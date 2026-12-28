import { invokeCommand, listenEvent } from "../utils/ipc.js";
import { applyTheme, initTheme } from "../utils/theme.js";

const headerEl = document.getElementById("settings-header");
const versionEl = document.getElementById("settings-version");
const closeBtn = document.getElementById("settings-close");
const resetBtn = document.getElementById("settings-reset");
const doneBtn = document.getElementById("settings-done");
const saveNoteEl = document.getElementById("settings-save-note");

// Tabs
const tabGeneral = document.getElementById("tab-general");
const tabOutput = document.getElementById("tab-output");
const panelGeneral = document.getElementById("panel-general");
const panelOutput = document.getElementById("panel-output");
const tabs = [tabGeneral, tabOutput];

// General controls
const startupToggle = document.getElementById("startup-toggle");
const startupStatus = document.getElementById("startup-status");
const startupFeedback = document.getElementById("startup-feedback");
const holdDelaySlider = document.getElementById("hold-delay-slider");
const holdDelayValue = document.getElementById("hold-delay-value");
const holdPresetButtons = Array.from(document.querySelectorAll("[data-hold-preset]"));
const themeButtons = Array.from(document.querySelectorAll("[data-theme-option]"));

// Output controls
const qualityButtons = Array.from(document.querySelectorAll("[data-quality-option]"));
const locationButtons = Array.from(document.querySelectorAll("[data-location-option]"));
const customFolderRow = document.getElementById("custom-folder-row");
const customFolderPath = document.getElementById("custom-folder-path");
const browseFolderBtn = document.getElementById("browse-folder-btn");
const openFolderBtn = document.getElementById("open-folder-btn");
const recycleToggle = document.getElementById("recycle-toggle");
const recycleStatus = document.getElementById("recycle-status");

let state = {
  launchAtStartup: false,
  theme: "system",
  holdDelayMs: 250,
  outputQuality: 90,
  outputLocation: "sameFolder",
  outputCustomDir: "",
  recycleOriginals: false,
};

let savedTimer = null;
let holdDelaySaveTimer = null;
let resetConfirmTimer = null;
let isResetConfirming = false;

const DEFAULT_STATE = {
  launchAtStartup: false,
  theme: "system",
  holdDelayMs: 250,
  outputQuality: 90,
  outputLocation: "sameFolder",
  outputCustomDir: "",
  recycleOriginals: false,
};

function isAtDefaults(s) {
  return (
    !s.launchAtStartup &&
    s.theme === DEFAULT_STATE.theme &&
    Number(s.holdDelayMs) === DEFAULT_STATE.holdDelayMs &&
    Number(s.outputQuality) === DEFAULT_STATE.outputQuality &&
    s.outputLocation === DEFAULT_STATE.outputLocation &&
    !(s.outputCustomDir && s.outputCustomDir.trim()) &&
    !s.recycleOriginals
  );
}

function clearResetConfirm() {
  isResetConfirming = false;
  if (resetConfirmTimer) {
    clearTimeout(resetConfirmTimer);
    resetConfirmTimer = null;
  }
  if (resetBtn) {
    resetBtn.textContent = "Reset defaults";
    resetBtn.classList.remove("is-confirming");
  }
}

function syncResetButton() {
  if (!resetBtn) return;
  const atDefaults = isAtDefaults(state);
  resetBtn.disabled = atDefaults;
  if (atDefaults && isResetConfirming) {
    clearResetConfirm();
  }
}

function updateHoldSliderTrack(val) {
  const min = Number(holdDelaySlider.min) || 150;
  const max = Number(holdDelaySlider.max) || 500;
  const pct = Math.max(0, Math.min(100, ((Number(val) - min) / (max - min)) * 100));
  holdDelaySlider.style.setProperty("--slider-pct", `${pct.toFixed(2)}%`);
}

