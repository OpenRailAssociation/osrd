import { type StartTime, startTimeToMs, subtractStartTime } from 'utils/duration';

import type { TimesStopsRow } from '../types';
import { truncateStartTimeToDay } from './utils';

const honouredAlong = (rowSequence: TimesStopsRow[]) => {
  let honoured = true;
  return rowSequence.map(({ requestedArrival, computedArrival }) => {
    if (requestedArrival && computedArrival) {
      honoured = startTimeToMs(requestedArrival) === startTimeToMs(computedArrival);
    }
    return honoured;
  });
};

/**
 * For each row, compute the effective day offset relative to the train start time.
 * Times are read from the simulation between two honoured requested times.
 * It is ignored otherwise.
 * The floor is the day the train leaves the previous row on,
 * so a row with no time inherits it and a stop crossing midnight moves what follows.
 */
export const computeEffectiveDayOffsets = (
  rows: TimesStopsRow[],
  startTime: StartTime
): number[] => {
  const computeDayOffset = (time: StartTime): number =>
    Math.round(
      subtractStartTime(truncateStartTimeToDay(time), truncateStartTimeToDay(startTime)).total(
        'day'
      )
    );

  const honouredBefore = honouredAlong(rows);
  const honouredAfter = honouredAlong(rows.toReversed()).reverse();
  const readsSimulation = honouredBefore.map((before, i) => before && honouredAfter[i]);
  const effectiveDayOffsets: number[] = [];
  let floor = 0;

  for (const [index, row] of rows.entries()) {
    const {
      requestedArrival,
      computedArrival,
      requestedDeparture,
      computedDeparture,
      baseArrival,
    } = row;
    const arrival = readsSimulation[index]
      ? (computedArrival ?? requestedArrival)
      : requestedArrival;
    const departure = readsSimulation[index]
      ? (computedDeparture ?? requestedDeparture)
      : requestedDeparture;

    const arrivalOffset = Math.max(
      arrival ? computeDayOffset(arrival) : 0,
      baseArrival ? computeDayOffset(baseArrival) : 0
    );
    const offset = Math.max(arrivalOffset, floor);
    effectiveDayOffsets.push(offset);
    floor = departure ? Math.max(offset, computeDayOffset(departure)) : offset;
  }

  return effectiveDayOffsets;
};
