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
