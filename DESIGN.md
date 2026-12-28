---
name: "File Wheel"
description: "Achromatic Liquid Glass UI design system for File Wheel — colorless two-ring radial overlay with Dark, Light, and System themes."
colors:
  dark-glass-backdrop: "rgba(10, 10, 12, 0.62)"
  dark-glass-surface: "rgba(18, 18, 22, 0.76)"
  dark-glass-surface-alt: "rgba(26, 26, 30, 0.80)"
  dark-glass-hover: "rgba(48, 48, 54, 0.90)"
  dark-glass-hub: "rgba(14, 14, 17, 0.88)"
  dark-glass-toast: "rgba(16, 16, 20, 0.84)"
  dark-specular-rim: "rgba(255, 255, 255, 0.18)"
  dark-specular-rim-active: "rgba(255, 255, 255, 0.62)"
  dark-specular-sheen: "rgba(255, 255, 255, 0.12)"
  dark-pill-bg: "rgba(255, 255, 255, 0.12)"
  dark-text-primary: "#fafafa"
  dark-text-secondary: "rgba(244, 244, 245, 0.78)"
  dark-text-muted: "rgba(161, 161, 170, 0.86)"
  light-glass-backdrop: "rgba(244, 244, 246, 0.56)"
  light-glass-surface: "rgba(250, 250, 252, 0.78)"
  light-glass-surface-alt: "rgba(240, 240, 244, 0.82)"
  light-glass-hover: "rgba(255, 255, 255, 0.95)"
  light-glass-hub: "rgba(252, 252, 254, 0.90)"
  light-glass-toast: "rgba(250, 250, 252, 0.86)"
  light-specular-rim: "rgba(9, 9, 11, 0.14)"
  light-specular-rim-active: "rgba(9, 9, 11, 0.48)"
  light-specular-sheen: "rgba(255, 255, 255, 0.78)"
  light-pill-bg: "rgba(9, 9, 11, 0.08)"
  light-text-primary: "#09090b"
  light-text-secondary: "rgba(24, 24, 27, 0.76)"
  light-text-muted: "rgba(82, 82, 91, 0.84)"
typography:
  title:
    fontFamily: "\"Segoe UI Variable\", \"Segoe UI\", system-ui, -apple-system, sans-serif"
    fontSize: "13.5px"
    fontWeight: 700
    lineHeight: 1.25
    letterSpacing: "0.03em"
  body:
    fontFamily: "\"Segoe UI Variable\", \"Segoe UI\", system-ui, -apple-system, sans-serif"
    fontSize: "12px"
    fontWeight: 500
    lineHeight: 1.35
    letterSpacing: "0.01em"
  label:
    fontFamily: "\"Segoe UI Variable\", \"Segoe UI\", system-ui, -apple-system, sans-serif"
    fontSize: "11.5px"
    fontWeight: 700
    lineHeight: 1
    letterSpacing: "0.04em"
  micro:
    fontFamily: "\"Segoe UI Variable\", \"Segoe UI\", system-ui, -apple-system, sans-serif"
    fontSize: "9px"
    fontWeight: 700
    lineHeight: 1.2
    letterSpacing: "0.08em"
rounded:
  pill: "999px"
  card: "18px"
  badge: "11px"
  circle: "50%"
spacing:
  xs: "4px"
  sm: "8px"
  md: "12px"
  lg: "16px"
  xl: "20px"
