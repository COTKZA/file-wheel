import {
  describeAnnularSector,
  getInnerCategoryAngles,
  getSideSubSliceAngles,
  polarToCartesian,
} from "../utils/geometry.js";
import { listenEvent } from "../utils/ipc.js";
import {
  CATEGORY_ACCENTS,
  FORMAT_ACCENTS,
  getCategoryIconSvg,
  getFormatIconSvg,
} from "./icons.js";

const SVG_NS = "http://www.w3.org/2000/svg";
const CENTER = 260;

// Inner primary category ring
const INNER_CAT_R0 = 60;
const INNER_CAT_R1 = 122;
const INNER_CAT_LABEL_R = 91;

// Outer expandable sub-menu ring (fans out directly beside hovered category)
const OUTER_SUB_R0 = 132;
const OUTER_SUB_R1 = 236;
const OUTER_SUB_LABEL_R = 185;

const rootEl = document.getElementById("wheel-root");
const mainCategoriesLayer = document.getElementById("wheel-main-categories");
const subMenusLayer = document.getElementById("wheel-sub-menus");
const hubEl = document.getElementById("wheel-hub");
const hubCatEl = document.getElementById("wheel-hub-cat");
const hubTitleEl = document.getElementById("wheel-hub-title");
const hubSubEl = document.getElementById("wheel-hub-sub");

let categoriesById = new Map();
let mainCatElements = new Map();
let subMenuContainers = new Map();
let subSliceElementsByCat = new Map();
let currentFileLabel = "";

function renderWheel(payload) {
  const categories = payload.categories ?? [];
  currentFileLabel = payload.fileLabel ?? "";

  categoriesById.clear();
  mainCatElements.clear();
  subMenuContainers.clear();
  subSliceElementsByCat.clear();
  mainCategoriesLayer.innerHTML = "";
  subMenusLayer.innerHTML = "";

  const singleCategory = categories.length === 1;

  categories.forEach((cat) => {
    categoriesById.set(cat.id, cat);
    const accent = CATEGORY_ACCENTS[cat.id] ?? "#38bdf8";

    // 1. Render inner primary category wedge
    const { start, end, mid } = getInnerCategoryAngles(cat.side, singleCategory, 0.08);
    const catGroup = document.createElementNS(SVG_NS, "g");
    catGroup.classList.add("wheel-cat-slice");
    catGroup.dataset.category = cat.id;
    catGroup.style.setProperty("--cat-accent", accent);

    const catPath = document.createElementNS(SVG_NS, "path");
    catPath.classList.add("wheel-cat-path");
    catPath.setAttribute(
      "d",
      describeAnnularSector(CENTER, CENTER, INNER_CAT_R0, INNER_CAT_R1, start, end)
    );
    catGroup.appendChild(catPath);

    const catLabelPos = polarToCartesian(CENTER, CENTER, INNER_CAT_LABEL_R, mid);
    const catFo = document.createElementNS(SVG_NS, "foreignObject");
    catFo.setAttribute("x", String(catLabelPos.x - 38));
    catFo.setAttribute("y", String(catLabelPos.y - 26));
    catFo.setAttribute("width", "76");
    catFo.setAttribute("height", "52");

    const chevron = cat.side === "left" ? "‹" : "›";
    const catContent = document.createElement("div");
    catContent.className = "wheel-cat-content";
    catContent.innerHTML = `
      <span class="wheel-cat-icon">${getCategoryIconSvg(cat.id)}</span>
      <span class="wheel-cat-label">${cat.side === "left" ? `${chevron} ${cat.label}` : `${cat.label} ${chevron}`}</span>
    `;
    catFo.appendChild(catContent);
    catGroup.appendChild(catFo);

    mainCategoriesLayer.appendChild(catGroup);
    mainCatElements.set(cat.id, catGroup);

    // 2. Render expandable outer side sub-menu fan (hidden until parent category is hovered)
    const subContainer = document.createElementNS(SVG_NS, "g");
    subContainer.classList.add("wheel-submenu-fan");
    subContainer.dataset.category = cat.id;
    subContainer.dataset.side = cat.side;

    const subEls = [];
    const items = cat.items ?? [];
    items.forEach((item, idx) => {
      const angles = getSideSubSliceAngles(cat.side, idx, items.length, 0.036);
      const itemAccent = FORMAT_ACCENTS[item.id] ?? accent;

      const sliceGroup = document.createElementNS(SVG_NS, "g");
      sliceGroup.classList.add("wheel-sub-slice");
      sliceGroup.dataset.category = cat.id;
      sliceGroup.style.setProperty("--slice-accent", itemAccent);

      const slicePath = document.createElementNS(SVG_NS, "path");
      slicePath.classList.add("wheel-sub-path");
      slicePath.setAttribute(
        "d",
        describeAnnularSector(CENTER, CENTER, OUTER_SUB_R0, OUTER_SUB_R1, angles.start, angles.end)
      );
      sliceGroup.appendChild(slicePath);

      const itemPos = polarToCartesian(CENTER, CENTER, OUTER_SUB_LABEL_R, angles.mid);
      const itemFo = document.createElementNS(SVG_NS, "foreignObject");
      itemFo.setAttribute("x", String(itemPos.x - 42));
      itemFo.setAttribute("y", String(itemPos.y - 26));
      itemFo.setAttribute("width", "84");
      itemFo.setAttribute("height", "52");

      const itemContent = document.createElement("div");
      itemContent.className = "wheel-slice-content";
      itemContent.innerHTML = `
        <span class="wheel-slice-icon">${getFormatIconSvg(item.id)}</span>
        <span class="wheel-slice-label">${item.label}</span>
      `;
      itemFo.appendChild(itemContent);
      sliceGroup.appendChild(itemFo);

      subContainer.appendChild(sliceGroup);
      subEls.push(sliceGroup);
    });

    subMenusLayer.appendChild(subContainer);
    subMenuContainers.set(cat.id, subContainer);
    subSliceElementsByCat.set(cat.id, subEls);
  });

  updateHoverState(null, null);
  rootEl.classList.add("is-open");
}

