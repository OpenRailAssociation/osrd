import React, { useContext, useMemo, useEffect } from 'react';

import { X } from '@osrd-project/ui-icons';

import { MouseContext } from '../../common';
import { EmbeddedPositionContext } from '../../common/context';
import { BASE_WAYPOINT_HEIGHT } from '../../manchette';
import { CANVAS_PADDING, TRACK_HEIGHT_CONTAINER } from '../lib/consts';
import type { BrokenLinking, Linking, OccupancyZone, Track } from '../lib/types';
import BrokenLinkingLayer from './layers/BrokenLinkingLayer';
import DraggingOccupancyZonesLayer from './layers/DraggingOccupancyZonesLayer';
import LinkingLayer from './layers/LinkingLayer';
import OccupancyZonesLayer from './layers/OccupancyZonesLayer';
import TracksLayer from './layers/TracksLayer';

/** Distance in pixels to snap to a track while dragging an occupancy zone */
const DROP_SNAP_DISTANCE = 16;

const CloseButton = ({ top, onClose }: { top: number; onClose: () => void }) => (
  <button
    data-testid="close-track-occupancy-panel"
    className="close-track-occupancy-panel"
    // This button is nested inside the chart, which has its own click listener. We use
    // 'stopPropagation' because that listener would otherwise fire first and deselect the
    // train before onClose runs.
    onClickCapture={(e) => {
      e.stopPropagation();
      onClose();
    }}
    style={{ top }}
  >
    <span>
      <X />
    </span>
  </button>
);

const TrackOccupancyCanvas = ({
  top: explicitTop,
  height: explicitHeight,
  tracks,
  occupancyZones,
  draggingOccupancyZones,
  linkings,
  brokenLinkings,
  linkingIconUrl,
  deleteIconUrl,
  onClose,
  onDragOver,
  topPadding = 0,
  hideBorders = false,
}: {
  top?: number;
  height?: number;
  tracks: Track[];
  occupancyZones: OccupancyZone[];
  draggingOccupancyZones?: OccupancyZone[];
  linkings?: Linking[];
  brokenLinkings?: BrokenLinking[];
  linkingIconUrl?: string;
  deleteIconUrl?: string;
  onClose?: () => void;
  onDragOver?: (trackId: string | undefined) => void;
  topPadding?: number;
  hideBorders?: boolean;
}) => {
  const { top: implicitTop, height: implicitHeight } = useContext(EmbeddedPositionContext) ?? {};
  const top = explicitTop ?? implicitTop ?? 0;
  const height =
    explicitHeight ??
    implicitHeight ??
    tracks.length * TRACK_HEIGHT_CONTAINER + BASE_WAYPOINT_HEIGHT;
  const mouseContext = useContext(MouseContext);

  const highlightedTrackId = useMemo(() => {
    if (!draggingOccupancyZones?.length) {
      return undefined;
    }
    if (isNaN(mouseContext.position.y)) {
      return undefined; // mouse is outside of the canvas
    }
    // Vertical position relative to the middle of the first track
    const y =
      mouseContext.position.y - top - topPadding - CANVAS_PADDING - TRACK_HEIGHT_CONTAINER / 2;
    // Each track is vertically centered in a container with a fixed height, we
    // can divide by that height to find the closest track index
    const index = Math.round(y / TRACK_HEIGHT_CONTAINER);
    // If the mouse is close enough to a track, snap to that track
    if (
      index < 0 ||
      index >= tracks.length ||
      Math.abs(y - index * TRACK_HEIGHT_CONTAINER) > DROP_SNAP_DISTANCE
    ) {
      return undefined;
    }
    const track = tracks[index];
    return track.disabled ? undefined : track.id;
  }, [mouseContext.position.y, draggingOccupancyZones, tracks, top, topPadding]);

  useEffect(() => {
    if (onDragOver) onDragOver(highlightedTrackId);
  }, [onDragOver, highlightedTrackId]);

  return (
    <>
      <TracksLayer
        top={top}
        height={height}
        tracks={tracks}
        topPadding={topPadding}
        drawBorders={!hideBorders}
        highlightedTrackId={highlightedTrackId}
        showTicks={!draggingOccupancyZones?.length}
      />
      <OccupancyZonesLayer
        tracks={tracks}
        top={top}
        height={height}
        topPadding={topPadding}
        occupancyZones={occupancyZones}
      />
      {linkings && (
        <LinkingLayer
          tracks={tracks}
          linkings={linkings}
          top={top}
          topPadding={topPadding}
          symbolIconUrl={linkingIconUrl}
        />
      )}
      {draggingOccupancyZones && (
        <DraggingOccupancyZonesLayer occupancyZones={draggingOccupancyZones} />
      )}
      {brokenLinkings && (
        <BrokenLinkingLayer
          tracks={tracks}
          brokenLinkings={brokenLinkings}
          top={top}
          topPadding={topPadding}
          deleteIconUrl={deleteIconUrl}
        />
      )}
      {onClose && <CloseButton top={top} onClose={onClose} />}
    </>
  );
};

export default TrackOccupancyCanvas;
