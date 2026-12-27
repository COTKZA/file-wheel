import {
  describeAnnularSector,
  describeArc,
  describeUprightTextArc,
  getSliceAngles,
  polarToCartesian,
} from "../utils/geometry.js";
import { listenEvent } from "../utils/ipc.js";
import { CATEGORY_ACCENTS, FORMAT_ACCENTS, getFormatIconSvg } from "./icons.js";

const SVG_NS = "http://www.w3.org/2000/svg";
const CENTER = 220;
const INNER_RADIUS = 62;
const OUTER_RADIUS = 172;
const LABEL_RADIUS = 120;
const CATEGORY_ARC_RADIUS = 184;
const CATEGORY_TEXT_RADIUS = 197;

const rootEl = document.getElementById("wheel-root");
const defsEl = document.getElementById("wheel-defs");
const categoriesLayer = document.getElementById("wheel-categories");
const slicesLayer = document.getElementById("wheel-slices");
const hubEl = document.getElementById("wheel-hub");
const hubCatEl = document.getElementById("wheel-hub-cat");
const hubTitleEl = document.getElementById("wheel-hub-title");
const hubSubEl = document.getElementById("wheel-hub-sub");

let currentTargets = [];
let currentFileLabel = "";
let sliceElements = [];
let categoryArcMap = new Map();

function buildCategoryGroups(targets) {
  const groups = [];
  targets.forEach((target, index) => {
    const id = target.category || "convert";
    const label = target.categoryLabel || (id === "merge" ? "รวมไฟล์" : "แปลงไฟล์");
    const last = groups[groups.length - 1];
    if (last && last.id === id) {
      last.endIndex = index;
    } else {
      groups.push({ id, label, startIndex: index, endIndex: index });
    }
  });
  return groups;
}

function renderCategories(targets) {
  defsEl.innerHTML = "";
  categoriesLayer.innerHTML = "";
  categoryArcMap.clear();

  const count = targets.length;
  if (count === 0) return;

  const groups = buildCategoryGroups(targets);
  groups.forEach((group, groupIdx) => {
    const first = getSliceAngles(group.startIndex, count, 0.05);
    const last = getSliceAngles(group.endIndex, count, 0.05);
    const accent = CATEGORY_ACCENTS[group.id] ?? "#38bdf8";

    const g = document.createElementNS(SVG_NS, "g");
    g.classList.add("wheel-category-group");
    g.dataset.category = group.id;
    g.style.setProperty("--cat-accent", accent);

    // Outer translucent category arc
    const arcPath = document.createElementNS(SVG_NS, "path");
    arcPath.classList.add("wheel-category-arc");
    arcPath.setAttribute(
      "d",
      describeArc(CENTER, CENTER, CATEGORY_ARC_RADIUS, first.start, last.end)
    );
    g.appendChild(arcPath);

    // Curved upright label path inside <defs>
    const pathId = `cat-label-path-${groupIdx}`;
    const labelPath = document.createElementNS(SVG_NS, "path");
    labelPath.setAttribute("id", pathId);
    labelPath.setAttribute(
      "d",
      describeUprightTextArc(CENTER, CENTER, CATEGORY_TEXT_RADIUS, first.start, last.end)
    );
    defsEl.appendChild(labelPath);

    const text = document.createElementNS(SVG_NS, "text");
    text.classList.add("wheel-category-label");
    const textPath = document.createElementNS(SVG_NS, "textPath");
    textPath.setAttribute("href", `#${pathId}`);
    textPath.setAttribute("startOffset", "50%");
    textPath.setAttribute("text-anchor", "middle");
    textPath.textContent = group.label;
    text.appendChild(textPath);
    g.appendChild(text);

    categoriesLayer.appendChild(g);
    categoryArcMap.set(group.id, g);
  });
}

function renderWheel(payload) {
  currentTargets = payload.targets ?? [];
  currentFileLabel = payload.fileLabel ?? "";
  sliceElements = [];
  slicesLayer.innerHTML = "";

  renderCategories(currentTargets);

  const count = currentTargets.length;
  currentTargets.forEach((target, index) => {
    const { start, end, mid } = getSliceAngles(index, count, 0.05);
    const accent = FORMAT_ACCENTS[target.id] ?? "#38bdf8";
    const category = target.category || "convert";

    const group = document.createElementNS(SVG_NS, "g");
    group.classList.add("wheel-slice-group");
    group.dataset.category = category;
    group.style.setProperty("--slice-accent", accent);

    const path = document.createElementNS(SVG_NS, "path");
    path.classList.add("wheel-slice-path");
    path.setAttribute(
      "d",
      describeAnnularSector(CENTER, CENTER, INNER_RADIUS, OUTER_RADIUS, start, end)
    );
    group.appendChild(path);

    const labelPos = polarToCartesian(CENTER, CENTER, LABEL_RADIUS, mid);
    const fo = document.createElementNS(SVG_NS, "foreignObject");
    fo.setAttribute("x", String(labelPos.x - 42));
    fo.setAttribute("y", String(labelPos.y - 28));
    fo.setAttribute("width", "84");
    fo.setAttribute("height", "56");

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
  rootEl.classList.add("is-open");
}

function updateHub(hoveredIndex) {
  categoryArcMap.forEach((el) => el.classList.remove("is-active"));

  if (hoveredIndex === null || hoveredIndex === undefined || !currentTargets[hoveredIndex]) {
    hubEl.classList.remove("has-target");
    hubEl.style.removeProperty("--hub-accent");
    hubCatEl.textContent = "FILE WHEEL";
    hubCatEl.classList.remove("is-merge", "is-convert");
    hubTitleEl.textContent = "ยกเลิก";
    hubSubEl.textContent = currentFileLabel || "ปล่อยตรงกลาง";
    return;
  }

  const target = currentTargets[hoveredIndex];
  const accent = FORMAT_ACCENTS[target.id] ?? "#38bdf8";
  const category = target.category || "convert";
  const catLabel = target.categoryLabel || (category === "merge" ? "รวมไฟล์" : "แปลงไฟล์");

  hubEl.classList.add("has-target");
  hubEl.style.setProperty("--hub-accent", accent);
  hubCatEl.textContent = catLabel;
  hubCatEl.classList.toggle("is-merge", category === "merge");
  hubCatEl.classList.toggle("is-convert", category === "convert");
  hubTitleEl.textContent = target.label;
  hubSubEl.textContent = currentFileLabel || target.ext;

  const catGroup = categoryArcMap.get(category);
  if (catGroup) {
    catGroup.classList.add("is-active");
  }
}

function handleMove(payload) {
  const hovered = payload.hoveredIndex ?? null;
  sliceElements.forEach((el, idx) => {
    el.classList.toggle("is-hovered", idx === hovered);
  });

  updateHub(hovered);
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
