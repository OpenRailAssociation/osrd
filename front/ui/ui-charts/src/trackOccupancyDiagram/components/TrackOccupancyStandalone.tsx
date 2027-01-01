import React, { useMemo, useRef, useState, useCallback } from 'react';

import { KebabHorizontal } from '@osrd-project/ui-icons';

import { HOUR } from '../../common/consts';
import { TimeCaptions } from '../../common/layers/TimeCaptions';
import type { ChartEventHandlers, TimeChartContextType } from '../../common/types';
import { Manchette, useManchetteWithSpaceTimeChart, BASE_WAYPOINT_HEIGHT } from '../../manchette';
import { DEFAULT_THEME, SpaceTimeChart, type SpaceTimeChartProps } from '../../spaceTimeChart';
import useEdgePan from '../hooks/useEdgePan';
import { TRACK_HEIGHT_CONTAINER } from '../lib/consts';
import type { BrokenLinking, Linking, OccupancyZone, Track } from '../lib/types';
import { isBrokenLinkingPickingElement } from './layers/BrokenLinkingLayer';
import { isOccupancyPickingElement } from './layers/OccupancyZonesLayer';
import TrackOccupancyCanvas from './TrackOccupancyCanvas';
import TrackOccupancyManchette from './TrackOccupancyManchette';

