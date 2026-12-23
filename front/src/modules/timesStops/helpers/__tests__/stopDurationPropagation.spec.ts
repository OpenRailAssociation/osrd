import { renderHookWithStore } from 'store/__tests__';
import { describe, it, expect, vi } from 'vitest';

import type { ScheduleItem } from 'common/api/osrdEditoastApi';
import type { Train } from 'reducers/osrdconf/types';
import { Duration } from 'utils/duration';

import useUpdateTimesStopsTable from '../../hooks/useUpdateTimesStopsTable';
import type { StopDurationUpdate, StopPropagationMode, TimesStopsRow } from '../../types';
import { formatStopDurationDeltaLabel, propagateStopDuration } from '../stopDurationPropagation';

// The hook reads the scenario contexts: only the timetable type matters to compute an edit.
vi.mock('applications/operationalStudies/hooks/useScenarioContext', () => ({
  useScenarioContext: () => ({ timetableType: 'CALENDAR' }),
}));
vi.mock('applications/operationalStudies/hooks/useTimetableContext', () => ({
  useTimetableContext: () => ({ upsertTrainSchedules: vi.fn() }),
}));

const at = (time: string, day = 1) => new Date(`2026-01-0${day}T${time}:00.000Z`);

const makeTrain = (schedule: Train['schedule']): Train =>
  ({
    start_time: at('18:00').getTime(),
    // op1 at index 0 through op20 at index 19
    path: Array.from({ length: 20 }, (_, i) => ({ key: `op${i + 1}`, location: {} })),
    schedule,
  }) as unknown as Train;

describe('formatStopDurationDeltaLabel', () => {
  it('treats a missing value as 0', () => {
    expect(formatStopDurationDeltaLabel(null, Duration.parse('PT5M'))).toBe('+00:05:00');
  });
});

describe('propagateStopDuration', () => {
  it('an unanchored row returns undefined', () => {
    const row = { pathStepKey: null, opOnPathIndex: 10 } as unknown as TimesStopsRow;
    expect(
      propagateStopDuration(
        { row, field: 'stopDuration', value: 900, propagationMode: 'toDestination' },
        makeTrain([{ at: 'op17', arrival: 'PT50M' }]),
        'CALENDAR'
      )
    ).toBeUndefined();
  });

  // OP11 has no schedule item yet: a brand new stop is being created
  it('fromDeparture — no schedule item on the edited point, start_time still shifts', () => {
    const row = {
      pathStepKey: 'op11',
      opOnPathIndex: 10,
      stopDuration: null,
    } as unknown as TimesStopsRow;
    const result = propagateStopDuration(
      { row, field: 'stopDuration', value: 600, propagationMode: 'fromDeparture' }, // +10min
      makeTrain([{ at: 'op17', arrival: 'PT50M' }]),
      'CALENDAR'
    );
    expect(result).toBeDefined();
    const { updatedSchedule, updatedStartTime } = result!;
    const scheduleByAt = Object.fromEntries(updatedSchedule.map((item) => [item.at, item]));

    expect(updatedStartTime).toEqual(at('17:50')); // 18:00 - 10min
    expect(scheduleByAt.op11?.stop_for).toBe('PT10M');
    expect(scheduleByAt.op11?.arrival).toBeNull();
    expect(scheduleByAt.op17?.arrival).toBe('PT1H'); // 50min + 10min
  });
});

// Stop duration edits at OP11, with and without a requested arrival, in every propagation mode.

/** The train fields computed by useUpdateTimesStopsTable for an edit, before they are saved. */
const computeTrainPatch = (train: Train, update: StopDurationUpdate) => {
  const { result } = renderHookWithStore(() => useUpdateTimesStopsTable(train, [update.row], []));
  return result.current.computeTrainUpdate(update).patch!;
};

type Case = {
  mode: StopPropagationMode;
  label: string; // delta displayed in the menu
  startTime: Date;
  op11: Partial<ScheduleItem> | undefined;
  op17: string;
};

/** `typed` is the new stop duration in seconds, null when cleared. */
const runCases = (train: Train, row: TimesStopsRow, typed: number | null, cases: Case[]) =>
  it.each(cases)('$mode', ({ mode, label, startTime, op11, op17 }) => {
    const newDuration = typed === null ? null : new Duration({ seconds: typed });
    expect(formatStopDurationDeltaLabel(row.stopDuration, newDuration)).toBe(label);

    const patch = computeTrainPatch(train, {
      row,
      field: 'stopDuration',
      value: typed,
      propagationMode: mode,
    });
    const scheduleByAt = Object.fromEntries(patch.schedule!.map((item) => [item.at, item]));

    expect(patch.start_time).toBe(startTime.getTime());
    if (op11) expect(scheduleByAt['op11']).toMatchObject(op11);
    else expect(scheduleByAt['op11']).toBeUndefined();
    expect(scheduleByAt['op17']?.arrival).toBe(op17);
  });

