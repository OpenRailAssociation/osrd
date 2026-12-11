import { useCallback, useEffect, useRef, useState } from 'react';

import { getEventPosition } from '../helpers/utils';
import { type MouseState } from '../types';

/**
 * This hook handles SpaceTimeChart mouse tracking.
 * It is an internal hook, and should only be used inside SpaceTimeChart.
 */
export function useMouseTracking(dom: HTMLElement | null) {
  const [mouseState, setMouseState] = useState<MouseState>({
    isHover: false,
    position: { x: NaN, y: NaN },
  });

  const isMouseDown = useRef(false); // whether the user pressed `dom` and is still pressing the mouse button
  const wasHover = useRef(false); // whether the last mousemove event was in `dom`

  // Generate event handlers:
  const downHandler = useCallback(
    (e: MouseEvent) => {
      if (!dom) return;

      isMouseDown.current = true;
      setMouseState((state) => ({
        ...state,
        down: { ctrl: e.ctrlKey, shift: e.shiftKey },
      }));
    },
    [dom]
  );
  const upHandler = useCallback(() => {
    if (!dom) return;

    isMouseDown.current = false;
    setMouseState((state) => ({ ...state, down: undefined }));
  }, [dom]);
  const moveHandler = useCallback(
    (event: MouseEvent) => {
      if (!dom) return;

      const position = getEventPosition(event, dom);
      const { x, y } = position;
      const width = dom.offsetWidth;
      const height = dom.offsetHeight;
      const isHover = x >= 0 && x <= width && y >= 0 && y <= height;

      // To prevent spurious component updates, only call setMouseState for relevant mouse moves:
      // - when the user pressed the element and is still pressing the mouse button
      // - when the mouse is over the element
      // - when the mouse just left the element (isHover is false but wasHover is true)
      if (!(isMouseDown.current || isHover || wasHover.current)) return;

      wasHover.current = isHover;

      setMouseState((state) => ({
        ...state,
        position,
        isHover,
      }));
    },
    [dom]
  );

  // Bind event handlers:
  useEffect(() => {
    if (!dom) return;
    dom.addEventListener('mousedown', downHandler);
    return () => {
      dom.removeEventListener('mousedown', downHandler);
    };
  }, [dom, downHandler]);
  useEffect(() => {
    document.addEventListener('mouseup', upHandler);
    return () => {
      document.removeEventListener('mouseup', upHandler);
    };
  }, [upHandler]);
  useEffect(() => {
    document.addEventListener('mousemove', moveHandler);
    return () => {
      document.removeEventListener('mousemove', moveHandler);
    };
  }, [moveHandler]);

  return mouseState;
}
