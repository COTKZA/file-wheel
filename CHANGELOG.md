# Changelog

Plain-English release notes for **File Wheel**.

## Unreleased - Full v1 engine, Win32 hooks, Dark Glass UI, and Windows installer

- **Offline image conversion (`fw-converter`):** converts images locally without external tools. Supports **PNG**, **JPG** (flattens transparency onto white), **WEBP**, **ICO** (automatically fits within 256×256), **BMP**, and single-page **PDF** (PDF 1.4 with embedded JPEG).
- **Safe output naming:** saves converted files next to the original without overwriting or deleting it. Existing filenames automatically get `_1`, `_2`, and so on.
- **Right-click hold gesture (`fw-win32`):** holds on the right mouse button for 250 ms (`WH_MOUSE_LL`) open the radial wheel when the cursor is over supported image files in File Explorer (including Windows 11 tabs) or on the Desktop. Short right-clicks and normal right-drag keep working natively, and pressing `Esc` cancels at any time.
- **Modern Dark Glass overlay and Toast (`fw-app`):** frameless, click-through radial wheel that hides the source file's own extension when all selected files share the same format, plus a bottom-right Toast notification showing conversion results. Uses local offline SVG icons aligned with [theSVG](https://thesvg.org/).
- **Windows `.exe` installer and built-in updates:** packages as a lightweight NSIS installer (`File Wheel_0.1.0_x64-setup.exe`), adds **Check for Updates** to the System Tray menu (`tauri-plugin-updater` + `tauri-plugin-process` + `tauri-plugin-dialog`), and ships a GitHub Actions workflow (`.github/workflows/release.yml`) to build, sign, and publish releases automatically on `v*` tags.
- **Multi-crate Cargo workspace:** split the project into `crates/fw-converter` (pure Rust library + integration tests), `crates/fw-win32` (Windows hooks and Shell COM), and `crates/fw-app` (Tauri v2 desktop app).

## 0.1.0 (2026-12-27) - Initial repository setup

- **Project scaffold:** created the repository layout, `.gitignore`, `README.md`, `CHANGELOG.md`, and `PROJECT_STRUCTURE.md`.
- **Maintenance rules:** added `.agents/rules/project-maintenance.md` to keep documentation and changelogs up to date automatically.
