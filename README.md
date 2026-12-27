# File Wheel

Convert images directly inside Windows File Explorer or on the Desktop. **Hold right-click (~250 ms)** on one or more image files, drag toward the format you want on the radial wheel, and release.

**[Download](https://github.com/COTKZA/file-wheel/releases)** · **[Report a problem](https://github.com/COTKZA/file-wheel/issues)** · **[Changelog](CHANGELOG.md)** · **[Project Structure](PROJECT_STRUCTURE.md)**

## What it does

- **Right-click hold radial wheel:** hold the right mouse button for ~250 ms over image files in File Explorer (including Windows 11 tabs) or on the Desktop, flick to a format, and release to convert immediately. Release in the center or press `Esc` to cancel. Normal right-clicks and right-drags are untouched.
- **Six output formats, 100% offline:** converts to **PNG**, **JPG**, **WEBP**, **PDF**, **ICO** (auto-scaled to ≤256×256), and **BMP**. Automatically hides the source extension when all selected files share the same format, and supports converting multiple selected files at once.
- **Non-destructive saving:** writes output files into the same folder as the originals, never deletes source files, and appends `_1`, `_2`, etc. when a file with the target name already exists.
- **Modern Dark Glass UI:** translucent, click-through radial wheel overlay with smooth highlight feedback and a bottom-right Toast notification when conversions finish.
- **Quiet background tray app:** lives in the Windows System Tray with **Pause / Resume**, **Check for Updates**, and **Quit**.

## Install

### Windows installer (`.exe`)

1. Download the latest `file-wheel-<version>-x64-setup.exe` from the [GitHub Releases](https://github.com/COTKZA/file-wheel/releases) page.
2. Run the installer — it installs for the current user without requiring administrator privileges.
3. Once running, File Wheel stays in the System Tray (bottom-right taskbar area).

### Updates

Right-click the **File Wheel** icon in the System Tray and choose **Check for Updates**. The app checks `latest.json` from GitHub Releases, verifies the release signature before installing, and restarts automatically when you confirm.

## Requirements

- Windows 10 or Windows 11 (64-bit) with WebView2 (preinstalled on Windows 11 and updated Windows 10).

## Build from source

You need **Rust** (via `rustup` with the `x86_64-pc-windows-msvc` toolchain), **Visual Studio Build Tools** (Desktop development with C++), and the **Tauri CLI v2** (`npm install -g @tauri-apps/cli@^2` or `cargo install tauri-cli --version "^2"`).

```powershell
# Run core converter tests
cargo test -p fw-converter

# Check the entire workspace
cargo check --workspace

# Run the desktop app in development mode
cd crates\fw-app
tauri dev

# Build the Windows NSIS installer (.exe)
cd crates\fw-app
tauri build
```

The installer is generated in `target\release\bundle\nsis\`.

## Project layout

File Wheel is organized as a multi-crate Rust Cargo Workspace under `crates/`:

- `crates/fw-converter` — pure Rust offline image & PDF conversion engine (reusable outside Tauri/Windows).
- `crates/fw-win32` — low-level Windows mouse/keyboard hooks (`WH_MOUSE_LL`, `WH_KEYBOARD_LL`) and File Explorer / Desktop Shell COM selection queries.
- `crates/fw-app` — Tauri v2 desktop application, Modern Dark Glass WebView UI, System Tray, auto-updater, and NSIS installer configuration.

See [PROJECT_STRUCTURE.md](PROJECT_STRUCTURE.md) for the full directory tree and file descriptions.

## License

Released under the **MIT License**.
