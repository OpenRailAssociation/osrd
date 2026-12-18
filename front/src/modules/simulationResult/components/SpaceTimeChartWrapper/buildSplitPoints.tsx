import {
  BASE_WAYPOINT_HEIGHT,
  DEFAULT_THEME,
  TRACK_HEIGHT_CONTAINER,
  TrackOccupancyCanvas,
  TrackOccupancyManchette,
  WaypointComponent,
  isBrokenLinkingPickingElement,
  isLinkingPickingElement,
  isOccupancyPickingElement,
  type PickingElement,
  type SplitPoint,
  type OccupancyZone,
} from '@osrd-project/ui-charts';
import { keyBy, sortBy } from 'lodash';

import type { CategoryColors } from 'applications/operationalStudies/types';
import linkingIcon from 'assets/pictures/linking.svg';
import trashIcon from 'assets/pictures/trash-white.svg';
import { Spinner } from 'common/Loaders';
import getPathStyleV2 from 'modules/simulationResult/helpers/getPathStyleV2';
import type { TimeRange } from 'modules/simulationResult/helpers/getTrainScheduleRepeatOffsets';
import type { CurveStyleInput } from 'modules/simulationResult/types';
import type { TrainId } from 'reducers/osrdconf/types';
import type { SelectedTrain } from 'reducers/simulationResults/types';
import type { Duration } from 'utils/duration';
import { extractTrainScheduleIdFromOccurrenceId, isOccurrenceId } from 'utils/trainId';

import type { PanelSelectionMode } from './CurveSelectionSidePanel';
import buildWaypointLinkings, { type ExistingLinking } from './helpers/linkings';
import {
  type MovableOccupancyZone,
  type DeployedWaypoint,
  parseOccupancyZonePathId,
  repeatOccupancyZonesInRange,
} from './helpers/zones';

type Path = {
  id: string;
  label: string;
  points: { time: number; position: number }[];
  colors: CategoryColors;
  isSimulated?: boolean;
};

type BuildSplitPointsProps = {
  occupancyZonesLayers: DeployedWaypoint[] | undefined;
  paths: Path[];
  activeWaypointRef?: React.RefObject<HTMLDivElement | null>;
  selectedTrain?: SelectedTrain;
  selectedWaypointId?: string;
  panelMode?: PanelSelectionMode;
  onCloseOccupancyLayer?: (waypointId: string) => void;
  handleWaypointClick?: (waypointId: string) => void;
  activeWaypointId?: string;
  hoveredTrainIdForChart?: TrainId;
  curveHover?: CurveStyleInput['hover'];
  isDraggingOccupancyZoneId?: (waypointId: string, trainId: TrainId) => boolean;
  activeTrackId?: string;
  onTrackDragOver?: (trackId: string | undefined) => void;
  linkings?: {
    existing: ExistingLinking[];
    hovered?: PickingElement;
    showSuggestions: boolean;
  };
  repeatTimeRange?: TimeRange;
  hourlyTimetableDuration?: Duration;
};

