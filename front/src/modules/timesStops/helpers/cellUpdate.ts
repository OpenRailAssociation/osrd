import { v4 as uuidV4 } from 'uuid';

import type {
  TrainSchedule,
  PathItem,
  PowerRestrictionItem,
  ScheduleItem,
} from 'common/api/osrdEditoastApi';
import type { Train } from 'reducers/osrdconf/types';
import { addElementAtIndex, removeElementAtIndex, replaceElementAtIndex } from 'utils/array';
import {
  Duration,
  type StartTime,
  addDurationToStartTime,
  subtractStartTime,
  subtractDurationFromStartTime,
  startTimeToMs,
} from 'utils/duration';

import type {
  ArrivalUpdate,
  DepartureUpdate,
  OptimisticEdit,
  PendingEdit,
  TimesStopsRow,
} from '../types';
import { receptionSignalToSignalBooleans, getTruncatedToSecondSchedule } from './utils';

/** Compute the insertion index for a new PathStep using row opOnPathIndex values. */
const computeInsertIndex = (
  editedOpIndex: number,
  allRows: TimesStopsRow[],
  currentPath: PathItem[]
): number => {
  // Build a map of pathStepKey -> opOnPathIndex from rows that are path steps
  const pathStepOpIndices = new Map(
    allRows.filter((r) => r.pathStepKey).map((r) => [r.pathStepKey!, r.opOnPathIndex])
  );

  // Find the first PathStep whose opOnPathIndex is greater than the edited OP's
  const foundIndex = currentPath.findIndex((step) => {
    const opIndex = pathStepOpIndices.get(step.key);
    return opIndex !== undefined && opIndex > editedOpIndex;
  });

  return foundIndex === -1 ? currentPath.length : foundIndex;
};

/** Find existing PathStep or create a new one at the correct position. */
export const upsertPathStep = (
  editedRow: TimesStopsRow,
  currentPath: PathItem[],
  allRows: TimesStopsRow[]
): { pathStepKey: string; updatedPath: PathItem[] } => {
  if (editedRow.pathStepKey) {
    return { pathStepKey: editedRow.pathStepKey, updatedPath: currentPath };
  }

  const newPathStep: PathItem = { key: uuidV4(), location: editedRow.location };
  const insertIndex = computeInsertIndex(editedRow.opOnPathIndex, allRows, currentPath);
  const updatedPath = addElementAtIndex(currentPath, insertIndex, newPathStep);

  return { pathStepKey: newPathStep.key, updatedPath };
};

/** Compute departure from arrival and stop duration. */
const computeDeparture = (arrival: StartTime | null, stop: Duration | null): StartTime | null =>
  arrival !== null && stop !== null ? addDurationToStartTime(arrival, stop) : null;

/** State of a stop's schedule in display format (Date / Duration). */
export type ScheduleState = {
  arrival: StartTime | null;
  stop: Duration | null;
};

/**
 * Apply a schedule field edit to the current state.
 * Single source of truth for schedule editing business rules.
 * Both optimistic display updates and API payload computation derive from this function.
 *
 * Note: Day adjustment for overnight journeys is handled by TimeCell using referenceDate.
 * The dates received here are already on the correct calendar day.
 */
export const applyScheduleEdit = (
  current: ScheduleState,
  edit: OptimisticEdit
): ScheduleState & { departure: StartTime | null } => {
  const { arrival, stop } = current;

  switch (edit.field) {
    case 'requestedArrival': {
      const newArrival = edit.value;
      return {
        arrival: newArrival,
        stop,
        departure: computeDeparture(newArrival, stop),
      };
    }

    case 'stopDuration': {
      const newStop = edit.value;
      return {
        arrival,
        stop: newStop,
        departure: computeDeparture(arrival, newStop),
      };
    }

    case 'stopDurationWithArrival': {
      const { stop: newStop, arrival: newArrival } = edit.value;
      return {
        arrival: newArrival,
        stop: newStop,
        departure: computeDeparture(newArrival, newStop),
      };
    }

    case 'requestedDeparture': {
      const newDeparture = edit.value;
      if (newDeparture === null) {
        return { arrival: null, stop, departure: null };
      }
      if (arrival !== null) {
        // Arrival exists → stop = departure - arrival
        // TimeCell already ensured departure >= arrival by using arrival as referenceDate
        return {
          arrival,
          stop: subtractStartTime(newDeparture, arrival),
          departure: newDeparture,
        };
      }
      // No arrival → arrival = departure - existingStop
      return {
        arrival: subtractDurationFromStartTime(newDeparture, stop ?? Duration.zero),
        stop,
        departure: newDeparture,
      };
    }

    default: {
      return {
        arrival,
        stop,
        departure: computeDeparture(arrival, stop),
      };
    }
  }
};

