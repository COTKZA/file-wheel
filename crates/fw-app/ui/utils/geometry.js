const PI = Math.PI;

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
 * Compute padded inner category arc angles directly from Rust-provided radians.
 */
export function getInnerCategoryArc(innerStartRad, innerEndRad, centerAngleRad, singleCategory = false, padRad = 0.08) {
  if (singleCategory) {
    return {
      start: innerStartRad,
      end: innerEndRad,
      mid: centerAngleRad,
    };
  }
  return {
    start: innerStartRad + padRad / 2,
    end: innerEndRad - padRad / 2,
    mid: centerAngleRad,
  };
}

/**
 * Angles for sub-item `index` out of `count` fanned beside its parent category.
 * Matches Rust `resolve_radial_hover` identically.
 */
export function getCategorySubSliceAngles(
  centerAngleRad,
  fanSpanRad,
  fanClockwise,
  index,
  count,
  padRad = 0.036
) {
  const halfSpan = fanSpanRad / 2;
  const step = fanSpanRad / Math.max(count, 1);
  const relStart = -halfSpan + index * step + padRad / 2;
  const relEnd = -halfSpan + (index + 1) * step - padRad / 2;
  const relMid = (relStart + relEnd) / 2;

  if (fanClockwise) {
    return {
      start: centerAngleRad + relStart,
      end: centerAngleRad + relEnd,
      mid: centerAngleRad + relMid,
    };
  }

  return {
    start: centerAngleRad - relEnd,
    end: centerAngleRad - relStart,
    mid: centerAngleRad - relMid,
  };
}
