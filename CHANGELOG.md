# Changelog

Plain-English release notes for **File Wheel**.

## 0.9.0 (2026-12-28) - Batch Rename with 1-step Undo, Win32 Clipboard tools, Rotate 90° & universal single-file support

- **Batch Rename dialog (`Tools → Rename…`) with 1-step Undo:** select any 2+ files or folders to rename them together with **Find & Replace** (case toggle), **Prefix / Suffix**, letter case (**Keep**, **lower**, **UPPER**, **Title**), and optional **Sequential Numbering** (`01`/`001`, prefix/suffix, replace name). Live preview flags conflicts before running, two-phase temp staging handles cyclic swaps (`a ↔ b`) and case-only NTFS renames with rollback on error, and the completion Toast includes an inline **`Undo`** button (`6s`, hover pauses dismissal).
- **Quick Clipboard tools (`Copy Image`, `Copy Path`, `SHA-256`):** copies raster/SVG images to the Windows clipboard as both **`PNG`** (preserving transparency in Discord, LINE, Chrome, Word) and **`CF_DIB`**, copies clean file paths (`\r\n`-separated for multi-select), and computes streaming **SHA-256** digests across CPU cores (`64 KiB` chunks).
- **Rotate 90° CW for images, SVGs, and PDFs:** moves Resize + new **`Rotate 90°`** under the **`Edit`** wheel sector for images (auto-orienting EXIF first), and adds **`Rotate 90°`** to the **`PDF`** wheel sector (updating `/Rotate` cleanly into `<name>_rot90.pdf`).
- **Single generic file support (Option A):** right-click-holding any single file (such as `.exe`, `.iso`, `.docx`, or `.mp4`) now opens **`Tools`** (`Copy Path`, `SHA-256`) and **`Archive`** (`ZIP Here`, `Compress…`).

## 0.8.0 (2026-12-28) - Advanced archiving (.zip/.7z/.rar), password lock/unlock, Extract To… & UX polish

- **UX/UI polish across Wheel, Toast, Settings, and Archive dialog:**
  - **Settings:** fixes `ArrowLeft` tab navigation, formats GitHub **Release Notes** cleanly (strips Markdown symbols and `<details>` blocks), and refreshes `docs/images/settings-preview.png` to the 4-tab layout with the GitHub shortcut.
  - **Toast notifications:** appears on the same monitor where the wheel opened, auto-runs the update check when clicking the `"Update available"` Toast, allows 2-line Error details with a `5s` timeout, and lets you hover over Error Toasts to pause dismissal.
  - **Radial wheel:** renames archive-only right sectors from **Merge** to **Archive** (`ZIP Here`, `Compress…`), turns single-category wheels into intuitive right-facing crescents with a `›` cue, and widens the center hub to `108px` so longer labels fit comfortably.
  - **Compress Archive dialog:** compacts **Destination** onto a single row so validation errors fit inside `440×548` with no scrollbar, and shows format-specific decryption hints when a password is typed (`.zip` / `.7z` / `.rar`).
- **GitHub shortcut in Settings:** adds a monochrome GitHub icon button in the Settings top bar beside the close button that opens `https://github.com/COTKZA/file-wheel` in your default browser.
- **Extract To… custom folder picker:** adds a third **Extract** wheel option (**Extract To…**) alongside **To Folder** and **Extract Here** so you can choose any destination folder directly via the Windows folder picker (collision-safe `_1`/`_2` renaming).
- **Compress Archive dialog (`Compress…`) for `.zip`, `.7z`, and optional `.rar`:** right-click-holding folders, archives, or multiple files now pairs instant **ZIP Here** with **Compress…**, opening a solid monochrome dialog where you can set a custom filename (Windows-safe sanitization), pick a destination folder, select **`.zip`** (DEFLATE + optional **AES-256**), **`.7z`** (LZMA2 + optional **AES-256**), or **`.rar`** (auto-detects installed `WinRAR\Rar.exe` and cleanly shows **No WinRAR** when absent), and optionally lock with a password.
- **Password-protected extraction (`Password Required` dialog):** upgrades extraction to support **`.zip`** (plain, ZipCrypto, AES-128/192/256, ZIP64 via `zip` v9), **`.7z`** (plain & AES-256 via `sevenz-rust2`), and optional **`.rar`** (`UnRAR.exe` / `Rar.exe`) while keeping Zip-Slip blocking and the 2 GiB safety cap. Opening any locked archive prompts for the password, leaves no empty folder behind on failure, supports inline retry on wrong passwords, and keeps passwords strictly in memory.

