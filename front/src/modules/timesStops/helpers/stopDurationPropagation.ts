import type { ScheduleItem, TimetableType } from 'common/api/osrdEditoastApi';
import type { Train } from 'reducers/osrdconf/types';
import { Duration, subtractDurationFromStartTime } from 'utils/duration';

import { ONE_DAY } from '../consts';
import type { StopDurationUpdate, PropagationResult } from '../types';
import { cascadeArrivals } from './arrivalCascade';
import { insertScheduleItemInOrder, upsertScheduleItem } from './cellUpdate';
import {
  formatSignedDelta,
  getTruncatedToSecondSchedule,
  getTruncatedToSecondStartTime,
} from './utils';

/** Bring negative stop durations back within a day. */
export const normalizeStopDurations = (schedule: ScheduleItem[]): ScheduleItem[] =>
  schedule.map((item) => {
    const stop = item.stop_for ? getTruncatedToSecondSchedule(item.stop_for) : null;
    if (!stop || stop.ms >= 0) return item;

    return {
      ...item,
      stop_for: new Duration({ milliseconds: stop.ms + ONE_DAY.ms }).toISOString(),
    };
  });

export const formatStopDurationDeltaLabel = (
  oldValue: Duration | null,
  newValue: Duration | null
): string => formatSignedDelta((newValue ?? Duration.zero).sub(oldValue ?? Duration.zero));

/**
 * Propagate a stop-duration edit along the path.
 * - Edited point's own arrival: never touched.
 * - toDestination: arrivals after, +delta.
 * - fromDeparture: start_time, -delta too; edited point and everything before, free ride;
 *   arrivals after, +delta to cancel the start_time shift back out.
 * - Day crossing: +24h bump.
 * - No previous duration: treated as 0.
 * - Cleared: removed but treated as 0.
 */
export const propagateStopDuration = (
  update: StopDurationUpdate,
  selectedTrain: Train,
  timetableType: TimetableType
): PropagationResult | undefined => {
  if (update.propagationMode === 'atThisWaypoint' || !update.row.pathStepKey) return undefined;

  const pathStepKey = update.row.pathStepKey;
  const editedPathIndex = selectedTrain.path.findIndex((step) => step.key === pathStepKey);
  if (editedPathIndex < 0) return undefined;

  // Delta between the old and new stop duration — drives every shift below.
  const oldDuration = update.row.stopDuration ?? Duration.zero;
  const newDuration =
    update.value === null ? Duration.zero : new Duration({ seconds: update.value });
  const newStopFor = update.value === null ? null : newDuration.toISOString();
  const delta = newDuration.sub(oldDuration);

  // The edited point's current schedule state, if it already has one.
  const currentSchedule = selectedTrain.schedule ?? [];
  const editedItem = currentSchedule.find((item) => item.at === pathStepKey);
  const currentStartTime = getTruncatedToSecondStartTime(selectedTrain, timetableType);

  // Set the edited point's new duration (its arrival stays the same)
  const updatedScheduleStop: ScheduleItem[] = editedItem
    ? (upsertScheduleItem(currentSchedule, selectedTrain.path, {
        ...editedItem,
        stop_for: newStopFor,
      }) ?? currentSchedule)
    : insertScheduleItemInOrder(
        currentSchedule,
        { at: pathStepKey, arrival: null, stop_for: newStopFor },
        selectedTrain.path
      );

  // Shift every scheduled arrival after the edited point by +delta, in path order. Bump +24h
  // if a shifted arrival ends up before the previous departure.
  const updatedSchedule = cascadeArrivals({
    schedule: normalizeStopDurations(updatedScheduleStop),
    path: selectedTrain.path,
    fromPathIndex: editedPathIndex + 1,
    shift: (arrival) => arrival.add(delta),
  });

  const updatedStartTime =
    update.propagationMode === 'fromDeparture'
      ? subtractDurationFromStartTime(currentStartTime, delta)
      : currentStartTime;

  return {
    updatedPath: selectedTrain.path,
    updatedSchedule,
    updatedStartTime,
  };
};
