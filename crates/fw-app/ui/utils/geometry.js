const TAU = Math.PI * 2;
const HALF_PI = Math.PI / 2;

export function polarToCartesian(cx, cy, radius, angleRad) {
  return {
    x: cx + radius * Math.cos(angleRad),
    y: cy + radius * Math.sin(angleRad),
  };
}

/**
 * Compute start/end/mid angles (in radians) for slice `index` out of `count`.
 * Slice 0 is centered at 12 o'clock (-PI/2) and proceeds clockwise — matching Rust `resolve_slice_index`.
 */
export function getSliceAngles(index, count, padRad = 0.045) {
  if (count <= 1) {
    const start = -HALF_PI - Math.PI + 0.06;
    const end = -HALF_PI + Math.PI - 0.06;
    return { start, end, mid: -HALF_PI };
  }

  const step = TAU / count;
  const mid = -HALF_PI + index * step;
  const half = step / 2 - padRad / 2;
  return {
    start: mid - half,
    end: mid + half,
    mid,
  };
}

/**
 * Build an SVG path string for a rounded-gap annular sector (radial wheel slice).
 */
export function describeAnnularSector(cx, cy, innerR, outerR, startAngle, endAngle) {
  const outerStart = polarToCartesian(cx, cy, outerR, startAngle);
  const outerEnd = polarToCartesian(cx, cy, outerR, endAngle);
  const innerEnd = polarToCartesian(cx, cy, innerR, endAngle);
  const innerStart = polarToCartesian(cx, cy, innerR, startAngle);
  const largeArc = endAngle - startAngle > Math.PI ? 1 : 0;

  return [
    `M ${outerStart.x.toFixed(2)} ${outerStart.y.toFixed(2)}`,
    `A ${outerR} ${outerR} 0 ${largeArc} 1 ${outerEnd.x.toFixed(2)} ${outerEnd.y.toFixed(2)}`,
    `L ${innerEnd.x.toFixed(2)} ${innerEnd.y.toFixed(2)}`,
    `A ${innerR} ${innerR} 0 ${largeArc} 0 ${innerStart.x.toFixed(2)} ${innerStart.y.toFixed(2)}`,
    "Z",
  ].join(" ");
}

/**
 * Build an open SVG arc path from `startAngle` to `endAngle`.
 */
export function describeArc(cx, cy, radius, startAngle, endAngle) {
  const start = polarToCartesian(cx, cy, radius, startAngle);
  const end = polarToCartesian(cx, cy, radius, endAngle);
  const largeArc = endAngle - startAngle > Math.PI ? 1 : 0;
  return `M ${start.x.toFixed(2)} ${start.y.toFixed(2)} A ${radius} ${radius} 0 ${largeArc} 1 ${end.x.toFixed(2)} ${end.y.toFixed(2)}`;
}

/**
 * Build an SVG arc path oriented so `<textPath>` always reads upright (flips bottom-half arcs).
 */
export function describeUprightTextArc(cx, cy, radius, startAngle, endAngle) {
  const mid = (startAngle + endAngle) / 2;
  const isBottomHalf = Math.sin(mid) > 0.15;
  const largeArc = endAngle - startAngle > Math.PI ? 1 : 0;

  if (isBottomHalf) {
    const start = polarToCartesian(cx, cy, radius + 7, endAngle);
    const end = polarToCartesian(cx, cy, radius + 7, startAngle);
    return `M ${start.x.toFixed(2)} ${start.y.toFixed(2)} A ${radius + 7} ${radius + 7} 0 ${largeArc} 0 ${end.x.toFixed(2)} ${end.y.toFixed(2)}`;
  }

  const start = polarToCartesian(cx, cy, radius, startAngle);
  const end = polarToCartesian(cx, cy, radius, endAngle);
  return `M ${start.x.toFixed(2)} ${start.y.toFixed(2)} A ${radius} ${radius} 0 ${largeArc} 1 ${end.x.toFixed(2)} ${end.y.toFixed(2)}`;
}