describe('Stop edit at OP11 (no requested arrival, 5 min stop)', () => {
  const train = makeTrain([
    { at: 'op11', stop_for: 'PT5M' },
    { at: 'op17', arrival: 'PT50M' },
  ]);
  const row = {
    pathStepKey: 'op11',
    opOnPathIndex: 10,
    requestedArrival: null,
    stopDuration: Duration.parse('PT5M'),
    requestedDeparture: null,
  } as unknown as TimesStopsRow;

  describe('+5 min (5min → 10min)', () => {
    runCases(train, row, 600, [
      {
        mode: 'atThisWaypoint',
        label: '+00:05:00',
        startTime: at('18:00'),
        op11: { stop_for: 'PT10M' },
        op17: 'PT50M',
      },
      {
        mode: 'toDestination',
        label: '+00:05:00',
        startTime: at('18:00'),
        op11: { stop_for: 'PT10M' },
        op17: 'PT55M',
      },
      {
        mode: 'fromDeparture',
        label: '+00:05:00',
        startTime: at('17:55'),
        op11: { stop_for: 'PT10M' },
        op17: 'PT55M',
      },
    ]);
  });

  describe('+55 min (5min → 60min)', () => {
    runCases(train, row, 3600, [
      {
        mode: 'atThisWaypoint',
        label: '+00:55:00',
        startTime: at('18:00'),
        op11: { stop_for: 'PT1H' },
        op17: 'PT24H50M',
      },
      {
        mode: 'toDestination',
        label: '+00:55:00',
        startTime: at('18:00'),
        op11: { stop_for: 'PT1H' },
        op17: 'PT1H45M',
      },
      {
        mode: 'fromDeparture',
        label: '+00:55:00',
        startTime: at('17:05'),
        op11: { stop_for: 'PT1H' },
        op17: 'PT1H45M',
      },
    ]);
  });

  // Nothing left on OP11 → its schedule item is removed
  describe('cleared (5min → none)', () => {
    runCases(train, row, null, [
      {
        mode: 'atThisWaypoint',
        label: '-00:05:00',
        startTime: at('18:00'),
        op11: undefined,
        op17: 'PT50M',
      },
      {
        mode: 'toDestination',
        label: '-00:05:00',
        startTime: at('18:00'),
        op11: undefined,
        op17: 'PT45M',
      },
      {
        mode: 'fromDeparture',
        label: '-00:05:00',
        startTime: at('18:05'),
        op11: undefined,
        op17: 'PT45M',
      },
    ]);
  });
});

describe('Stop edit at OP11 (18:30, 5 min stop)', () => {
  const train = makeTrain([
    { at: 'op11', arrival: 'PT30M', stop_for: 'PT5M' },
    { at: 'op17', arrival: 'PT50M' },
  ]);
  const row = {
    pathStepKey: 'op11',
    opOnPathIndex: 10,
    requestedArrival: at('18:30'),
    stopDuration: Duration.parse('PT5M'),
    requestedDeparture: at('18:35'),
  } as unknown as TimesStopsRow;

  describe('+5 min (5min → 10min)', () => {
    runCases(train, row, 600, [
      {
        mode: 'atThisWaypoint',
        label: '+00:05:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT30M', stop_for: 'PT10M' },
        op17: 'PT50M',
      },
      {
        mode: 'toDestination',
        label: '+00:05:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT30M', stop_for: 'PT10M' },
        op17: 'PT55M',
      },
      {
        mode: 'fromDeparture',
        label: '+00:05:00',
        startTime: at('17:55'),
        op11: { arrival: 'PT30M', stop_for: 'PT10M' },
        op17: 'PT55M',
      },
    ]);
  });

  describe('+35 min (5min → 40min)', () => {
    runCases(train, row, 2400, [
      {
        mode: 'atThisWaypoint',
        label: '+00:35:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT30M', stop_for: 'PT40M' },
        op17: 'PT24H50M',
      },
      {
        mode: 'toDestination',
        label: '+00:35:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT30M', stop_for: 'PT40M' },
        op17: 'PT1H25M', // 50min + 35min
      },
      {
        mode: 'fromDeparture',
        label: '+00:35:00',
        startTime: at('17:25'),
        op11: { arrival: 'PT30M', stop_for: 'PT40M' },
        op17: 'PT1H25M', // 17:25 + 1h25 = 18:50
      },
    ]);
  });

  describe('cleared (5min → none)', () => {
    runCases(train, row, null, [
      {
        mode: 'atThisWaypoint',
        label: '-00:05:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT30M', stop_for: null },
        op17: 'PT50M',
      },
      {
        mode: 'toDestination',
        label: '-00:05:00',
        startTime: at('18:00'),
        op11: { arrival: 'PT30M', stop_for: null },
        op17: 'PT45M',
      },
      {
        mode: 'fromDeparture',
        label: '-00:05:00',
        startTime: at('18:05'),
        op11: { arrival: 'PT30M', stop_for: null },
        op17: 'PT45M',
      },
    ]);
  });
});
