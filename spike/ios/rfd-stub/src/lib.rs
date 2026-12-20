//! SPIKE-ONLY backing for the `rfd` 0.17 API surface used by pdfcraft.
//!
//! Upstream `rfd` has no iOS backend. This crate is swapped in via
//! `[patch.crates-io]` on the spike branch only.
//!
//! IMPORTANT: pdfcraft creates the pick future on the UI thread but polls it
//! on a worker thread (`pickers.rs`: "creating the future shows the panel").
//! So like real `rfd`, presentation happens eagerly inside the (non-async)
//! `pick_*` constructors, never on first poll.
//!
//! - Other targets: constructors resolve to "picked nothing".
//! - iOS: file picking goes through `UIDocumentPickerViewController` in Import
//!   mode (single tap picks; system copies into the sandbox); folder/save
//!   panels ask for a destination.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};

/// Builder for an async file dialog. File-type filters are collected and, on
/// iOS, become the picker's document types.
#[derive(Debug, Clone, Default)]
pub struct AsyncFileDialog {
    filters: Vec<String>,
}

impl AsyncFileDialog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_filter(mut self, _name: impl Into<String>, extensions: &[impl ToString]) -> Self {
        self.filters
            .extend(extensions.iter().map(|e| e.to_string().to_ascii_lowercase()));
        self
    }

    pub fn set_directory<P: AsRef<Path>>(self, _path: P) -> Self {
        self
    }

    pub fn set_file_name(self, file_name: impl Into<String>) -> Self {
        *SAVE_NAME.lock().unwrap() = Some(file_name.into());
        self
    }

    pub fn set_title(self, _title: impl Into<String>) -> Self {
        self
    }

    pub fn set_can_create_directories(self, _can: bool) -> Self {
        self
    }
    pub fn set_parent<W: ?Sized>(self, _parent: &W) -> Self {
        self
    }
    
    pub fn pick_file(self) -> impl Future<Output = Option<FileHandle>> {
        // NOTE: `pick_now` must run HERE (UI thread at tap time), not inside
        // the async block (which first polls on a worker thread).
        #[cfg(target_os = "ios")]
        {
            let fut = ios_impl::pick_now(false, self.filters);
            return async move {
                fut.await
                    .into_iter()
                    .next()
                    .map(FileHandle::from_path)
            };
        }
        #[cfg(not(target_os = "ios"))]
        {
            async move { None }
        }
    }

    pub fn pick_files(self) -> impl Future<Output = Option<Vec<FileHandle>>> {
        // NOTE: same as `pick_file`: present now, await later.
        #[cfg(target_os = "ios")]
        {
            let fut = ios_impl::pick_now(true, self.filters);
            return async move {
                let paths = fut.await;
                if paths.is_empty() {
                    None
                } else {
                    Some(paths.into_iter().map(FileHandle::from_path).collect())
                }
            };
        }
        #[cfg(not(target_os = "ios"))]
        {
            async move { None }
        }
    }

    pub fn pick_folder(self) -> impl Future<Output = Option<FileHandle>> {
        // NOTE: presents now (UI thread), like `pick_file`.
        #[cfg(target_os = "ios")]
        {
            let fut = ios_impl::folder_now(false);
            return async move {
                fut.await
                    .into_iter()
                    .next()
                    .map(FileHandle::from_path)
            };
        }
        #[cfg(not(target_os = "ios"))]
        {
            async move { sandbox_fallback_dir().map(FileHandle::from_path) }
        }
    }

    pub fn pick_folders(self) -> impl Future<Output = Option<Vec<FileHandle>>> {
        // NOTE: presents now (UI thread), like `pick_file`.
        #[cfg(target_os = "ios")]
        {
            let fut = ios_impl::folder_now(true);
            return async move {
                let paths = fut.await;
                if paths.is_empty() {
                    None
                } else {
                    Some(paths.into_iter().map(FileHandle::from_path).collect())
                }
            };
        }
        #[cfg(not(target_os = "ios"))]
        {
            async move { sandbox_fallback_dir().map(|p| vec![FileHandle::from_path(p)]) }
        }
    }

    pub fn pick_file_or_folder(self) -> impl Future<Output = Option<FileHandle>> {
        self.pick_file()
    }

    pub fn pick_files_or_folders(
        self,
    ) -> impl Future<Output = Option<Vec<FileHandle>>> {
        self.pick_files()
    }

    pub fn save_file(self) -> impl Future<Output = Option<FileHandle>> {
        // iOS: write straight to sandboxed Documents (visible in Files); the
        // app presents the share sheet afterwards for the real destination.
        // Other targets keep the folder picker.
        #[cfg(target_os = "ios")]
        {
            async move {
                let name = take_name().unwrap_or_else(|| "document.pdf".to_string());
                let mut path = sandbox_fallback_dir()?;
                path.push(uniquify(&path, &name));
                Some(FileHandle::from_path(path))
            }
        }
        #[cfg(not(target_os = "ios"))]
        {
            async move {
                let name = take_name().unwrap_or_else(|| "document.pdf".to_string());
                let mut path = sandbox_fallback_dir()?;
                path.push(uniquify(&path, &name));
                Some(FileHandle::from_path(path))
            }
        }
    }
}

