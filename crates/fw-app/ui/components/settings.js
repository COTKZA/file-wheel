import { invokeCommand, listenEvent } from "../utils/ipc.js";
import { applyTheme, initTheme } from "../utils/theme.js";

const headerEl = document.getElementById("settings-header");
const versionEl = document.getElementById("settings-version");
const githubBtn = document.getElementById("settings-github");
const closeBtn = document.getElementById("settings-close");
const resetBtn = document.getElementById("settings-reset");
const doneBtn = document.getElementById("settings-done");
const saveNoteEl = document.getElementById("settings-save-note");

// Tabs
const tabGeneral = document.getElementById("tab-general");
const tabOutput = document.getElementById("tab-output");
const tabRecent = document.getElementById("tab-recent");
const tabUpdates = document.getElementById("tab-updates");
const panelGeneral = document.getElementById("panel-general");
const panelOutput = document.getElementById("panel-output");
const panelRecent = document.getElementById("panel-recent");
const panelUpdates = document.getElementById("panel-updates");
const tabs = [tabGeneral, tabOutput, tabRecent, tabUpdates];
const panelsByTab = new Map([
  ["tab-general", panelGeneral],
  ["tab-output", panelOutput],
  ["tab-recent", panelRecent],
  ["tab-updates", panelUpdates],
]);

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

// Recent controls
const clearHistoryBtn = document.getElementById("clear-history-btn");
const recentListEl = document.getElementById("recent-list");

// Updates controls
const updateCurrentPill = document.getElementById("update-current-pill");
const updateStatusDesc = document.getElementById("update-status-desc");
const checkUpdateBtn = document.getElementById("check-update-btn");
const installUpdateBtn = document.getElementById("install-update-btn");
const updateReleaseNotesEl = document.getElementById("update-release-notes");
const autoUpdateToggle = document.getElementById("auto-update-toggle");
const autoUpdateStatus = document.getElementById("auto-update-status");
const rollbackSelect = document.getElementById("rollback-select");
const rollbackBtn = document.getElementById("rollback-btn");
const rollbackStatusDesc = document.getElementById("rollback-status-desc");

let state = {
  launchAtStartup: false,
  theme: "system",
  holdDelayMs: 250,
  outputQuality: 90,
  outputLocation: "sameFolder",
  outputCustomDir: "",
  recycleOriginals: false,
  autoCheckUpdates: false,
};

let savedTimer = null;
let holdDelaySaveTimer = null;
let resetConfirmTimer = null;
let isResetConfirming = false;
let rollbackConfirmTimer = null;
let isRollbackConfirming = false;
let previousVersionsLoaded = false;

const DEFAULT_STATE = {
  launchAtStartup: false,
  theme: "system",
  holdDelayMs: 250,
  outputQuality: 90,
  outputLocation: "sameFolder",
  outputCustomDir: "",
  recycleOriginals: false,
  autoCheckUpdates: false,
};