components:
  wheel-hub-dark:
    backgroundColor: "{colors.dark-glass-hub}"
    textColor: "{colors.dark-text-primary}"
    typography: "{typography.title}"
    rounded: "{rounded.circle}"
    padding: "8px"
    width: "104px"
    height: "104px"
  wheel-hub-light:
    backgroundColor: "{colors.light-glass-hub}"
    textColor: "{colors.light-text-primary}"
    typography: "{typography.title}"
    rounded: "{rounded.circle}"
    padding: "8px"
    width: "104px"
    height: "104px"
  wheel-slice-dark:
    backgroundColor: "{colors.dark-glass-surface}"
    textColor: "{colors.dark-text-secondary}"
    typography: "{typography.label}"
    rounded: "{rounded.circle}"
  wheel-slice-dark-hover:
    backgroundColor: "{colors.dark-glass-hover}"
    textColor: "{colors.dark-text-primary}"
    typography: "{typography.label}"
    rounded: "{rounded.circle}"
  wheel-slice-light:
    backgroundColor: "{colors.light-glass-surface}"
    textColor: "{colors.light-text-secondary}"
    typography: "{typography.label}"
    rounded: "{rounded.circle}"
  wheel-slice-light-hover:
    backgroundColor: "{colors.light-glass-hover}"
    textColor: "{colors.light-text-primary}"
    typography: "{typography.label}"
    rounded: "{rounded.circle}"
  category-pill-dark:
    backgroundColor: "{colors.dark-pill-bg}"
    textColor: "{colors.dark-text-primary}"
    typography: "{typography.micro}"
    rounded: "{rounded.pill}"
    padding: "2px 7px"
  category-pill-light:
    backgroundColor: "{colors.light-pill-bg}"
    textColor: "{colors.light-text-primary}"
    typography: "{typography.micro}"
    rounded: "{rounded.pill}"
    padding: "2px 7px"
  toast-card-dark:
    backgroundColor: "{colors.dark-glass-toast}"
    textColor: "{colors.dark-text-primary}"
    typography: "{typography.body}"
    rounded: "{rounded.card}"
    padding: "13px 16px"
  toast-card-light:
    backgroundColor: "{colors.light-glass-toast}"
    textColor: "{colors.light-text-primary}"
    typography: "{typography.body}"
    rounded: "{rounded.card}"
    padding: "13px 16px"
---

# Design System: File Wheel

## Overview

**Creative North Star: "Achromatic Liquid Lens"**

File Wheel lives directly on top of whatever the user already has open — a bright Windows 11 File Explorer folder, a dark Desktop wallpaper, or a colorful photo grid. To stay calm, timeless, and completely out of the way of the images being processed, the entire interface is **colorless (0% saturation)**: pure optical liquid glass sculpted only with frosted density, hairline specular edges, soft caustic sheen, and monochrome ink.

The system adapts across **three theme modes** — **System** (default, following Windows Light/Dark mode automatically), **Dark** (smoked obsidian glass), and **Light** (frosted crystal glass). On an **Operate** overlay that appears for less than a second during a right-click hold, removing decorative hue makes selection instantaneous: the hovered target reads through luminance lift, crisp rim brightening, and subtle scale alone.

**Key Characteristics:**
- **Zero chromatic color on the wheel:** no colored icons, borders, fills, or glows on any category or format slice — pure monochrome glass and ink.
- **Full Dark, Light, and System parity:** defaults to **System** (`prefers-color-scheme`), with manual **Dark** and **Light** overrides available from the System Tray.
- **Dual-surface legibility:** dense frosted opacity guarantees crisp contrast whether the user triggers the wheel over a pure-white folder or a pitch-black wallpaper.
- **Refractive specular rims:** every glass body pairs a subtle white top-left highlight with a neutral edge stroke and gentle caustic inner sheen.
- **Offline precision:** native Windows typography and local monochrome SVG icons (`thesvg.org`-aligned) render instantly with zero network requests.

## Colors

This is a **0%-saturation achromatic palette** — there are intentionally no Primary, Secondary, or Tertiary chromatic roles. All hierarchy, separation, and hover states are expressed through neutral luminance shifts, translucency, and specular catchlights.

### Theme Modes
- **System (default):** automatically tracks Windows app theme via `prefers-color-scheme: dark` and `prefers-color-scheme: light` with no attribute override.
- **Dark (`data-theme="dark"`):** forces smoked obsidian Liquid Glass regardless of Windows theme.
- **Light (`data-theme="light"`):** forces frosted crystal Liquid Glass regardless of Windows theme.
- Switching between **System**, **Dark**, and **Light** happens in the System Tray **Theme** submenu and persists across restarts.

