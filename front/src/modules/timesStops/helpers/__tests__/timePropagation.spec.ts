import { renderHookWithStore } from 'store/__tests__';
import { describe, it, expect, vi } from 'vitest';

import type { ScheduleItem } from 'common/api/osrdEditoastApi';
import type { Train } from 'reducers/osrdconf/types';
import { Duration } from 'utils/duration';

import useUpdateTimesStopsTable from '../../hooks/useUpdateTimesStopsTable';
import type { ArrivalUpdate, DepartureUpdate, PropagationMode, TimesStopsRow } from '../../types';
import { formatPropagationDeltaLabelByMode } from '../timePropagation';

// The hook reads the scenario contexts: only the timetable type matters to compute an edit.
vi.mock('applications/operationalStudies/hooks/useScenarioContext', () => ({
  useScenarioContext: () => ({ timetableType: 'CALENDAR' }),
}));
vi.mock('applications/operationalStudies/hooks/useTimetableContext', () => ({
  useTimetableContext: () => ({ upsertTrainSchedules: vi.fn() }),
}));

// Arrival and departure edits, with and without a stop, in every propagation mode.

const at = (time: string, day = 1) => new Date(`2026-01-0${day}T${time}:00.000Z`);

const makeTrain = (schedule: Train['schedule']): Train =>
  ({
    start_time: at('18:00').getTime(),
    // op1 at index 0 through op20 at index 19
    path: Array.from({ length: 20 }, (_, i) => ({ key: `op${i + 1}`, location: {} })),
    schedule,
  }) as unknown as Train;

// Mocked trains - OP11: arrival 18:30, with or without a 15 min stop; OP17: arrival 18:50.
const trainWithoutStop = makeTrain([
  { at: 'op11', arrival: 'PT30M' },
  { at: 'op17', arrival: 'PT50M' },
]);
const trainWithStop = makeTrain([
  { at: 'op11', arrival: 'PT30M', stop_for: 'PT15M' },
  { at: 'op17', arrival: 'PT50M' },
]);

const originRow = {
  pathStepKey: 'op1',
  opOnPathIndex: 0,
  requestedArrival: at('18:00'),
  stopDuration: null,
  requestedDeparture: null,
} as unknown as TimesStopsRow;

const rowWithoutStop = {
  pathStepKey: 'op11',
  opOnPathIndex: 10,
  requestedArrival: at('18:30'),
  stopDuration: null,
  requestedDeparture: null,
} as unknown as TimesStopsRow;

const rowWithStop = {
  pathStepKey: 'op11',
  opOnPathIndex: 10,
  requestedArrival: at('18:30'),
  stopDuration: Duration.parse('PT15M'),
  requestedDeparture: at('18:45'),
} as unknown as TimesStopsRow;

/** The train fields computed by useUpdateTimesStopsTable for an edit, before they are saved. */
const computeTrainPatch = (train: Train, update: ArrivalUpdate | DepartureUpdate) => {
  const { result } = renderHookWithStore(() => useUpdateTimesStopsTable(train, [update.row], []));
  return result.current.computeTrainUpdate(update).patch!;
};

type Case = {
  mode: PropagationMode;
  label: string; // delta displayed in the menu
  startTime: Date;
  op11: Partial<ScheduleItem>;
  op17: string;
};

const runCases = (
  train: Train,
  row: TimesStopsRow,
  field: 'requestedArrival' | 'requestedDeparture',
  typed: Date,
  cases: Case[]
) => {
  const isOriginArrival = field === 'requestedArrival' && row.opOnPathIndex === 0;
  it.each(cases)('$mode', ({ mode, label, startTime, op11, op17 }) => {
    expect(formatPropagationDeltaLabelByMode(row[field], typed, mode, isOriginArrival)).toBe(label);

    const patch = computeTrainPatch(train, {
      field,
      row,
      value: typed,
      propagationMode: mode,
    });
    const scheduleByAt = Object.fromEntries(patch.schedule!.map((item) => [item.at, item]));

    expect(patch.start_time).toBe(startTime.getTime());
    expect(scheduleByAt['op11']).toMatchObject(op11);
    expect(scheduleByAt['op17']?.arrival).toBe(op17);
  });
};

// HH:mm:ss diff = 29s, but raw ms diff = 29 700ms → would round up to 30s without the fix
it('formatPropagationDeltaLabelByMode: ignores sub-second precision', () => {
  const oldValue = new Date('2024-01-01T10:00:00.200Z');
  const newValue = new Date('2024-01-01T10:00:29.900Z');
  expect(formatPropagationDeltaLabelByMode(oldValue, newValue, 'atThisWaypoint')).toBe('+00:00:29');
});

