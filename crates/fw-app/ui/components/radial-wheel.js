import {
  describeAnnularSector,
  getCategorySubSliceAngles,
  getInnerCategoryArc,
  polarToCartesian,
} from "../utils/geometry.js";
import { listenEvent } from "../utils/ipc.js";
import { applyTheme, initTheme } from "../utils/theme.js";
import { getCategoryIconSvg, getFormatIconSvg } from "./icons.js";

const SVG_NS = "http://www.w3.org/2000/svg";
const CENTER = 260;

// Inner primary category ring (DESIGN.md exact geometry)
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

function appendLiquidGlassPaths(group, pathData, baseClass) {
  const glassPath = document.createElementNS(SVG_NS, "path");
  glassPath.classList.add(baseClass);
  glassPath.setAttribute("d", pathData);
  group.appendChild(glassPath);

  const sheenPath = document.createElementNS(SVG_NS, "path");
  sheenPath.classList.add("wheel-glass-sheen");
  sheenPath.setAttribute("d", pathData);
  group.appendChild(sheenPath);
}

function renderWheel(payload) {
  if (typeof payload.theme === "string") {
    applyTheme(payload.theme);
  }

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

    // 1. Inner primary category wedge
    const { start, end, mid } = getInnerCategoryArc(
      cat.innerStartRad,
      cat.innerEndRad,
      cat.centerAngleRad,
      singleCategory,
      0.08
    );
    const catPathData = describeAnnularSector(
      CENTER,
      CENTER,
      INNER_CAT_R0,
      INNER_CAT_R1,
      start,
      end
    );

    const catGroup = document.createElementNS(SVG_NS, "g");
    catGroup.classList.add("wheel-cat-slice");
    catGroup.dataset.category = cat.id;
    appendLiquidGlassPaths(catGroup, catPathData, "wheel-cat-path");

    const catLabelPos = polarToCartesian(CENTER, CENTER, INNER_CAT_LABEL_R, mid);
    const catFo = document.createElementNS(SVG_NS, "foreignObject");
    catFo.setAttribute("x", String(catLabelPos.x - 40));
    catFo.setAttribute("y", String(catLabelPos.y - 26));
    catFo.setAttribute("width", "80");
    catFo.setAttribute("height", "52");

    const catContent = document.createElement("div");
    catContent.className = "wheel-cat-content";
    const catLabelText = singleCategory ? `${cat.label} ›` : cat.label;
    catContent.innerHTML = `
      <span class="wheel-cat-icon">${getCategoryIconSvg(cat.id)}</span>
      <span class="wheel-cat-label">${catLabelText}</span>
    `;
    catFo.appendChild(catContent);
    catGroup.appendChild(catFo);

    mainCategoriesLayer.appendChild(catGroup);
    mainCatElements.set(cat.id, catGroup);

    // 2. Expandable outer sub-menu fan (hidden until parent category is hovered)
    const subContainer = document.createElementNS(SVG_NS, "g");
    subContainer.classList.add("wheel-submenu-fan");
    subContainer.dataset.category = cat.id;

    const subEls = [];
    const items = cat.items ?? [];
    items.forEach((item, idx) => {
      const angles = getCategorySubSliceAngles(
        cat.centerAngleRad,
        cat.fanSpanRad,
        cat.fanClockwise,
        idx,
        items.length,
        0.036
      );
      const slicePathData = describeAnnularSector(
        CENTER,
        CENTER,
        OUTER_SUB_R0,
        OUTER_SUB_R1,
        angles.start,
        angles.end
      );

      const sliceGroup = document.createElementNS(SVG_NS, "g");
      sliceGroup.classList.add("wheel-sub-slice");
      sliceGroup.dataset.category = cat.id;
      appendLiquidGlassPaths(sliceGroup, slicePathData, "wheel-sub-path");

      const itemPos = polarToCartesian(CENTER, CENTER, OUTER_SUB_LABEL_R, angles.mid);
      const itemFo = document.createElementNS(SVG_NS, "foreignObject");
      itemFo.setAttribute("x", String(itemPos.x - 46));
      itemFo.setAttribute("y", String(itemPos.y - 26));
      itemFo.setAttribute("width", "92");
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

  if (!activeCategoryId || !categoriesById.has(activeCategoryId)) {
    hubEl.classList.remove("has-target");
    hubCatEl.classList.remove("is-active");
    hubCatEl.textContent = "Wheel";
    hubTitleEl.textContent = "Cancel";
    hubSubEl.textContent = currentFileLabel || "Center";
    return;
  }

  const cat = categoriesById.get(activeCategoryId);
  hubEl.classList.add("has-target");
  hubCatEl.classList.add("is-active");
  hubCatEl.textContent = cat.label;

  const hoveredItem =
    hoveredSubIndex !== null && hoveredSubIndex !== undefined
      ? cat.items?.[hoveredSubIndex]
      : null;

  if (hoveredItem) {
    hubTitleEl.textContent = hoveredItem.label;
    hubSubEl.textContent = currentFileLabel || hoveredItem.ext;
  } else {
    hubTitleEl.textContent = cat.label;
    hubSubEl.textContent = cat.hint || "Slide out";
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
  await initTheme();
  await listenEvent("wheel:open", renderWheel);
  await listenEvent("wheel:move", handleMove);
  await listenEvent("wheel:close", handleClose);
}

init();
