import type {
  TimetableType,
  TrainSchedule,
  TrainScheduleResponse,
} from 'common/api/osrdEditoastApi';
import { Duration } from 'utils/duration';
import { lcm } from 'utils/numbers';

import { isPacedTrain } from './pacedTrain';

// Timetable into which services are created or imported.
export type TimetableTarget = { timetableType: TimetableType; hourlyTimetableDuration: Duration };

/**
 * Default duration for an hourly timetable, used when it contains no paced trains.
 */
export const DEFAULT_HOURLY_TIMETABLE_DURATION = new Duration({ hours: 2 });

/**
 * Compute the hourly timetable duration from the paced trains it contains.
 *
 * The duration is the least common multiple (LCM) of the paced train durations (their
 * `time_window`): the minimal duration needed to have a repeating pattern. For example, a 2h
 * paced train and a 3h paced train give a 6h hourly timetable.
 *
 * When there is no paced train, the duration defaults to `DEFAULT_HOURLY_TIMETABLE_DURATION`.
 *
 */
export function computeHourlyTimetableDuration(trainSchedules: TrainScheduleResponse[]): Duration {
  const pacedTrainDurationsMs = trainSchedules
    .filter(isPacedTrain)
    .map((trainSchedule) => Duration.parse(trainSchedule.paced.time_window).ms);

  if (pacedTrainDurationsMs.length === 0) {
    return DEFAULT_HOURLY_TIMETABLE_DURATION;
  }

  return new Duration({
    milliseconds: pacedTrainDurationsMs.reduce((acc, ms) => lcm(acc, ms)),
  });
}

export const computeDefaultHourlyPacedTrainTimeWindow = (
  hourlyTimetableDuration: Duration,
  interval: Duration
): Duration => new Duration({ milliseconds: lcm(hourlyTimetableDuration.ms, interval.ms) });

/**
 * Duration given to a paced train imported into an hourly timetable: the hourly timetable duration
 * (2h when it contains no paced train) if the interval divides it, or the interval otherwise.
 */
export const computeImportedHourlyPacedTrainTimeWindow = (
  hourlyTimetableDuration: Duration,
  interval: Duration
): Duration =>
  interval.ms > 0 && hourlyTimetableDuration.ms % interval.ms === 0
    ? hourlyTimetableDuration
    : interval;

/**
 * Paced attributes given to a unique train imported into an hourly timetable: its interval and
 * duration are both equal to the hourly timetable duration.
 */
export const getHourlyUniqueTrainPacedAttributes = (
  hourlyTimetableDuration: Duration
): NonNullable<TrainSchedule['paced']> => ({
  interval: hourlyTimetableDuration.toISOString(),
  time_window: hourlyTimetableDuration.toISOString(),
  exceptions: [],
});

/**
 * In an hourly timetable, the start time of a paced train must stay in `[0, interval)`, and the
 * one of an occurrence (indexed or added) in `[0, time_window)`. Return it modulo this period if it is out of
 * it, or undefined if it is already valid.
 */
export const wrapHourlyStartTime = (
  startTime: Duration,
  paced: { interval: string; time_window: string },
  isOccurrence: boolean
): Duration | undefined => {
  const period = Duration.parse(isOccurrence ? paced.time_window : paced.interval);
  if (startTime.ms >= 0 && startTime.ms < period.ms) return undefined;
  return new Duration({ milliseconds: ((startTime.ms % period.ms) + period.ms) % period.ms });
};