function isAtDefaults(s) {
  return (
    !s.launchAtStartup &&
    s.theme === DEFAULT_STATE.theme &&
    Number(s.holdDelayMs) === DEFAULT_STATE.holdDelayMs &&
    Number(s.outputQuality) === DEFAULT_STATE.outputQuality &&
    s.outputLocation === DEFAULT_STATE.outputLocation &&
    !(s.outputCustomDir && s.outputCustomDir.trim()) &&
    !s.recycleOriginals &&
    !s.autoCheckUpdates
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

function clearRollbackConfirm() {
  isRollbackConfirming = false;
  if (rollbackConfirmTimer) {
    clearTimeout(rollbackConfirmTimer);
    rollbackConfirmTimer = null;
  }
  if (rollbackBtn) {
    rollbackBtn.textContent = "Roll back";
    rollbackBtn.classList.remove("is-confirming");
  }
}

function formatRelativeTime(epochSecs) {
  const sec = Number(epochSecs) || 0;
  if (sec <= 0) return "";
  const diff = Math.max(0, Math.floor(Date.now() / 1000) - sec);
  if (diff < 60) return "Just now";
  if (diff < 3600) return `${Math.floor(diff / 60)}m ago`;
  if (diff < 86400) return `${Math.floor(diff / 3600)}h ago`;
  return `${Math.floor(diff / 86400)}d ago`;
}

function renderRecentHistory(items) {
  if (!recentListEl || !clearHistoryBtn) return;
  const list = Array.isArray(items) ? items : [];
  clearHistoryBtn.disabled = list.length === 0;
  recentListEl.innerHTML = "";
  if (list.length === 0) {
    const empty = document.createElement("div");
    empty.className = "settings-empty";
    empty.textContent = "No recent files yet.";
    recentListEl.appendChild(empty);
    return;
  }
  for (const item of list) {
    const row = document.createElement("div");
    row.className = "settings-recent-row";

    const copy = document.createElement("div");
    copy.className = "settings-recent-copy";
    const title = document.createElement("div");
    title.className = "settings-recent-title";
    title.textContent = item.title || "Processed file";
    const meta = document.createElement("div");
    meta.className = "settings-recent-meta";
    const rel = formatRelativeTime(item.timestampEpoch);
    meta.textContent = rel ? `${item.detail || ""} · ${rel}` : item.detail || "";
    meta.title = item.path || "";
    copy.appendChild(title);
    copy.appendChild(meta);

    const openBtn = document.createElement("button");
    openBtn.className = "settings-btn-secondary settings-btn-xs";
    openBtn.type = "button";
    openBtn.textContent = "Open";
    openBtn.addEventListener("click", () => {
      if (item.path) {
        invokeCommand("reveal_in_explorer", { path: item.path }).catch(() => {});
      }
    });

    row.appendChild(copy);
    row.appendChild(openBtn);
    recentListEl.appendChild(row);
  }
}

async function refreshRecentHistory() {
  try {
    const items = await invokeCommand("get_recent_history");
    renderRecentHistory(items);
  } catch {
    renderRecentHistory([]);
  }
}

async function loadPreviousVersions(force = false) {
  if (!rollbackSelect || !rollbackBtn || !rollbackStatusDesc) return;
  if (previousVersionsLoaded && !force) return;
  rollbackSelect.disabled = true;
  rollbackBtn.disabled = true;
  rollbackStatusDesc.textContent = "Loading earlier signed releases from GitHub…";
  try {
    const versions = await invokeCommand("list_previous_versions");
    rollbackSelect.innerHTML = "";
    if (!Array.isArray(versions) || versions.length === 0) {
      const opt = document.createElement("option");
      opt.value = "";
      opt.textContent = "No earlier releases found";
      rollbackSelect.appendChild(opt);
      rollbackStatusDesc.textContent = "No older signed installers are available.";
      previousVersionsLoaded = true;
      return;
    }
    for (const v of versions) {
      const opt = document.createElement("option");
      opt.value = v.version;
      const mb = v.sizeBytes ? ` · ${(v.sizeBytes / (1024 * 1024)).toFixed(1)} MB` : "";
      opt.textContent = v.publishedAt
        ? `v${v.version} (${v.publishedAt}${mb})`
        : `v${v.version}${mb}`;
      rollbackSelect.appendChild(opt);
    }
    rollbackSelect.disabled = false;
    rollbackBtn.disabled = false;
    rollbackStatusDesc.textContent = "Verified against File Wheel's signing key before launch.";
    previousVersionsLoaded = true;
  } catch (err) {
    rollbackSelect.innerHTML = "";
    const opt = document.createElement("option");
    opt.value = "";
    opt.textContent = "Could not load releases";
    rollbackSelect.appendChild(opt);
    rollbackStatusDesc.textContent = `Could not reach GitHub: ${err}`;
  }
}

function activateTab(tabId) {
  const validId = panelsByTab.has(tabId) ? tabId : "tab-general";
  for (const tab of tabs) {
    const active = tab.id === validId;
    tab.classList.toggle("is-active", active);
    tab.setAttribute("aria-selected", String(active));
    tab.tabIndex = active ? 0 : -1;
    const panel = panelsByTab.get(tab.id);
    if (panel) {
      panel.hidden = !active;
    }
  }
  if (validId === "tab-recent") {
    refreshRecentHistory();
  } else if (validId === "tab-updates") {
    loadPreviousVersions(false);
  }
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
    if (updateCurrentPill) {
      updateCurrentPill.textContent = `v${snapshot.version}`;
    }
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
  if (autoUpdateToggle && autoUpdateStatus) {
    renderSwitch(autoUpdateToggle, autoUpdateStatus, state.autoCheckUpdates);
  }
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
    if (event.key === "ArrowRight") {
      targetIndex = (index + 1) % tabs.length;
    } else if (event.key === "ArrowLeft") {
      targetIndex = (index - 1 + tabs.length) % tabs.length;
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

// Auto-update daily check toggle
if (autoUpdateToggle) {
  autoUpdateToggle.addEventListener("click", () => {
    const next = !state.autoCheckUpdates;
    state.autoCheckUpdates = next;
    renderSwitch(autoUpdateToggle, autoUpdateStatus, next);
    syncResetButton();
    patchSettings({ autoCheckUpdates: next });
  });
}

// Recent clear button
if (clearHistoryBtn) {
  clearHistoryBtn.addEventListener("click", async () => {
    clearHistoryBtn.disabled = true;
    try {
      await invokeCommand("clear_recent_history");
      renderRecentHistory([]);
      flashSaved("History cleared");
    } catch {
      renderRecentHistory([]);
    }
  });
}

function formatReleaseNotes(raw) {
  if (typeof raw !== "string") return "";
  return raw
    .replace(/<details[\s\S]*?<\/details>/gi, "")
    .replace(/\[([^\]]+)\]\([^)]+\)/g, "$1")
    .replace(/\*\*([^*]+)\*\*/g, "$1")
    .replace(/__([^_]+)__/g, "$1")
    .replace(/`([^`]+)`/g, "$1")
    .replace(/^#{1,6}\s+/gm, "")
    .replace(/^[-*]\s+/gm, "• ")
    .replace(/\r\n/g, "\n")
    .replace(/\n{3,}/g, "\n\n")
    .trim();
}

// Check version & install update
async function runUpdateCheck() {
  if (!checkUpdateBtn || checkUpdateBtn.disabled) return;
  checkUpdateBtn.disabled = true;
  installUpdateBtn.hidden = true;
  if (updateReleaseNotesEl) {
    updateReleaseNotesEl.textContent = "";
    updateReleaseNotesEl.hidden = true;
  }
  updateStatusDesc.textContent = "Checking GitHub Releases…";
  try {
    const res = await invokeCommand("check_app_updates");
    if (res?.error) {
      updateStatusDesc.textContent = `Check failed: ${res.error}`;
    } else if (res?.updateAvailable && res?.latestVersion) {
      updateStatusDesc.textContent = `Version v${res.latestVersion} is available to install.`;
      installUpdateBtn.textContent = `Update to v${res.latestVersion}`;
      installUpdateBtn.hidden = false;
      const notes = formatReleaseNotes(res.releaseNotes);
      if (notes && updateReleaseNotesEl) {
        updateReleaseNotesEl.textContent = notes;
        updateReleaseNotesEl.hidden = false;
      }
    } else {
      updateStatusDesc.textContent = `You are on the latest version (v${res?.currentVersion || ""}).`;
    }
    loadPreviousVersions(true);
  } catch (err) {
    updateStatusDesc.textContent = `Check failed: ${err}`;
  } finally {
    checkUpdateBtn.disabled = false;
  }
}

if (checkUpdateBtn) {
  checkUpdateBtn.addEventListener("click", runUpdateCheck);
}

if (installUpdateBtn) {
  installUpdateBtn.addEventListener("click", async () => {
    installUpdateBtn.disabled = true;
    checkUpdateBtn.disabled = true;
    updateStatusDesc.textContent = "Downloading, verifying signature, and installing…";
    try {
      await invokeCommand("install_latest_update");
    } catch (err) {
      updateStatusDesc.textContent = `Update failed: ${err}`;
      installUpdateBtn.disabled = false;
      checkUpdateBtn.disabled = false;
    }
  });
}

// Roll back to an older signed version (two-step inline confirmation)
if (rollbackBtn && rollbackSelect) {
  rollbackSelect.addEventListener("change", clearRollbackConfirm);
  rollbackBtn.addEventListener("click", async () => {
    const version = rollbackSelect.value;
    if (!version || rollbackBtn.disabled) return;
    if (!isRollbackConfirming) {
      isRollbackConfirming = true;
      rollbackBtn.textContent = "Confirm?";
      rollbackBtn.classList.add("is-confirming");
      if (rollbackConfirmTimer) clearTimeout(rollbackConfirmTimer);
      rollbackConfirmTimer = setTimeout(clearRollbackConfirm, 3500);
      return;
    }

    clearRollbackConfirm();
    rollbackBtn.disabled = true;
    rollbackSelect.disabled = true;
    rollbackStatusDesc.textContent = `Downloading & verifying v${version}…`;
    try {
      await invokeCommand("rollback_to_version", { version });
    } catch (err) {
      rollbackStatusDesc.textContent = `Rollback failed: ${err}`;
      rollbackBtn.disabled = false;
      rollbackSelect.disabled = false;
    }
  });
}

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
  clearRollbackConfirm();
  invokeCommand("close_settings").catch(() => {});
}

if (githubBtn) {
  githubBtn.addEventListener("click", () => {
    if (typeof window.__TAURI__?.core?.invoke === "function") {
      invokeCommand("open_github_repo").catch(() => {});
    } else {
      window.open("https://github.com/COTKZA/file-wheel", "_blank", "noopener");
    }
  });
}

closeBtn.addEventListener("click", closeWindow);
doneBtn.addEventListener("click", closeWindow);

window.addEventListener("keydown", (event) => {
  if (event.key === "Escape") {
    if (isResetConfirming) {
      clearResetConfirm();
      return;
    }
    if (isRollbackConfirming) {
      clearRollbackConfirm();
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
    refreshRecentHistory();
  });
  await listenEvent("settings:switch-tab", (tabId) => {
    if (typeof tabId === "string") {
      activateTab(tabId);
    }
  });
  await listenEvent("updates:check-now", () => {
    runUpdateCheck();
  });
  await listenEvent("history:changed", (items) => {
    renderRecentHistory(items);
  });
  await refreshSettings();
  await refreshRecentHistory();
})();
