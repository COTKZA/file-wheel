const PI = Math.PI;
const HALF_PI = Math.PI / 2;

export const CONVERT_FAN_SPAN_RAD = (168 * PI) / 180;
export const MERGE_FAN_SPAN_2_RAD = (96 * PI) / 180;
export const MERGE_FAN_SPAN_1_RAD = (60 * PI) / 180;

export function polarToCartesian(cx, cy, radius, angleRad) {
  return {
    x: cx + radius * Math.cos(angleRad),
    y: cy + radius * Math.sin(angleRad),
  };
}

/**
 * Build an SVG path string for an annular sector (radial ring slice).
 */
export function describeAnnularSector(cx, cy, innerR, outerR, startAngle, endAngle) {
  const outerStart = polarToCartesian(cx, cy, outerR, startAngle);
  const outerEnd = polarToCartesian(cx, cy, outerR, endAngle);
  const innerEnd = polarToCartesian(cx, cy, innerR, endAngle);
  const innerStart = polarToCartesian(cx, cy, innerR, startAngle);
  const largeArc = endAngle - startAngle > PI ? 1 : 0;

  return [
    `M ${outerStart.x.toFixed(2)} ${outerStart.y.toFixed(2)}`,
    `A ${outerR} ${outerR} 0 ${largeArc} 1 ${outerEnd.x.toFixed(2)} ${outerEnd.y.toFixed(2)}`,
    `L ${innerEnd.x.toFixed(2)} ${innerEnd.y.toFixed(2)}`,
    `A ${innerR} ${innerR} 0 ${largeArc} 0 ${innerStart.x.toFixed(2)} ${innerStart.y.toFixed(2)}`,
    "Z",
  ].join(" ");
}

/**
 * Angles for a main category slice on the inner ring ("left" = Convert, "right" = Merge).
 */
export function getInnerCategoryAngles(side, singleCategory = false, padRad = 0.08) {
  if (singleCategory) {
    // Full inner ring with a small visual seam at top when only one category is available
    return {
      start: -HALF_PI + 0.06,
      end: PI + HALF_PI - 0.06,
      mid: side === "left" ? PI : 0,
    };
  }

  if (side === "left") {
    return {
      start: HALF_PI + padRad / 2,
      end: PI + HALF_PI - padRad / 2,
      mid: PI,
    };
  }

  return {
    start: -HALF_PI + padRad / 2,
    end: HALF_PI - padRad / 2,
    mid: 0,
  };
}

/**
 * Angles for sub-item `index` out of `count` fanned beside its parent category.
 * Matches Rust `resolve_two_ring_hover` top-to-bottom ordering identically.
 */
export function getSideSubSliceAngles(side, index, count, padRad = 0.04) {
  const span =
    side === "left"
      ? CONVERT_FAN_SPAN_RAD
      : count <= 1
        ? MERGE_FAN_SPAN_1_RAD
        : MERGE_FAN_SPAN_2_RAD;

  const halfSpan = span / 2;
  const step = span / Math.max(count, 1);
  const relStart = -halfSpan + index * step + padRad / 2;
  const relEnd = -halfSpan + (index + 1) * step - padRad / 2;
  const relMid = (relStart + relEnd) / 2;

  if (side === "left") {
    // Standard SVG angle = PI - rel (so rel < 0 is upper-left, rel > 0 is lower-left)
    return {
      start: PI - relEnd,
      end: PI - relStart,
      mid: PI - relMid,
    };
  }

  // Right side: standard SVG angle = rel (rel < 0 is upper-right, rel > 0 is lower-right)
  return {
    start: relStart,
    end: relEnd,
    mid: relMid,
  };
}
