import { WHITE_ALPHA_100 } from '../../../../common/helpers/colors';
import { drawSvgImageWithColor } from '../../../../common/helpers/utils';
import type { Point, TimeChartContextType } from '../../../../common/types';
import { OCCUPANCY_SEPARATOR_WIDTH, OCCUPANCY_ZONE_HEIGHT } from '../../../lib/consts';
import type { Linking, LinkingColors } from '../../../lib/types';
import { getOccupancyZonesY } from './drawOccupancyZones';

const CAPSULE_HEIGHT = 9;
const CAPSULE_RADIUS = 6;
const CAPSULE_OPACITY = 0.5;
const CAPSULE_BORDER_WIDTH = 1;
const CAPSULE_OUTLINE_WIDTH = 4;
const STRIPE_WIDTH = OCCUPANCY_ZONE_HEIGHT - OCCUPANCY_SEPARATOR_WIDTH;
const STRIPE_DASH_PATTERN = [6, 6];
const OUTLINE_OVERHANG = CAPSULE_OUTLINE_WIDTH / 2;
export const TIGHT_LINKING_WIDTH = 36;
const SYMBOL_SIZE = 16;
/** From the middle of the occupancy bars down to the middle of the symbol, below the minutes. */
const SYMBOL_Y_OFFSET = 24.5;
type XRange = { x1: number; x2: number };
type LinkingGeometry = {
  /** The space between the two occupancies */
  gap: XRange;
  /** Where the capsule is drawn. It is wider than the gap when the linking is tight */
  capsule: XRange;
  highlighted: boolean;
  /** Top left corner of the symbol of a tight linking */
  symbol?: Point & { size: number };
};

/**
 * Where a linking is drawn along its track.
 *
 * A linking is tight when it is too narrow on screen for its capsule to fit between the two
 * occupancies. A symbol below the minutes shows that the linking is there. Its capsule is only
 * drawn when the linking is highlighted: it then has a fixed width and covers the ends of both
 * occupancies.
 */
export const getLinkingGeometry = (
  { getTimePixel }: Pick<TimeChartContextType, 'getTimePixel'>,
  { startTime, endTime, hover, hoveredByOccupancy }: Linking,
  yCenter: number
): LinkingGeometry => {
  const gap: XRange = { x1: getTimePixel(startTime), x2: getTimePixel(endTime) };
  const xCenter = (gap.x1 + gap.x2) / 2;
  const isTight = gap.x2 - gap.x1 <= TIGHT_LINKING_WIDTH;
  const capsule: XRange = isTight
    ? { x1: xCenter - TIGHT_LINKING_WIDTH / 2, x2: xCenter + TIGHT_LINKING_WIDTH / 2 }
    : gap;

  return {
    gap,
    capsule,
    highlighted: !!hover || (isTight && !!hoveredByOccupancy),
    symbol: isTight
      ? {
          x: Math.round(xCenter - SYMBOL_SIZE / 2),
          y: yCenter + SYMBOL_Y_OFFSET - SYMBOL_SIZE / 2,
          size: SYMBOL_SIZE,
        }
      : undefined,
  };
};

// The capsule fills the gap between the two occupancies, and must touch them without covering them:
// that is what the inset is for. The same path is also used to clip the stripes.
const buildCapsulePath = ({ x1, x2 }: XRange, yCenter: number, inset = 0) => {
  const path = new Path2D();
  path.roundRect(
    x1 + inset,
    yCenter - CAPSULE_HEIGHT / 2,
    Math.max(x2 - x1 - inset * 2, 0),
    CAPSULE_HEIGHT,
    CAPSULE_RADIUS
  );
  return path;
};

const drawCapsule = (
  ctx: CanvasRenderingContext2D,
  path: Path2D,
  { base, soft }: LinkingColors
) => {
  ctx.save();
  ctx.globalAlpha = CAPSULE_OPACITY;
  ctx.strokeStyle = soft;
  ctx.lineWidth = CAPSULE_OUTLINE_WIDTH;
  ctx.stroke(path);
  ctx.fillStyle = WHITE_ALPHA_100;
  ctx.fill(path);
  ctx.strokeStyle = base;
  ctx.lineWidth = CAPSULE_BORDER_WIDTH;
  ctx.stroke(path);
  ctx.restore();
};

// Two overlaid lines making the striped effect from the mockup: a solid light
// one below, a dashed dark one above. The lines are clipped by the capsule
// path: a stripe reaching the border is cut there.
const drawStripes = (
  ctx: CanvasRenderingContext2D,
  path: Path2D,
  { x1, x2 }: XRange,
  yCenter: number,
  { line, dashes }: { line: string; dashes: string }
) => {
  ctx.save();
  ctx.clip(path);
  // do not inherit the round caps set by the occupancy zones layer
  ctx.lineCap = 'butt';
  ctx.lineWidth = STRIPE_WIDTH;
  ctx.strokeStyle = line;
  ctx.beginPath();
  ctx.moveTo(x1, yCenter);
  ctx.lineTo(x2, yCenter);
  ctx.stroke();
  ctx.strokeStyle = dashes;
  ctx.setLineDash(STRIPE_DASH_PATTERN);
  ctx.stroke();
  ctx.restore();
};

export const drawLinking = (
  ctx: CanvasRenderingContext2D,
  tcContext: TimeChartContextType,
  {
    linking,
    top,
    yOffset,
    symbolIcon,
  }: { linking: Linking; top: number; yOffset: number; symbolIcon?: HTMLImageElement }
) => {
  const yCenter = getOccupancyZonesY(top) + yOffset + OCCUPANCY_ZONE_HEIGHT / 2;
  const { gap, capsule, highlighted, symbol } = getLinkingGeometry(tcContext, linking, yCenter);
  const { colors } = linking;

  // Two kinds of linking:
  //   - suggested: an empty capsule you click to create the linking
  //   - non-suggested: an existing linking, shown as stripes
  // Highlighted, both draw stripes inside the capsule, in the most contrasted shades.
  // A tight suggestion is too narrow for its empty capsule: only its symbol is drawn.
  if (highlighted) {
    const capsulePath = buildCapsulePath(capsule, yCenter, OUTLINE_OVERHANG);
    drawCapsule(ctx, capsulePath, colors);
    drawStripes(ctx, capsulePath, capsule, yCenter, {
      line: colors.surface,
      dashes: colors.strong,
    });
  } else if (!linking.suggested) {
    drawStripes(ctx, buildCapsulePath(gap, yCenter), gap, yCenter, {
      line: colors.soft,
      dashes: colors.base,
    });
  } else if (!symbol) {
    drawCapsule(ctx, buildCapsulePath(capsule, yCenter, OUTLINE_OVERHANG), colors);
  }

  if (symbol && symbolIcon) {
    const { x, y, size } = symbol;
    drawSvgImageWithColor(ctx, symbolIcon, x, y, size, size, colors.soft);
  }
};
