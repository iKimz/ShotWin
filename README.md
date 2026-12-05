# Shotwin

A native Windows screenshot editor built in Rust. Capture a screen, region, or window, then annotate, redact, copy, or save the image locally.

[![Windows CI](https://github.com/iKimz/ShotWin/actions/workflows/ci.yml/badge.svg)](https://github.com/iKimz/ShotWin/actions/workflows/ci.yml)
[![GitHub Release](https://img.shields.io/github/v/release/iKimz/ShotWin)](https://github.com/iKimz/ShotWin/releases/latest)

## Download

Download the **Windows x64 executable** from [GitHub Releases](https://github.com/iKimz/ShotWin/releases/latest) and open it. The release also provides a SHA-256 checksum.

## Quick start

| Action | Default shortcut |
| --- | --- |
| Capture the screen under the pointer | Ctrl+Shift+3 |
| Select a region on the desktop | Ctrl+Shift+4 |
| Select a visible window | Ctrl+Shift+5 |
| Repeat the last successful region | Ctrl+Shift+7 |
| Open an image | Ctrl+O |
| Paste an image | Ctrl+V |
| Copy the edited image | Ctrl+C |
| Save a timestamped PNG to Desktop | Ctrl+S |
| Undo / redo | Ctrl+Z / Ctrl+Y |

Change the capture bindings in **Shortcuts**. Repeat uses the most recent successful region in the current session. Esc cancels the live selector. In Region, use Enter to anchor and confirm the selection. Arrow keys move by one pixel, and Shift+arrow moves by ten. In Window, Enter captures the highlighted window.

```mermaid
flowchart LR
    Capture["Screen, region, or window"] --> Editor["Edit image"]
    Import["Open or paste"] --> Editor
    History["Session history"] --> Editor
    Editor --> Copy["Copy image"]
    Editor --> Save["Save or resize and export"]
```

## Editor

- **Annotate** with arrows, lines, shapes, highlights, numbers, or text. Text supports Thai combining marks.
- **Edit annotations** by choosing Inspect and clicking an annotation. Use the controls to change position, size, color, or text. Raster edits such as crop, resize, blur, and redaction flatten existing annotations. Undo restores the editable version when available.
- **Protect sensitive details** with solid redaction, blur, or pixelate. Review the exported result before sharing.
- **Resize and export** from **Image options → Resize image**. Set the output dimensions, then apply the resize or open Save As. Save As supports PNG, JPEG, and WebP.
- **Return to earlier images** using **History**. It keeps up to eight recent image snapshots within a 128 MiB limit and clears when Shotwin exits. Use **Resume editing** to return to the current image and its undo history.
- **Inspect and recognize** with the color picker, ruler, QR reader, and Windows OCR. OCR requires a signed, installed MSIX with package identity and the selected Windows OCR language.

## Build and package

Shotwin is licensed under the [MIT License](LICENSE). Tag a release as `v*` to publish a standalone Windows x64 executable and its SHA-256 checksum; see the [publishing guide](docs/publishing.md). The executable is unsigned.

Use Windows 11 x64, Rust MSVC and the Visual Studio Desktop development with C++ workload. Use the Windows SDK for MSIX.

    cargo run --locked
    cargo fmt --all -- --check
    cargo clippy --locked --all-targets -- -D warnings
    cargo test --locked
    cargo build --locked --release
    pwsh -File packaging/build-msix.ps1

The standalone program is `target/release/shotwin.exe`. If that executable is running, exit its instance before rebuilding or use `cargo build --locked --release --target x86_64-pc-windows-msvc` to build an executable at a separate path. The packaging script emits target/Shotwin-x64.msix by default. Supply an available code-signing certificate thumbprint and matching publisher for a signed MSIX. See [development and verification](docs/development.md) for details. [Publishing checklist](docs/publishing.md) · [Architecture design archive](docs/design.md) · [Low-level design archive](docs/low-level-design.md) · [Diagrams archive](docs/diagrams.html)
