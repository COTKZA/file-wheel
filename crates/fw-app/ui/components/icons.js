/**
 * Local SVG icon set styled for Modern Dark Glass (thesvg.org-aligned offline SVG assets).
 * Stored locally so Tauri WebView renders instantaneously with zero network requests.
 */

export const FORMAT_ACCENTS = {
  png: "#38bdf8",
  jpg: "#fbbf24",
  webp: "#34d399",
  pdf: "#fb7185",
  ico: "#a78bfa",
  bmp: "#94a3b8",
  "merge-pdf": "#f43f5e",
  "merge-zip": "#2dd4bf",
};

export const CATEGORY_ACCENTS = {
  convert: "#38bdf8",
  merge: "#c084fc",
};

const CATEGORY_ICONS = {
  convert: `<svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">
    <path d="M17 3l4 4-4 4"/>
    <path d="M3 7h18"/>
    <path d="M7 21l-4-4 4-4"/>
    <path d="M21 17H3"/>
  </svg>`,
  merge: `<svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">
    <path d="M12 3l8 4.5-8 4.5-8-4.5L12 3z"/>
    <path d="M4 12l8 4.5 8-4.5"/>
    <path d="M4 16.5L12 21l8-4.5"/>
  </svg>`,
};

const FORMAT_ICONS = {
  png: `<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
    <rect x="3" y="4" width="18" height="16" rx="3"/>
    <circle cx="9" cy="10" r="1.75"/>
    <path d="M21 16l-4.5-4.5a1.5 1.5 0 0 0-2.12 0L7 19"/>
  </svg>`,
  jpg: `<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
    <path d="M4 7a3 3 0 0 1 3-3h10a3 3 0 0 1 3 3v10a3 3 0 0 1-3 3H7a3 3 0 0 1-3-3V7z"/>
    <circle cx="15.5" cy="9.5" r="1.5"/>
    <path d="M4 16l5-5 4 4 2.5-2.5L20 17"/>
  </svg>`,
  webp: `<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
    <circle cx="12" cy="12" r="9"/>
    <path d="M3.6 9h16.8M3.6 15h16.8"/>
    <path d="M12 3a13 13 0 0 1 0 18M12 3a13 13 0 0 0 0 18"/>
  </svg>`,
  pdf: `<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
    <path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z"/>
    <path d="M14 3v5h5"/>
    <path d="M9 13h6M9 17h4"/>
  </svg>`,
  ico: `<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
    <rect x="4" y="4" width="7" height="7" rx="1.8"/>
    <rect x="13" y="4" width="7" height="7" rx="1.8"/>
    <rect x="4" y="13" width="7" height="7" rx="1.8"/>
    <circle cx="16.5" cy="16.5" r="3.5"/>
  </svg>`,
  bmp: `<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
    <rect x="3" y="3" width="18" height="18" rx="3"/>
    <path d="M3 9h18M3 15h18M9 3v18M15 3v18"/>
  </svg>`,
  "merge-pdf": `<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
    <path d="M9 3h6l4 4v9a2 2 0 0 1-2 2H9a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z"/>
    <path d="M15 3v4h4"/>
    <path d="M5 8v10a3 3 0 0 0 3 3h8"/>
    <path d="M11 11h4M11 14h3"/>
  </svg>`,
  "merge-zip": `<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
    <path d="M4 6a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6z"/>
    <path d="M12 4v10"/>
    <path d="M10.5 7h3M10.5 10h3M10.5 13h3"/>
    <rect x="10" y="14.5" width="4" height="3.5" rx="1"/>
  </svg>`,
};

const STATUS_ICONS = {
  success: `<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
    <path d="M20 6L9 17l-5-5"/>
  </svg>`,
  error: `<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
    <circle cx="12" cy="12" r="9"/>
    <path d="M15 9l-6 6M9 9l6 6"/>
  </svg>`,
  info: `<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
    <circle cx="12" cy="12" r="9"/>
    <path d="M12 8h.01M12 12v4"/>
  </svg>`,
};

export function getCategoryIconSvg(categoryId) {
  return CATEGORY_ICONS[categoryId] ?? CATEGORY_ICONS.convert;
}

export function getFormatIconSvg(formatId) {
  return FORMAT_ICONS[formatId] ?? FORMAT_ICONS.png;
}

export function getStatusIconSvg(kind) {
  return STATUS_ICONS[kind] ?? STATUS_ICONS.info;
}
