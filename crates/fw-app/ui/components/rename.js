import { invokeCommand, listenEvent } from "../utils/ipc.js";
import { applyTheme, initTheme } from "../utils/theme.js";

const headerEl = document.getElementById("rename-header");
const subtitleEl = document.getElementById("rename-subtitle");
const closeBtn = document.getElementById("rename-close");
const cancelBtn = document.getElementById("rename-cancel");
const submitBtn = document.getElementById("rename-submit");
const errorEl = document.getElementById("rename-error");

const findInput = document.getElementById("rename-find");
const replaceInput = document.getElementById("rename-replace");
const ignoreCaseBtn = document.getElementById("rename-ignore-case");
const prefixInput = document.getElementById("rename-prefix");
const suffixInput = document.getElementById("rename-suffix");
const caseButtons = Array.from(document.querySelectorAll("[data-rename-case]"));

const numToggle = document.getElementById("rename-num-toggle");
const numStatus = document.getElementById("rename-num-status");
const numControls = document.getElementById("rename-num-controls");
const numStartInput = document.getElementById("rename-num-start");
const padButtons = Array.from(document.querySelectorAll("[data-num-pad]"));
const posButtons = Array.from(document.querySelectorAll("[data-num-pos]"));
const replaceStemCheckbox = document.getElementById("rename-replace-stem");

const previewSummary = document.getElementById("rename-preview-summary");
const previewList = document.getElementById("rename-preview-list");

let ignoreCase = true;
let caseMode = "keep";
let numberingEnabled = false;
let numberPadding = 2;
let numberPosition = "suffix";
let previewTimer = null;
let isSubmitting = false;

function setError(msg) {
  if (!msg) {
    errorEl.textContent = "";
    errorEl.hidden = true;
    return;
  }
  errorEl.textContent = msg;
  errorEl.hidden = false;
}

function getOptions() {
  return {
    find: findInput.value,
    replace: replaceInput.value,
    ignoreCase,
    prefix: prefixInput.value,
    suffix: suffixInput.value,
    caseMode,
    numberingEnabled,
    numberStart: Math.max(0, Number.parseInt(numStartInput.value || "1", 10) || 0),
    numberPadding,
    numberPosition,
    numberSeparator: "_",
    replaceStem: replaceStemCheckbox.checked,
  };
}

function setActiveGroup(buttons, matcher) {
  for (const btn of buttons) {
    const active = matcher(btn);
    btn.classList.toggle("is-active", active);
    btn.setAttribute("aria-checked", String(active));
  }
}

function resetForm() {
  findInput.value = "";
  replaceInput.value = "";
  prefixInput.value = "";
  suffixInput.value = "";
  ignoreCase = true;
  ignoreCaseBtn.classList.add("is-active");
  ignoreCaseBtn.setAttribute("aria-pressed", "true");
  caseMode = "keep";
  setActiveGroup(caseButtons, (b) => b.dataset.renameCase === "keep");

  numberingEnabled = false;
  numToggle.classList.remove("is-on");
  numToggle.setAttribute("aria-checked", "false");
  numStatus.textContent = "Off";
  numStatus.classList.remove("is-on");
  numControls.hidden = true;
  numStartInput.value = "1";
  numberPadding = 2;
  setActiveGroup(padButtons, (b) => Number(b.dataset.numPad) === 2);
  numberPosition = "suffix";
  setActiveGroup(posButtons, (b) => b.dataset.numPos === "suffix");
  replaceStemCheckbox.checked = false;
  setError("");
  isSubmitting = false;
}

function renderPreview(items) {
  const list = Array.isArray(items) ? items : [];
  previewList.innerHTML = "";

  let changedCount = 0;
  let conflictCount = 0;

  for (const item of list) {
    if (item.changed) changedCount += 1;
    if (item.conflict) conflictCount += 1;

    const row = document.createElement("div");
    row.className = "rename-preview-row";
    if (item.conflict) row.classList.add("has-conflict");
    else if (item.changed) row.classList.add("is-changed");

    const fromEl = document.createElement("span");
    fromEl.className = "rename-name-from";
    fromEl.textContent = item.originalName;
    fromEl.title = item.originalName;

    const arrowEl = document.createElement("span");
    arrowEl.className = "rename-name-arrow";
    arrowEl.textContent = "→";
    arrowEl.setAttribute("aria-hidden", "true");

    const toEl = document.createElement("span");
    toEl.className = "rename-name-to";
    toEl.textContent = item.conflict ? `${item.newName} (${item.conflict})` : item.newName;
    toEl.title = item.conflict ? `${item.newName} — ${item.conflict}` : item.newName;

    row.appendChild(fromEl);
    row.appendChild(arrowEl);
    row.appendChild(toEl);
    previewList.appendChild(row);
  }

  if (conflictCount > 0) {
    previewSummary.textContent = `${conflictCount} conflict${conflictCount === 1 ? "" : "s"}`;
    submitBtn.disabled = true;
  } else {
    previewSummary.textContent = `${changedCount} of ${list.length} will change`;
    submitBtn.disabled = changedCount === 0 || isSubmitting;
  }
}