/**
 * Convert a ScheduleState to API ScheduleItem fields (ISO duration strings relative to startTime).
 */
export const scheduleStateToApiFields = (
  state: ScheduleState,
  startTime: StartTime
): { arrival: string | null; stop_for: string | null } => ({
  arrival:
    state.arrival !== null ? subtractStartTime(state.arrival, startTime).toISOString() : null,
  stop_for: state.stop !== null ? state.stop.toISOString() : null,
});

const getPathIndex = (pathStepKey: string, path: PathItem[]) =>
  path.findIndex((step) => step.key === pathStepKey);

/**
 * Insert a schedule item at the correct position to maintain path order.
 * Schedule items should be ordered according to their path step position.
 */
export const insertScheduleItemInOrder = (
  schedule: ScheduleItem[],
  newItem: ScheduleItem,
  path: PathItem[]
): ScheduleItem[] => {
  const newItemPathIndex = getPathIndex(newItem.at, path);

  const foundIndex = schedule.findIndex((item) => getPathIndex(item.at, path) > newItemPathIndex);
  const insertIndex = foundIndex === -1 ? schedule.length : foundIndex;

  return addElementAtIndex(schedule, insertIndex, newItem);
};

/**
 * Insert, replace or remove the schedule item of a path step.
 */
export const upsertScheduleItem = (
  schedule: ScheduleItem[],
  path: PathItem[],
  item: ScheduleItem
): ScheduleItem[] | undefined => {
  const index = schedule.findIndex((i) => i.at === item.at);
  const newItem = item.at === path[0].key ? { ...item, arrival: null } : item;

  if (index < 0) return insertScheduleItemInOrder(schedule, newItem, path);

  const editedItem = { ...schedule[index], ...newItem };
  // Nothing left to schedule: remove the item entirely
  if (
    !editedItem.arrival &&
    !editedItem.stop_for &&
    !editedItem.reference_base_arrival &&
    (editedItem.reference_position === undefined || editedItem.reference_position === null)
  )
    return index < 0 ? undefined : removeElementAtIndex(schedule, index);

  return replaceElementAtIndex(schedule, index, editedItem);
};

/**
 * Compute the optimistic display values for the fields affected by a cell edit.
 * Returns only the fields that need to change — the caller is expected to merge
 * the result with the row (e.g. `{ ...row, ...computeOptimisticRow(row, edit) }`).
 */
export const computeOptimisticRow = (
  row: TimesStopsRow,
  edit: OptimisticEdit
): Partial<
  Pick<
    TimesStopsRow,
    | 'requestedArrival'
    | 'stopDuration'
    | 'requestedDeparture'
    | 'closedSignal'
    | 'shortSlipDistance'
    | 'requestedTheoreticalMargin'
    | 'powerRestriction'
    | 'baseArrival'
    | 'position'
  >
> => {
  if (edit.field === 'powerRestriction') return { powerRestriction: edit.value };

  if (edit.field === 'receptionSignal') return receptionSignalToSignalBooleans(edit.value);

  if (edit.field === 'requestedTheoreticalMargin')
    return row.isTheoreticalMarginBoundary
      ? { requestedTheoreticalMargin: edit.value ?? undefined }
      : {};

  if (edit.field === 'referenceBaseArrival') {
    return { baseArrival: edit.value };
  }

  if (edit.field === 'referencePosition') {
    return { position: edit.value };
  }

  const { arrival, stop, departure } = applyScheduleEdit(
    { arrival: row.requestedArrival, stop: row.stopDuration },
    edit
  );

  return {
    requestedArrival: arrival,
    stopDuration: stop,
    requestedDeparture: departure,
  };
};

/**
 * Lists the edits needed for the rows to display the given schedule.
 * Each changed row gets its new requestedArrival and/or stopDuration.
 * Arrivals are rebuilt from the schedule offsets, which are relative to startTime,
 * except for the origin, whose arrival is startTime itself.
 */
export const computePendingEditsFromSchedule = (
  schedule: ScheduleItem[],
  startTime: StartTime,
  rows: TimesStopsRow[]
): PendingEdit[] =>
  rows.flatMap((row): PendingEdit[] => {
    const item = schedule.find((s) => s.at === row.pathStepKey);

    let newArrival: StartTime | null = null;
    if (row.opOnPathIndex === 0) {
      newArrival = startTime;
    } else if (item?.arrival) {
      newArrival = addDurationToStartTime(startTime, getTruncatedToSecondSchedule(item.arrival));
    }
    // A missing value counts as a change
    const arrivalChanged = newArrival
      ? !row.requestedArrival || startTimeToMs(newArrival) !== startTimeToMs(row.requestedArrival)
      : !!row.requestedArrival;

    const newStop = item?.stop_for ? getTruncatedToSecondSchedule(item.stop_for) : null;
    const stopChanged = newStop?.ms !== row.stopDuration?.ms;

    if (!arrivalChanged)
      return stopChanged ? [{ rowId: row.id, field: 'stopDuration', value: newStop }] : [];

    if (!stopChanged || !newArrival)
      return [{ rowId: row.id, field: 'requestedArrival', value: newArrival }];

    return [
      {
        rowId: row.id,
        field: 'stopDurationWithArrival',
        value: { stop: newStop, arrival: newArrival },
      },
    ];
  });

