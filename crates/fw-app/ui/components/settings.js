import { invokeCommand, listenEvent } from "../utils/ipc.js";
import { applyTheme, initTheme } from "../utils/theme.js";

const headerEl = document.getElementById("settings-header");
const versionEl = document.getElementById("settings-version");
const closeBtn = document.getElementById("settings-close");
const doneBtn = document.getElementById("settings-done");
const startupToggle = document.getElementById("startup-toggle");
const startupStatus = document.getElementById("startup-status");
const startupFeedback = document.getElementById("startup-feedback");
const saveNoteEl = document.getElementById("settings-save-note");
const themeButtons = Array.from(document.querySelectorAll("[data-theme-option]"));

let launchAtStartup = false;
let currentTheme = "system";
let savedTimer = null;

function flashSaved() {
  if (!saveNoteEl) return;
  saveNoteEl.textContent = "Saved";
  saveNoteEl.classList.add("is-saved");
  if (savedTimer) {
    clearTimeout(savedTimer);
  }
  savedTimer = setTimeout(() => {
    saveNoteEl.textContent = "Saved automatically";
    saveNoteEl.classList.remove("is-saved");
    savedTimer = null;
  }, 1600);
}

function renderStartup(enabled) {
  launchAtStartup = Boolean(enabled);
  startupToggle.setAttribute("aria-checked", String(launchAtStartup));
  startupToggle.classList.toggle("is-on", launchAtStartup);
  startupStatus.textContent = launchAtStartup ? "On" : "Off";
  startupStatus.classList.toggle("is-on", launchAtStartup);
}

function renderTheme(mode) {
  currentTheme = mode === "dark" || mode === "light" ? mode : "system";
  for (const btn of themeButtons) {
    const active = btn.dataset.themeOption === currentTheme;
    btn.classList.toggle("is-active", active);
    btn.setAttribute("aria-checked", String(active));
    btn.tabIndex = active ? 0 : -1;
  }
}

function setFeedback(message) {
  if (!message) {
    startupFeedback.textContent = "";
    startupFeedback.hidden = true;
    return;
  }
  startupFeedback.textContent = message;
  startupFeedback.hidden = false;
}

async function refreshSettings() {
  setFeedback("");
  try {
    const snapshot = await invokeCommand("get_settings");
    if (!snapshot) return;
    if (typeof snapshot.version === "string" && snapshot.version) {
      versionEl.textContent = `v${snapshot.version}`;
    }
    renderStartup(snapshot.launchAtStartup);
    if (typeof snapshot.theme === "string") {
      applyTheme(snapshot.theme);
      renderTheme(snapshot.theme);
    }
  } catch (err) {
    setFeedback(`Could not load settings: ${err}`);
  }
}

async function selectTheme(mode) {
  if (!mode || mode === currentTheme) return;
  applyTheme(mode);
  renderTheme(mode);
  try {
    const saved = await invokeCommand("set_theme", { mode });
    if (typeof saved === "string") {
      applyTheme(saved);
      renderTheme(saved);
    }
    flashSaved();
  } catch {
    // Keep local selection when previewing outside Tauri
  }
}

startupToggle.addEventListener("click", async () => {
  const next = !launchAtStartup;
  startupToggle.disabled = true;
  setFeedback("");
  try {
    const result = await invokeCommand("set_launch_at_startup", { enabled: next });
    renderStartup(typeof result === "boolean" ? result : next);
    flashSaved();
  } catch (err) {
    setFeedback(`Could not update startup setting: ${err}`);
    renderStartup(launchAtStartup);
  } finally {
    startupToggle.disabled = false;
  }
});

themeButtons.forEach((btn, index) => {
  btn.addEventListener("click", () => {
    selectTheme(btn.dataset.themeOption);
  });

  btn.addEventListener("keydown", (event) => {
    let targetIndex = -1;
    if (event.key === "ArrowRight" || event.key === "ArrowDown") {
      targetIndex = (index + 1) % themeButtons.length;
    } else if (event.key === "ArrowLeft" || event.key === "ArrowUp") {
      targetIndex = (index - 1 + themeButtons.length) % themeButtons.length;
    } else if (event.key === "Home") {
      targetIndex = 0;
    } else if (event.key === "End") {
      targetIndex = themeButtons.length - 1;
    }
    if (targetIndex < 0) return;

    event.preventDefault();
    const targetBtn = themeButtons[targetIndex];
    targetBtn.focus();
    selectTheme(targetBtn.dataset.themeOption);
  });
});

headerEl.addEventListener("mousedown", (event) => {
  if (event.button !== 0) return;
  if (event.target.closest("button")) return;
  invokeCommand("drag_settings").catch(() => {});
});

function closeWindow() {
  invokeCommand("close_settings").catch(() => {});
}

closeBtn.addEventListener("click", closeWindow);
doneBtn.addEventListener("click", closeWindow);

window.addEventListener("keydown", (event) => {
  if (event.key === "Escape") {
    closeWindow();
  }
});

(async () => {
  await initTheme();
  await listenEvent("theme:changed", (mode) => {
    if (typeof mode === "string") {
      renderTheme(mode);
    }
  });
  await listenEvent("settings:refresh", () => {
    refreshSettings();
  });
  await refreshSettings();
})();