async function refreshPreview() {
  const params = new URLSearchParams(window.location.search);
  if (params.get("preview")) {
    return;
  }
  try {
    const items = await invokeCommand("preview_rename_dialog", { options: getOptions() });
    renderPreview(items);
  } catch (err) {
    setError(String(err));
  }
}

function schedulePreview() {
  setError("");
  if (previewTimer) clearTimeout(previewTimer);
  previewTimer = setTimeout(() => {
    previewTimer = null;
    refreshPreview();
  }, 60);
}

async function loadState() {
  resetForm();
  const params = new URLSearchParams(window.location.search);
  const previewTheme = params.get("theme");
  if (previewTheme) {
    applyTheme(previewTheme);
  }
  const preview = params.get("preview");
  if (preview === "rename-numbering") {
    prefixInput.value = "Trip";
    numberingEnabled = true;
    numToggle.classList.add("is-on");
    numToggle.setAttribute("aria-checked", "true");
    numStatus.textContent = "On";
    numStatus.classList.add("is-on");
    numControls.hidden = false;
    replaceStemCheckbox.checked = true;
    subtitleEl.textContent = "5 items selected";
    renderPreview([
      { originalName: "IMG_8471.JPG", newName: "Trip_01.JPG", changed: true, conflict: null },
      { originalName: "IMG_8472.JPG", newName: "Trip_02.JPG", changed: true, conflict: null },
      { originalName: "IMG_8473.JPG", newName: "Trip_03.JPG", changed: true, conflict: null },
      { originalName: "IMG_8474.JPG", newName: "Trip_04.JPG", changed: true, conflict: null },
      { originalName: "IMG_8475.JPG", newName: "Trip_05.JPG", changed: true, conflict: null },
    ]);
    return;
  }

  try {
    const data = await invokeCommand("get_rename_dialog_state");
    if (data) {
      if (typeof data.theme === "string") applyTheme(data.theme);
      const count = data.itemCount || 0;
      subtitleEl.textContent = count === 1 ? "1 item selected" : `${count} items selected`;
      renderPreview(data.items || []);
    }
  } catch {
    // Ignore outside Tauri
  }
  requestAnimationFrame(() => findInput.focus());
}

async function closeDialog() {
  setError("");
  try {
    await invokeCommand("close_rename_dialog");
  } catch {
    // Ignore outside Tauri
  }
}

async function handleSubmit() {
  if (isSubmitting || submitBtn.disabled) return;
  isSubmitting = true;
  submitBtn.disabled = true;
  submitBtn.textContent = "Renaming…";
  setError("");
  try {
    await invokeCommand("submit_rename_dialog", { options: getOptions() });
  } catch (err) {
    setError(typeof err === "string" ? err : String(err || "Rename failed."));
    isSubmitting = false;
    submitBtn.disabled = false;
  } finally {
    submitBtn.textContent = "Rename";
  }
}

[findInput, replaceInput, prefixInput, suffixInput, numStartInput].forEach((el) => {
  el.addEventListener("input", schedulePreview);
});
replaceStemCheckbox.addEventListener("change", schedulePreview);

ignoreCaseBtn.addEventListener("click", () => {
  ignoreCase = !ignoreCase;
  ignoreCaseBtn.classList.toggle("is-active", ignoreCase);
  ignoreCaseBtn.setAttribute("aria-pressed", String(ignoreCase));
  schedulePreview();
});

caseButtons.forEach((btn) => {
  btn.addEventListener("click", () => {
    caseMode = btn.dataset.renameCase || "keep";
    setActiveGroup(caseButtons, (b) => b.dataset.renameCase === caseMode);
    schedulePreview();
  });
});

numToggle.addEventListener("click", () => {
  numberingEnabled = !numberingEnabled;
  numToggle.classList.toggle("is-on", numberingEnabled);
  numToggle.setAttribute("aria-checked", String(numberingEnabled));
  numStatus.textContent = numberingEnabled ? "On" : "Off";
  numStatus.classList.toggle("is-on", numberingEnabled);
  numControls.hidden = !numberingEnabled;
  schedulePreview();
});

padButtons.forEach((btn) => {
  btn.addEventListener("click", () => {
    numberPadding = Number(btn.dataset.numPad) || 2;
    setActiveGroup(padButtons, (b) => Number(b.dataset.numPad) === numberPadding);
    schedulePreview();
  });
});

posButtons.forEach((btn) => {
  btn.addEventListener("click", () => {
    numberPosition = btn.dataset.numPos || "suffix";
    setActiveGroup(posButtons, (b) => b.dataset.numPos === numberPosition);
    schedulePreview();
  });
});

headerEl.addEventListener("mousedown", (event) => {
  if (event.button !== 0) return;
  if (event.target.closest("button")) return;
  invokeCommand("drag_rename_dialog").catch(() => {});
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
    if (tag === "button" && document.activeElement !== submitBtn) return;
    event.preventDefault();
    handleSubmit();
  }
});

(async () => {
  await initTheme();
  await listenEvent("theme:changed", (theme) => {
    if (typeof theme === "string") applyTheme(theme);
  });
  await listenEvent("rename:open", () => {
    loadState();
  });
  await loadState();
})();
