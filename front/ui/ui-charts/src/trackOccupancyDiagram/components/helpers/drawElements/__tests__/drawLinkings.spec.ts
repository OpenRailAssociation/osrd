import { describe, expect, it } from 'vitest';

import type { Linking } from '../../../../lib/types';
import { getLinkingGeometry, TIGHT_LINKING_WIDTH } from '../drawLinkings';

/** One pixel by time unit, so that the times of a linking read as pixels. */
const TC_CONTEXT = { getTimePixel: (time: number) => time };
const Y_CENTER = 50;
const START = 100;
const TIGHT_END = START + TIGHT_LINKING_WIDTH;
const WIDE_END = TIGHT_END + 1;

const buildLinking = (linking: Partial<Linking>): Linking => ({
  id: 'linking',
  trackId: 'track',
  colors: { surface: '#eee', soft: '#ccc', base: '#888', strong: '#444' },
  startTime: START,
  endTime: WIDE_END,
  ...linking,
});

describe('getLinkingGeometry', () => {
  it(`should fit the capsule in the gap of a linking wider than ${TIGHT_LINKING_WIDTH}px`, () => {
    const linking = buildLinking({ endTime: WIDE_END });

    const geometry = getLinkingGeometry(TC_CONTEXT, linking, Y_CENTER);

    expect(geometry).toEqual({
      gap: { x1: START, x2: WIDE_END },
      capsule: { x1: START, x2: WIDE_END },
      highlighted: false,
      symbol: undefined,
    });
  });

  it(`should center a ${TIGHT_LINKING_WIDTH}px capsule and a symbol on the gap of a tight linking`, () => {
    const linking = buildLinking({ startTime: 100, endTime: 120 });

    const geometry = getLinkingGeometry(TC_CONTEXT, linking, Y_CENTER);

    expect(geometry).toEqual({
      gap: { x1: 100, x2: 120 },
      capsule: { x1: 110 - TIGHT_LINKING_WIDTH / 2, x2: 110 + TIGHT_LINKING_WIDTH / 2 },
      highlighted: false,
      symbol: { x: 102, y: 66.5, size: 16 },
    });
  });

  it.each([
    { width: `${TIGHT_LINKING_WIDTH}px wide`, endTime: TIGHT_END },
    { width: '0px wide, between two occupancies that touch', endTime: START },
  ])('should take a linking $width as tight', ({ endTime }) => {
    const linking = buildLinking({ endTime });

    const { symbol } = getLinkingGeometry(TC_CONTEXT, linking, Y_CENTER);

    expect(symbol).toBeDefined();
  });

  it.each([
    {
      state: 'a hovered linking',
      linking: buildLinking({ endTime: WIDE_END, hover: true }),
      expected: true,
    },
    {
      state: 'a tight linking with a hovered occupancy',
      linking: buildLinking({ endTime: TIGHT_END, hoveredByOccupancy: true }),
      expected: true,
    },
    {
      state: 'a wide linking with a hovered occupancy',
      linking: buildLinking({ endTime: WIDE_END, hoveredByOccupancy: true }),
      expected: false,
    },
    {
      state: 'a tight linking at rest',
      linking: buildLinking({ endTime: TIGHT_END }),
      expected: false,
    },
  ])('should tell whether $state is highlighted', ({ linking, expected }) => {
    const { highlighted } = getLinkingGeometry(TC_CONTEXT, linking, Y_CENTER);

    expect(highlighted).toBe(expected);
  });
});
