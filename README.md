# File Wheel

Convert, resize, merge, and extract files directly inside Windows File Explorer or on the Desktop. **Hold right-click (default 250 ms)** on selected files, drag onto the action you want on the radial wheel, and release.

**[Download](https://github.com/COTKZA/file-wheel/releases)** · **[Report a problem](https://github.com/COTKZA/file-wheel/issues)** · **[Design System](DESIGN.md)** · **[Changelog](CHANGELOG.md)** · **[Project Structure](PROJECT_STRUCTURE.md)**

<p align="center">
  <img src="docs/images/wheel-preview.png" alt="File Wheel radial overlay showing Resize, Convert, and Merge" width="380" />
  &nbsp;&nbsp;
  <img src="docs/images/settings-preview.png" alt="File Wheel Settings window" width="350" />
</p>

## What it does

- **Adaptive radial wheel with sticky hover:** hold right-click over selected files or folders to open the wheel cleanly inside your monitor's usable work area (multi-monitor aware with screen-edge clamping). Images show a 4-category ring (**Edit** top, **Convert** left, **Merge** right, **Tools** bottom); `.pdf` files show **PDF** (`Split Pages`, `Rotate 90°`), **Tools**, and **Merge**/**Archive**; `.zip` / `.7z` (and `.rar` when WinRAR/UnRAR is installed) show **Extract** (`To Folder`, `Extract Here`, `Extract To…`), **Tools**, and **Archive**; any generic single file, folder, or multi-selection opens **Tools** + **Archive**. Sliding into the outer ring keeps the expanded category locked so diagonal drags never collapse the menu.
- **Convert images & SVG offline (6 formats):** converts raster images and **SVG** vectors (`resvg`) to **PNG**, **JPG**, **WEBP**, **PDF**, **ICO** (auto-scaled to ≤256×256), and **BMP**, automatically fixing phone photo EXIF orientation. Tiny SVG icons upscale cleanly to at least `512 px`.
- **Batch Rename dialog with live preview & 1-step Undo:** select 2+ files or folders and choose **Tools → Rename…** to apply **Find & Replace** (case-sensitive toggle), **Prefix / Suffix**, letter case (**Keep / lower / UPPER / Title**), and **Sequential Numbering** (`01`/`001`, prefix/suffix, or replace name). Uses two-phase temp staging so cyclic swaps (`a ↔ b`) and case-only renames succeed safely, detects conflicts before running, and shows an inline **Undo** button on the completion Toast.
- **Quick Clipboard & Rotate 90°:** copy images straight into the Windows clipboard (**`PNG` + `CF_DIB`** preserving alpha transparency in Discord/LINE/Chrome/Word), copy clean file paths (`Copy Path`), compute streaming **SHA-256** checksums across CPU cores (`SHA-256`), and rotate images, SVGs, or PDFs **90° CW** into non-overwriting `_rot90` copies.
- **Privacy — Strip EXIF / GPS:** removes EXIF, GPS location, camera info, XMP, and text metadata into `<name>_clean.<ext>` — losslessly on upright JPEG and PNG files, and with EXIF auto-orientation when rotated.
- **Real PDF tools (`Merge PDF` & `Split Pages`):** powered by pure-Rust `lopdf`, merges multiple `.pdf` documents offline or splits any `.pdf` into individual page files inside `<name>_pages\`.
- **Folder → ZIP & Compress Archive dialog (`.zip`, `.7z`, optional `.rar`):** use **ZIP Here** for one-flick pure-Rust archiving (preserving empty subfolders and UTF-8 names), or choose **Compress…** to set a custom filename, pick any destination folder, choose **`.zip`** (DEFLATE + optional **AES-256**), **`.7z`** (LZMA2 + optional **AES-256**), or **`.rar`** (automatically enabled when `WinRAR\Rar.exe` is installed), and lock with a password.
- **Safe offline extraction with password unlock:** right-click-hold `.zip`, `.7z`, or `.rar` (when WinRAR/UnRAR is installed) to extract **To Folder** (`<name>\`), **Extract Here**, or **Extract To…** (native folder picker). Supports plain, ZipCrypto, AES-128/192/256, and ZIP64 archives with Zip-Slip path blocking and a 2 GiB safety limit. Password-protected archives automatically open the **Password Required** dialog (inline retry on wrong password, never saved to disk).
- **Live progress & clickable Toasts:** batch conversions, resizes, metadata cleanup, merges, splits, and extractions show a persistent **Working…** Toast with a live counter (for example `Converted 4 of 12…`) and summarize multiple failures clearly. Click any completed Toast to open File Explorer highlighting the created file (`/select`) or opening the extracted/split folder directly. Hovering pauses auto-dismiss.
- **4-tab Settings window (`General`, `Output`, `Recent`, `Updates`):**
  - **General:** **Start with Windows** (default **Off**), **Right-click Hold Delay** (`150 ms – 500 ms` with clickable presets), and **Theme** (**System**, **Dark**, **Light**) synced with the System Tray.
  - **Output:** **Output Quality** (**Small 80%**, **Balanced 90%**, **Max 100%**), **Save Location** (**Same folder** or **Custom** with native **Browse…** / **Open**), and **Move Originals to Recycle Bin** (default **Off**; **Convert only**).
  - **Recent:** last 5 processed files/folders persisted in `history.json` with one-click **Open** and **Clear**.
  - **Updates:** **Check version**, **Update now**, optional **Check for Updates Automatically** daily toggle (default **Off**), and **Previous Versions** rollback verified with minisign before launch.
  - **Reset defaults** with two-step inline confirmation.
- **Single-instance quiet tray app with paused icon:** prevents duplicate tray icons using a Win32 Named Mutex, and swaps the taskbar tray icon to a dimmed pause badge (`icon-paused.png`) whenever **Pause** is active.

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