/// Handle to a picked file.
#[derive(Debug, Clone, Default)]
pub struct FileHandle {
    path: PathBuf,
}

impl FileHandle {
    fn from_path(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn file_name(&self) -> String {
        self.path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub async fn read(&self) -> Vec<u8> {
        std::fs::read(&self.path).unwrap_or_default()
    }

    pub async fn write(&self, data: &[u8]) -> std::io::Result<()> {
        std::fs::write(&self.path, data)
    }

    pub fn inner(&self) -> &Path {
        &self.path
    }
}

static SAVE_NAME: Mutex<Option<String>> = Mutex::new(None);

fn take_name() -> Option<String> {
    SAVE_NAME.lock().unwrap().take()
}

/// Uniquified file name inside `dir` so saves never silently overwrite.
fn uniquify(dir: &Path, name: &str) -> String {
    if !dir.join(name).exists() {
        return name.to_string();
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    for n in 2..1000 {
        let candidate = format!("{stem} ({n}){ext}");
        if !dir.join(&candidate).exists() {
            return candidate;
        }
    }
    name.to_string()
}

/// App sandbox Documents directory (visible in Files with
/// `UIFileSharingEnabled`). Created on demand.
fn sandbox_fallback_dir() -> Option<PathBuf> {
    let home = std::env::var("HOME").ok()?;
    let docs = PathBuf::from(home).join("Documents");
    std::fs::create_dir_all(&docs).ok()?;
    Some(docs)
}

#[cfg(target_os = "ios")]
mod ios_impl;

/// Present the iOS share sheet for an already-written file (call right after
/// saving, on the UI thread). Returns false when no window is available.
#[cfg(target_os = "ios")]
pub fn ios_share_file(path: &Path) -> bool {
    ios_impl::share_file(path)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MessageLevel {
    #[default]
    Info,
    Warning,
    Error,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum MessageButtons {
    #[default]
    Ok,
    OkCancel,
    YesNo,
    YesNoCancel,
    OkCustom(String),
    OkCancelCustom(String, String),
    YesNoCancelCustom(String, String, String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum MessageDialogResult {
    Yes,
    No,
    #[default]
    Ok,
    Cancel,
    Custom(String),
}

#[derive(Clone, Debug, Default)]
pub struct MessageDialog;

impl MessageDialog {
    pub fn new() -> Self { Self }
    pub fn set_level(self, _level: MessageLevel) -> Self { self }
    pub fn set_title(self, _title: impl Into<String>) -> Self { self }
    pub fn set_description(self, _text: impl Into<String>) -> Self { self }
    pub fn set_buttons(self, _buttons: MessageButtons) -> Self { self }
    pub fn show(self) -> MessageDialogResult { MessageDialogResult::Ok }
}
#[derive(Clone, Debug, Default)]
pub struct AsyncMessageDialog;
impl AsyncMessageDialog {
    pub fn new() -> Self { Self }
    pub fn set_level(self, _level: MessageLevel) -> Self { self }
    pub fn set_title(self, _title: impl Into<String>) -> Self { self }
    pub fn set_description(self, _text: impl Into<String>) -> Self { self }
    pub fn set_buttons(self, _buttons: MessageButtons) -> Self { self }
    pub fn set_parent<W: ?Sized>(self, _parent: &W) -> Self { self }
    pub fn show(self) -> impl Future<Output = MessageDialogResult> {
        async { MessageDialogResult::Ok }
    }
}