function flashSaved(label = "Saved") {
  if (!saveNoteEl) return;
  saveNoteEl.textContent = label;
  saveNoteEl.classList.add("is-saved");
  if (savedTimer) clearTimeout(savedTimer);
  savedTimer = setTimeout(() => {
    saveNoteEl.textContent = "Saved automatically";
    saveNoteEl.classList.remove("is-saved");
    savedTimer = null;
  }, 1600);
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

function activateTab(tabId) {
  const isGeneral = tabId === "tab-general";
  tabGeneral.classList.toggle("is-active", isGeneral);
  tabGeneral.setAttribute("aria-selected", String(isGeneral));
  tabGeneral.tabIndex = isGeneral ? 0 : -1;
  panelGeneral.hidden = !isGeneral;

  tabOutput.classList.toggle("is-active", !isGeneral);
  tabOutput.setAttribute("aria-selected", String(!isGeneral));
  tabOutput.tabIndex = isGeneral ? -1 : 0;
  panelOutput.hidden = isGeneral;
}

function renderSwitch(button, statusEl, enabled) {
  const on = Boolean(enabled);
  button.setAttribute("aria-checked", String(on));
  button.classList.toggle("is-on", on);
  statusEl.textContent = on ? "On" : "Off";
  statusEl.classList.toggle("is-on", on);
}

function renderRadioGroup(buttons, isMatch) {
  for (const btn of buttons) {
    const active = isMatch(btn);
    btn.classList.toggle("is-active", active);
    btn.setAttribute("aria-checked", String(active));
    btn.tabIndex = active ? 0 : -1;
  }
}

function renderAll(snapshot) {
  state = { ...state, ...snapshot };
  if (typeof snapshot.version === "string" && snapshot.version) {
    versionEl.textContent = `v${snapshot.version}`;
  }
  renderSwitch(startupToggle, startupStatus, state.launchAtStartup);
  holdDelaySlider.value = String(state.holdDelayMs);
  holdDelayValue.textContent = `${state.holdDelayMs} ms`;
  updateHoldSliderTrack(state.holdDelayMs);
  applyTheme(state.theme);
  renderRadioGroup(themeButtons, (b) => b.dataset.themeOption === state.theme);
  renderRadioGroup(qualityButtons, (b) => Number(b.dataset.qualityOption) === state.outputQuality);
  renderRadioGroup(locationButtons, (b) => b.dataset.locationOption === state.outputLocation);
  customFolderRow.hidden = state.outputLocation !== "customFolder";
  const hasDir = Boolean(state.outputCustomDir && state.outputCustomDir.trim());
  customFolderPath.textContent = hasDir
    ? state.outputCustomDir
    : "No folder selected (uses Same folder)";
  customFolderPath.title = hasDir ? state.outputCustomDir : "";
  customFolderPath.classList.toggle("is-empty", !hasDir);
  openFolderBtn.disabled = !hasDir;
  renderSwitch(recycleToggle, recycleStatus, state.recycleOriginals);
  syncResetButton();
}

async function patchSettings(patch) {
  try {
    const next = await invokeCommand("update_settings", { patch });
    if (next) {
      renderAll(next);
    }
    flashSaved();
  } catch {
    // Keep optimistic UI state when previewing outside Tauri
  }
}

async function refreshSettings() {
  setFeedback("");
  try {
    const snapshot = await invokeCommand("get_settings");
    if (snapshot) {
      renderAll(snapshot);
    }
  } catch (err) {
    setFeedback(`Could not load settings: ${err}`);
  }
}

function bindRovingRadio(buttons, onSelect) {
  buttons.forEach((btn, index) => {
    btn.addEventListener("click", () => onSelect(btn));
    btn.addEventListener("keydown", (event) => {
      let targetIndex = -1;
      if (event.key === "ArrowRight" || event.key === "ArrowDown") {
        targetIndex = (index + 1) % buttons.length;
      } else if (event.key === "ArrowLeft" || event.key === "ArrowUp") {
        targetIndex = (index - 1 + buttons.length) % buttons.length;
      } else if (event.key === "Home") {
        targetIndex = 0;
      } else if (event.key === "End") {
        targetIndex = buttons.length - 1;
      }
      if (targetIndex < 0) return;
      event.preventDefault();
      const targetBtn = buttons[targetIndex];
      targetBtn.focus();
      onSelect(targetBtn);
    });
  });
}

// Tab events
tabs.forEach((tab, index) => {
  tab.addEventListener("click", () => activateTab(tab.id));
  tab.addEventListener("keydown", (event) => {
    let targetIndex = -1;
    if (event.key === "ArrowRight" || event.key === "ArrowLeft") {
      targetIndex = (index + 1) % tabs.length;
    } else if (event.key === "Home") {
      targetIndex = 0;
    } else if (event.key === "End") {
      targetIndex = tabs.length - 1;
    }
    if (targetIndex < 0) return;
    event.preventDefault();
    tabs[targetIndex].focus();
    activateTab(tabs[targetIndex].id);
  });
});

// Startup toggle
startupToggle.addEventListener("click", async () => {
  const next = !state.launchAtStartup;
  startupToggle.disabled = true;
  setFeedback("");
  try {
    const result = await invokeCommand("set_launch_at_startup", { enabled: next });
    state.launchAtStartup = typeof result === "boolean" ? result : next;
    renderSwitch(startupToggle, startupStatus, state.launchAtStartup);
    syncResetButton();
    flashSaved();
  } catch (err) {
    setFeedback(`Could not update startup setting: ${err}`);
    renderSwitch(startupToggle, startupStatus, state.launchAtStartup);
  } finally {
    startupToggle.disabled = false;
  }
});

// Hold delay slider
holdDelaySlider.addEventListener("input", () => {
  const val = Number(holdDelaySlider.value);
  state.holdDelayMs = val;
  holdDelayValue.textContent = `${val} ms`;
  updateHoldSliderTrack(val);
  syncResetButton();
  if (holdDelaySaveTimer) clearTimeout(holdDelaySaveTimer);
  holdDelaySaveTimer = setTimeout(() => {
    holdDelaySaveTimer = null;
    patchSettings({ holdDelayMs: val });
  }, 150);
});

holdDelaySlider.addEventListener("change", () => {
  if (holdDelaySaveTimer) {
    clearTimeout(holdDelaySaveTimer);
    holdDelaySaveTimer = null;
  }
  patchSettings({ holdDelayMs: Number(holdDelaySlider.value) });
});

holdPresetButtons.forEach((btn) => {
  btn.addEventListener("click", () => {
    const val = Number(btn.dataset.holdPreset);
    if (!val) return;
    if (holdDelaySaveTimer) {
      clearTimeout(holdDelaySaveTimer);
      holdDelaySaveTimer = null;
    }
    state.holdDelayMs = val;
    holdDelaySlider.value = String(val);
    holdDelayValue.textContent = `${val} ms`;
    updateHoldSliderTrack(val);
    syncResetButton();
    patchSettings({ holdDelayMs: val });
  });
});

// Theme cards
bindRovingRadio(themeButtons, (btn) => {
  const mode = btn.dataset.themeOption;
  if (!mode || mode === state.theme) return;
  state.theme = mode;
  applyTheme(mode);
  renderRadioGroup(themeButtons, (b) => b.dataset.themeOption === mode);
  patchSettings({ theme: mode });
});

// Output quality
bindRovingRadio(qualityButtons, (btn) => {
  const q = Number(btn.dataset.qualityOption);
  if (!q || q === state.outputQuality) return;
  state.outputQuality = q;
  renderRadioGroup(qualityButtons, (b) => Number(b.dataset.qualityOption) === q);
  patchSettings({ outputQuality: q });
});

// Save location
bindRovingRadio(locationButtons, (btn) => {
  const loc = btn.dataset.locationOption;
  if (!loc || loc === state.outputLocation) return;
  state.outputLocation = loc;
  renderRadioGroup(locationButtons, (b) => b.dataset.locationOption === loc);
  customFolderRow.hidden = loc !== "customFolder";
  patchSettings({ outputLocation: loc });
});

// Custom folder picker & open
browseFolderBtn.addEventListener("click", async () => {
  browseFolderBtn.disabled = true;
  try {
    const next = await invokeCommand("pick_output_folder");
    if (next) {
      renderAll(next);
      flashSaved();
    }
  } catch {
    // Ignore outside Tauri
  } finally {
    browseFolderBtn.disabled = false;
  }
});

openFolderBtn.addEventListener("click", () => {
  if (!state.outputCustomDir) return;
  invokeCommand("open_output_folder", { path: state.outputCustomDir }).catch(() => {});
});

// Recycle bin toggle
recycleToggle.addEventListener("click", () => {
  const next = !state.recycleOriginals;
  state.recycleOriginals = next;
  renderSwitch(recycleToggle, recycleStatus, next);
  patchSettings({ recycleOriginals: next });
});

// Reset defaults (two-step inline confirmation)
if (resetBtn) {
  resetBtn.addEventListener("click", async () => {
    if (resetBtn.disabled) return;
    if (!isResetConfirming) {
      isResetConfirming = true;
      resetBtn.textContent = "Confirm reset?";
      resetBtn.classList.add("is-confirming");
      if (resetConfirmTimer) clearTimeout(resetConfirmTimer);
      resetConfirmTimer = setTimeout(clearResetConfirm, 3500);
      return;
    }

    clearResetConfirm();
    resetBtn.disabled = true;
    try {
      const defaults = await invokeCommand("reset_settings");
      renderAll(defaults || { ...DEFAULT_STATE });
      flashSaved("Defaults restored");
    } catch {
      renderAll({ ...DEFAULT_STATE });
      flashSaved("Defaults restored");
    }
  });
}

// Drag & close
headerEl.addEventListener("mousedown", (event) => {
  if (event.button !== 0) return;
  if (event.target.closest("button")) return;
  invokeCommand("drag_settings").catch(() => {});
});

function closeWindow() {
  clearResetConfirm();
  invokeCommand("close_settings").catch(() => {});
}

closeBtn.addEventListener("click", closeWindow);
doneBtn.addEventListener("click", closeWindow);

window.addEventListener("keydown", (event) => {
  if (event.key === "Escape") {
    if (isResetConfirming) {
      clearResetConfirm();
      return;
    }
    closeWindow();
  }
});

(async () => {
  await initTheme();
  await listenEvent("theme:changed", (mode) => {
    if (typeof mode === "string") {
      state.theme = mode;
      renderRadioGroup(themeButtons, (b) => b.dataset.themeOption === mode);
    }
  });
  await listenEvent("settings:refresh", () => {
    refreshSettings();
  });
  await refreshSettings();
})();
