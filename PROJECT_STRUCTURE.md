# Project Structure — File Wheel

Reference map of every directory and file in **File Wheel**, organized as a **Rust Cargo Workspace (Multi-Crate)**.

> **Note:** Keep this document in sync with the repository on every file or folder change (see `.agents/rules/project-maintenance.md`).

## Workspace Layout

```text
file-wheel/
├── .agents/
│   └── rules/
│       ├── documentation-style.md     # Plain-English writing style guide for README, CHANGELOG, and GitHub Releases
│       └── project-maintenance.md     # Rules requiring CHANGELOG.md & PROJECT_STRUCTURE.md updates
├── .github/
│   └── workflows/
│       ├── ci.yml                     # GitHub Actions: runs cargo test, clippy (-D warnings), and JS syntax checks on main
│       └── release.yml                # GitHub Actions: tests, builds NSIS .exe, signs .sig, generates latest.json & publishes Release
├── .impeccable/
│   └── design.json                    # Impeccable design system sidecar (tonal ramps, shadows, motion, HTML/CSS previews)
├── .gitignore                         # Ignores build artifacts, local dist/ outputs, .exe/.sig installers, and temp files
├── build-local.bat                    # Local Windows build helper (portable .exe, unsigned NSIS installer, or tauri dev -> dist/)
├── Cargo.lock                         # Locked dependency graph for the Cargo Workspace
├── Cargo.toml                         # Cargo Workspace root (members & shared dependencies)
├── CHANGELOG.md                       # Release history in plain English
├── DESIGN.md                          # Liquid Glass UI design system specification and tokens
├── PROJECT_STRUCTURE.md               # This project structure reference
├── README.md                          # Overview, installation, usage, and build instructions
├── docs/
│   └── images/
│       ├── settings-preview.png       # README preview of the solid monochrome Settings window
│       └── wheel-preview.png          # README preview of the 3-category Liquid Glass radial wheel
├── crates/                            # All workspace crates
    ├── fw-converter/                  # Pure Rust library: offline image conversion, SVG rasterization, resizing, rotating, metadata stripping, PDF tools, ZIP/7Z & optional RAR, Batch Rename & SHA-256
    │   ├── Cargo.toml                 # Crate manifest (pure-Rust `image` v0.25, `lopdf` v0.34, `resvg` v0.45, `zip` v9, `sevenz-rust2` v0.30, `sha2` v0.11, `flate2`, `crc32fast`)
    │   ├── src/
    │   │   ├── lib.rs                 # Public API re-exports (`convert_*`, `resize_*`, `rotate_*`, `strip_metadata_*`, `merge_pdfs_*`, `split_pdf_*`, `compress_with_options`, `extract_archive_with_password`, `preview_batch_rename`, `execute_batch_rename`, `undo_batch_rename`, `sha256_*`, `decode_image_for_clipboard`, ...)
    │   │   ├── error.rs               # `ConvertError` enum (including `PasswordRequired` and `InvalidPassword`)
    │   │   ├── imaging.rs             # EXIF auto-orient image decoder, `resvg` SVG rasterizer & RGBA-to-RGB8 flattening helpers
    │   │   ├── naming.rs              # Non-colliding output filenames (`_1`, `_2`, `_merged`, suffixes), `sanitize_archive_stem`, unique folders & custom output paths
    │   │   ├── archive/               # Multi-format compression category (`.zip`, `.7z`, optional `.rar`)
    │   │   │   ├── mod.rs             # `ArchiveFormat`, `CompressOptions`, recursive collector, AES-256 `.zip` & LZMA2/AES-256 `.7z` writers
    │   │   │   └── rar.rs             # Auto-detection & silent `CREATE_NO_WINDOW` wrapper for installed `WinRAR\Rar.exe` / `UnRAR.exe`
    │   │   ├── convert/               # Single/batch format conversion category
    │   │   │   ├── mod.rs             # `ConvertOptions`, `convert_file*`, and `convert_batch*` orchestration
    │   │   │   ├── format.rs          # `ImageFormat`, raster/SVG source detection, and source-extension hiding
    │   │   │   └── raster.rs          # Raster encoding & conversion (`PNG`, `JPG` quality, `WEBP` lossless, `ICO`, `BMP`)
    │   │   ├── extract/               # Safe archive extraction category (`.zip`, `.7z`, optional `.rar`)
    │   │   │   └── mod.rs             # `extract_archive_with_password` (`zip` v9 + `sevenz-rust2` + optional `UnRAR`), AES-256/ZipCrypto unlock, Zip-Slip guard & 2 GiB cap
    │   │   ├── merge/                 # Multi-file merge & archive category
    │   │   │   ├── mod.rs             # `merge_to_pdf*` and `merge_to_zip*` orchestration
    │   │   │   ├── pdf.rs             # Single-page & multi-page PDF 1.4 image writer with configurable JPEG quality
    │   │   │   └── zip.rs             # Pure-Rust PKZIP 2.0 archiver with recursive Folder -> ZIP, empty dirs & UTF-8 filenames
    │   │   ├── hash/                  # Streaming SHA-256 checksum utility
    │   │   │   └── mod.rs             # `sha256_file_hex` (64 KiB streaming) and parallel `sha256_batch_lines`
    │   │   ├── pdf_tools/             # Real PDF document manipulation category (`lopdf`)
    │   │   │   └── mod.rs             # `is_pdf_document`, `merge_pdfs_with_options`, `split_pdf_with_options`, and `rotate_pdf_with_options`
    │   │   ├── privacy/               # Image privacy & metadata cleanup category
    │   │   │   └── mod.rs             # `strip_metadata_with_options` (lossless JPEG/PNG stripping + EXIF auto-orient fallback)
    │   │   ├── rename/                # Safe Batch Rename & 1-step Undo category
    │   │   │   └── mod.rs             # `preview_batch_rename`, two-phase `execute_batch_rename`, and `undo_batch_rename`
    │   │   ├── resize/                # Quick image downscaling category
    │   │   │   └── mod.rs             # `ResizePreset` (`50%`, `1920 px`, `1080 px`) with Lanczos3, vector-sharp SVG & no-upscale guard
    │   │   └── rotate/                # Quick orthogonal image rotation category
    │   │       └── mod.rs             # `RotateDirection` & `rotate_image_with_options` (EXIF auto-orient + SVG/raster)
    │   └── tests/
    │       └── converter_tests.rs     # Integration tests covering formats, quality, resize, Folder->ZIP, PDF merge/split, EXIF/strip, SVG & ZIP security
    ├── fw-win32/                      # Windows API library: hooks, Explorer/Desktop Shell COM, single-instance, Recycle Bin & startup registry
    │   ├── Cargo.toml                 # Crate manifest (`windows` v0.58)
    │   └── src/
    │       ├── lib.rs                 # Public API of `fw-win32`
    │       ├── clipboard.rs           # Native Win32 clipboard helpers (`CF_UNICODETEXT` and dual `"PNG"` + `CF_DIB` image copy)
    │       ├── error.rs               # `Win32Error` enum
    │       ├── hook.rs                # `WH_MOUSE_LL` (live adjustable hold delay) & `WH_KEYBOARD_LL` (`Esc` cancel)
    │       ├── recycle.rs             # Moves files silently to the Windows Recycle Bin (`SHFileOperationW` + `FOF_ALLOWUNDO`)
    │       ├── shell.rs               # Reads selected files from File Explorer (incl. Win11 tabs) & Desktop via COM
    │       ├── single_instance.rs     # Session-scoped Win32 Named Mutex & activation event preventing duplicate tray icons
    │       └── startup.rs             # Reads/toggles Windows auto-start (`HKCU\...\Run` + `StartupApproved\Run`)
    └── fw-app/                        # Tauri v2 desktop app: Overlay Window, Toast, System Tray & NSIS Installer
        ├── build.rs                   # Tauri build script (`tauri_build::build()`)
        ├── Cargo.toml                 # App manifest (`fw-converter`, `fw-win32`, `tauri` v2, dialog, process, updater)
        ├── tauri.conf.json            # Tauri v2 windows (`wheel`, `toast`, `settings`, `archive`, `rename`), NSIS `.exe` bundle, and updater config
        ├── capabilities/
        │   └── default.json           # WebView capabilities for `wheel`, `toast`, `settings`, `archive`, and `rename` (`core`, `dialog`, `process`, `updater`)
        ├── icons/                     # Application, installer, and tray icon assets
        │   ├── app/                   # App & taskbar icons (`icon.ico`, `icon.png`, `icon-paused.png`, `32x32`..`128x128@2x.png`, `source-icon.png`)
        │   ├── installer/             # Windows NSIS installer branding bitmaps (`nsis-header.bmp`, `nsis-sidebar.bmp`)
        │   └── tray/                  # Theme-adaptive achromatic Liquid Glass 32×32 System Tray menu icons
        │       ├── dark/              # Dark theme icons (`pause.png`, `resume.png`, `settings.png`, `theme.png`, `update.png`, `quit.png`)
        │       └── light/             # Light theme icons (`pause.png`, `resume.png`, `settings.png`, `theme.png`, `update.png`, `quit.png`)
        ├── src/
        │   ├── main.rs                # Binary entry point (hides console in Release builds and calls `fw_app::run()`)
        │   ├── lib.rs                 # App setup: single-instance guard, `settings.json` persistence, clamped wheel overlay & Recycle Bin flow
        │   ├── commands.rs            # Target calculation, IPC DTOs, `get_settings`/`update_settings`, folder picker/open, `reveal_in_explorer`, and `hide_toast`
        │   ├── state.rs               # Shared state (`AppState`, `UserSettings`, `ThemeMode`, `OutputLocation`), edge clamping & hit resolution
        │   └── tray.rs                # System Tray menu (`Pause / Resume`, `Settings`, `Theme: System/Dark/Light`, `Check for Updates`, `Quit`)
        └── ui/                        # WebView frontend (HTML / CSS / local SVG icons / vanilla ES modules)
            ├── archive.html           # Solid monochrome Compress Archive & Password Required dialog (`440×548`)
            ├── index.html             # Radial wheel overlay page (`wheel` window) with Liquid Glass SVG defs
            ├── rename.html            # Solid monochrome Batch Rename dialog (`540×604`) with live preview
            ├── settings.html          # Solid monochrome 4-tab Settings window (`General`, `Output`, `Recent`, `Updates`)
            ├── toast.html             # Bottom-right Toast notification page (`toast` window) with inline Undo button
            ├── components/            # UI components and offline monochrome icon registry
            │   ├── archive.js         # Archive dialog controller (name, `.zip`/`.7z`/`.rar` picker, destination, password show/hide & unlock retry)
            │   ├── icons.js           # Offline monochrome SVG icons (aligned with thesvg.org, inheriting `currentColor`)
            │   ├── radial-wheel.js    # Two-ring SVG wheel renderer (primary categories + expandable side sub-menus)
            │   ├── rename.js          # Batch Rename controller (Find/Replace, Prefix/Suffix, Case, Numbering & live preview)
            │   ├── settings.js        # Settings controller (4 tabs, startup, hold delay, theme, quality, custom folder, Recent history, Updates/rollback & reset)
            │   └── toast.js           # Clickable Toast notification controller with hover-to-pause & File Explorer reveal
            ├── styles/
            │   └── theme.css          # Achromatic Liquid Glass theme tokens (`System`, `Dark`, `Light`) and transitions
            └── utils/
                ├── geometry.js        # Polar math and annular sector SVG path generator
                ├── ipc.js             # Thin wrapper over Tauri v2 global IPC (`window.__TAURI__`)
                └── theme.js           # Applies `System / Dark / Light` theme mode and listens for live Tray changes
```

