import { invokeCommand, listenEvent } from "../utils/ipc.js";
import { applyTheme, initTheme } from "../utils/theme.js";

const headerEl = document.getElementById("archive-header");
const headerIconEl = document.getElementById("archive-header-icon");
const titleEl = document.getElementById("archive-title");
const subtitleEl = document.getElementById("archive-subtitle");
const closeBtn = document.getElementById("archive-close");
const cancelBtn = document.getElementById("archive-cancel");
const submitBtn = document.getElementById("archive-submit");
const errorEl = document.getElementById("archive-error");

const viewCompress = document.getElementById("view-compress");
const compressNameInput = document.getElementById("compress-name");
const compressExtBadge = document.getElementById("compress-ext-badge");
const formatButtons = Array.from(document.querySelectorAll("[data-archive-format]"));
const formatRarBtn = document.getElementById("format-rar-btn");
const formatRarSub = document.getElementById("format-rar-sub");
const compressDestPath = document.getElementById("compress-dest-path");
const compressBrowseBtn = document.getElementById("compress-browse-btn");
const compressResetDirBtn = document.getElementById("compress-reset-dir-btn");
const compressPasswordInput = document.getElementById("compress-password");
const compressPwToggle = document.getElementById("compress-pw-toggle");
const compressPwHint = document.getElementById("compress-pw-hint");

const viewUnlock = document.getElementById("view-unlock");
const unlockArchiveName = document.getElementById("unlock-archive-name");
const unlockDestPath = document.getElementById("unlock-dest-path");
const unlockPasswordInput = document.getElementById("unlock-password");
const unlockPwToggle = document.getElementById("unlock-pw-toggle");

const EYE_OPEN_SVG = `<svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round">
  <path d="M1 12s4-7 11-7 11 7 11 7-4 7-11 7S1 12 1 12z" />
  <circle cx="12" cy="12" r="3" />
</svg>`;

const EYE_OFF_SVG = `<svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round">
  <path d="M17.94 17.94A10.94 10.94 0 0 1 12 19c-7 0-11-7-11-7a21.8 21.8 0 0 1 5.06-5.94" />
  <path d="M9.9 4.24A9.12 9.12 0 0 1 12 4c7 0 11 7 11 7a21.8 21.8 0 0 1-2.16 3.19" />
  <path d="M14.12 14.12a3 3 0 1 1-4.24-4.24" />
  <line x1="1" y1="1" x2="23" y2="23" />
</svg>`;

const COMPRESS_HEADER_SVG = `<svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round">
  <rect x="3" y="4" width="18" height="16" rx="2.5" />
  <path d="M12 4v9" />
  <path d="M10.5 7h3M10.5 10h3" />
  <rect x="9.5" y="13" width="5" height="4" rx="1" />
</svg>`;

const LOCK_HEADER_SVG = `<svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round">
  <rect x="4" y="11" width="16" height="10" rx="2" />
  <path d="M8 11V7a4 4 0 0 1 8 0v4" />
</svg>`;

let mode = "compress";
let selectedFormat = "zip";
let defaultDir = "";
let currentDir = "";
let rarAvailable = false;
let isSubmitting = false;

function setError(message) {
  if (!message) {
    errorEl.textContent = "";
    errorEl.hidden = true;
    return;
  }
  errorEl.textContent = message;
  errorEl.hidden = false;
}

function resetPasswordInput(inputEl, toggleEl) {
  inputEl.value = "";
  inputEl.type = "password";
  toggleEl.setAttribute("aria-pressed", "false");
  toggleEl.setAttribute("aria-label", "Show password");
  toggleEl.innerHTML = EYE_OPEN_SVG;
}

function bindPasswordToggle(inputEl, toggleEl) {
  toggleEl.addEventListener("click", () => {
    const showing = inputEl.type === "text";
    inputEl.type = showing ? "password" : "text";
    toggleEl.setAttribute("aria-pressed", String(!showing));
    toggleEl.setAttribute("aria-label", showing ? "Show password" : "Hide password");
    toggleEl.innerHTML = showing ? EYE_OPEN_SVG : EYE_OFF_SVG;
    inputEl.focus();
  });
}

function updatePasswordHint() {
  if (selectedFormat === "rar") {
    compressPwHint.textContent = "Uses WinRAR header + content encryption (-hp).";
    return;
  }
  const hasPassword = Boolean(compressPasswordInput.value);
  if (!hasPassword) {
    compressPwHint.textContent = "Optional — uses AES-256 encryption when set.";
  } else if (selectedFormat === "zip") {
    compressPwHint.textContent = "AES-256 encrypted — unlock with File Wheel, 7-Zip, or WinRAR.";
  } else {
    compressPwHint.textContent = "AES-256 encrypted — unlock with File Wheel or 7-Zip.";
  }
}

