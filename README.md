# PdfCraft for iOS & iPadOS

An unofficial community fork of [storytold/pdfcraft](https://github.com/storytold/pdfcraft) patched to compile for `aarch64-apple-ios` and package an unsigned `.ipa` for sideloading on iPadOS and iOS 17.0+.

> **Note:** This is an experimental community build and is not affiliated with Storytold / ArtCraft. For desktop (macOS, Windows, Linux) or web builds, see the upstream [storytold/pdfcraft](https://github.com/storytold/pdfcraft) repository.

## Download & Sideload

1. Download the latest `PdfCraft-ios-*.ipa` from the [Releases](https://github.com/surfrpt1/pdfcraft/releases) page.
2. Re-sign and install the unsigned `.ipa` onto your iPad or iPhone using **AltStore**, **SideStore**, **Sideloadly**, or **LiveContainer**.
   - **Minimum OS:** iOS / iPadOS 17.0 (`arm64`, Metal)
   - **Bundle ID:** `com.surfrpt1.pdfcraft`

## What's Included

- **Upstream PdfCraft (v0.23.1 base):** Full PDF viewing, editing, annotations, forms, redaction, rendering, and OCR engine running natively on Metal (`wgpu`).
- **Native iOS File Picker:** Uses `UIDocumentPickerViewController` (via `spike/ios/rfd-stub`) to import PDFs, images, and documents into the app sandbox.
- **Files App & Share Sheet Integration:** Saving writes to the app's `Documents` folder (exposed in the Apple **Files** app via `UIFileSharingEnabled`) and opens the native iOS share sheet so you can export or save anywhere.
- **Bundled OCR Models:** Includes `text-detection.onnx` and `text-recognition.onnx` inside `PdfCraft.app/models/`.

## iOS Port Architecture

Only minimal, target-gated changes are maintained on top of upstream:

- **`spike/ios/rfd-stub/`** — Patched in via `[patch.crates-io]` in root `Cargo.toml` to provide an `rfd` 0.17.2-compatible iOS implementation backed by `UIKit` (`UIDocumentPickerViewController` and `UIActivityViewController`).
- **Metal-only renderer (`wgpu`)** — Drops `eframe`'s `glow` (OpenGL), `wayland`, `x11`, and desktop `clipboard` features on `target_os = "ios"` (`apps/pdfcraft/Cargo.toml`, `crates/ui-egui/Cargo.toml`, `apps/pdfcraft/src/main.rs`, `apps/pdfcraft/src/compatibility_frame.rs`, `crates/ui-egui/src/app.rs`).
- **In-app clipboard & save flow** — Uses `MemoryClipboard` on iOS (`crates/ui-egui/src/app.rs`, `crates/ui-egui/src/canvas/image_pick.rs`) and triggers Save As + iOS share sheet on save (`crates/ui-egui/src/editing/save.rs`).

## Building & Publishing Releases (GitHub Actions)

- **Build IPA:** Go to **Actions → `ios-ipa` → Run workflow** on `main`. Compiles `pdfcraft` for `aarch64-apple-ios`, bundles icons and ONNX OCR models, and uploads the unsigned `.ipa` as a workflow artifact.
- **Publish Release:** Go to **Actions → `ios-release` → Run workflow**, enter the completed `ios-ipa` run ID, release tag, and title to publish the `.ipa` directly to **Releases**.

## License

Licensed under the same terms as upstream [storytold/pdfcraft](https://github.com/storytold/pdfcraft) — dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE). See [NOTICE](NOTICE) and [ATTRIBUTION.md](ATTRIBUTION.md) for third-party credits.