## Crate Responsibilities

| Crate | Kind | Core Responsibility | OS / UI Bound |
| :--- | :--- | :--- | :--- |
| `crates/fw-converter` | Library (`lib`) | Offline image conversion (`PNG`, `JPG`, `WEBP`, `PDF`, `ICO`, `BMP`), multi-page PDF merging, `.zip` archiving, and safe collision naming (`_1`, `_2`) | No (Pure Rust, reusable in CLI) |
| `crates/fw-win32` | Library (`lib`) | System-wide right-click hold detection (`WH_MOUSE_LL`, `WH_KEYBOARD_LL`) and Explorer / Desktop file selection via COM | Yes (Windows Win32 / COM) |
| `crates/fw-app` | Binary + Library (`bin` + `lib`) | Tauri v2 desktop app combining Modern Dark Glass wheel overlay, Toast, System Tray, auto-updater, and NSIS `.exe` installer | Yes (Tauri v2 + WebView) |

## Root Files

| File / Directory | Purpose |
| :--- | :--- |
| `.agents/rules/documentation-style.md` | Writing style rules for `README.md`, `CHANGELOG.md`, and GitHub Release notes |
| `.agents/rules/project-maintenance.md` | Maintenance rules keeping `CHANGELOG.md` and `PROJECT_STRUCTURE.md` accurate on every update |
| `.github/workflows/ci.yml` | Automated CI running `cargo test --workspace`, `cargo clippy -- -D warnings`, and JS syntax checks on `main` |
| `.github/workflows/release.yml` | Automated Windows release pipeline triggered on `v*` tags (tests workspace, builds `.exe`, signs `.sig`, generates `latest.json`, and publishes to GitHub Releases) |
| `docs/images/` | Preview screenshots embedded in `README.md` (`wheel-preview.png`, `settings-preview.png`) |
| `.impeccable/design.json` | Machine-readable Liquid Glass UI extensions (OKLCH tonal ramps, shadows, motion tokens, component previews) paired with `DESIGN.md` |
| `.gitignore` | Excludes build artifacts and local test outputs (`/target/`, `/dist/`, `*.exe`, `*.sig`, `latest.json`, etc.) |
| `build-local.bat` | Windows batch script to locally build a portable `.exe`, unsigned NSIS installer into `dist/`, or run `tauri dev` for testing |
| `Cargo.toml` / `Cargo.lock` | Cargo Workspace configuration and locked dependency versions |
| `CHANGELOG.md` | Plain-English release notes for each version |
| `DESIGN.md` | Liquid Glass UI design system specification, tokens, geometry, and visual rules |
| `PROJECT_STRUCTURE.md` | Repository layout and file reference |
| `README.md` | Project overview, install guide, and build instructions |

## Icons & UI Assets

- **Primary icon source:** Use SVG icons from **[theSVG](https://thesvg.org/)** (`https://thesvg.org/`) for UI icons under `crates/fw-app/ui/` (wheel format icons, Toast status icons, and supporting UI graphics).
- **Offline Tauri packaging:**
  - Store selected SVG icons locally inside `crates/fw-app/ui/` (such as `crates/fw-app/ui/components/icons.js`, or via the `thesvg` package if a bundler is added later) so the desktop app works 100% offline with instant rendering.
  - Keep application and Windows System Tray icons (`.ico`, `.png`) in `crates/fw-app/icons/`.
  - Prefer clean monochrome, outline, glass, or dark-mode icon variants that fit the **Modern Dark Glass** theme.