export function buildSplitPoints({
  occupancyZonesLayers,
  paths,
  activeWaypointRef,
  selectedTrain,
  selectedWaypointId,
  panelMode,
  onCloseOccupancyLayer,
  handleWaypointClick,
  activeWaypointId,
  hoveredTrainIdForChart,
  curveHover,
  isDraggingOccupancyZoneId,
  activeTrackId,
  onTrackDragOver,
  linkings,
  repeatTimeRange,
  hourlyTimetableDuration,
}: BuildSplitPointsProps): SplitPoint[] {
  if (!occupancyZonesLayers?.length) return [];

  const pathsById = keyBy(paths, ({ id }) => id);

  const { hovered } = linkings ?? {};
  const hoveredLinkingId =
    hovered && isLinkingPickingElement(hovered) ? hovered.linkingId : undefined;
  const hoveredBadge = hovered && isBrokenLinkingPickingElement(hovered) ? hovered : undefined;
  const hoveredZone =
    hovered && isOccupancyPickingElement(hovered)
      ? parseOccupancyZonePathId(hovered.pathId)
      : undefined;

  const countZonesByTrainScheduleId = (zones: MovableOccupancyZone[] = []) => {
    const counts = new Map<TrainId, Map<string, number>>();
    for (const zone of zones) {
      if (isOccurrenceId(zone.trainId)) {
        const trainScheduleId = extractTrainScheduleIdFromOccurrenceId(zone.trainId);
        const trainScheduleIdCounts = counts.get(trainScheduleId) ?? new Map();
        trainScheduleIdCounts.set(zone.trackId, (trainScheduleIdCounts.get(zone.trackId) ?? 0) + 1);
        counts.set(trainScheduleId, trainScheduleIdCounts);
      }
    }
    return counts;
  };

  return sortBy(
    occupancyZonesLayers,
    ({ operationalPointPosition }) => operationalPointPosition
  ).map(
    ({
      waypointId,
      operationalPointName,
      operationalPointPosition,
      zones,
      possibleLinkings,
      tracks,
      loading,
    }) => {
      const baseZones = zones ?? [];
      const zonesCountByTrainScheduleId = countZonesByTrainScheduleId(baseZones);

      // A 'tod' selection only stays 'active' on the TOD waypoint it was made from.
      const waypointEffectiveSelection: SelectedTrain | undefined =
        selectedTrain?.by === 'tod' && selectedWaypointId !== waypointId
          ? { ...selectedTrain, by: 'std' }
          : selectedTrain;

      let occupancyZones: (OccupancyZone & MovableOccupancyZone)[] = baseZones.flatMap((zone) => {
        const isHovered = hoveredTrainIdForChart === zone.trainId;
        let totalOccurrencesOnTrack = 0;
        if (isOccurrenceId(zone.trainId)) {
          const trainScheduleId = extractTrainScheduleIdFromOccurrenceId(zone.trainId);
          totalOccurrencesOnTrack =
            zonesCountByTrainScheduleId.get(trainScheduleId)?.get(zone.trackId) ?? 0;
        }

        const path = pathsById[zone.trainId];
        // No matching curve on the STD (e.g. a disabled occurrence): skip this zone instead of
        // showing it in the TOD without a curveStyle.
        if (!path) return [];

        const curveStyle = getPathStyleV2(
          {
            chart: 'tod',
            train: isOccurrenceId(zone.trainId)
              ? { id: zone.trainId, relevantExceptionTypes: zone.exceptionTypes }
              : { id: zone.trainId },
            selection: waypointEffectiveSelection,
            panelMode,
            hover: curveHover,
          },
          { colors: path.colors, isSimulated: path.isSimulated }
        );

        return [
          {
            ...zone,
            trailingText:
              isHovered && totalOccurrencesOnTrack > 1
                ? `+${Math.max(0, totalOccurrencesOnTrack - 1)}`
                : undefined,
            curveStyle,
          },
        ];
      });

      if (repeatTimeRange) {
        // A linking is built from its two zones. Repeat one pattern further than the chart on each
        // side, so that a linking with one zone off screen is still drawn up to the edge.
        // No linking is longer than a pattern.
        const range = hourlyTimetableDuration
          ? {
              start: repeatTimeRange.start.sub(hourlyTimetableDuration),
              end: repeatTimeRange.end.add(hourlyTimetableDuration),
            }
          : repeatTimeRange;
        occupancyZones = repeatOccupancyZonesInRange(occupancyZones, range);
      }

      const { linkings: waypointLinkings, brokenLinkings } = buildWaypointLinkings({
        zones: occupancyZones,
        possibleLinkings,
        existingLinkings: linkings?.existing ?? [],
        showSuggestions: linkings?.showSuggestions ?? false,
        hourlyPatternDuration: hourlyTimetableDuration?.ms,
      });
      // A badge names the train missing at this end of the linking:
      const namedBrokenLinkings = brokenLinkings.flatMap(({ trainId, ...badge }) => {
        const path = pathsById[trainId];
        if (!path) return [];
        return [
          {
            ...badge,
            name: path.label,
            hover:
              badge.id === hoveredBadge?.brokenLinkingId &&
              badge.direction === hoveredBadge.direction,
          },
        ];
      });
      // A linking takes the colors of the train departing after it, and tells whether one of the
      // two occupancies it links is hovered:
      const coloredLinkings = waypointLinkings.flatMap(
        ({ sourceTrainId, targetTrainId, ...linking }) => {
          const path = pathsById[targetTrainId];
          if (!path) return [];
          return [
            {
              ...linking,
              colors: path.colors,
              hover: linking.id === hoveredLinkingId,
              hoveredByOccupancy:
                hoveredZone?.waypointId === waypointId &&
                (hoveredZone.trainId === sourceTrainId || hoveredZone.trainId === targetTrainId),
            },
          ];
        }
      );

      const waypoint = {
        id: waypointId,
        name: (
          <div className="d-flex flex-row align-items-center">
            {/* TODO: find a better fallback when OP isn't found in infra */}
            {operationalPointName || waypointId}
            {loading && <Spinner className="ml-2 small" spinnerClassName="spinner-border-sm" />}
          </div>
        ),
        position: operationalPointPosition,
        onClick: handleWaypointClick,
      };

      const isDraggingOccupancyZone = (zone: MovableOccupancyZone) => {
        if (!isDraggingOccupancyZoneId) {
          return false;
        }
        return isDraggingOccupancyZoneId(waypointId, zone.trainId);
      };

      return {
        id: waypointId,
        position: operationalPointPosition,
        size: (tracks?.length || 0) * TRACK_HEIGHT_CONTAINER + DEFAULT_THEME.timeCaptionsSize,
        spaceTimeChartNode: (
          <TrackOccupancyCanvas
            tracks={tracks || []}
            occupancyZones={occupancyZones.filter((zone) => !isDraggingOccupancyZone(zone))}
            draggingOccupancyZones={occupancyZones.filter(isDraggingOccupancyZone)}
            linkings={coloredLinkings}
            brokenLinkings={namedBrokenLinkings}
            linkingIconUrl={linkingIcon}
            deleteIconUrl={trashIcon}
            onClose={() => onCloseOccupancyLayer?.(waypointId)}
            onDragOver={onTrackDragOver}
            topPadding={BASE_WAYPOINT_HEIGHT}
          />
        ),
        manchetteNode: (
          <TrackOccupancyManchette tracks={tracks || []} activeTrackId={activeTrackId}>
            <WaypointComponent
              waypoint={waypoint}
              waypointRef={waypointId === activeWaypointId ? activeWaypointRef : undefined}
              isActive={waypointId === activeWaypointId}
              isMenuActive={false}
            />
          </TrackOccupancyManchette>
        ),
      };
    }
  );
}