function updateFormatUi(fmt) {
  selectedFormat = fmt === "rar" && !rarAvailable ? "zip" : fmt;
  compressExtBadge.textContent = `.${selectedFormat}`;

  for (const btn of formatButtons) {
    const active = btn.dataset.archiveFormat === selectedFormat && !btn.disabled;
    btn.classList.toggle("is-active", active);
    btn.setAttribute("aria-checked", String(active));
    btn.tabIndex = active ? 0 : -1;
  }

  updatePasswordHint();
}

function updateDestUi(path) {
  currentDir = path || "";
  compressDestPath.textContent = currentDir || "No folder selected";
  compressDestPath.title = currentDir;
  compressDestPath.classList.toggle("is-empty", !currentDir);
  compressResetDirBtn.hidden = !defaultDir || currentDir === defaultDir;
}

function renderState(data) {
  if (!data) return;
  if (typeof data.theme === "string") {
    applyTheme(data.theme);
  }

  setError("");
  isSubmitting = false;
  submitBtn.disabled = false;
  resetPasswordInput(compressPasswordInput, compressPwToggle);
  resetPasswordInput(unlockPasswordInput, unlockPwToggle);

  mode = data.mode === "unlock" ? "unlock" : "compress";

  if (mode === "unlock") {
    headerIconEl.innerHTML = LOCK_HEADER_SVG;
    titleEl.textContent = data.title || "Password Required";
    subtitleEl.textContent = data.subtitle || "Enter password to extract";
    viewCompress.hidden = true;
    viewUnlock.hidden = false;
    unlockArchiveName.textContent = data.archiveName || "Encrypted archive";
    unlockDestPath.textContent = data.destDisplay
      ? `Extract to: ${data.destDisplay}`
      : "Extract to destination folder";
    unlockDestPath.title = data.destDisplay || "";
    submitBtn.textContent = "Extract";
    requestAnimationFrame(() => unlockPasswordInput.focus());
    return;
  }

  headerIconEl.innerHTML = COMPRESS_HEADER_SVG;
  titleEl.textContent = data.title || "Compress Archive";
  subtitleEl.textContent = data.subtitle || "Choose name, format, and destination";
  viewCompress.hidden = false;
  viewUnlock.hidden = true;
  submitBtn.textContent = "Compress";

  rarAvailable = Boolean(data.rarAvailable);
  formatRarBtn.disabled = !rarAvailable;
  formatRarBtn.classList.toggle("is-disabled", !rarAvailable);
  formatRarSub.textContent = rarAvailable ? "WinRAR" : "No WinRAR";
  formatRarBtn.title = rarAvailable
    ? "Create .rar archive via installed WinRAR"
    : "Requires WinRAR (Rar.exe) installed on Windows";

  compressNameInput.value = data.defaultName || "archive";
  defaultDir = data.defaultDir || "";
  updateDestUi(defaultDir);
  updateFormatUi("zip");

  requestAnimationFrame(() => {
    compressNameInput.focus();
    compressNameInput.select();
  });
}

async function loadStateFromBackend() {
  const params = new URLSearchParams(window.location.search);
  const previewTheme = params.get("theme");
  if (previewTheme) {
    applyTheme(previewTheme);
  }
  const preview = params.get("preview");
  if (preview === "compress" || preview === "compress-error") {
    renderState({
      mode: "compress",
      title: "Compress Archive",
      subtitle: "ProjectAssets (folder)",
      defaultName: "ProjectAssets",
      defaultDir: "D:\\Work\\Exports",
      rarAvailable: true,
    });
    if (preview === "compress-error") {
      updateDestUi("D:\\Work\\Custom");
      compressPasswordInput.value = "secret";
      updatePasswordHint();
      setError("Please enter a valid archive filename.");
    }
    return;
  }
  if (preview === "compress-norar") {
    renderState({
      mode: "compress",
      title: "Compress Archive",
      subtitle: "3 items selected",
      defaultName: "photo_archive",
      defaultDir: "D:\\Work\\Exports",
      rarAvailable: false,
    });
    return;
  }
  if (preview === "unlock" || preview === "unlock-error") {
    renderState({
      mode: "unlock",
      title: "Password Required",
      subtitle: "Encrypted archive",
      archiveName: "secret_backup.zip",
      destDisplay: "D:\\Work\\Extracted\\secret_backup",
    });
    if (preview === "unlock-error") {
      setError("Incorrect password. Please try again.");
    }
    return;
  }

  try {
    const data = await invokeCommand("get_archive_dialog_state");
    if (data) {
      renderState(data);
    }
  } catch {
    // Ignore outside Tauri
  }
}