### Neutral — Dark Theme
- **Dark Glass Backdrop** (`dark-glass-backdrop`): subtle smoked disc behind the inner ring separating the wheel from busy desktop thumbnails.
- **Dark Glass Surface** (`dark-glass-surface`): standard smoked obsidian glass fill for **Convert** category and format wedges.
- **Dark Glass Surface Alt** (`dark-glass-surface-alt`): slightly brighter neutral step distinguishing **Merge** from **Convert** through luminance only, zero hue.
- **Dark Glass Hover** (`dark-glass-hover`): lifted slate-glass state when a category wedge or outer sub-slice is targeted.
- **Dark Glass Hub** (`dark-glass-hub`): dense obsidian center disc guaranteeing crisp contrast for the live target title and cancel cue.
- **Dark Glass Toast** (`dark-glass-toast`): smoked translucent notification card anchored above the Windows taskbar.
- **Dark Specular Rim** (`dark-specular-rim`): delicate white hairline edge defining dark glass contours at rest.
- **Dark Specular Rim Active** (`dark-specular-rim-active`): bright frosted-white perimeter edge signaling the active category or release-ready sub-slice.
- **Dark Specular Sheen** (`dark-specular-sheen`): faint diagonal white highlight giving dark glass curved optical thickness.
- **Dark Pill Background** (`dark-pill-bg`): subtle frosted-white capsule fill behind the center hub's uppercase category pill.
- **Dark Text Primary** (`dark-text-primary`): crisp off-white ink for hovered labels, icons, hub target titles, and Toast headlines.
- **Dark Text Secondary** (`dark-text-secondary`): softer cool-white ink for resting labels and Toast detail lines.
- **Dark Text Muted** (`dark-text-muted`): restrained neutral gray for subtitles and resting cancel hints.

### Neutral — Light Theme
- **Light Glass Backdrop** (`light-glass-backdrop`): soft frosted veil behind the inner ring lifting the wheel off busy thumbnails.
- **Light Glass Surface** (`light-glass-surface`): airy frosted crystal fill for **Convert** category and format wedges.
- **Light Glass Surface Alt** (`light-glass-surface-alt`): subtly denser pearl-gray step distinguishing **Merge** from **Convert** through luminance only, zero hue.
- **Light Glass Hover** (`light-glass-hover`): crisp near-opaque frosted white state when a category wedge or outer sub-slice is targeted.
- **Light Glass Hub** (`light-glass-hub`): high-clarity crystal center disc ensuring sharp dark ink over any underlying wallpaper.
- **Light Glass Toast** (`light-glass-toast`): frosted crystal notification card layered cleanly over a light Windows taskbar.
- **Light Specular Rim** (`light-specular-rim`): delicate graphite hairline stroke giving light glass crisp definition over white File Explorer windows.
- **Light Specular Rim Active** (`light-specular-rim-active`): darkened graphite perimeter stroke signaling the active category or release-ready sub-slice.
- **Light Specular Sheen** (`light-specular-sheen`): bright inner top-left highlight simulating daylight catching crystal glass.
- **Light Pill Background** (`light-pill-bg`): subtle graphite-tinted capsule fill behind the center hub's uppercase category pill.
- **Light Text Primary** (`light-text-primary`): deep ink black for hovered labels, icons, hub target titles, and Toast headlines.
- **Light Text Secondary** (`light-text-secondary`): soft charcoal ink for resting labels and Toast detail lines.
- **Light Text Muted** (`light-text-muted`): muted zinc gray for subtitles and resting cancel hints.

### Named Rules
- **The Achromatic Wheel Rule.** Zero chromatic hues on the radial wheel — no colored icons, borders, fills, or glows on any category or format slice. Communicate state strictly through luminance lift, specular rim brightening, and subtle scale.
- **The System-First Theme Rule.** Default to **System** mode so Light Windows users see frosted crystal glass and Dark Windows users see smoked obsidian glass automatically, with manual **Dark** and **Light** overrides always available in the System Tray.
- **The Dual-Wallpaper Contrast Rule.** Maintain dense frosted opacity — `0.76–0.90` in Dark mode and `0.78–0.95` in Light mode — so ink stays effortlessly readable over both bright File Explorer folders and dark wallpapers.

## Typography

**Display & UI Font:** `"Segoe UI Variable"`, falling back to `"Segoe UI"`, `system-ui`, `-apple-system`, `sans-serif`.

**Character:** Native Windows 11 variable humanist sans-serif — optically sharp at small sizes (`9px–13.5px`), zero font-loading delay, and visually seamless beside File Explorer and System Tray menus.

### Hierarchy
- **Title** (`700`, `13.5px`, `1.25` line-height, `0.03em` tracking): primary target readout inside the center hub and Toast notification headline. Single-line with ellipsis truncation for long filenames.
- **Body** (`500`, `12px`, `1.35` line-height, `0.01em` tracking): inner category labels (`Convert`, `Merge`) and Toast secondary detail text (saved filename or file count).
- **Label** (`700`, `11.5px`, `1` line-height, `0.04em` tracking): outer sub-menu action labels (`PNG`, `JPG`, `WEBP`, `PDF`, `ICO`, `BMP`, `Merge PDF`, `Merge ZIP`). Always single-line, `white-space: nowrap`.
- **Micro** (`700`, `9px`, `1.2` line-height, `0.08em` tracking, uppercase): compact category pill badge (`FILE WHEEL`, `CONVERT`, `MERGE`) at the top of the center hub.

