import { invokeCommand, listenEvent } from "../utils/ipc.js";
import { applyTheme, initTheme } from "../utils/theme.js";
import { getStatusIconSvg } from "./icons.js";

const cardEl = document.getElementById("toast-card");
const iconEl = document.getElementById("toast-icon");
const titleEl = document.getElementById("toast-title");
const detailEl = document.getElementById("toast-detail");
const undoBtn = document.getElementById("toast-undo");
const actionEl = document.getElementById("toast-action");

let hideTimer = null;
let closeWindowTimer = null;
let currentRevealPath = null;
let currentAction = null;
let isUndoable = false;
let isPersistent = false;
let isHovered = false;

function clearTimers() {
  clearTimeout(hideTimer);
  clearTimeout(closeWindowTimer);
  hideTimer = null;
  closeWindowTimer = null;
}

function scheduleDismiss(delayMs) {
  clearTimers();
  hideTimer = setTimeout(() => {
    cardEl.classList.remove("is-visible");
    closeWindowTimer = setTimeout(() => {
      currentRevealPath = null;
      currentAction = null;
      isUndoable = false;
      isHovered = false;
      if (undoBtn) undoBtn.hidden = true;
      invokeCommand("hide_toast");
    }, 240);
  }, delayMs);
}

function updateClickableState(revealPath, action, undoable) {
  currentRevealPath = typeof revealPath === "string" && revealPath.trim() ? revealPath : null;
  currentAction = typeof action === "string" && action.trim() ? action : null;
  isUndoable = Boolean(undoable);
  if (undoBtn) {
    undoBtn.hidden = !isUndoable;
    undoBtn.disabled = false;
  }
  const clickable = Boolean(currentRevealPath || currentAction);
  cardEl.classList.toggle("is-clickable", clickable);
  if (actionEl) {
    actionEl.hidden = !clickable || isUndoable;
  }
  if (clickable) {
    cardEl.setAttribute("role", "button");
    cardEl.setAttribute("tabindex", "0");
    cardEl.setAttribute(
      "title",
      currentAction === "open_updates"
        ? "Click to open Updates"
        : "Click to show in File Explorer"
    );
  } else {
    cardEl.removeAttribute("role");
    cardEl.removeAttribute("tabindex");
    cardEl.removeAttribute("title");
  }
}

function activateCurrentToast() {
  if (!currentRevealPath && !currentAction) return;
  const pathToReveal = currentRevealPath;
  const actionToRun = currentAction;
  clearTimers();
  currentRevealPath = null;
  currentAction = null;
  isHovered = false;
  cardEl.classList.remove("is-visible", "is-clickable");
  if (actionEl) {
    actionEl.hidden = true;
  }
  if (actionToRun === "open_updates") {
    invokeCommand("open_settings_tab", { tab: "tab-updates", autoCheck: true });
  } else if (pathToReveal) {
    invokeCommand("reveal_in_explorer", { path: pathToReveal });
  }
}

function showToast(payload) {
  clearTimers();
  isHovered = false;

  if (typeof payload.theme === "string") {
    applyTheme(payload.theme);
  }

  const kind = payload.kind || "info";
  const persistent = Boolean(payload.persistent);
  isPersistent = persistent;
  cardEl.dataset.kind = kind;
  iconEl.classList.toggle("is-spinning", kind === "working");
  iconEl.innerHTML = getStatusIconSvg(kind);
  titleEl.textContent = payload.title || "File Wheel";
  detailEl.textContent = payload.detail || "";
  updateClickableState(
    persistent ? null : payload.revealPath,
    persistent ? null : payload.action,
    persistent ? false : payload.undoable
  );

  requestAnimationFrame(() => {
    cardEl.classList.add("is-visible");
  });

  if (!persistent) {
    const duration = isUndoable
      ? 6000
      : kind === "error"
      ? 5000
      : currentRevealPath || currentAction
      ? 3600
      : 2800;
    scheduleDismiss(duration);
  }
}

cardEl.addEventListener("mouseenter", () => {
  if (isPersistent) return;
  if (!currentRevealPath && !currentAction && !isUndoable && cardEl.dataset.kind !== "error") return;
  isHovered = true;
  clearTimers();
});

cardEl.addEventListener("mouseleave", () => {
  if (!isHovered) return;
  isHovered = false;
  if (cardEl.classList.contains("is-visible")) {
    scheduleDismiss(1200);
  }
});

if (undoBtn) {
  undoBtn.addEventListener("click", (event) => {
    event.stopPropagation();
    if (!isUndoable || undoBtn.disabled) return;
    undoBtn.disabled = true;
    clearTimers();
    isUndoable = false;
    invokeCommand("undo_last_rename").catch(() => {});
  });
}

cardEl.addEventListener("click", activateCurrentToast);

cardEl.addEventListener("keydown", (event) => {
  if (!currentRevealPath && !currentAction) return;
  if (event.key === "Enter" || event.key === " ") {
    event.preventDefault();
    activateCurrentToast();
  }
});

async function init() {
  await initTheme();
  await listenEvent("toast:show", showToast);
}

init();
