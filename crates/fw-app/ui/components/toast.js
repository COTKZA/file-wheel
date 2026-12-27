import { invokeCommand, listenEvent } from "../utils/ipc.js";
import { getStatusIconSvg } from "./icons.js";

const cardEl = document.getElementById("toast-card");
const iconEl = document.getElementById("toast-icon");
const titleEl = document.getElementById("toast-title");
const detailEl = document.getElementById("toast-detail");

let hideTimer = null;
let closeWindowTimer = null;

function showToast(payload) {
  clearTimeout(hideTimer);
  clearTimeout(closeWindowTimer);

  const kind = payload.kind || "info";
  cardEl.dataset.kind = kind;
  iconEl.innerHTML = getStatusIconSvg(kind);
  titleEl.textContent = payload.title || "File Wheel";
  detailEl.textContent = payload.detail || "";

  requestAnimationFrame(() => {
    cardEl.classList.add("is-visible");
  });

  hideTimer = setTimeout(() => {
    cardEl.classList.remove("is-visible");
    closeWindowTimer = setTimeout(() => {
      invokeCommand("hide_toast");
    }, 240);
  }, 2800);
}

async function init() {
  await listenEvent("toast:show", showToast);
}

init();
