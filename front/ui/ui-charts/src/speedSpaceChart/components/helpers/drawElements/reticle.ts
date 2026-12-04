import { FONT_SANS_REGULAR } from '../../../../common/consts';
import {
  BLACK_ALPHA_100,
  BLACK_ALPHA_40,
  WHITE_ALPHA_100,
} from '../../../../common/helpers/colors';
import {
  type DrawFunctionParams,
  type EtcsBrakingCurves,
  EtcsBrakingCurveType,
  EtcsBrakingType,
  type EtcsSpeedValue,
  type LayerData,
} from '../../../types';
import { MARGINS } from '../../consts';
import type { SpeedSpaceChartProps } from '../../SpeedSpaceChart';
import {
  clearCanvas,
  binarySearch,
  maxPositionValue,
  maxSpeedValue,
  interpolate,
  positionToPosX,
  getCursorPosition,
  getSnappedStop,
  getGraphWidth,
} from '../../utils';

const {
  RIGHT_TICK_MARGINS,
  MARGIN_LEFT,
  MARGIN_BOTTOM,
  CURVE_MARGIN_TOP,
  CURVE_MARGIN_SIDES,
} = MARGINS;

const RETICLE_LINE = 12.75;
const SNAPPED_STOP_TEXT_OFFSET = 36;
const CURSOR_HEIGHT = 12;
const SNAPPED_CURSOR_HEIGHT = 24;

const getEtcsSpeedsAtPosition = (curves: EtcsBrakingCurves, position: number) => {
  const result: Record<EtcsBrakingType, Record<EtcsBrakingCurveType, EtcsSpeedValue[]>> = {
    [EtcsBrakingType.STOP]: {
      [EtcsBrakingCurveType.IND]: [],
      [EtcsBrakingCurveType.PS]: [],
      [EtcsBrakingCurveType.GUI]: [],
    },
    [EtcsBrakingType.SLOWDOWN]: {
      [EtcsBrakingCurveType.IND]: [],
      [EtcsBrakingCurveType.PS]: [],
      [EtcsBrakingCurveType.GUI]: [],
    },
    [EtcsBrakingType.SPACING]: {
      [EtcsBrakingCurveType.IND]: [],
      [EtcsBrakingCurveType.PS]: [],
      [EtcsBrakingCurveType.GUI]: [],
    },
    [EtcsBrakingType.ROUTING]: {
      [EtcsBrakingCurveType.IND]: [],
      [EtcsBrakingCurveType.PS]: [],
      [EtcsBrakingCurveType.GUI]: [],
    },
  };

  const getEtcsSpeedAndEndOfCurveAtPosition = (
    speeds: LayerData<number>[],
    pos: number
  ): EtcsSpeedValue | undefined => {
    if (speeds.length === 0) return undefined;

    const first = speeds[0];
    const last = speeds[speeds.length - 1];
    const firstPosition = first.position.start;
    const lastPosition = last.position.end ? last.position.end : last.position.start;

    // Reject if position is outside the curve range
    if (pos < firstPosition || pos > lastPosition) {
      return undefined;
    }

    const index = binarySearch(speeds, pos, (p) => p.position.start);
    // If there is an exact match, return speed
    if (
      speeds[index].position.start === pos ||
      (speeds[index].position.end && speeds[index].position.end === pos)
    ) {
      return { etcsSpeed: speeds[index].value, etcsEndOfCurvePos: lastPosition };
    }
    // Else, interpolate speed.
    const p1 = speeds[index];
    const p2 = speeds[index + 1];
    return {
      etcsSpeed: interpolate(p1.position.start, p1.value, p2.position.start, p2.value, pos),
      etcsEndOfCurvePos: lastPosition,
    };
  };

  for (const brakingType of Object.values(EtcsBrakingType) as EtcsBrakingType[]) {
    const curveList = curves[brakingType] ?? [];
    curveList.forEach((curve) => {
      for (const curveType of Object.values(EtcsBrakingCurveType) as EtcsBrakingCurveType[]) {
        const etcsSpeeds = curve[curveType] ?? [];
        const value = getEtcsSpeedAndEndOfCurveAtPosition(etcsSpeeds, position);
        if (value !== undefined) {
          result[brakingType][curveType].push(value);
        }
      }
    });
  }

  return result;
};