## 0.7.0 (2026-12-28) - Folder-to-ZIP, PDF tools, EXIF privacy, SVG, multi-core & 4-tab Settings

- **Folder → ZIP recursive archiving:** right-click-holding a folder (or multiple folders mixed with files) in File Explorer or on the Desktop now opens **Merge → Merge ZIP** and packs the entire directory tree recursively while preserving empty folders and UTF-8/Thai filenames. Skips symlinks to avoid cycles and never includes the output `.zip` inside itself.
- **Real PDF tools (`Merge PDF` & `Split Pages`):** powered by pure-Rust `lopdf`, right-click-holding a `.pdf` file opens **PDF → Split Pages** (saving individual `<name>_page_01.pdf`, ... files into `<name>_pages\`). Selecting 2+ `.pdf` files adds **Merge → Merge PDF** to combine PDF documents offline without uploading sensitive files.
- **4-category image wheel with dedicated `Privacy` (`Strip EXIF`):** raster image selections now show 4 cardinal `90°` sectors — **Resize** (top), **Convert** (left), **Merge** (right), and **Privacy** (bottom, **Strip EXIF**). Images are auto-oriented from EXIF metadata during Convert and Resize so sideways phone photos stay upright, and **Strip EXIF** removes EXIF, GPS, camera, and text metadata (`_clean.<ext>`) losslessly on upright JPEG/PNG files.
- **SVG → PNG / raster / Resize support:** pure-Rust `resvg` lets you convert `.svg` files into `PNG`, `JPG`, `WEBP`, `ICO`, `BMP`, or `PDF` (upscaling tiny icons to at least `512 px` for crisp output), and resize `.svg` vectors directly at `1920 px` or `1080 px`.
- **Multi-core parallel processing across all engines (`rayon`):** batch **Convert**, **Resize**, **Strip EXIF**, **Merge PDF** (images and PDF loading), **Merge ZIP** / **Folder → ZIP** (bounded parallel chunks), **Extract `.zip`** (parallel entry inflation), and **Split PDF** (parallel page output) all run across CPU cores. Adds atomic path reservation to prevent filename collisions when saving duplicates into the same folder concurrently.
- **Reliability & UX polish:** fixes PDF merge page ordering and preserves inherited `/Resources`/`/MediaBox`/`/CropBox`/`/Rotate`, preserves JPEG `APP2` (`ICC_PROFILE`) color profiles during **Strip EXIF**, throttles **Working…** Toast updates to `80 ms` without re-showing visible windows, shows `"N items"` when folders are selected, displays short **Release Notes** in **Settings → Updates**, routes System Tray **Check for Updates** straight into **Settings → Updates**, cleans up stale rollback installers in `%TEMP%`, and upgrades `actions/setup-node` to `@v5` in CI.
- **Distinct paused System Tray icon:** pausing File Wheel now swaps the main taskbar tray icon to a dimmed monochrome pause-badged icon (`icon-paused.png`) with tooltip `File Wheel (Paused)`.
- **4-tab Settings window (`General`, `Output`, `Recent`, `Updates`):**
  - **Recent tab:** keeps the last 5 completed files/folders in `history.json` with relative timestamps, one-click **Open** in File Explorer, and a **Clear** button.
  - **Updates tab:** adds **Check version**, **Update now**, an optional **Check for Updates Automatically** daily toggle (default **Off**; shows a clickable Toast when a newer release exists), and **Previous Versions** rollback that verifies every downloaded older installer against the embedded minisign public key before launching it.

## 0.6.0 (2026-12-28) - Quick Resize, safe ZIP Extract, 3-category sticky wheel, live Working Toasts & Settings overhaul

- **Quick image resize (`50%`, `1920 px`, `1080 px`):** adds a **Resize** sector at the top of the image radial wheel powered by pure-Rust `Lanczos3` downscaling. Preserves aspect ratio, never upscales smaller images, keeps the source format (falling back to PNG for GIF/TIFF), respects your JPG **Output Quality** and **Save Location**, and appends `_50pct`, `_1920px`, or `_1080px` with collision-safe `_1`/`_2` naming.
- **Safe offline `.zip` extraction (`To Folder`, `Extract Here`):** right-click-holding `.zip` files now reveals an **Extract** wheel (paired with **Merge ZIP** when 2+ files are selected). Uses a pure-Rust Central Directory reader supporting `STORE`/`DEFLATE` and UTF-8/Thai filenames, with CRC-32 verification, Zip-Slip path blocking, a 2 GiB safety limit, and clear errors for encrypted or ZIP64 archives.
- **3-category radial wheel with sticky-category hover:** generalizes wheel geometry across 1, 2, or 3 sectors (**Resize** top, **Convert** lower-left, **Merge** lower-right for images) driven from one shared angle definition in Rust. Once your cursor enters the outer ring, the active category stays locked across its entire fan arc so diagonal drags to corner options never collapse the menu.
- **Live `Working…` Toast & clearer multi-error summaries:** batch conversions, resizes, merges, and archive extractions now show a persistent **Working…** Toast with a spinning monochrome indicator and live progress (`Converting 4 of 12…`), replaced smoothly in-place when finished. Multiple failures summarize cleanly as `<file>: <reason> (+N more failed)`.
- **One-click Explorer reveal for extracted folders:** clicking a Toast for an extracted folder opens that folder directly in File Explorer, while file outputs continue to highlight the file via `explorer.exe /select`.
- **Reset to defaults & Settings ergonomics:** adds a **Reset defaults** button in the Settings footer with two-step inline confirmation (**Confirm reset?**, auto-disabled when already at defaults), a filled monochrome Hold Delay slider track with clickable `150 ms` / `250 ms` / `500 ms` presets, clearer empty-folder fallback copy, and explicit **Convert only** Recycle Bin wording.
- **Single-instance protection:** prevents duplicate **File Wheel** icons in the Windows System Tray using a session-scoped Win32 Named Mutex and activation event. Launching the app a second time opens the **Settings** window on the already-running instance and exits cleanly.
- **Screen-edge clamping for the radial wheel:** keeps the `520×520` wheel inside the active monitor's usable work area (including negative-coordinate secondary monitors) when triggered near screen edges, syncs hit-testing to the clamped center, and requires `8 px` of cursor movement before releasing a clamped wheel executes an action.
- **Clickable Toast to reveal outputs:** clicking a success or partial-success Toast opens File Explorer with the generated file selected (`explorer.exe /select`). Hovering over a clickable Toast pauses auto-dismiss, and a subtle trailing arrow icon indicates it can be clicked.
- **Right-click Hold Delay slider (`150 ms – 500 ms`):** adjust how long you hold right-click before the wheel opens (default `250 ms`). Changes apply immediately to the active Win32 mouse hook without restarting File Wheel.
- **Output Quality (`Small 80%`, `Balanced 90%`, `Max 100%`):** choose JPG and embedded PDF JPEG compression quality in **Settings → Output** with plain-English presets (default `Balanced 90%`; pure-Rust WEBP encoding stays lossless).
- **Save Location & Recycle Bin options:** save outputs in the **Same folder** (default) or a **Custom** folder picked via the native Windows **Browse…** dialog with an **Open** button to jump straight into File Explorer. Optionally enable **Move Originals to Recycle Bin** (default **Off**; sends source images to the Windows Recycle Bin only after successful conversions, never on Resize, Merge PDF/ZIP, or Extract).
- **Two-tab Settings window (`General` / `Output`) & `settings.json`:** reorganized Settings (`480×576`) into **General** and **Output** tabs with all preferences persisted in `settings.json` (automatically migrating legacy `theme.txt`).
- **Automated CI, release test gate & updated docs:** adds `.github/workflows/ci.yml` (`cargo test --workspace`, `cargo clippy -- -D warnings`, and JS syntax checks), gates `.github/workflows/release.yml` on `cargo test --workspace`, upgrades `actions/checkout` to `@v5`, adds preview screenshots in `docs/images/`, and updates `README.md`, `DESIGN.md`, and `PROJECT_STRUCTURE.md`.

## 0.5.0 (2026-12-28) - Settings window with Start with Windows and visual Theme picker

- **Solid monochrome Settings window:** added a dedicated **Settings** window opened from the Windows System Tray (with a new theme-adaptive gear icon), built on a clean solid two-layer neutral layout (`Dark`, `Light`, and `System`) with keyboard navigation, Escape-to-close, and live save confirmation.
- **Start with Windows (`On` / `Off`, default `Off`):** lets you launch File Wheel automatically in the System Tray when you sign in to Windows via `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (no administrator rights needed), while respecting Windows Task Manager's `StartupApproved` state.
- **Visual Theme picker synced with System Tray:** added 3 miniature wheel preview cards (**System**, **Dark**, **Light**) inside Settings that stay synced live in both directions with the System Tray **Theme** submenu and icons.

## 0.4.0 (2026-12-28) - Achromatic Liquid Glass UI, System/Dark/Light themes, and theme-adaptive tray icons

- **Achromatic Liquid Glass UI (`DESIGN.md`):** redesigned the radial wheel and Toast overlays in colorless Liquid Glass (0% saturation) with specular top-edge rims, subtle caustic sheen, monochrome `thesvg.org`-aligned outline SVG icons, and reduced-motion support.
- **System, Dark, and Light theme modes:** added a **Theme** submenu (**System**, **Dark**, **Light**) to the Windows System Tray. Defaults to **System** (`prefers-color-scheme`), persists your choice to `theme.txt` in app config, and updates open overlays immediately.
- **Theme-adaptive System Tray menu icons:** replaced the colored tray icons with achromatic Liquid Glass 32×32 PNG pairs (`dark` and `light`) for **Pause** / **Resume**, **Theme**, **Check for Updates**, and **Quit** that switch automatically with **System**, **Dark**, and **Light** modes (including live Windows theme changes in **System** mode).
- **Cleaner repository layout & local build helper:** split `crates/fw-converter/src/` into `convert/` and `merge/` modules, organized `crates/fw-app/icons/` into `app/`, `installer/`, and `tray/{dark,light}/` (removing unused Android/iOS/macOS/MSIX assets), and added `build-local.bat` with expanded `.gitignore` rules for local testing.

## 0.3.1 (2026-12-27) - Icons in the Windows System Tray right-click menu

- **System Tray menu icons:** upgraded the Windows Notification Area right-click menu (`Pause` / `Resume`, `Check for Updates`, `Quit`) from plain text items to `IconMenuItem` entries with embedded 32×32 PNG icons designed to stay clear on both Windows Light and Dark themes.
- **Dynamic Pause / Resume icon:** toggling **Pause** automatically swaps both the label and icon between the amber Pause badge and the emerald Resume badge.

## 0.3.0 (2026-12-27) - Two-ring expandable wheel: Convert & Merge main categories with side sub-menus

- **Main categories first on open:** holding right-click now opens a clean inner wheel showing just the primary categories — **Convert** (left) and **Merge** (right) — keeping the overlay uncluttered until you pick a side.
- **Side-expanding sub-menus on hover:** moving the cursor onto **Convert** smoothly fans out its target formats (`PNG`, `JPG`, `WEBP`, `PDF`, `ICO`, `BMP`, hiding the source format when uniform) directly beside it on the left outer ring. Moving onto **Merge** fans out **Merge PDF** and **Merge ZIP** directly beside it on the right outer ring.
- **Safer release behavior:** releasing in the center hub or while still on an inner category label cancels safely without triggering an unintended action; actions run only when released over an outer sub-menu option.

## 0.2.1 (2026-12-27) - Full English UI across the wheel, toasts, and updater dialogs

- **English radial wheel labels:** updated category names (`Convert`, `Merge`), merge actions (`Merge PDF`, `Merge ZIP`), file counts (`3 files`), and center hub prompts (`Cancel`, `Release to cancel`) to English.
- **English Toast notifications:** translated conversion, PDF merge, and ZIP archive status messages to clear, concise English with proper singular/plural counts.
- **English System Tray update dialogs:** translated all **Check for Updates** confirmation, up-to-date, and error dialogs to English.

## 0.2.0 (2026-12-27) - Convert & Merge categories: multi-page PDF and ZIP archiving

- **Two clear categories on the radial wheel:** grouped wheel actions into **แปลงไฟล์ (Convert)** and **รวมไฟล์ (Merge)** with curved outer category arcs, distinct color accents, and a live category badge in the center hub.
- **Merge images into one multi-page PDF (`รวม PDF`):** stitches multiple selected images sequentially into a single PDF 1.4 document (one page per image) saved beside the first file as `<name>_merged.pdf` without touching the originals.
- **Combine files into a `.zip` archive (`รวม ZIP`):** packs selected images — or any two or more selected files in File Explorer or Desktop — into a single PKZIP 2.0 archive (`<name>_merged.zip`) with DEFLATE compression and full UTF-8 filename support (including Thai filenames).
- **Lowercase installer filenames in CI:** switched `tauri-action@v0` to `assetNamePattern: "file-wheel-[version]-[arch][setup][ext]"` and `includeUpdaterJson: true` so releases publish `file-wheel-0.2.0-x64-setup.exe`, `.sig`, and matching `latest.json` automatically.

## 0.1.1 (2026-12-27) - Cleaner wheel UI, branded installer, and lowercase release filenames

- **Cleaner radial wheel without drag line:** removed the pointer line and dot while dragging toward a format slice so only the hovered slice glow and center preview stay visible.
- **Branded Windows installer:** added the File Wheel logo to the NSIS installer icon, uninstaller icon, Welcome/Finish sidebar (`164×314`), and top header bar (`150×57`).
- **Standard lowercase release filenames:** configured the release workflow to publish installers as `file-wheel-<version>-x64-setup.exe` (for example `file-wheel-0.1.1-x64-setup.exe`) alongside matching `.sig` signatures and `latest.json` for automatic in-app updates.
- **Documentation style guide:** added `.agents/rules/documentation-style.md` so `README.md`, `CHANGELOG.md`, and GitHub Release notes stay in plain, scannable English.

## 0.1.0 (2026-12-27) - First release: offline radial image converter and Windows installer

- **Offline image conversion (`fw-converter`):** converts images locally without external tools. Supports **PNG**, **JPG** (flattens transparency onto white), **WEBP**, **ICO** (automatically fits within 256×256), **BMP**, and single-page **PDF** (PDF 1.4 with embedded JPEG).
- **Safe output naming:** saves converted files next to the original without overwriting or deleting it. Existing filenames automatically get `_1`, `_2`, and so on.
- **Right-click hold gesture (`fw-win32`):** holding the right mouse button for 250 ms (`WH_MOUSE_LL`) opens the radial wheel when the cursor is over supported image files in File Explorer (including Windows 11 tabs) or on the Desktop. Short right-clicks and normal right-drag keep working natively, and pressing `Esc` cancels at any time.
- **Modern Dark Glass overlay and Toast (`fw-app`):** frameless, click-through radial wheel that hides the source file's own extension when all selected files share the same format, plus a bottom-right Toast notification showing conversion results. Uses local offline SVG icons aligned with [theSVG](https://thesvg.org/).
- **Windows `.exe` installer and built-in updates:** packages as a lightweight NSIS installer (`file-wheel-0.1.0-x64-setup.exe`), adds **Check for Updates** to the System Tray menu (`tauri-plugin-updater` + `tauri-plugin-process` + `tauri-plugin-dialog`), and ships a GitHub Actions workflow (`.github/workflows/release.yml`) to build, sign, and publish releases automatically on `v*` tags.
- **Multi-crate Cargo workspace:** organized into `crates/fw-converter` (pure Rust library + integration tests), `crates/fw-win32` (Windows hooks and Shell COM), and `crates/fw-app` (Tauri v2 desktop app), along with `.agents/rules/` documentation and maintenance guidelines.
