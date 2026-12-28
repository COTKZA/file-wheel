import { invokeCommand, listenEvent } from "./ipc.js";

/**
 * Apply the selected theme mode ("system" | "dark" | "light") to the document root.
 * - "system": removes `data-theme` so CSS `prefers-color-scheme` follows Windows automatically.
 * - "dark" / "light": locks `data-theme` explicitly.
 */
export function applyTheme(mode) {
  const root = document.documentElement;
  if (mode === "dark" || mode === "light") {
    root.dataset.theme = mode;
  } else {
    delete root.dataset.theme;
  }
}

/**
 * Sync the initial theme from Rust and subscribe to live Tray menu theme changes.
 */
export async function initTheme() {
  try {
    const initial = await invokeCommand("get_theme");
    if (typeof initial === "string") {
      applyTheme(initial);
    }
  } catch {
    // Keep System default when running outside Tauri
  }

  await listenEvent("theme:changed", (mode) => {
    if (typeof mode === "string") {
      applyTheme(mode);
    }
  });
}
