import { invokeCommand, listenEvent } from "../utils/ipc.js";
import { applyTheme, initTheme } from "../utils/theme.js";
import { getStatusIconSvg } from "./icons.js";

const cardEl = document.getElementById("toast-card");
const iconEl = document.getElementById("toast-icon");
const titleEl = document.getElementById("toast-title");
const detailEl = document.getElementById("toast-detail");
const actionEl = document.getElementById("toast-action");

let hideTimer = null;
let closeWindowTimer = null;
let currentRevealPath = null;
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
      isHovered = false;
      invokeCommand("hide_toast");
    }, 240);
  }, delayMs);
}

function updateClickableState(revealPath) {
  currentRevealPath = typeof revealPath === "string" && revealPath.trim() ? revealPath : null;
  const clickable = Boolean(currentRevealPath);
  cardEl.classList.toggle("is-clickable", clickable);
  if (actionEl) {
    actionEl.hidden = !clickable;
  }
  if (clickable) {
    cardEl.setAttribute("role", "button");
    cardEl.setAttribute("tabindex", "0");
    cardEl.setAttribute("title", "Click to show in File Explorer");
  } else {
    cardEl.removeAttribute("role");
    cardEl.removeAttribute("tabindex");
    cardEl.removeAttribute("title");
  }
}

function revealCurrentOutput() {
  if (!currentRevealPath) return;
  const pathToReveal = currentRevealPath;
  clearTimers();
  currentRevealPath = null;
  isHovered = false;
  cardEl.classList.remove("is-visible", "is-clickable");
  if (actionEl) {
    actionEl.hidden = true;
  }
  invokeCommand("reveal_in_explorer", { path: pathToReveal });
}

function showToast(payload) {
  clearTimers();
  isHovered = false;

  if (typeof payload.theme === "string") {
    applyTheme(payload.theme);
  }

  const kind = payload.kind || "info";
  const persistent = Boolean(payload.persistent);
  cardEl.dataset.kind = kind;
  iconEl.classList.toggle("is-spinning", kind === "working");
  iconEl.innerHTML = getStatusIconSvg(kind);
  titleEl.textContent = payload.title || "File Wheel";
  detailEl.textContent = payload.detail || "";
  updateClickableState(persistent ? null : payload.revealPath);

  requestAnimationFrame(() => {
    cardEl.classList.add("is-visible");
  });

  if (!persistent) {
    scheduleDismiss(currentRevealPath ? 3200 : 2800);
  }
}

cardEl.addEventListener("mouseenter", () => {
  if (!currentRevealPath) return;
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

cardEl.addEventListener("click", revealCurrentOutput);

cardEl.addEventListener("keydown", (event) => {
  if (!currentRevealPath) return;
  if (event.key === "Enter" || event.key === " ") {
    event.preventDefault();
    revealCurrentOutput();
  }
});

async function init() {
  await initTheme();
  await listenEvent("toast:show", showToast);
}

init();