### Named Rules
- **The Micro-Scan Rule.** Every label on the radial wheel stays under two words and never wraps onto two lines. Long source filenames appear only in the center hub subtitle or Toast detail line with ellipsis truncation.

## Layout

File Wheel uses two frameless, transparent, always-on-top, click-through overlay windows (`focus: false`, `shadow: false`, `skipTaskbar: true`) scaled cleanly by Windows DPI (`scale_factor`):

- **Three-Category Radial Wheel (`wheel` window: `520×520` logical px):** clamped inside the active monitor's usable work area (including negative-coordinate secondary monitors, with `8 px` margin).
  - **Center cancel dead-zone:** `r < 54px` (`108px` hub diameter for extra room on labels like `Extract To…`). Releasing here cancels safely.
  - **Inner primary category ring:** `r = 60px` to `122px` (`62px` radial thickness), label midline at `r = 91px`.
    - **1+ raster images selected:** 4 cardinal `90°` sectors — **Resize** (top, `-90°`), **Convert** (left, `180°`), **Merge** (right, `0°`), **Privacy** (bottom, `90°`).
    - **Only `.svg` images selected:** 3 equal `120°` sectors — **Resize** (top), **Convert** (lower-left), **Merge** (lower-right).
    - **1 `.pdf` selected:** single right-facing **PDF ›** crescent (`Split Pages`).
    - **1+ `.pdf` with 2+ items (no images):** **PDF** (left, `Split Pages`) and **Merge** (right, `Merge PDF` + `ZIP Here` + `Compress…` for 2+ PDFs) or **Archive** (right, `ZIP Here` + `Compress…` when only 1 PDF is present).
    - **1 `.zip` / `.7z` / supported `.rar` selected:** single right-facing **Extract ›** crescent (`To Folder`, `Extract Here`, `Extract To…`).
    - **1+ supported archives with 2+ items (no images/PDF):** **Extract** (left, 3 options) and **Archive** (`ZIP Here`, `Compress…`, right).
    - **1+ folders or 2+ other files:** single right-facing **Archive ›** crescent (`ZIP Here`, `Compress…`).
  - **Optical channel gap:** `10px` clear breathing ring (`122px–132px`) separating primary categories from expanded outer sub-menus.
  - **Outer expandable fan:** `r = 132px` to `236px` (`104px` radial thickness), label midline at `r = 185px`. Spans scale by item count (`156°` Convert, `120°` Resize, `104°` 2-item fans, `84°` 1-item fans).
  - **Sticky Active Category Hysteresis:** once the cursor enters the outer ring (`r >= 126px`), the expanded category stays locked across its full fan arc (plus `0.22 rad` edge forgiveness) so diagonal drags to corner items never collapse the menu.
- **Toast Notification Overlay (`toast` window: `360×124` logical px):** anchored to the bottom-right corner of the monitor where the wheel was last opened (`20px` from the right edge, `16px` above the usable work-area bottom edge). Error toasts stay visible for `5s`, wrap up to 2 lines, and pause dismissal on hover.
- **Spacing scale:** tight optical steps (`xs: 4px`, `sm: 8px`, `md: 12px`, `lg: 16px`, `xl: 20px`) keep icon-to-label gaps (`5px` inside wedges) and Toast internal rhythm (`13px 16px` padding, `12px` icon-to-text gap) consistent.

## Elevation & Depth

Liquid Glass builds depth through a **four-layer achromatic optical stack** tuned per theme — zero chromatic glow, pure light and shadow:

