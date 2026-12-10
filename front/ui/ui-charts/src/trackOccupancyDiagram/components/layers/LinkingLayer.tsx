import { useCallback, useEffect, useMemo, useState } from 'react';

import { TimeChartCanvasContext } from '../../../common/context';
import { indexToColor } from '../../../common/helpers/colors';
import { drawAliasedRect, loadSvgImage } from '../../../common/helpers/utils';
import { useDraw, usePicking } from '../../../common/hooks/useCanvas';
import type {
  DrawingFunction,
  PickingDrawingFunction,
  PickingElement,
  TimeChartContextType,
} from '../../../common/types';
import {
  CANVAS_PADDING,
  OCCUPANCY_ZONE_HEIGHT,
  OCCUPANCY_ZONE_Y_START,
  TRACK_HEIGHT_CONTAINER,
} from '../../lib/consts';
import type { Linking, LinkingPickingElement, Track } from '../../lib/types';
import { drawLinking, getLinkingGeometry } from '../helpers/drawElements/drawLinkings';
import { getOccupancyZonesY } from '../helpers/drawElements/drawOccupancyZones';

const PICKING_MARGIN = 6;

export function isLinkingPickingElement(element: PickingElement): element is LinkingPickingElement {
  return element.type === 'linking';
}

const LinkingLayer = ({
  tracks,
  linkings,
  top,
  topPadding,
  symbolIconUrl,
}: {
  tracks: Track[];
  linkings: Linking[];
  top: number;
  topPadding: number;
  symbolIconUrl?: string;
}) => {
  const [symbolIcon, setSymbolIcon] = useState<HTMLImageElement>();
  useEffect(() => {
    if (symbolIconUrl) void loadSvgImage(symbolIconUrl).then(setSymbolIcon);
  }, [symbolIconUrl]);

  const linkingsToDraw = useMemo(() => {
    const trackIndexById = new Map(tracks.map((track, index) => [track.id, index]));

    return linkings.map((linking) => {
      const trackIndex = trackIndexById.get(linking.trackId);
      if (trackIndex === undefined) {
        throw new Error(`Linking "${linking.id}" references unknown track "${linking.trackId}"`);
      }
      const yOffset =
        topPadding + CANVAS_PADDING + trackIndex * TRACK_HEIGHT_CONTAINER + OCCUPANCY_ZONE_Y_START;
      return { linking, yOffset };
    });
  }, [linkings, topPadding, tracks]);

  const drawingFunction = useCallback<DrawingFunction<TimeChartContextType>>(
    (ctx, tcContext) => {
      linkingsToDraw.forEach(({ linking, yOffset }) => {
        drawLinking(ctx, tcContext, { linking, top, yOffset, symbolIcon });
      });
    },
    [top, linkingsToDraw, symbolIcon]
  );

  const pickingFunction = useCallback<PickingDrawingFunction<TimeChartContextType>>(
    (imageData, { registerPickingElement, getTimePixel }, scalingRatio) => {
      linkingsToDraw.forEach(({ linking, yOffset }) => {
        const y = getOccupancyZonesY(top) + yOffset;
        const { gap, capsule, highlighted, symbol } = getLinkingGeometry(
          { getTimePixel },
          linking,
          y + OCCUPANCY_ZONE_HEIGHT / 2
        );
        const { x1, x2 } = highlighted ? capsule : gap;

        const pickingElement: LinkingPickingElement = {
          type: 'linking',
          linkingId: linking.id,
        };
        const pickingIndex = registerPickingElement(pickingElement);
        const color = indexToColor(pickingIndex);

        drawAliasedRect(
          imageData,
          { x: x1 - PICKING_MARGIN, y: y - PICKING_MARGIN },
          x2 - x1 + 2 * PICKING_MARGIN,
          OCCUPANCY_ZONE_HEIGHT + 2 * PICKING_MARGIN,
          color,
          scalingRatio
        );
        if (symbol && symbolIcon) {
          drawAliasedRect(imageData, symbol, symbol.size, symbol.size, color, scalingRatio);
        }
      });
    },
    [top, linkingsToDraw, symbolIcon]
  );

  usePicking(TimeChartCanvasContext, 'paths', pickingFunction);
  useDraw(TimeChartCanvasContext, 'paths', drawingFunction);

  return null;
};

export default LinkingLayer;