function updateHoverState(activeCategoryId, hoveredSubIndex) {
  // Highlight active primary category and expand its side sub-menu fan
  mainCatElements.forEach((el, catId) => {
    el.classList.toggle("is-active", catId === activeCategoryId);
  });

  subMenuContainers.forEach((el, catId) => {
    el.classList.toggle("is-expanded", catId === activeCategoryId);
  });

  subSliceElementsByCat.forEach((slices, catId) => {
    slices.forEach((sliceEl, idx) => {
      const isHovered = catId === activeCategoryId && idx === hoveredSubIndex;
      sliceEl.classList.toggle("is-hovered", isHovered);
    });
  });

  // Update center hub display
  if (!activeCategoryId || !categoriesById.has(activeCategoryId)) {
    hubEl.classList.remove("has-target");
    hubEl.style.removeProperty("--hub-accent");
    hubCatEl.textContent = "FILE WHEEL";
    hubCatEl.classList.remove("is-convert", "is-merge");
    hubTitleEl.textContent = "Cancel";
    hubSubEl.textContent = currentFileLabel || "Release to cancel";
    return;
  }

  const cat = categoriesById.get(activeCategoryId);
  const catAccent = CATEGORY_ACCENTS[cat.id] ?? "#38bdf8";

  hubCatEl.textContent = cat.label;
  hubCatEl.classList.toggle("is-convert", cat.id === "convert");
  hubCatEl.classList.toggle("is-merge", cat.id === "merge");

  const hoveredItem =
    hoveredSubIndex !== null && hoveredSubIndex !== undefined
      ? cat.items?.[hoveredSubIndex]
      : null;

  if (hoveredItem) {
    const itemAccent = FORMAT_ACCENTS[hoveredItem.id] ?? catAccent;
    hubEl.classList.add("has-target");
    hubEl.style.setProperty("--hub-accent", itemAccent);
    hubTitleEl.textContent = hoveredItem.label;
    hubSubEl.textContent = currentFileLabel || hoveredItem.ext;
  } else {
    hubEl.classList.add("has-target");
    hubEl.style.setProperty("--hub-accent", catAccent);
    hubTitleEl.textContent = cat.label;
    hubSubEl.textContent = cat.side === "left" ? "Slide left" : "Slide right";
  }
}

function handleMove(payload) {
  updateHoverState(payload.activeCategory ?? null, payload.hoveredSubIndex ?? null);
}

function handleClose() {
  rootEl.classList.remove("is-open");
  updateHoverState(null, null);
}

async function init() {
  await listenEvent("wheel:open", renderWheel);
  await listenEvent("wheel:move", handleMove);
  await listenEvent("wheel:close", handleClose);
}

init();