describe('Arrival edit at OP11 (18:30, no stop)', () => {
  describe('+10 min (18:30 → 18:40)', () => {
    runCases(trainWithoutStop, rowWithoutStop, 'requestedArrival', at('18:40'), [
      {
        mode: 'atThisWaypoint',
        label: '+00:10:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT40M' },
        op17: 'PT50M',
      },
      {
        mode: 'toDestination',
        label: '+00:10:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT40M' },
        op17: 'PT1H',
      },
      {
        mode: 'fromDeparture',
        label: '+00:10:00',
        startTime: at('18:10'),
        op11: { arrival: 'PT30M' },
        op17: 'PT40M', // 18:10 + 40min = 18:50, same as before the edit
      },
      {
        mode: 'shiftAllWaypoints',
        label: '+00:10:00',
        startTime: at('18:10'),
        op11: { arrival: 'PT30M' },
        op17: 'PT50M',
      },
    ]);
  });

  describe('+30 min (18:30 → 19:00)', () => {
    runCases(trainWithoutStop, rowWithoutStop, 'requestedArrival', at('19:00'), [
      {
        mode: 'atThisWaypoint',
        label: '+00:30:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT1H' },
        op17: 'PT24H50M', // 19:00 > 18:50 → midnight crossing
      },
      {
        mode: 'toDestination',
        label: '+00:30:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT1H' },
        op17: 'PT1H20M',
      },
      {
        mode: 'fromDeparture',
        label: '+00:30:00',
        startTime: at('18:30'),
        op11: { arrival: 'PT30M' },
        op17: 'PT24H20M', // 50min - 30min = 20min < 30min (OP11 offset) → midnight crossing
      },
      {
        mode: 'shiftAllWaypoints',
        label: '+00:30:00',
        startTime: at('18:30'),
        op11: { arrival: 'PT30M' },
        op17: 'PT50M',
      },
    ]);
  });

  // 17:50 < 18:30 → typed value is on the next day
  describe('+23h20min (18:30 → next day 17:50)', () => {
    runCases(trainWithoutStop, rowWithoutStop, 'requestedArrival', at('17:50', 2), [
      {
        mode: 'atThisWaypoint',
        label: '+23:20:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT23H50M' },
        op17: 'PT24H50M',
      },
      {
        mode: 'toDestination',
        label: '+23:20:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT23H50M' },
        op17: 'PT24H10M',
      },
      {
        mode: 'fromDeparture',
        label: '-00:40:00',
        startTime: at('17:20'),
        op11: { arrival: 'PT30M' },
        op17: 'PT1H30M', // 17:20 + 1h30 = 18:50, same as before the edit
      },
      {
        mode: 'shiftAllWaypoints',
        label: '-00:40:00',
        startTime: at('17:20'),
        op11: { arrival: 'PT30M' },
        op17: 'PT50M',
      },
    ]);
  });
});

// At the origin, the label compares HH:mm:ss whatever the mode, as start_time absorbs the shift.
describe('Arrival edit at the origin (OP1, 18:00)', () => {
  describe('+40 min (18:00 → 18:40)', () => {
    runCases(trainWithoutStop, originRow, 'requestedArrival', at('18:40'), [
      // atThisWaypoint and fromDeparture shift start_time only, absolute times after are preserved:
      // 30min - 40min = -10min → midnight crossing, then OP17 cascades after it.
      {
        mode: 'atThisWaypoint',
        label: '+00:40:00',
        startTime: at('18:40'),
        op11: { arrival: 'PT23H50M' },
        op17: 'PT24H10M',
      },
      {
        mode: 'fromDeparture',
        label: '+00:40:00',
        startTime: at('18:40'),
        op11: { arrival: 'PT23H50M' },
        op17: 'PT24H10M',
      },
      // toDestination and shiftAllWaypoints shift the entire train.
      {
        mode: 'toDestination',
        label: '+00:40:00',
        startTime: at('18:40'),
        op11: { arrival: 'PT30M' },
        op17: 'PT50M',
      },
      {
        mode: 'shiftAllWaypoints',
        label: '+00:40:00',
        startTime: at('18:40'),
        op11: { arrival: 'PT30M' },
        op17: 'PT50M',
      },
    ]);
  });
});

