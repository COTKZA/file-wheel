# File Wheel

Convert, resize, merge, and extract files directly inside Windows File Explorer or on the Desktop. **Hold right-click (default 250 ms)** on selected files, drag onto the action you want on the radial wheel, and release.

**[Download](https://github.com/COTKZA/file-wheel/releases)** · **[Report a problem](https://github.com/COTKZA/file-wheel/issues)** · **[Design System](DESIGN.md)** · **[Changelog](CHANGELOG.md)** · **[Project Structure](PROJECT_STRUCTURE.md)**

<p align="center">
  <img src="docs/images/wheel-preview.png" alt="File Wheel radial overlay showing Resize, Convert, and Merge" width="380" />
  &nbsp;&nbsp;
  <img src="docs/images/settings-preview.png" alt="File Wheel Settings window" width="350" />
</p>

## What it does

- **Adaptive radial wheel with sticky hover:** hold right-click over selected files to open the wheel cleanly inside your monitor's usable work area (multi-monitor aware with screen-edge clamping). Images show a 3-category ring (**Resize** top, **Convert** lower-left, **Merge** lower-right); `.zip` archives show **Extract** (paired with **Merge** when 2+ files are selected). Sliding into the outer ring keeps the expanded category locked so diagonal drags never collapse the menu. Release in the center, on an inner wedge, or press `Esc` to cancel.
- **Convert images offline (6 formats):** converts images to **PNG**, **JPG**, **WEBP**, **PDF**, **ICO** (auto-scaled to ≤256×256), and **BMP**. Hides the source extension when all selected images share the same format, and supports batch conversion.
- **Quick image resize:** downscales images offline using `Lanczos3` to **`50%`**, **`1920 px`**, or **`1080 px`** (longest side), preserving aspect ratio and never upscaling smaller images. Keeps the source format (falling back to PNG for GIF/TIFF) and appends `_50pct`, `_1920px`, or `_1080px`.
- **Merge into multi-page PDF or `.zip`:** stitches multiple images sequentially into one PDF (`<name>_merged.pdf`), or packs any two or more files into a UTF-8 `.zip` archive (`<name>_merged.zip`).
- **Safe offline `.zip` extraction:** right-click-hold a `.zip` file to extract **To Folder** (`<name>\`) or **Extract Here** (with collision-safe `_1`/`_2` renaming). Written in pure Rust with Central Directory parsing, CRC-32 verification, Zip-Slip path blocking, and a 2 GiB extraction safety cap. Password-protected and ZIP64 archives return a clear error.
- **Live progress & clickable Toasts:** batch conversions, resizes, merges, and extractions show a persistent **Working…** Toast with a live counter (for example `Converting 4 of 12…`) and summarize multiple failures clearly. Click any completed Toast to open File Explorer highlighting the created file (`/select`) or opening the extracted folder directly. Hovering pauses auto-dismiss.
- **Flexible output & Settings window:** open **Settings** (`480×576`, two tabs: **General** and **Output**) from the System Tray to configure:
  - **Start with Windows** (`On` / `Off`, default `Off`) via `HKCU\...\Run`.
  - **Right-click Hold Delay** (`150 ms – 500 ms`, default `250 ms`, with clickable presets) applied live to the Win32 mouse hook.
  - **Theme** (**System**, **Dark**, or **Light**) with miniature wheel preview cards synced with the System Tray menu.
  - **Output Quality** (**Small 80%**, **Balanced 90%**, **Max 100%**) for JPG and embedded PDF JPEGs (pure-Rust WEBP encodes losslessly).
  - **Save Location** (**Same folder** by default, or **Custom** with native **Browse…** and **Open** buttons).
  - **Move Originals to Recycle Bin** (default **Off**; **Convert only**, never removes originals on Resize, Merge, or Extract).
  - **Reset defaults** with two-step inline confirmation.
- **Single-instance quiet tray app:** prevents duplicate tray icons using a Win32 Named Mutex — launching File Wheel again focuses the existing **Settings** window.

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
# Run all workspace tests
cargo test --workspace

# Run Clippy with warnings treated as errors
cargo clippy --workspace --all-targets -- -D warnings

# Run the desktop app in development mode
cd crates\fw-app
tauri dev

# Build the Windows NSIS installer (.exe)
cd crates\fw-app
tauri build
```

You can also use `build-local.bat` for quick local test builds into `dist\`.

## Project layout

File Wheel is organized as a multi-crate Rust Cargo Workspace under `crates/`:

- `crates/fw-converter` — pure Rust offline image conversion, resizing, PDF/ZIP merging, and ZIP extraction engine (reusable outside Tauri/Windows).
- `crates/fw-win32` — low-level Windows mouse/keyboard hooks (`WH_MOUSE_LL`, `WH_KEYBOARD_LL`), File Explorer / Desktop Shell COM selection queries, single-instance guard, Recycle Bin deletion, and startup registry management.
- `crates/fw-app` — Tauri v2 desktop application, Achromatic Liquid Glass overlay & Toast, solid monochrome Settings window, System Tray, auto-updater, and NSIS installer configuration.

See [PROJECT_STRUCTURE.md](PROJECT_STRUCTURE.md) for the full directory tree and file descriptions.

## License

Released under the **MIT License**.