async function closeDialog() {
  resetPasswordInput(compressPasswordInput, compressPwToggle);
  resetPasswordInput(unlockPasswordInput, unlockPwToggle);
  setError("");
  try {
    await invokeCommand("close_archive_dialog");
  } catch {
    // Ignore outside Tauri
  }
}

async function handleSubmit() {
  if (isSubmitting) return;
  setError("");

  if (mode === "unlock") {
    const password = unlockPasswordInput.value;
    if (!password) {
      setError("Please enter a password.");
      unlockPasswordInput.focus();
      return;
    }
    isSubmitting = true;
    submitBtn.disabled = true;
    submitBtn.textContent = "Checking…";
    try {
      await invokeCommand("submit_unlock_dialog", { password });
      resetPasswordInput(unlockPasswordInput, unlockPwToggle);
    } catch (err) {
      setError(typeof err === "string" ? err : String(err || "Could not unlock archive."));
      unlockPasswordInput.focus();
      unlockPasswordInput.select();
    } finally {
      isSubmitting = false;
      submitBtn.disabled = false;
      submitBtn.textContent = "Extract";
    }
    return;
  }

  const name = compressNameInput.value.trim();
  if (!name) {
    setError("Please enter an archive name.");
    compressNameInput.focus();
    return;
  }
  if (!currentDir.trim()) {
    setError("Please choose a destination folder.");
    compressBrowseBtn.focus();
    return;
  }

  const password = compressPasswordInput.value || null;
  isSubmitting = true;
  submitBtn.disabled = true;
  try {
    await invokeCommand("submit_compress_dialog", {
      name,
      outputDir: currentDir,
      format: selectedFormat,
      password,
    });
    resetPasswordInput(compressPasswordInput, compressPwToggle);
  } catch (err) {
    setError(typeof err === "string" ? err : String(err || "Could not start compression."));
  } finally {
    isSubmitting = false;
    submitBtn.disabled = false;
  }
}

// Format radio buttons with roving keyboard nav (skipping disabled options)
formatButtons.forEach((btn, idx) => {
  btn.addEventListener("click", () => {
    if (btn.disabled) return;
    updateFormatUi(btn.dataset.archiveFormat);
  });
  btn.addEventListener("keydown", (event) => {
    const enabled = formatButtons.filter((b) => !b.disabled);
    const curPos = enabled.indexOf(btn);
    if (curPos < 0) return;
    let nextPos = -1;
    if (event.key === "ArrowRight" || event.key === "ArrowDown") {
      nextPos = (curPos + 1) % enabled.length;
    } else if (event.key === "ArrowLeft" || event.key === "ArrowUp") {
      nextPos = (curPos - 1 + enabled.length) % enabled.length;
    }
    if (nextPos < 0) return;
    event.preventDefault();
    const target = enabled[nextPos];
    target.focus();
    updateFormatUi(target.dataset.archiveFormat);
  });
  void idx;
});

bindPasswordToggle(compressPasswordInput, compressPwToggle);
bindPasswordToggle(unlockPasswordInput, unlockPwToggle);
compressPasswordInput.addEventListener("input", updatePasswordHint);

compressBrowseBtn.addEventListener("click", async () => {
  compressBrowseBtn.disabled = true;
  try {
    const picked = await invokeCommand("pick_archive_folder", {
      initialDir: currentDir || defaultDir || null,
    });
    if (picked) {
      updateDestUi(picked);
      setError("");
    }
  } catch {
    // Ignore outside Tauri
  } finally {
    compressBrowseBtn.disabled = false;
  }
});

compressResetDirBtn.addEventListener("click", () => {
  if (defaultDir) {
    updateDestUi(defaultDir);
    setError("");
  }
});

headerEl.addEventListener("mousedown", (event) => {
  if (event.button !== 0) return;
  if (event.target.closest("button")) return;
  invokeCommand("drag_archive_dialog").catch(() => {});
});

closeBtn.addEventListener("click", closeDialog);
cancelBtn.addEventListener("click", closeDialog);
submitBtn.addEventListener("click", handleSubmit);

window.addEventListener("keydown", (event) => {
  if (event.key === "Escape") {
    event.preventDefault();
    closeDialog();
  } else if (event.key === "Enter") {
    const tag = document.activeElement?.tagName?.toLowerCase();
    if (tag === "button" && document.activeElement !== submitBtn) {
      return;
    }
    event.preventDefault();
    handleSubmit();
  }
});

(async () => {
  await initTheme();
  await listenEvent("theme:changed", (theme) => {
    if (typeof theme === "string") {
      applyTheme(theme);
    }
  });
  await listenEvent("archive:open", () => {
    loadStateFromBackend();
  });
  await loadStateFromBackend();
})();