describe('Arrival edit at OP11 (18:30, 15 min stop)', () => {
  describe('+2 min (18:30 → 18:32)', () => {
    runCases(trainWithStop, rowWithStop, 'requestedArrival', at('18:32'), [
      {
        mode: 'atThisTime',
        label: '+00:02:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT32M', stop_for: 'PT13M' },
        op17: 'PT50M',
      },
      {
        mode: 'atThisWaypoint',
        label: '+00:02:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT32M', stop_for: 'PT15M' },
        op17: 'PT50M',
      },
      {
        mode: 'toDestination',
        label: '+00:02:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT32M', stop_for: 'PT15M' },
        op17: 'PT52M',
      },
      {
        mode: 'fromDeparture',
        label: '+00:02:00',
        startTime: at('18:02'),
        op11: { arrival: 'PT30M', stop_for: 'PT13M' },
        op17: 'PT48M',
      },
      {
        mode: 'shiftAllWaypoints',
        label: '+00:02:00',
        startTime: at('18:02'),
        op11: { arrival: 'PT30M', stop_for: 'PT15M' },
        op17: 'PT50M',
      },
    ]);
  });

  // 18:47 > 18:45 departure → the stop crosses midnight (15min - 17min → 23h58min)
  describe('+17 min (18:30 → 18:47)', () => {
    runCases(trainWithStop, rowWithStop, 'requestedArrival', at('18:47'), [
      {
        mode: 'atThisTime',
        label: '+00:17:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT47M', stop_for: 'PT23H58M' },
        op17: 'PT24H50M',
      },
      {
        mode: 'atThisWaypoint',
        label: '+00:17:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT47M', stop_for: 'PT15M' },
        op17: 'PT24H50M',
      },
      {
        mode: 'toDestination',
        label: '+00:17:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT47M', stop_for: 'PT15M' },
        op17: 'PT1H7M',
      },
      {
        mode: 'fromDeparture',
        label: '+00:17:00',
        startTime: at('18:17'),
        op11: { arrival: 'PT30M', stop_for: 'PT23H58M' },
        op17: 'PT24H33M',
      },
      {
        mode: 'shiftAllWaypoints',
        label: '+00:17:00',
        startTime: at('18:17'),
        op11: { arrival: 'PT30M', stop_for: 'PT15M' },
        op17: 'PT50M',
      },
    ]);
  });

  describe('+30 min (18:30 → 19:00)', () => {
    runCases(trainWithStop, rowWithStop, 'requestedArrival', at('19:00'), [
      {
        mode: 'atThisTime',
        label: '+00:30:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT1H', stop_for: 'PT23H45M' },
        op17: 'PT24H50M',
      },
      {
        mode: 'atThisWaypoint',
        label: '+00:30:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT1H', stop_for: 'PT15M' },
        op17: 'PT24H50M',
      },
      {
        mode: 'toDestination',
        label: '+00:30:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT1H', stop_for: 'PT15M' },
        op17: 'PT1H20M',
      },
      {
        mode: 'fromDeparture',
        label: '+00:30:00',
        startTime: at('18:30'),
        op11: { arrival: 'PT30M', stop_for: 'PT23H45M' },
        op17: 'PT24H20M',
      },
      {
        mode: 'shiftAllWaypoints',
        label: '+00:30:00',
        startTime: at('18:30'),
        op11: { arrival: 'PT30M', stop_for: 'PT15M' },
        op17: 'PT50M',
      },
    ]);
  });

  // 17:50 < 18:30 → typed value is on the next day
  describe('+23h20min (18:30 → next day 17:50)', () => {
    runCases(trainWithStop, rowWithStop, 'requestedArrival', at('17:50', 2), [
      {
        mode: 'atThisTime',
        label: '+23:20:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT23H50M', stop_for: 'PT55M' },
        op17: 'PT24H50M',
      },
      {
        mode: 'atThisWaypoint',
        label: '+23:20:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT23H50M', stop_for: 'PT15M' },
        op17: 'PT24H50M',
      },
      {
        mode: 'toDestination',
        label: '+23:20:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT23H50M', stop_for: 'PT15M' },
        op17: 'PT24H10M',
      },
      {
        mode: 'fromDeparture',
        label: '-00:40:00',
        startTime: at('17:20'),
        op11: { arrival: 'PT30M', stop_for: 'PT55M' },
        op17: 'PT1H30M',
      },
      {
        mode: 'shiftAllWaypoints',
        label: '-00:40:00',
        startTime: at('17:20'),
        op11: { arrival: 'PT30M', stop_for: 'PT15M' },
        op17: 'PT50M',
      },
    ]);
  });
});

