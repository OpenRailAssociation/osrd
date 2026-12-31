import { describe, it, expect } from 'vitest';

import type { TimesStopsRow } from '../../types';
import { computeEffectiveDayOffsets } from '../dayOffsets';

// A day-change banner is shown above a row whose day offset is greater than the previous row's.

const at = (time: string, day = 1) => new Date(`2026-01-0${day}T${time}:00.000Z`);

const makeRows = (rows: Partial<TimesStopsRow>[]) =>
  rows.map((row) => ({
    requestedArrival: null,
    computedArrival: null,
    requestedDeparture: null,
    computedDeparture: null,
    baseArrival: null,
    ...row,
  })) as unknown as TimesStopsRow[];

/** Indices of the rows with a day-change banner above them. */
const bannerIndices = (offsets: number[]) =>
  offsets.flatMap((offset, i) => (offset > (i > 0 ? offsets[i - 1] : 0) ? [i] : []));

const startTime = at('23:40');

describe('computeEffectiveDayOffsets', () => {
  it('Scenario 1 — stop crossing midnight at OP5 — should show the banner below OP5', () => {
    const rows = makeRows([
      { requestedArrival: at('23:40'), computedArrival: at('23:40') }, // OP1
      { computedArrival: at('23:50') },
      { computedArrival: at('23:55') },
      { computedArrival: at('00:05', 2) },
      {
        requestedArrival: at('23:50'),
        computedArrival: at('00:15', 2),
        requestedDeparture: at('00:05', 2),
        computedDeparture: at('00:30', 2),
      }, // OP5
      { computedArrival: at('00:40', 2) }, // OP6
      { computedArrival: at('00:50', 2) },
      { computedArrival: at('01:00', 2) },
      { requestedArrival: at('00:30', 2), computedArrival: at('01:10', 2) }, // OP9
    ]);
    expect(bannerIndices(computeEffectiveDayOffsets(rows, startTime))).toEqual([5]);
  });

  it('Scenario 2 — no day change between requested times — should show no banner', () => {
    const rows = makeRows([
      { requestedArrival: at('23:40'), computedArrival: at('23:40') }, // OP1
      { computedArrival: at('23:50') },
      { computedArrival: at('23:55') },
      { computedArrival: at('00:05', 2) },
      { requestedArrival: at('23:50'), computedArrival: at('00:15', 2) }, // OP5
    ]);
    expect(bannerIndices(computeEffectiveDayOffsets(rows, startTime))).toEqual([]);
  });

  it('Scenario 3 — day change between requested times, no computed times — should show the banner above OP5', () => {
    const rows = makeRows([
      { requestedArrival: at('23:40') }, // OP1
      {},
      {},
      {},
      { requestedArrival: at('00:20', 2) }, // OP5
    ]);
    expect(bannerIndices(computeEffectiveDayOffsets(rows, startTime))).toEqual([4]);
  });

  it('Scenario 4 — computed times equal to requested ones — should show the banner where the computed time changes day (OP7)', () => {
    const rows = makeRows([
      { requestedArrival: at('23:40'), computedArrival: at('23:40') }, // OP1
      { computedArrival: at('23:42') },
      { computedArrival: at('23:45') },
      { computedArrival: at('23:47') },
      { requestedArrival: at('23:50'), computedArrival: at('23:50') }, // OP5
      { computedArrival: at('23:57') },
      { computedArrival: at('00:35', 2) }, // OP7
      { computedArrival: at('00:45', 2) },
      { requestedArrival: at('00:55', 2), computedArrival: at('00:55', 2) }, // OP9
    ]);
    expect(bannerIndices(computeEffectiveDayOffsets(rows, startTime))).toEqual([6]);
  });

  it('Scenario 5 — computed time differs from the requested one at OP9 — should show the banner above OP9', () => {
    const rows = makeRows([
      { requestedArrival: at('23:40'), computedArrival: at('23:40') }, // OP1
      { computedArrival: at('23:42') },
      { computedArrival: at('23:45') },
      { computedArrival: at('23:47') },
      { requestedArrival: at('23:50'), computedArrival: at('23:50') }, // OP5
      { computedArrival: at('23:57') },
      { computedArrival: at('00:35', 2) },
      { computedArrival: at('00:45', 2) },
      { requestedArrival: at('00:30', 2), computedArrival: at('00:55', 2) }, // OP9
    ]);
    expect(bannerIndices(computeEffectiveDayOffsets(rows, startTime))).toEqual([8]);
  });

  it('Scenario 6 — day change on requested times only — should show the banner above OP9', () => {
    const rows = makeRows([
      { requestedArrival: at('23:40'), computedArrival: at('23:40') }, // OP1
      { computedArrival: at('23:50') },
      { computedArrival: at('23:55') },
      { computedArrival: at('00:05', 2) },
      { requestedArrival: at('23:50'), computedArrival: at('00:15', 2) }, // OP5
      { computedArrival: at('00:25', 2) },
      { computedArrival: at('00:35', 2) },
      { computedArrival: at('00:45', 2) },
      { requestedArrival: at('00:30', 2), computedArrival: at('00:55', 2) }, // OP9
    ]);
    expect(bannerIndices(computeEffectiveDayOffsets(rows, startTime))).toEqual([8]);
  });
});