export const drawCursor = ({
  ctx,
  width,
  height,
  store,
  translations,
}: DrawFunctionParams & { translations: SpeedSpaceChartProps['translations'] }) => {
  clearCanvas(ctx, width, height);

  const {
    cursor,
    layersDisplay,
    ratioX,
    leftOffset,
    speeds,
    ecoSpeeds,
    etcsBrakingCurves,
    electrifications,
    slopes,
    electricalProfiles,
    powerRestrictions,
    driverActions,
  } = store;

  let speedText = '';
  let ecoSpeedText = '';
  let stopText = '';
  let effortText = translations?.driverActions[driverActions.values[0]] ?? '';
  let electricalModeText = '';
  let electricalProfileText = '';
  let powerRestrictionText = '';
  let previousGradientText = 0;
  let modeText = '';
  let reticleY = 0;

  const maxSpeed = maxSpeedValue(store);
  const maxPosition = maxPositionValue(store.speeds);

  const cursorBoxHeight = height - MARGIN_BOTTOM;
  const cursorBoxWidth = width - MARGIN_LEFT;

  const xPositionReference = (ref: number) =>
    ref * ((cursorBoxWidth - CURVE_MARGIN_SIDES) / maxPosition) * ratioX +
    leftOffset +
    CURVE_MARGIN_SIDES / 2;

  // Skip drawing the reticle if the cursor is outside the graph
  const maxX = layersDisplay.declivities ? width - RIGHT_TICK_MARGINS : width;
  if (cursor.x === null || cursor.y === null || cursor.x < MARGIN_LEFT || cursor.x > maxX || cursor.y > height - MARGIN_BOTTOM) {
    return;
  }

  let reticleX = cursor.x;

  const graphWidth = getGraphWidth(width, store.layersDisplay.declivities);
  let cursorPosition = getCursorPosition(cursor.x, graphWidth, store);
  if (cursorPosition < 0 || cursorPosition > maxPosition) {
    return;
  }

  // Check if cursor is snapping to stop
  let snapToStop = false;
  if (layersDisplay.steps) {
    const snappedStop = getSnappedStop(cursor.x, graphWidth, store);
    if (snappedStop !== null) {
      snapToStop = true;
      cursorPosition = snappedStop.position.start;
      reticleX = positionToPosX(cursorPosition, maxPosition, graphWidth, ratioX, leftOffset) + MARGIN_LEFT;
      stopText = snappedStop.value.name;
    }
  }

  // Get the electrical profile name based on the position of the cursor
  if (electricalProfiles) {
    const electricalProfileValue = electricalProfiles.find(
      ({ position }) =>
        xPositionReference(position.start) <= cursor.x! &&
        xPositionReference(position.end!) >= cursor.x!
    )?.value.electricalProfile;

    if (electricalProfileValue) {
      electricalProfileText = electricalProfileValue;
    }
  }

  // Get the power restriction code based on the position of the cursor
  if (powerRestrictions) {
    const currentPowerRestriction = powerRestrictions.find(
      ({ position }) =>
        cursor.x! >= xPositionReference(position.start) &&
        cursor.x! <= xPositionReference(position.end!)
    );
    powerRestrictionText = currentPowerRestriction?.value.powerRestriction || '';
  }

  const previousElectrification = electrifications.findLast(
    ({ position }) => position.start <= cursorPosition
  );

  const electrificationUsage = previousElectrification?.value;
  if (electrificationUsage) {
    const isElectrified = electrificationUsage.type === 'electrification';
    modeText = isElectrified ? 'electric' : '--';
    electricalModeText = electrificationUsage.voltage!;
  }

  let predecessorSpeedIndex = binarySearch(
    speeds,
    cursorPosition,
    (element: LayerData<number>) => element.position.start
  );
  if (predecessorSpeedIndex === speeds.length - 1) predecessorSpeedIndex--;

  let predecessorEcoSpeedIndex = binarySearch(
    ecoSpeeds,
    cursorPosition,
    (element: LayerData<number>) => element.position.start
  );
  if (predecessorEcoSpeedIndex === ecoSpeeds.length - 1) predecessorEcoSpeedIndex--;

  const prevSpeed = speeds[predecessorSpeedIndex];
  const nextSpeed = speeds[predecessorSpeedIndex + 1];
  const speedValue = interpolate(
    prevSpeed.position.start,
    prevSpeed.value,
    nextSpeed.position.start,
    nextSpeed.value,
    cursorPosition
  );
  speedText = speedValue.toFixed(1);
  const baseReticleY =
    cursorBoxHeight - (speedValue / maxSpeed) * (cursorBoxHeight - CURVE_MARGIN_TOP);

  const prevEcoSpeed = ecoSpeeds[predecessorEcoSpeedIndex];
  const nextEcoSpeed = ecoSpeeds[predecessorEcoSpeedIndex + 1];
  const ecoSpeedValue = interpolate(
    prevEcoSpeed.position.start,
    prevEcoSpeed.value,
    nextEcoSpeed.position.start,
    nextEcoSpeed.value,
    cursorPosition
  );
  ecoSpeedText = ecoSpeedValue.toFixed(1);

  if (cursorPosition > driverActions.boundaries[0]) {
    const driverActionIndex =
      binarySearch(driverActions.boundaries, cursorPosition, (pos) => pos) + 1;
    effortText = translations?.driverActions[driverActions.values[driverActionIndex]] ?? '';
  }

  const etcsSpeedValues = etcsBrakingCurves
    ? getEtcsSpeedsAtPosition(etcsBrakingCurves, cursorPosition)
    : undefined;

  reticleY =
    cursorBoxHeight -
    (ecoSpeedValue / maxSpeed) * (cursorBoxHeight - CURVE_MARGIN_TOP);

  previousGradientText = slopes.findLast(({ position }) => position.start <= cursorPosition)!.value;

  // DRAWING
  ctx.font = FONT_SANS_REGULAR;
  ctx.fillStyle = BLACK_ALPHA_100;

  // V & H lines
  ctx.beginPath();
  ctx.strokeStyle = BLACK_ALPHA_40;
  ctx.lineWidth = 0.5;
  ctx.moveTo(reticleX, baseReticleY);
  ctx.lineTo(reticleX, height - MARGIN_BOTTOM);

  ctx.moveTo(reticleX, reticleY);
  ctx.lineTo(MARGIN_LEFT, reticleY);
  if (Math.abs(baseReticleY - reticleY) > 2) {
    ctx.moveTo(reticleX, baseReticleY);
    ctx.lineTo(MARGIN_LEFT, baseReticleY);
  }
  ctx.stroke();

  // Crosshair borders
  ctx.beginPath();
  ctx.lineWidth = 3;
  ctx.strokeStyle = WHITE_ALPHA_100;
  ctx.lineCap = 'round';
  ctx.moveTo(reticleX - RETICLE_LINE, reticleY);
  ctx.lineTo(reticleX + RETICLE_LINE, reticleY);
  ctx.moveTo(reticleX, reticleY - RETICLE_LINE);
  ctx.lineTo(reticleX, reticleY + RETICLE_LINE);
  ctx.stroke();

  // Crosshair insides
  ctx.beginPath();
  ctx.lineWidth = 1;
  ctx.strokeStyle = BLACK_ALPHA_100;
  ctx.moveTo(reticleX - RETICLE_LINE, reticleY);
  ctx.lineTo(reticleX + RETICLE_LINE, reticleY);
  ctx.moveTo(reticleX, reticleY - RETICLE_LINE);
  ctx.lineTo(reticleX, reticleY + RETICLE_LINE);
  ctx.stroke();

  // lines along the axis
  // horizontal
  ctx.beginPath();
  ctx.strokeStyle = BLACK_ALPHA_100;
  ctx.lineCap = 'butt';
  ctx.lineWidth = 1;
  ctx.moveTo(MARGIN_LEFT, reticleY);
  ctx.lineTo(MARGIN_LEFT, reticleY);
  ctx.stroke();

  // we need to draw the vertical line along the axis after all the other lines to clear them without this one
  const roundedCursorPosition = Math.floor(cursorPosition * 10) / 10;
  const textPosition = roundedCursorPosition.toFixed(1).toString();

  ctx.textAlign = 'center';
  if (snapToStop) {
    ctx.beginPath();
    ctx.lineWidth = 2;
    ctx.roundRect(
      reticleX - 0.5,
      height - MARGIN_BOTTOM - SNAPPED_CURSOR_HEIGHT * 0.6,
      1,
      SNAPPED_CURSOR_HEIGHT,
      [1, 1, 1, 1]
    );
    ctx.fill();
    ctx.stroke();
  } else {
    ctx.beginPath();
    ctx.lineWidth = 1;
    ctx.moveTo(reticleX, height - MARGIN_BOTTOM);
    ctx.lineTo(reticleX, height - MARGIN_BOTTOM + CURSOR_HEIGHT);
    ctx.stroke();
  }
  ctx.fillText(textPosition, reticleX, height - MARGIN_BOTTOM + CURSOR_HEIGHT / 2 + 18);

  if (reticleX - MARGIN_LEFT < ctx.measureText(stopText).width / 2) {
    ctx.textAlign = 'start';
  } else if (reticleX - MARGIN_LEFT > cursorBoxWidth - ctx.measureText(stopText).width / 2) {
    ctx.textAlign = 'end';
  }
  ctx.fillText(stopText, reticleX, height - MARGIN_BOTTOM + SNAPPED_STOP_TEXT_OFFSET);

  return {
    curveX: reticleX,
    curveY: reticleY,
    speedText,
    ecoSpeedText,
    etcsSpeedValues,
    effortText,
    electricalModeText,
    electricalProfileText,
    powerRestrictionText,
    previousGradientText,
    modeText,
  };
};