describe('Departure edit at OP11 (18:45, 15 min stop)', () => {
  describe('-2 min (18:45 → 18:43)', () => {
    runCases(trainWithStop, rowWithStop, 'requestedDeparture', at('18:43'), [
      {
        mode: 'atThisTime',
        label: '-00:02:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT30M', stop_for: 'PT13M' },
        op17: 'PT50M',
      },
      {
        mode: 'atThisWaypoint',
        label: '-00:02:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT28M', stop_for: 'PT15M' },
        op17: 'PT50M',
      },
      {
        mode: 'toDestination',
        label: '-00:02:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT30M', stop_for: 'PT13M' },
        op17: 'PT48M',
      },
      {
        mode: 'fromDeparture',
        label: '-00:02:00',
        startTime: at('17:58'),
        op11: { arrival: 'PT30M', stop_for: 'PT15M' },
        op17: 'PT52M',
      },
      {
        mode: 'shiftAllWaypoints',
        label: '-00:02:00',
        startTime: at('17:58'),
        op11: { arrival: 'PT30M', stop_for: 'PT15M' },
        op17: 'PT50M',
      },
    ]);
  });

  // 18:10 < 18:45 → typed value is on the next day
  describe('+23h25min (18:45 → next day 18:10)', () => {
    runCases(trainWithStop, rowWithStop, 'requestedDeparture', at('18:10', 2), [
      {
        mode: 'atThisTime',
        label: '+23:25:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT30M', stop_for: 'PT23H40M' },
        op17: 'PT24H50M',
      },
      {
        mode: 'atThisWaypoint',
        label: '+23:25:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT23H55M', stop_for: 'PT15M' },
        op17: 'PT24H50M',
      },
      {
        mode: 'toDestination',
        label: '+23:25:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT30M', stop_for: 'PT23H40M' },
        op17: 'PT24H15M',
      },
      {
        mode: 'fromDeparture',
        label: '-00:35:00',
        startTime: at('17:25'),
        op11: { arrival: 'PT30M', stop_for: 'PT15M' },
        op17: 'PT1H25M',
      },
      {
        mode: 'shiftAllWaypoints',
        label: '-00:35:00',
        startTime: at('17:25'),
        op11: { arrival: 'PT30M', stop_for: 'PT15M' },
        op17: 'PT50M',
      },
    ]);
  });

  // 19:00 > 18:50 → OP17 midnight crossing
  describe('+15 min (18:45 → 19:00)', () => {
    runCases(trainWithStop, rowWithStop, 'requestedDeparture', at('19:00'), [
      {
        mode: 'atThisTime',
        label: '+00:15:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT30M', stop_for: 'PT30M' },
        op17: 'PT24H50M',
      },
      {
        mode: 'atThisWaypoint',
        label: '+00:15:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT45M', stop_for: 'PT15M' },
        op17: 'PT24H50M',
      },
      {
        mode: 'toDestination',
        label: '+00:15:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT30M', stop_for: 'PT30M' },
        op17: 'PT1H5M',
      },
      {
        mode: 'fromDeparture',
        label: '+00:15:00',
        startTime: at('18:15'),
        op11: { arrival: 'PT30M', stop_for: 'PT15M' },
        op17: 'PT24H35M',
      },
      {
        mode: 'shiftAllWaypoints',
        label: '+00:15:00',
        startTime: at('18:15'),
        op11: { arrival: 'PT30M', stop_for: 'PT15M' },
        op17: 'PT50M',
      },
    ]);
  });

  // 17:50 < 18:45 → typed value is on the next day
  describe('+23h05min (18:45 → next day 17:50)', () => {
    runCases(trainWithStop, rowWithStop, 'requestedDeparture', at('17:50', 2), [
      {
        mode: 'atThisTime',
        label: '+23:05:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT30M', stop_for: 'PT23H20M' },
        op17: 'PT24H50M',
      },
      {
        mode: 'atThisWaypoint',
        label: '+23:05:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT23H35M', stop_for: 'PT15M' },
        op17: 'PT24H50M',
      },
      {
        mode: 'toDestination',
        label: '+23:05:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT30M', stop_for: 'PT23H20M' },
        op17: 'PT23H55M',
      },
      {
        mode: 'fromDeparture',
        label: '-00:55:00',
        startTime: at('17:05'),
        op11: { arrival: 'PT30M', stop_for: 'PT15M' },
        op17: 'PT1H45M',
      },
      {
        mode: 'shiftAllWaypoints',
        label: '-00:55:00',
        startTime: at('17:05'),
        op11: { arrival: 'PT30M', stop_for: 'PT15M' },
        op17: 'PT50M',
      },
    ]);
  });
});