1. **Refractive neutral glass fill:** HTML containers (`wheel-hub`, `toast-card`) apply `backdrop-filter: blur(22px) saturate(140%)` over translucent obsidian (Dark) or crystal white (Light) rgba fills. SVG ring wedges (where per-path OS backdrop blur is unavailable in WebView2) replicate the same optical density with subtle diagonal neutral gradients.
2. **Specular edge bevel:** crisp `1px` top/top-left highlight (`inset 0 1px 0 rgba(255,255,255,0.22)` in Dark; `inset 0 1px 0 rgba(255,255,255,0.88)` in Light) paired with a neutral rim (`dark-specular-rim` or `light-specular-rim`).
3. **Caustic liquid sheen:** faint diagonal white highlight (`dark-specular-sheen` or `light-specular-sheen`) sitting behind icons and labels to convey curved optical thickness.
4. **Achromatic hover halo:** hovering a category or sub-slice brightens its rim (`dark-specular-rim-active` or `light-specular-rim-active`) and casts a tight neutral halo — pure white diffusion in Dark mode, crisp soft graphite shadow in Light mode.

### Shadow Vocabulary
- **Dark ambient stage** (`drop-shadow(0 18px 34px rgba(0, 0, 0, 0.58))`): anchors the smoked glass wheel above dark or mixed desktops.
- **Light ambient stage** (`drop-shadow(0 16px 32px rgba(9, 9, 11, 0.18))`): lifts the frosted crystal wheel cleanly off bright File Explorer folders.
- **Dark hub depth** (`inset 0 1px 1px rgba(255, 255, 255, 0.22), 0 8px 24px rgba(0, 0, 0, 0.50)`): separates the obsidian cancel hub from the inner ring.
- **Light hub depth** (`inset 0 1px 1px rgba(255, 255, 255, 0.90), 0 8px 22px rgba(9, 9, 11, 0.14)`): gives the crystal cancel hub gentle physical lift.
- **Dark hover halo** (`drop-shadow(0 0 12px rgba(255, 255, 255, 0.24))`): crisp colorless luminous lift signaling a release-ready target in Dark mode.
- **Light hover halo** (`drop-shadow(0 6px 14px rgba(9, 9, 11, 0.18))`): clean elevated glass shadow signaling a release-ready target in Light mode.

### Motion Physics
- **Wheel open:** `opacity 140ms ease, transform 180ms cubic-bezier(0.22, 1, 0.36, 1)` scaling from `0.84` to `1`.
- **Sub-menu side fan expand:** `opacity 150ms ease, transform 190ms cubic-bezier(0.22, 1, 0.36, 1)` scaling smoothly from `0.84` to `1` outward beside the active category.
- **Slice hover lift:** `110ms–130ms` ease scaling `1.03` on the outer wedge and `1.05` on its icon and label.
- **Toast enter / exit:** slides up `18px` and scales `0.96 → 1` over `240ms cubic-bezier(0.22, 1, 0.36, 1)`, holds `2800ms`, then fades out cleanly in `240ms` before hiding the window.
- **Reduced motion:** honor `@media (prefers-reduced-motion: reduce)` by disabling scale bounces and keeping instant opacity swaps only.

### Named Rules
- **The Optical Layering Rule.** Never substitute a flat solid box or heavy opaque border for translucent glass + specular rim. Always keep edge highlights thinner and subtler than the inner sheen.
- **The Zero-Pointer-Line Rule.** Do not render a line, tether, or dot tracking the cursor inside the wheel. Slice luminance lift and the center hub readout provide the entire directional feedback cleanly.

## Shapes