/**
 * Rebuilds the power_restrictions API array from path step rows.
 * Each non-null powerRestriction on a path step row marks the start of a range.
 * The range extends until the next path step with an explicit value (or the last path step).
 *
 * @example
 * // rows: [{ pathStepKey: 'A', powerRestriction: 'C1' }, { pathStepKey: 'B', powerRestriction: null }, { pathStepKey: 'C', powerRestriction: '∅' }, { pathStepKey: 'D', powerRestriction: null }]
 * // → [{ from: 'A', to: 'C', value: 'C1' }, { from: 'C', to: 'D', value: '∅' }]
 *
 * // rows: [{ pathStepKey: 'A', powerRestriction: null }, { pathStepKey: 'B', powerRestriction: 'C2' }, { pathStepKey: 'C', powerRestriction: null }]
 * // → [{ from: 'B', to: 'C', value: 'C2' }]
 */
export const buildPowerRestrictionsFromRows = (rows: TimesStopsRow[]): PowerRestrictionItem[] => {
  const pathStepRows = rows.filter((r) => r.pathStepKey);
  const result: PowerRestrictionItem[] = [];

  for (let i = 0; i < pathStepRows.length - 1; i++) {
    const code = pathStepRows[i].powerRestriction;
    if (!code) continue;

    const from = pathStepRows[i].pathStepKey!;
    let j = i + 1;
    while (j < pathStepRows.length - 1 && !pathStepRows[j].powerRestriction) {
      j++;
    }
    const to = pathStepRows[j].pathStepKey!;
    result.push({ from, to, value: code });
  }

  return result;
};

/** Build a TrainSchedule object from a Train. */
export const buildUpdatedOccurrence = (selectedTrain: Train, trainName: string): TrainSchedule => ({
  category: selectedTrain.category,
  comfort: selectedTrain.comfort,
  constraint_distribution: selectedTrain.constraint_distribution,
  initial_speed: selectedTrain.initial_speed,
  labels: selectedTrain.labels,
  margins: selectedTrain.margins,
  options: selectedTrain.options,
  path: selectedTrain.path,
  power_restrictions: selectedTrain.power_restrictions,
  rolling_stock_name: selectedTrain.rolling_stock_name,
  schedule: selectedTrain.schedule,
  speed_limit_tag: selectedTrain.speed_limit_tag,
  start_time: selectedTrain.start_time,
  train_name: trainName,
});

const truncateStartTimeToSecond = (time: StartTime): StartTime =>
  time instanceof Date
    ? new Date(Math.floor(time.getTime() / 1000) * 1000)
    : getTruncatedToSecondSchedule(time.ms);

/**
 * A time with no requested value can still be propagated from its computed value: it is first
 * saved as the requested value, creating the path step if needed, so that the propagation can
 * compute its delta from it and shift it like any other requested time.
 * Returns the train and rows as if the computed value had been requested, along with the update
 * on the matching row. Returns undefined if there is nothing to fill.
 */
export const fillRequestedTimeFromComputed = <T extends ArrivalUpdate | DepartureUpdate>(
  update: T,
  train: Train,
  allRows: TimesStopsRow[],
  startTime: StartTime
): { train: Train; update: T; rows: TimesStopsRow[] } | undefined => {
  const { row, field } = update;
  const computedValue = field === 'requestedArrival' ? row.computedArrival : row.computedDeparture;
  if (row[field] !== null || computedValue === null) return undefined;

  const { pathStepKey, updatedPath } = upsertPathStep(row, train.path, allRows);
  const edit: OptimisticEdit = { field, value: truncateStartTimeToSecond(computedValue) };
  const filled = applyScheduleEdit({ arrival: row.requestedArrival, stop: row.stopDuration }, edit);
  const updatedSchedule = upsertScheduleItem(train.schedule ?? [], updatedPath, {
    at: pathStepKey,
    ...scheduleStateToApiFields(filled, startTime),
  });
  if (!updatedSchedule) return undefined;

  const filledRow: TimesStopsRow = {
    ...row,
    pathStepKey,
    requestedArrival: filled.arrival,
    stopDuration: filled.stop,
    requestedDeparture: filled.departure,
  };
  return {
    train: { ...train, path: updatedPath, schedule: updatedSchedule },
    update: { ...update, row: filledRow },
    rows: allRows.map((r) => (r.id === row.id ? filledRow : r)),
  };
};
