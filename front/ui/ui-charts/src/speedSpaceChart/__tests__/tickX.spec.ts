import { describe, expect, it, vi } from 'vitest';

import { drawTickX } from '../components/helpers/drawElements/tickX';
import type { DrawFunctionParams, Store } from '../types';

describe('drawTickX', () => {
  it('does not throw when there are no speeds to draw', () => {
    const ctx = {
      save: vi.fn(),
      restore: vi.fn(),
      translate: vi.fn(),
      beginPath: vi.fn(),
      closePath: vi.fn(),
      moveTo: vi.fn(),
      lineTo: vi.fn(),
      stroke: vi.fn(),
      clearRect: vi.fn(),
      fillText: vi.fn(),
      measureText: vi.fn(() => ({ width: 10 })),
    } as unknown as CanvasRenderingContext2D;
    const store = {
      speeds: [],
      ratioX: 1,
      leftOffset: 0,
      cursor: { x: null, y: null },
    } as unknown as Store;

    expect(() =>
      drawTickX({ ctx, width: 800, height: 400, store } as DrawFunctionParams)
    ).not.toThrow();
  });
});