const TrackOccupancyStandalone = ({
  tracks,
  occupancyZones,
  draggingOccupancyZones,
  linkings,
  brokenLinkings,
  linkingIconUrl,
  deleteIconUrl,
  onDeleteBrokenLinking,
  selectedPathId,
  onSelectedPathIdChange,
  onHoveredChildUpdate,
  onDragOver,
  height = TRACK_HEIGHT_CONTAINER * tracks.length + DEFAULT_THEME.timeCaptionsSize,
}: {
  tracks: Track[];
  occupancyZones: OccupancyZone[];
  draggingOccupancyZones?: OccupancyZone[];
  linkings?: Linking[];
  brokenLinkings?: BrokenLinking[];
  linkingIconUrl?: string;
  deleteIconUrl?: string;
  onDeleteBrokenLinking?: (brokenLinkingId: string) => void;
  selectedPathId?: string;
  onSelectedPathIdChange?: (selectedPathId?: string) => void;
  onHoveredChildUpdate?: ChartEventHandlers<TimeChartContextType>['onHoveredChildUpdate'];
  onDragOver?: (trackId: string | undefined) => void;
  height?: number;
}) => {
  const manchetteWithSpaceTimeChartRef = useRef<HTMLDivElement>(null);
  const spaceTimeChartRef = useRef<HTMLDivElement>(null);
  const defaultTimeOrigin = useMemo(() => {
    // TODO: fix this lint
    /* eslint-disable-next-line react/purity */
    const minTime = Math.min(...(occupancyZones.map((zone) => zone.startTime) || Date.now()));
    // Take first round hour before minTime:
    return Math.floor(minTime / HOUR) * HOUR;
  }, [occupancyZones]);
  const [highlightedTrackId, setHighlightedTrackId] = useState<string>();

  const handleDragOver = useCallback(
    (trackId: string | undefined) => {
      setHighlightedTrackId(trackId);
      onDragOver?.(trackId);
    },
    [onDragOver]
  );

  // To make SpaceTimeChart and Manchette work, we have to provide them some dummy data:
  const waypoints = useMemo(
    () => [
      {
        id: 'FAKE_WAYPOINT_1',
        position: 0,
      },
    ],
    []
  );
  const splitPoints = useMemo(
    () => [
      {
        id: 'ACTUAL_TRACK_OCCUPANCY_DIAGRAM',
        position: 0,
        size: Math.max(
          height,
          tracks.length * TRACK_HEIGHT_CONTAINER + DEFAULT_THEME.timeCaptionsSize
        ),
        spaceTimeChartNode: (
          <TrackOccupancyCanvas
            tracks={tracks}
            topPadding={BASE_WAYPOINT_HEIGHT * 1.5}
            occupancyZones={occupancyZones}
            draggingOccupancyZones={draggingOccupancyZones}
            linkings={linkings}
            brokenLinkings={brokenLinkings}
            linkingIconUrl={linkingIconUrl}
            deleteIconUrl={deleteIconUrl}
            onDragOver={handleDragOver}
            hideBorders
          />
        ),
        manchetteNode: (
          <TrackOccupancyManchette tracks={tracks} activeTrackId={highlightedTrackId} />
        ),
      },
    ],
    [
      height,
      tracks,
      occupancyZones,
      draggingOccupancyZones,
      linkings,
      brokenLinkings,
      linkingIconUrl,
      deleteIconUrl,
      highlightedTrackId,
      handleDragOver,
    ]
  );

  /**
   * We now use useManchetteWithSpaceTimeChart, to get proper pan along the time (and space axis if
   * the container is smaller than the contents):
   */
  const { manchetteProps, spaceTimeChartProps, handleScroll, pan } = useManchetteWithSpaceTimeChart(
    {
      waypoints,
      manchetteWithSpaceTimeChartRef,
      height,
      spaceTimeChartRef,
      splitPoints,
      defaultTimeOrigin,
      verticalPadding: 0,
      options: {
        displayTimeCaptions: true,
        enableTimePan: true,
        enableSpacePan: true,
        enableTimeZoom: false,
      },
    }
  );

  const isDragging = Boolean(draggingOccupancyZones?.length);

  const { onMouseMove } = useEdgePan({
    enableY: isDragging,
    hideTimeCaptions: spaceTimeChartProps.hideTimeCaptions,
    themeTimeCaptionsSize: spaceTimeChartProps.theme?.timeCaptionsSize,
    pan,
  });

  const handleClick = useCallback<NonNullable<SpaceTimeChartProps['onClick']>>(
    ({ hoveredItem }) => {
      if (hoveredItem?.element && isBrokenLinkingPickingElement(hoveredItem.element)) {
        onDeleteBrokenLinking?.(hoveredItem.element.brokenLinkingId);
        return;
      }
      if (onSelectedPathIdChange) {
        if (hoveredItem?.layer && isOccupancyPickingElement(hoveredItem.element)) {
          const newId = hoveredItem.element.pathId;
          onSelectedPathIdChange(newId === selectedPathId ? undefined : newId);
        } else {
          onSelectedPathIdChange(undefined);
        }
      }
    },
    [onDeleteBrokenLinking, onSelectedPathIdChange, selectedPathId]
  );

  return (
    <div className="track-occupancy-standalone flex flex-col">
      <div className="bg-ambientB-5 flex flex-col justify-center main-container-header grow-0 shrink-0">
        {/* TODO: Bind actions? */}
        <KebabHorizontal />
      </div>
      <div className="ui-manchette-space-time-chart-wrapper" style={{ maxHeight: height }}>
        <div
          ref={manchetteWithSpaceTimeChartRef}
          className="manchette flex h-100"
          onScroll={handleScroll}
          style={{ height, cursor: isDragging ? 'ns-resize' : undefined }}
        >
          <Manchette {...manchetteProps} />
          <div className="space-time-chart-container w-full sticky" ref={spaceTimeChartRef}>
            <SpaceTimeChart
              className="inset-0 absolute h-full"
              {...spaceTimeChartProps}
              hideGrid={true}
              onClick={onSelectedPathIdChange || onDeleteBrokenLinking ? handleClick : undefined}
              onPan={isDragging ? undefined : spaceTimeChartProps.onPan}
              onMouseMove={onMouseMove}
              onHoveredChildUpdate={onHoveredChildUpdate}
            >
              <TimeCaptions />
            </SpaceTimeChart>
          </div>
        </div>
      </div>
    </div>
  );
};

export default TrackOccupancyStandalone;
