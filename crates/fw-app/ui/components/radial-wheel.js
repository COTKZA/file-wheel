import { describeAnnularSector, getSliceAngles, polarToCartesian } from "../utils/geometry.js";
import { listenEvent } from "../utils/ipc.js";
import { FORMAT_ACCENTS, getFormatIconSvg } from "./icons.js";

const SVG_NS = "http://www.w3.org/2000/svg";
const CENTER = 196;
const INNER_RADIUS = 58;
const OUTER_RADIUS = 166;
const LABEL_RADIUS = 114;

const rootEl = document.getElementById("wheel-root");
const slicesLayer = document.getElementById("wheel-slices");
const pointerLine = document.getElementById("wheel-pointer-line");
const pointerDot = document.getElementById("wheel-pointer-dot");
const hubEl = document.getElementById("wheel-hub");
const hubTitleEl = document.getElementById("wheel-hub-title");
const hubSubEl = document.getElementById("wheel-hub-sub");

let currentTargets = [];
let currentFileLabel = "";
let sliceElements = [];

function renderWheel(payload) {
  currentTargets = payload.targets ?? [];
  currentFileLabel = payload.fileLabel ?? "";
  sliceElements = [];
  slicesLayer.innerHTML = "";

  const count = currentTargets.length;
  currentTargets.forEach((target, index) => {
    const { start, end, mid } = getSliceAngles(index, count, 0.05);
    const accent = FORMAT_ACCENTS[target.id] ?? "#38bdf8";

    const group = document.createElementNS(SVG_NS, "g");
    group.classList.add("wheel-slice-group");
    group.style.setProperty("--slice-accent", accent);

    const path = document.createElementNS(SVG_NS, "path");
    path.classList.add("wheel-slice-path");
    path.setAttribute("d", describeAnnularSector(CENTER, CENTER, INNER_RADIUS, OUTER_RADIUS, start, end));
    group.appendChild(path);

    const labelPos = polarToCartesian(CENTER, CENTER, LABEL_RADIUS, mid);
    const fo = document.createElementNS(SVG_NS, "foreignObject");
    fo.setAttribute("x", String(labelPos.x - 36));
    fo.setAttribute("y", String(labelPos.y - 26));
    fo.setAttribute("width", "72");
    fo.setAttribute("height", "52");

    const content = document.createElement("div");
    content.className = "wheel-slice-content";
    content.innerHTML = `
      <span class="wheel-slice-icon">${getFormatIconSvg(target.id)}</span>
      <span class="wheel-slice-label">${target.label}</span>
    `;
    fo.appendChild(content);
    group.appendChild(fo);

    slicesLayer.appendChild(group);
    sliceElements.push(group);
  });

  updateHub(null);
  updatePointer(0, 0, null);
  rootEl.classList.add("is-open");
}

function updateHub(hoveredIndex) {
  if (hoveredIndex === null || hoveredIndex === undefined || !currentTargets[hoveredIndex]) {
    hubEl.classList.remove("has-target");
    hubEl.style.removeProperty("--hub-accent");
    hubTitleEl.textContent = "ยกเลิก";
    hubSubEl.textContent = currentFileLabel || "ปล่อยตรงกลาง";
    return;
  }

  const target = currentTargets[hoveredIndex];
  const accent = FORMAT_ACCENTS[target.id] ?? "#38bdf8";
  hubEl.classList.add("has-target");
  hubEl.style.setProperty("--hub-accent", accent);
  hubTitleEl.textContent = target.label;
  hubSubEl.textContent = currentFileLabel || `แปลงเป็น ${target.ext}`;
}

function updatePointer(dx, dy, hoveredIndex) {
  const dist = Math.hypot(dx, dy);
  if (dist < 10) {
    pointerLine.setAttribute("x2", String(CENTER));
    pointerLine.setAttribute("y2", String(CENTER));
    pointerDot.classList.remove("is-visible");
    return;
  }

  const clamped = Math.min(dist, OUTER_RADIUS - 8);
  const ratio = clamped / dist;
  const px = CENTER + dx * ratio;
  const py = CENTER + dy * ratio;

  const accent =
    hoveredIndex !== null && hoveredIndex !== undefined && currentTargets[hoveredIndex]
      ? FORMAT_ACCENTS[currentTargets[hoveredIndex].id] ?? "#38bdf8"
      : "rgba(255, 255, 255, 0.55)";

  pointerLine.setAttribute("x1", String(CENTER));
  pointerLine.setAttribute("y1", String(CENTER));
  pointerLine.setAttribute("x2", px.toFixed(1));
  pointerLine.setAttribute("y2", py.toFixed(1));
  pointerLine.style.stroke = accent;

  pointerDot.setAttribute("cx", px.toFixed(1));
  pointerDot.setAttribute("cy", py.toFixed(1));
  pointerDot.style.fill = accent;
  pointerDot.classList.add("is-visible");
}

function handleMove(payload) {
  const hovered = payload.hoveredIndex ?? null;
  sliceElements.forEach((el, idx) => {
    el.classList.toggle("is-hovered", idx === hovered);
  });

  updateHub(hovered);
  updatePointer(payload.dx ?? 0, payload.dy ?? 0, hovered);
}

function handleClose() {
  rootEl.classList.remove("is-open");
}

async function init() {
  await listenEvent("wheel:open", renderWheel);
  await listenEvent("wheel:move", handleMove);
  await listenEvent("wheel:close", handleClose);
}

init();