- **Concentric annular sectors:** smooth curved wedges with exact radial seams — `0.08 rad` between inner primary categories (`Convert` / `Merge`) and `0.036 rad` between outer sub-menu options.
- **Circular center hub:** pure circle (`50%` radius, `104×104px`) anchoring visual balance and framing the dead-zone cancel target.
- **Category pills:** full capsule (`999px` radius) inside the center hub separating the uppercase mode badge from the target title.
- **Toast card:** rounded liquid-glass rectangle (`18px` radius) paired with a monochrome squircle icon container (`11px` radius, `36×36px`).
- **System Tray badges:** 32×32 supersampled PNG rounded-square badges styled neutrally so icons stay clean on both Light and Dark Windows taskbars.
- **Iconography:** clean `20px–22px` monochrome outline SVG icons (`stroke-width: 1.8–1.9`, round caps/joins, inheriting `currentColor`) stored locally following **[theSVG](https://thesvg.org/)** offline-first packaging guidelines.

## Components

Every overlay component ships with matched **Dark** and **Light** Liquid Glass treatments driven automatically by **System** mode unless overridden.

### Center Cancel & Status Hub
Circular liquid-glass anchor showing whether releasing the mouse cancels or runs an action.
- **Shape:** pure circle (`50%`, `104×104px`), `1.5px` rim stroke.
- **Dark mode:** `dark-glass-hub` fill, `dark-specular-rim` at rest → `dark-specular-rim-active` when active, `dark-text-primary` title, `dark-text-muted` subtitle.
- **Light mode:** `light-glass-hub` fill, `light-specular-rim` at rest → `light-specular-rim-active` when active, `light-text-primary` title, `light-text-muted` subtitle.
- **States:** resting shows `FILE WHEEL` pill + `Cancel` + filename (`Release to cancel`); category-active shows `CONVERT` or `MERGE` + `Slide left` / `Slide right`; target-ready shows the hovered action (`WEBP`, `Merge PDF`, `Merge ZIP`) + filename or file count.

### Inner Category Wedges (Convert & Merge)
Primary left/right ring segments revealed immediately when the wheel opens.
- **Shape:** annular sectors (`r = 60–122px`, `0.08 rad` seam gap).
- **Resting state:** `dark-glass-surface` / `light-glass-surface` for **Convert**, and the subtly shifted `dark-glass-surface-alt` / `light-glass-surface-alt` for **Merge** (distinguished purely by neutral luminance, never color). Uses `22px` monochrome icon and chevron (`‹ Convert`, `Merge ›`).
- **Active state:** lifts to `dark-glass-hover` / `light-glass-hover`, thickens rim to `2px` using the active specular rim token, shifts ink to `text-primary`, and expands its adjacent outer sub-menu fan. Releasing directly on an inner wedge cancels safely.

### Outer Side Sub-Menu Fan
Expandable outer wedges appearing directly beside the hovered primary category.
- **Shape:** annular sectors (`r = 132–236px`, `0.036 rad` seam gap).
- **Hidden / Expanded:** smoothly scales `0.84 → 1` and fades `0 → 1` directly beside the active inner wedge (`168°` left fan for Convert; `96°`/`60°` right fan for Merge).
- **Hovered state:** lifts `scale(1.03)` with `dark-glass-hover` / `light-glass-hover`, `2px` active neutral rim, colorless hover halo, monochrome icon + crisp `1.05` scaled label.

### Category Pill Badge
Compact capsule indicator inside the center hub clarifying the current mode.
- **Shape:** pill (`999px`), padding `2px 7px`.
- **Dark mode:** `dark-pill-bg` fill with `dark-text-primary` ink (muted slightly at rest).
- **Light mode:** `light-pill-bg` fill with `light-text-primary` ink (muted slightly at rest).

### Toast Notification Card
Bottom-right confirmation and live-progress card displayed during and after batch conversion, resizing, PDF merge, ZIP archiving, or extraction.
- **Shape:** rounded rectangle (`18px`), minimum height `72px`, internal padding `13px 16px`, `12px` gap.
- **Material:** `dark-glass-toast` or `light-glass-toast` with `backdrop-filter: blur(22px) saturate(140%)`, specular top-edge bevel, and matching ambient drop shadow.
- **Icon tile:** `36×36px`, `11px` radius, neutral tinted fill (`dark-pill-bg` / `light-pill-bg`) and monochrome hairline border. Outcome (`success`, `error`, `info`, `working`) is communicated cleanly by the SVG glyph (checkmark, cross circle, info circle, or spinning 270° arc).
- **Working & clickable states:** `working` toasts stay open (`persistent: true`) while updating progress (`Converting 4 of 12…`) and spinning smoothly (static under `prefers-reduced-motion`). Completed toasts with a `revealPath` toggle cursor pass-through off, pause auto-dismiss on hover, display a trailing external-arrow icon, and open File Explorer (`/select` for files, direct folder open for extracted directories).

### Solid Monochrome Settings Window (`480×576`, non-Glass)
Dedicated configuration window designed for crisp readability with zero translucency (`transparent: false`, `decorations: false`, `shadow: true`).
- **Surface tokens:** solid two-layer achromatic neutrals — Dark (`#111113` canvas, `#18181b` panel, `#222226` hover, `#27272a` hairline border, `#52525b` strong border) and Light (`#f4f4f6` canvas, `#ffffff` panel, `#e4e4e7` border, `#18181b` strong border).
- **Layout:** custom draggable top bar (icon, title, version pill, close button), two-tab switcher (**General** / **Output**) with a `2px` underline indicator, stacked single-panel rows, and a fixed footer.
- **Controls:** binary pill switches (`44×24px`), monochrome Hold Delay range slider (`150–500 ms`) with filled left track and clickable preset scale labels, 3-card miniature wheel **Theme** picker (**System**, **Dark**, **Light**), 3-way segmented controls (**Output Quality**, **Save Location**), and inline **Browse… / Open** folder controls.
- **Footer reset:** left-aligned ghost button (**Reset defaults**, disabled when all preferences match defaults) uses a safe two-step inline confirmation (**Confirm reset?**, 3.5 s timeout, `Esc` cancels confirm before closing window) beside the automatic save status text and primary **Done** button.

### Solid Monochrome Archive & Unlock Dialog (`440×548`, non-Glass)
Dedicated modal utility window sharing the Settings monochrome tokens (`transparent: false`, `decorations: false`, `shadow: true`, `center: true`) for both compression options and encrypted archive unlocking.
- **Compress Archive mode:** custom **File name** input with live extension pill (`.zip` / `.7z` / `.rar`), 3-way **Format** picker (`.zip` **Standard**, `.7z` **Compact**, `.rar` **WinRAR** / disabled **No WinRAR** when `Rar.exe` is absent), **Destination** folder bar with **Browse…** and **Same folder**, and optional **Password** input with show/hide toggle and AES-256 note.
- **Password Required (Unlock) mode:** displays the archive filename and target folder beside an auto-focused **Password** input with show/hide toggle. Wrong passwords keep the dialog open with inline error feedback for immediate retry. Passwords remain strictly in memory and clear on every open/close.

### Solid Monochrome Batch Rename Dialog (`540×604`, non-Glass)
Dedicated rules + live preview dialog sharing the Settings/Archive monochrome tokens (`transparent: false`, `decorations: false`, `shadow: true`, `center: true`).
- **Rules panel:** Find & Replace with `Aa` case-sensitivity toggle, Prefix/Suffix paired with a 4-way letter-case segment (`Keep` / `lower` / `UPPER` / `Title`), and a collapsible **Sequential Numbering** switch (`Start`, `01`/`001` padding, `Suffix`/`Prefix`, `Replace name`).
- **Live Preview panel:** scrollable `originalName → newName` table driven directly by Rust (`preview_batch_rename`), showing exact change count, highlighting changed names, and disabling **Rename** when conflicts exist.
- **1-Step Undo Toast:** completing a batch rename displays an inline **`Undo`** button on the bottom-right Toast (`6s`, hover pauses dismissal) to revert every file atomically back to its original name.

### System Tray Menu & Theme Switcher
Native Windows Notification Area right-click menu controlling app state and theme selection.
- **Items:** `Pause` / `Resume`, **`Theme`** submenu (**`System`** checked by default, **`Dark`**, **`Light`**), `Check for Updates`, separator, `Quit`.
- **Iconography:** crisp 32×32 monochrome/neutral rounded-square icons embedded as PNG assets for clean legibility on both Windows Light and Dark taskbar themes.

## Do's and Don'ts

### Do:
- **Do** keep the entire radial wheel and Toast overlay strictly colorless (0% saturation), using only frosted density, specular rims, and monochrome ink for hierarchy and hover states.
- **Do** default to **System** theme mode (`prefers-color-scheme`) and ensure **Dark** and **Light** overrides offer identical contrast, spacing, and motion parity.
- **Do** keep `wheel` and `toast` windows click-through (`set_ignore_cursor_events(true)`), non-focusing (`focus: false`), and shadowless at the OS window frame level so no rectangular box ever leaks behind rounded glass.
- **Do** store all monochrome SVG icons locally inside `crates/fw-app/ui/` following `thesvg.org` offline guidelines for zero-latency rendering.
- **Do** restrict transitions to GPU-composited `transform`, `opacity`, and subtle `filter` shifts under `240ms`, and respect `prefers-reduced-motion: reduce`.

### Don't:
- **Don't** add colored icons, rainbow format accents, tinted borders, or neon glows anywhere on the radial wheel.
- **Don't** expand outer sub-menu options immediately on wheel open — always reveal `Convert` and `Merge` inner categories first.
- **Don't** trigger a conversion or merge when releasing in the center dead-zone or over an inner category wedge; only releasing on an outer sub-menu option executes an action.
- **Don't** add a cursor pointer line, tether, or trailing dot inside the wheel.
- **Don't** wrap labels onto multiple lines or load remote fonts, stylesheets, or CDN icons at runtime.
