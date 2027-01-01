import { useMemo, useRef, useState, useCallback, useEffect } from 'react';

import {
  type Conflict,
  type HoveredItem,
  type SpaceTimeChartProps,
  useManchetteWithSpaceTimeChart,
  useEdgePan,
  ZoomRect,
  ConflictLayer,
  PathLayer,
  SpaceTimeChart,
  WorkScheduleLayer,
  OccupancyBlockLayer,
  Manchette,
  type SplitPoint,
  isSegmentPickingElement,
  isPointPickingElement,
  isInteractiveWaypoint,
  isOccupancyPickingElement,
  isBrokenLinkingPickingElement,
  isLinkingPickingElement,
  DEFAULT_ZOOM_MS_PER_PX,
  timeScaleToZoomValue,
  PeriodicMarker,
  TrainInfoBar,
} from '@osrd-project/ui-charts';
import { Slider } from '@osrd-project/ui-core';
import cx from 'classnames';
import { createPortal } from 'react-dom';
import { useTranslation } from 'react-i18next';
import { useSelector } from 'react-redux';

import { useScenarioContext } from 'applications/operationalStudies/hooks/useScenarioContext';
import upward from 'assets/pictures/workSchedules/ScheduledMaintenanceUp.svg';
import { type PostWorkSchedulesProjectPathApiResponse } from 'common/api/osrdEditoastApi';
import { useSubCategoryContext } from 'common/SubCategoryContext';
import { configureHandlePan } from 'modules/simulationResult/components/SpaceTimeChartWrapper/helpers/configureHandlePan';
import getPathStyleV2 from 'modules/simulationResult/helpers/getPathStyleV2';
import repeatConflictsInRange from 'modules/simulationResult/helpers/repeatConflictsInRange';
import type {
  CurveStyleExceptionType,
  CurveStyleInput,
  ProjectionWaypoint,
  TrainSpaceTimeData,
  WaypointsPanelData,
  DraggingState,
} from 'modules/simulationResult/types';
import {
  findTrainScheduleAndException,
  getFirstActiveOccurrenceId,
  isPacedTrainWithDetails,
} from 'modules/trainSchedule/helpers/pacedTrain';
import type { TrainScheduleWithDetails } from 'modules/trainSchedule/types';
import type { OccurrenceId, TrainId } from 'reducers/osrdconf/types';
import { updateSelectedTrain } from 'reducers/simulationResults';
import {
  getHoveredTrainId,
  getIsSimulationEnabled,
  getSelectedTrain,
} from 'reducers/simulationResults/selectors';
import type { SelectionSource } from 'reducers/simulationResults/types';
import { useAppDispatch } from 'store';
import { Duration, startTimeToMs, type StartTime } from 'utils/duration';
import { usePrevious } from 'utils/hooks/state';
import {
  extractEditoastIdFromTrainScheduleId,
  extractExceptionIdFromOccurrenceId,
  extractOccurrenceIndexFromOccurrenceId,
  extractTrainScheduleIdFromOccurrenceId,
  extractTrainScheduleIdFromTrainId,
  formatTrainScheduleIdToIndexedOccurrenceId,
  isAddedExceptionId,
  isOccurrenceId,
  isTrainScheduleId,
  isTrainId,
} from 'utils/trainId';
import { mapBy } from 'utils/types';

import { buildSplitPoints } from './buildSplitPoints';
import CurveSelectionSidePanel, {
  PANEL_SELECTION_MODES,
  type PanelSelectionMode,
} from './CurveSelectionSidePanel';
import canDragHoveredTrain from './helpers/canDragHoveredTrain';
import cutSpaceTimeCurves from './helpers/cutSpaceTimeCurves';
import formatSpaceTimeCurves from './helpers/formatSpaceTimeCurves';
import getPanelOccurrenceCounts, {
  getTodOccurrenceCounts,
} from './helpers/getPanelOccurrenceCounts';
import getTrainExceptionTypes from './helpers/getTrainExceptionTypes';
import type { ExistingLinking } from './helpers/linkings';
import makeProjectedTrains from './helpers/makeProjectedTrains';
import { extractLocalTrackName } from './helpers/sortTracks';
import { getOccupancyBlocks, isTrainSelected, splitOccupancyBlocks } from './helpers/utils';
import {
  parseOccupancyZonePathId,
  formatOccupancyZonePathId,
  type MovableOccupancyZone,
  type DeployedWaypoint,
  type OccupancyZoneReference,
} from './helpers/zones';
import ProjectionLoadingMessage from './ProjectionLoadingMessage';
import SettingsPanel from './SettingsPanel';
import SpaceTimeChartToolbar from './SpaceTimeChartToolbar';
import TimeRangeObserver from './TimeRangeObserver';
import useLinkingMode from './useLinkingMode';
import useWaypointMenu from './useWaypointMenu';
import WaypointsPanel from './WaypointsPanel';

type SpaceTimeChartWrapperBaseProps = {
  operationalPoints: ProjectionWaypoint[];
  trainScheduleProjections: TrainSpaceTimeData[];
  conflicts?: Conflict[];
  workSchedules?: PostWorkSchedulesProjectPathApiResponse;
  trackOccupancyDiagramsData?: DeployedWaypoint[];
  linkings?: ExistingLinking[];
  onCreateLinking?: (source: TrainId, target: TrainId) => void;
  onDeleteLinking?: (linkingId: number) => void;
  onCloseOccupancyLayer?: (waypointId: string) => void;
  projectionLoaderData: {
    totalTrains: number;
    allTrainsProjected: boolean;
  };
  handleTrainDrag?: ({
    draggedTrainId,
    newDepartureTime,
    initialDepartureTime,
    stopPanning,
    panelSelectionMode,
  }: {
    draggedTrainId: TrainId;
    initialDepartureTime: StartTime;
    newDepartureTime: StartTime;
    stopPanning: boolean;
    panelSelectionMode: PanelSelectionMode;
  }) => Promise<void>;
  height?: number;
  onOccupancyZoneDrop?: (
    waypointId: string,
    trainId: TrainId,
    zone: MovableOccupancyZone,
    localTrackName: string | null,
    panelSelectionMode: PanelSelectionMode
  ) => void;
  selectedProjectionId: TrainId;
  trainSchedulesWithDetails?: TrainScheduleWithDetails[];
  pathfindingHasFailed?: boolean;
  /**
   * Duration of the hourly timetable pattern; when set, the time axis renders
   * in hourly pattern mode (signed integer hours around 0). `undefined` for
   * calendar scenarios.
   */
  hourlyTimetableDuration?: Duration;
};

type SpaceTimeChartWrapperProps = SpaceTimeChartWrapperBaseProps &
  (
    | {
        waypointsPanelData: WaypointsPanelData;
        waypointsPanelIsOpen: boolean;
        setWaypointsPanelIsOpen: (waypointsModalOpen: boolean) => void;
      }
    | {
        waypointsPanelData?: undefined;
        waypointsPanelIsOpen?: undefined;
        setWaypointsPanelIsOpen?: undefined;
      }
  );

export const MANCHETTE_WITH_SPACE_TIME_CHART_DEFAULT_HEIGHT = 561;
const NO_CONFLICTS: Conflict[] = [];

/**
 * Builds the hover input for the curve-style helper: the hovered train, the
 * chart it is hovered from (STD wins over TOD, which wins over the train
 * list hover) and its exception types.
 */
const buildCurveStyleHover = (
  hoveredItem: HoveredItem | null,
  hoveredTrainIdFromTimetable: TrainId | undefined,
  trainSchedulesWithDetailsById: Map<number, TrainScheduleWithDetails>
): CurveStyleInput['hover'] => {
  let trainId: TrainId | undefined;
  let from: SelectionSource | undefined;

  if (
    hoveredItem &&
    (isSegmentPickingElement(hoveredItem.element) || isPointPickingElement(hoveredItem.element))
  ) {
    trainId = hoveredItem.element.pathId as TrainId;
    from = 'std';
  } else if (hoveredItem && isOccupancyPickingElement(hoveredItem.element)) {
    ({ trainId } = parseOccupancyZonePathId(hoveredItem.element.pathId));
    from = 'tod';
  } else if (hoveredTrainIdFromTimetable) {
    trainId = hoveredTrainIdFromTimetable;
    from = 'timetable';
  }

  if (!trainId || !from) return undefined;
  return {
    trainId,
    from,
    relevantExceptionTypes: getTrainExceptionTypes(trainSchedulesWithDetailsById, trainId),
  };
};
function formatDragOffset(ms: number): string {
  const sign = ms >= 0 ? '+' : '-';
  const minutes = Math.round(Math.abs(ms) / 60_000);
  return `${sign} ${minutes} min`;
}

// Format a duration as `Xh YYmin` (e.g. `1h 00min`).
function formatHourlyDuration(duration: Duration): string {
  const totalMinutes = Math.round(duration.total('minute'));
  return `${Math.floor(totalMinutes / 60)}h ${(totalMinutes % 60).toString().padStart(2, '0')}min`;
}

const SpaceTimeChartWrapper = ({
  operationalPoints,
  trainScheduleProjections,
  waypointsPanelData,
  conflicts = NO_CONFLICTS,
  workSchedules,
  trackOccupancyDiagramsData,
  linkings,
  onCreateLinking,
  onDeleteLinking,
  onCloseOccupancyLayer,
  projectionLoaderData: { totalTrains, allTrainsProjected },
  height = MANCHETTE_WITH_SPACE_TIME_CHART_DEFAULT_HEIGHT,
  handleTrainDrag,
  onOccupancyZoneDrop,
  selectedProjectionId,
  trainSchedulesWithDetails,
  waypointsPanelIsOpen,
  setWaypointsPanelIsOpen,
  pathfindingHasFailed = false,
  hourlyTimetableDuration,
}: SpaceTimeChartWrapperProps) => {
  const { t } = useTranslation('operational-studies');
  const dispatch = useAppDispatch();
  const hoveredTrainId = useSelector(getHoveredTrainId);
  const isSimulationEnabled = useSelector(getIsSimulationEnabled);
  const { timetableType } = useScenarioContext();
  const selection = useSelector(getSelectedTrain);
  const { id: selectedTrainId, by: selectedTrainBy } = selection ?? {};

  const wrapperRef = useRef<HTMLDivElement>(null);
  const manchetteWithSpaceTimeChartRef = useRef<HTMLDivElement>(null);
  const activeWaypointRef = useRef<HTMLDivElement>(null);

  const [hoveredItem, setHoveredItem] = useState<null | HoveredItem>(null);
  const [draggingState, setDraggingState] = useState<DraggingState>();
  const [draggingOccupancyZoneRef, setDraggingOccupancyZoneRef] =
    useState<OccupancyZoneReference | null>(null);
  const [dragOverTrackId, setDragOverTrackId] = useState<string | undefined>();
  const [dragOffsetMs, setDragOffsetMs] = useState<number | null>(null);
  const [mousePosition, setMousePosition] = useState({ x: 0, y: 0 });
  const [chartTimeRange, setChartTimeRange] = useState<{ start: number; end: number }>();

  // Update a ref on every render to use it in the callback below.
  const draggingStateRef = useRef<DraggingState | undefined>(draggingState);
  draggingStateRef.current = draggingState;
  useEffect(() => {
    const handleMouseMove = (e: MouseEvent) => {
      if (!draggingStateRef.current) return;
      setMousePosition({ x: e.clientX, y: e.clientY + 15 });
    };
    document.addEventListener('mousemove', handleMouseMove);
    return () => document.removeEventListener('mousemove', handleMouseMove);
  }, []);

  const hasDeployedWaypoint = !!trackOccupancyDiagramsData?.length;
  const { linkingMode, toggleLinkingMode, handleLinkingClick } = useLinkingMode({
    hasDeployedWaypoint,
    onCreateLinking,
    onDeleteLinking,
  });

  const [panelSelectionMode, setPanelSelectionMode] = useState<PanelSelectionMode>('compliant');
  const [lastClickedOccurrenceId, setLastClickedOccurrenceId] = useState<OccurrenceId>();
  // The TOD waypoint the current 'tod' selection was made from.
  const [selectedTrainWaypointId, setSelectedTrainWaypointId] = useState<string>();

  const translations = { linearMode: t('main.linearMode') };

  const isTrainScheduleValid = useMemo(() => {
    const selectedTrainScheduleId = extractEditoastIdFromTrainScheduleId(
      isOccurrenceId(selectedProjectionId)
        ? extractTrainScheduleIdFromOccurrenceId(selectedProjectionId)
        : selectedProjectionId
    );

    const trainScheduleUsedForProjectionWithDetails = trainSchedulesWithDetails?.find(
      (trainSchedule) => trainSchedule.id === selectedTrainScheduleId
    );

    if (
      trainScheduleUsedForProjectionWithDetails &&
      isPacedTrainWithDetails(trainScheduleUsedForProjectionWithDetails) &&
      isOccurrenceId(selectedProjectionId)
    ) {
      const exceptionUsedForProjection =
        trainScheduleUsedForProjectionWithDetails.paced.exceptions.find((exception) =>
          isAddedExceptionId(selectedProjectionId)
            ? exception.id === extractExceptionIdFromOccurrenceId(selectedProjectionId)
            : exception.occurrence_index ===
              extractOccurrenceIndexFromOccurrenceId(selectedProjectionId)
        );
      if (exceptionUsedForProjection?.summary) return exceptionUsedForProjection.summary.isValid;
    }

    return trainScheduleUsedForProjectionWithDetails?.summary?.isValid ?? false;
  }, [trainSchedulesWithDetails, selectedProjectionId]);

  const spaceTimeChartRef = useRef<HTMLDivElement>(null);

  const subCategories = useSubCategoryContext();

  const [previousPanning, setPreviousPanning] = useState(false);

  const [showSettingsPanel, setShowSettingsPanel] = useState(false);
  const [settings, setSettings] = useState({
    showConflicts: false,
    showSignalsStates: false,
  });

  const repeatTimeRange = useMemo(
    () =>
      chartTimeRange && timetableType === 'HOURLY'
        ? {
            start: new Duration({ milliseconds: chartTimeRange.start }),
            end: new Duration({ milliseconds: chartTimeRange.end }),
          }
        : undefined,
    [chartTimeRange, timetableType]
  );

  const projectedTrains = useMemo(
    () => makeProjectedTrains(trainScheduleProjections, repeatTimeRange),
    [trainScheduleProjections, repeatTimeRange]
  );

  // Cut the spacetime chart curves if the first or last waypoints are hidden
  const { cutProjectedTrains, cutConflicts: cutBaseConflicts } = useMemo(
    () => cutSpaceTimeCurves(projectedTrains, conflicts, operationalPoints, waypointsPanelData),
    [projectedTrains, conflicts, operationalPoints, waypointsPanelData]
  );

  const cutConflicts = useMemo(
    () =>
      repeatTimeRange && hourlyTimetableDuration
        ? repeatConflictsInRange(cutBaseConflicts, hourlyTimetableDuration, repeatTimeRange)
        : cutBaseConflicts,
    [cutBaseConflicts, hourlyTimetableDuration, repeatTimeRange]
  );

  const trainSchedulesWithDetailsById = useMemo(
    () => mapBy(trainSchedulesWithDetails, 'id'),
    [trainSchedulesWithDetails]
  );

  const paths = useMemo(
    () => formatSpaceTimeCurves(subCategories, cutProjectedTrains, trainSchedulesWithDetailsById),
    [subCategories, cutProjectedTrains, trainSchedulesWithDetailsById]
  );

  const manchetteWaypoints = useMemo(() => {
    const rawWaypoints = waypointsPanelData?.filteredWaypoints ?? operationalPoints;
    return rawWaypoints.map((waypoint) => ({
      id: waypoint.waypointId,
      position: waypoint.position,
      name: waypoint.name,
      secondaryCode: waypoint.secondary_code,
      secondaryName: waypoint.secondary_name,
      weight: waypoint.weight ?? 0,
    }));
  }, [waypointsPanelData, operationalPoints]);

  // Revert a 'tod' selection back to the 'std' one when the waypoint is closed.
  const closeTodSelectionIfWaypoint = useCallback(
    (waypointId: string) => {
      if (selectedTrainId && selectedTrainBy === 'tod' && selectedTrainWaypointId === waypointId) {
        setSelectedTrainWaypointId(undefined);
        dispatch(updateSelectedTrain({ id: selectedTrainId, by: 'std' }));
      }
    },
    [selectedTrainId, selectedTrainBy, selectedTrainWaypointId, dispatch]
  );

  const handleCloseOccupancyLayer = useCallback(
    (waypointId: string) => {
      closeTodSelectionIfWaypoint(waypointId);
      onCloseOccupancyLayer?.(waypointId);
    },
    [closeTodSelectionIfWaypoint, onCloseOccupancyLayer]
  );

  const { waypointMenu, activeWaypointId, handleWaypointClick } = useWaypointMenu(
    activeWaypointRef,
    waypointsPanelData && {
      ...waypointsPanelData,
      toggleDeployedWaypoint: (waypointId: string, deployed?: boolean) => {
        if (!deployed) handleCloseOccupancyLayer(waypointId);
        waypointsPanelData.toggleDeployedWaypoint(waypointId, deployed);
      },
    }
  );

  const hoveredTrainIdForChart = useMemo(() => {
    const element = hoveredItem?.element;
    if (element) {
      if (isSegmentPickingElement(element) || isPointPickingElement(element)) {
        return element.pathId as TrainId;
      }
      if (isOccupancyPickingElement(element)) {
        const { trainId } = parseOccupancyZonePathId(element.pathId);
        return trainId;
      }
    }
    return hoveredTrainId;
  }, [hoveredItem, hoveredTrainId]);

  const curveHover = useMemo(
    () => buildCurveStyleHover(hoveredItem, hoveredTrainId, trainSchedulesWithDetailsById),
    [hoveredItem, hoveredTrainId, trainSchedulesWithDetailsById]
  );

  const hoveredLinking = linkingMode ? hoveredItem?.element : undefined;

  // If we're dealing with a unique train, or in 'single' mode, only
  // this single occupancy zone gets dragged. Otherwise ('compliant' or 'all' mode), extract the
  // paced train ID so that every relevant occurrence gets dragged together.
  const draggingOccupancyZoneBaseTrainId = useMemo(() => {
    if (!draggingOccupancyZoneRef) {
      return null;
    }
    const { trainId } = draggingOccupancyZoneRef;
    if (isTrainScheduleId(trainId) || panelSelectionMode === 'single') {
      return trainId;
    }
    return extractTrainScheduleIdFromOccurrenceId(trainId);
  }, [draggingOccupancyZoneRef, panelSelectionMode]);

  const isDraggingOccupancyZoneId = useCallback(
    (waypointId: string, trainId: TrainId) => {
      if (waypointId !== draggingOccupancyZoneRef?.waypointId || !selection) {
        return false;
      }
      return isTrainSelected(
        trainId,
        'tod',
        getTrainExceptionTypes(trainSchedulesWithDetailsById, trainId),
        selection,
        panelSelectionMode
      );
    },
    [draggingOccupancyZoneRef, selection, trainSchedulesWithDetailsById, panelSelectionMode]
  );

  const splitPoints = useMemo<SplitPoint[]>(
    () =>
      buildSplitPoints({
        occupancyZonesLayers: trackOccupancyDiagramsData,
        paths,
        activeWaypointRef,
        selectedTrain: selection,
        selectedWaypointId: selectedTrainWaypointId,
        panelMode: panelSelectionMode,
        onCloseOccupancyLayer: handleCloseOccupancyLayer,
        handleWaypointClick,
        activeWaypointId,
        hoveredTrainIdForChart,
        curveHover,
        isDraggingOccupancyZoneId,
        activeTrackId: dragOverTrackId,
        onTrackDragOver: setDragOverTrackId,
        linkings: {
          existing: linkings ?? [],
          hovered: hoveredLinking,
          showSuggestions: linkingMode,
        },
        repeatTimeRange,
        hourlyTimetableDuration,
      }),
    [
      trackOccupancyDiagramsData,
      paths,
      selection,
      selectedTrainWaypointId,
      panelSelectionMode,
      handleCloseOccupancyLayer,
      handleWaypointClick,
      activeWaypointRef,
      hoveredTrainIdForChart,
      curveHover,
      isDraggingOccupancyZoneId,
      dragOverTrackId,
      setDragOverTrackId,
      linkings,
      hoveredLinking,
      linkingMode,
      repeatTimeRange,
      activeWaypointId,
      hourlyTimetableDuration,
    ]
  );

  const {
    manchetteProps,
    spaceTimeChartProps,
    rect,
    handleScroll,
    handleXZoom,
    xZoom,
    toggleZoomMode,
    zoomMode,
    setTimeOrigin,
    pan,
  } = useManchetteWithSpaceTimeChart({
    waypoints: manchetteWaypoints,
    manchetteWithSpaceTimeChartRef,
    height,
    spaceTimeChartRef,
    splitPoints,
    defaultTimeOrigin: 0,
    defaultSpaceOrigin:
      (waypointsPanelData?.filteredWaypoints ?? operationalPoints).at(0)?.position || 0,
  });

  const previousProjectionId = usePrevious(selectedProjectionId);

  useEffect(() => {
    const firstOccurrenceId = isTrainScheduleId(selectedProjectionId)
      ? formatTrainScheduleIdToIndexedOccurrenceId(selectedProjectionId, 0)
      : undefined;
    const trainUsedForProjection = projectedTrains.find(
      (train) => train.id === selectedProjectionId || train.id === firstOccurrenceId
    );
    if (trainUsedForProjection) {
      // Center the view on the newly projected train (+5mn).
      setTimeOrigin(
        startTimeToMs(trainUsedForProjection.departureTime) - new Duration({ minutes: 5 }).ms
      );
      // Only reset the pan when the projected train actually changed, not when this effect
      // re-runs because trainScheduleProjections.length changed for another reason (e.g.
      // adding/removing a different train) otherwise the user's current pan on the std is lost.
      if (previousProjectionId !== selectedProjectionId && spaceTimeChartProps.xOffset) {
        pan({ dx: -spaceTimeChartProps.xOffset });
      }
    } else {
      const minTime = Math.min(
        ...trainScheduleProjections
          .filter((train) => train.spaceTimeCurves.length > 0)
          .map((p) => startTimeToMs(p.departureTime))
      );

      if (Number.isFinite(minTime)) {
        setTimeOrigin(minTime);
      }
    }
    /* eslint-disable-next-line react-hooks/exhaustive-deps */
  }, [selectedProjectionId, trainScheduleProjections.length]);

  const occupancyBlocks = useMemo(
    () =>
      splitOccupancyBlocks(
        getOccupancyBlocks(cutProjectedTrains),
        (trackOccupancyDiagramsData ?? []).map(
          ({ operationalPointPosition }) => operationalPointPosition
        )
      ),
    [cutProjectedTrains, trackOccupancyDiagramsData]
  );

  const isZoomAtDefault = xZoom === timeScaleToZoomValue(DEFAULT_ZOOM_MS_PER_PX);
  const handleResetClick = useCallback(() => {
    let xPosition: number | undefined;

    if (hourlyTimetableDuration) {
      if (spaceTimeChartProps.xOffset) {
        pan({ dx: -spaceTimeChartProps.xOffset });
      }
      setTimeOrigin(0);
      xPosition = 0;
    }

    if (!isZoomAtDefault) {
      // Reset the X zoom to it's default value
      handleXZoom(timeScaleToZoomValue(DEFAULT_ZOOM_MS_PER_PX), xPosition);
    }

    // Reset the Y zoom
    manchetteProps.resetZoom();
  }, [
    hourlyTimetableDuration,
    spaceTimeChartProps.xOffset,
    pan,
    setTimeOrigin,
    isZoomAtDefault,
    handleXZoom,
    manchetteProps,
  ]);

  const isResetButtonDisabled =
    isZoomAtDefault &&
    (!hourlyTimetableDuration ||
      (spaceTimeChartProps.timeOrigin === 0 && spaceTimeChartProps.xOffset === 0));

  const manchettePropsWithWaypointMenu = useMemo(
    () => ({
      ...manchetteProps,
      contents: manchetteProps.contents.map((content) =>
        isInteractiveWaypoint(content)
          ? {
              ...content,
              onClick: handleWaypointClick,
            }
          : content
      ),
      activeWaypointId,
      activeWaypointRef,
    }),
    [manchetteProps, activeWaypointId, handleWaypointClick]
  );

  const handleOccupancyZoneDragStart = useCallback((zoneRef: OccupancyZoneReference) => {
    setDraggingOccupancyZoneRef(zoneRef);
  }, []);

  const handleOccupancyZoneDrop = useCallback(() => {
    if (!draggingOccupancyZoneRef) {
      throw new Error('Got occupancy zone drop event with no dragging occupancy zone');
    }
    if (!draggingOccupancyZoneBaseTrainId) {
      throw new Error('Got occupancy zone drop event with no dragging base train ID');
    }

    const { waypointId } = draggingOccupancyZoneRef;
    const waypoint = trackOccupancyDiagramsData!.find((wp) => wp.waypointId === waypointId)!;
    const draggingPathId = formatOccupancyZonePathId(draggingOccupancyZoneRef);
    const zone = waypoint.zones!.find(({ pathId }) => pathId === draggingPathId)!;
    const dragOverTrack = waypoint.tracks!.find((tr) => tr.id === dragOverTrackId);
    if (dragOverTrack && zone.trackId !== dragOverTrackId && onOccupancyZoneDrop) {
      onOccupancyZoneDrop(
        waypointId,
        draggingOccupancyZoneBaseTrainId,
        zone,
        extractLocalTrackName(dragOverTrack),
        panelSelectionMode
      );
    }
    setDraggingOccupancyZoneRef(null);
  }, [
    trackOccupancyDiagramsData,
    draggingOccupancyZoneRef,
    draggingOccupancyZoneBaseTrainId,
    dragOverTrackId,
    onOccupancyZoneDrop,
    panelSelectionMode,
  ]);

  const isDraggingOccupancyZone = Boolean(draggingOccupancyZoneRef);

  // Whether the curve currently under the cursor can be dragged: it mirrors the
  // drag-start gate so the cursor previews the "move" affordance (ew-resize)
  // before the drag actually begins.
  const canDragHovered = useMemo(() => {
    if (selectedTrainBy !== 'std' || !hoveredItem) return false;
    const { element } = hoveredItem;
    if (!isSegmentPickingElement(element) && !isPointPickingElement(element)) return false;
    const hoveredPathId = element.pathId;
    if (!isTrainId(hoveredPathId)) return false;
    const hoveredTrain = projectedTrains.find((train) => train.id === hoveredPathId);
    if (!hoveredTrain) return false;
    return canDragHoveredTrain({
      panelSelectionMode,
      hoveredTrain,
      selectedTrainId,
      selectedTrainBy,
      relevantExceptionType: 'start_time',
    });
  }, [selectedTrainBy, hoveredItem, projectedTrains, panelSelectionMode, selectedTrainId]);

  /* eslint-disable-next-line react-hooks/exhaustive-deps */
  const handlePan = useCallback(
    configureHandlePan({
      spaceTimeChartOnPan: spaceTimeChartProps.onPan,
      handleTrainDrag,
      selectedTrainId,
      selectedTrainBy,
      panelSelectionMode,
      projectedTrains,
      draggingState,
      setDraggingState,
      setDragOffsetMs,
      hoveredItem,
      previousPanning,
      setPreviousPanning,
      zoomMode,
      trainScheduleProjections,
      occupancyZoneDragAndDrop: {
        isDragging: isDraggingOccupancyZone,
        onDragStart: handleOccupancyZoneDragStart,
        onDrop: handleOccupancyZoneDrop,
      },
    }),
    [
      spaceTimeChartProps.onPan,
      handleTrainDrag,
      selectedTrainBy,
      panelSelectionMode,
      draggingState,
      hoveredItem,
      previousPanning,
      zoomMode,
      trainScheduleProjections,
      isDraggingOccupancyZone,
      handleOccupancyZoneDragStart,
      handleOccupancyZoneDrop,
    ]
  );

  const handleHoveredChildUpdate: SpaceTimeChartProps['onHoveredChildUpdate'] = useCallback(
    ({ item }: { item: HoveredItem | null }) => {
      setHoveredItem(item);
    },
    [setHoveredItem]
  );

  const selectedTrainScheduleId = selectedTrainId
    ? extractTrainScheduleIdFromTrainId(selectedTrainId)
    : undefined;

  const selectedTrain = selectedTrainScheduleId
    ? trainSchedulesWithDetailsById.get(
        extractEditoastIdFromTrainScheduleId(selectedTrainScheduleId)
      )
    : undefined;

  const panelExceptionType: CurveStyleExceptionType =
    selectedTrainBy === 'tod' ? 'path_and_schedule' : 'start_time';

  // A 'tod' selection counts occurrences actually present at that waypoint.
  const activeWaypointZones =
    selectedTrainBy === 'tod' && selectedTrainWaypointId
      ? trackOccupancyDiagramsData?.find((wp) => wp.waypointId === selectedTrainWaypointId)?.zones
      : undefined;

  const panelCounts =
    selectedTrain && isPacedTrainWithDetails(selectedTrain) && selectedTrainBy !== 'timetable'
      ? activeWaypointZones && selectedTrainScheduleId
        ? getTodOccurrenceCounts(activeWaypointZones, selectedTrainScheduleId, panelExceptionType)
        : getPanelOccurrenceCounts(selectedTrain.paced, panelExceptionType)
      : undefined;
  const showCurvePanel = !!panelCounts;

  const selectedPacedTrain =
    hourlyTimetableDuration && selectedTrain && isPacedTrainWithDetails(selectedTrain)
      ? selectedTrain
      : undefined;

  const selectedPacedTrainColors = useMemo(
    () =>
      selectedPacedTrain
        ? paths.find(
            (path) =>
              extractTrainScheduleIdFromTrainId(path.id as TrainId) === selectedTrainScheduleId
          )?.colors
        : undefined,
    [selectedPacedTrain, paths, selectedTrainScheduleId]
  );

  const handlePanelModeChange = (mode: PanelSelectionMode) => {
    setPanelSelectionMode(mode);

    const by = selectedTrainBy === 'tod' ? 'tod' : 'std';
    // Switching panel mode stays on the same TOD waypoint when the selection came from one.
    if (mode === 'single') {
      const singleId =
        lastClickedOccurrenceId ??
        (selectedTrain && isPacedTrainWithDetails(selectedTrain) && selectedTrainScheduleId
          ? getFirstActiveOccurrenceId(selectedTrain, selectedTrainScheduleId)
          : undefined);
      if (singleId) {
        dispatch(updateSelectedTrain({ id: singleId, by }));
      }
      return;
    }
    if (selectedTrainScheduleId) {
      dispatch(updateSelectedTrain({ id: selectedTrainScheduleId, by }));
    }
  };

  const commitSelection = (
    id: TrainId,
    by: 'std' | 'tod',
    panelMode: PanelSelectionMode,
    waypointId?: string
  ) => {
    if (selectedTrainId === id && selectedTrainBy === by && selectedTrainWaypointId === waypointId)
      return;
    if (isOccurrenceId(id)) setLastClickedOccurrenceId(id);
    setPanelSelectionMode(panelMode);
    setSelectedTrainWaypointId(waypointId);
    dispatch(updateSelectedTrain({ id, by }));
  };

  const handleClick: SpaceTimeChartProps['onClick'] = ({ event }) => {
    if (draggingState) return;

    const element = hoveredItem?.element;

    if (handleLinkingClick(element)) return;

    if (
      !element ||
      (!isSegmentPickingElement(element) &&
        !isPointPickingElement(element) &&
        !isOccupancyPickingElement(element))
    ) {
      // Click outside any train → deselect (return to timetable selection).
      if (selectedTrainId) dispatch(updateSelectedTrain({ id: selectedTrainId, by: 'timetable' }));
      return;
    }

    // click on any STD curve
    if (isSegmentPickingElement(element) || isPointPickingElement(element)) {
      const clickedTrainId = element.pathId;
      if (isTrainId(clickedTrainId)) {
        const { exception } = findTrainScheduleAndException(
          trainSchedulesWithDetails ?? [],
          clickedTrainId
        );
        // By default selecting an occurrence selects its whole paced train; alt-click (or
        // clicking a start_time exception) isolates the single occurrence.
        const isolate = event.altKey || !!exception?.start_time;
        const id = isolate ? clickedTrainId : extractTrainScheduleIdFromTrainId(clickedTrainId);
        setLastClickedOccurrenceId(isOccurrenceId(clickedTrainId) ? clickedTrainId : undefined);
        commitSelection(id, 'std', isOccurrenceId(id) ? 'single' : 'compliant');
      }
      return;
    }

    // Click on a TOD occupancy zone.
    if (isOccupancyPickingElement(element)) {
      const { trainId, waypointId } = parseOccupancyZonePathId(element.pathId);
      const { exception } = findTrainScheduleAndException(trainSchedulesWithDetails ?? [], trainId);
      commitSelection(
        trainId,
        'tod',
        exception?.path_and_schedule ? 'single' : 'compliant',
        waypointId
      );
    }
  };

  const handleKeyDown: React.KeyboardEventHandler<HTMLDivElement> = (e) => {
    if (e.code === 'KeyS') {
      if (!selectedTrainScheduleId || selectedTrainBy !== 'std') return;
      e.preventDefault();
      const currentIndex = PANEL_SELECTION_MODES.indexOf(panelSelectionMode);
      const nextMode = PANEL_SELECTION_MODES[(currentIndex + 1) % PANEL_SELECTION_MODES.length];
      handlePanelModeChange(nextMode);
      return;
    }
    if (e.key === 'Escape' && selectedTrainId && selectedTrainBy !== 'timetable') {
      e.preventDefault();
      dispatch(updateSelectedTrain({ id: selectedTrainId, by: 'timetable' }));
      if (showCurvePanel) setPanelSelectionMode('compliant');
    }
  };

  const handleCloseSettingsPanel = () => {
    setShowSettingsPanel(false);
    wrapperRef.current?.focus();
  };

  const handleSetWaypointsPanelIsOpen = (open: boolean) => {
    setWaypointsPanelIsOpen?.(open);
    if (!open) wrapperRef.current?.focus();
  };

  const { onMouseMove } = useEdgePan({
    enableY: isDraggingOccupancyZone,
    hideTimeCaptions: spaceTimeChartProps.hideTimeCaptions,
    themeTimeCaptionsSize: spaceTimeChartProps.theme?.timeCaptionsSize,
    pan,
  });

  return (
    // eslint-disable-next-line jsx-a11y/no-static-element-interactions
    <div
      data-testid="manchette-space-time-chart"
      className="ui-manchette-space-time-chart-wrapper"
      ref={wrapperRef}
      tabIndex={-1}
      onKeyDown={handleKeyDown}
    >
      {waypointsPanelData &&
        waypointsPanelIsOpen &&
        createPortal(
          <WaypointsPanel
            waypointsPanelIsOpen={waypointsPanelIsOpen}
            setWaypointsPanelIsOpen={handleSetWaypointsPanelIsOpen}
            waypoints={operationalPoints}
            waypointsPanelData={waypointsPanelData}
            hideOffsets={pathfindingHasFailed}
          />,
          document.body
        )}
      {!allTrainsProjected && (
        <ProjectionLoadingMessage
          projectedTrainsNb={trainScheduleProjections.length}
          totalTrains={totalTrains}
        />
      )}
      <div
        data-testid="manchette-spacetimediagram-ref"
        ref={manchetteWithSpaceTimeChartRef}
        className="manchette flex"
        style={{ height, cursor: isDraggingOccupancyZone ? 'ns-resize' : undefined }}
        onScroll={handleScroll}
      >
        <Manchette
          {...manchettePropsWithWaypointMenu}
          hidePositions={pathfindingHasFailed}
          translations={translations}
        />
        {waypointMenu}
        <div
          ref={spaceTimeChartRef}
          data-testid="space-time-chart-container"
          className="space-time-chart-container"
          style={{
            cursor:
              draggingState || canDragHovered
                ? 'ew-resize'
                : hoveredItem &&
                    (isSegmentPickingElement(hoveredItem.element) ||
                      isPointPickingElement(hoveredItem.element) ||
                      isOccupancyPickingElement(hoveredItem.element) ||
                      (linkingMode &&
                        (isLinkingPickingElement(hoveredItem.element) ||
                          isBrokenLinkingPickingElement(hoveredItem.element))))
                  ? 'pointer'
                  : undefined,
          }}
        >
          <SpaceTimeChartToolbar
            onResetClick={handleResetClick}
            zoomMode={zoomMode}
            disableZoom={!!waypointsPanelData?.deployedWaypoints?.size}
            toggleZoomMode={toggleZoomMode}
            setShowSettingsPanel={setShowSettingsPanel}
            isResetButtonDisabled={isResetButtonDisabled}
            linkingMode={linkingMode}
            disableLinkingMode={!hasDeployedWaypoint}
            toggleLinkingMode={toggleLinkingMode}
          />
          {showSettingsPanel && (
            <SettingsPanel
              settings={settings}
              onChange={setSettings}
              onClose={handleCloseSettingsPanel}
              isTrainScheduleValid={isTrainScheduleValid}
            />
          )}

          <SpaceTimeChart
            className={cx('inset-0 absolute h-full', {
              'without-train-simulation-mode': !isSimulationEnabled,
            })}
            height={height}
            {...spaceTimeChartProps}
            onPan={handlePan}
            onClick={handleClick}
            onHoveredChildUpdate={handleHoveredChildUpdate}
            onMouseMove={onMouseMove}
            spaceOrigin={
              (waypointsPanelData?.filteredWaypoints ?? operationalPoints).at(0)?.position || 0
            }
            hourlyTimetableDuration={hourlyTimetableDuration?.ms}
          >
            {paths.map((path) => {
              const trainId = path.id as TrainId;
              const style = getPathStyleV2(
                {
                  chart: 'std',
                  train: isOccurrenceId(trainId)
                    ? {
                        id: trainId,
                        relevantExceptionTypes: getTrainExceptionTypes(
                          trainSchedulesWithDetailsById,
                          trainId
                        ),
                      }
                    : { id: trainId },
                  selection,
                  panelMode: panelSelectionMode,
                  hover: curveHover,
                  dragging: draggingState
                    ? {
                        trainId: draggingState.draggedTrain.id,
                        relevantExceptionTypes: getTrainExceptionTypes(
                          trainSchedulesWithDetailsById,
                          draggingState.draggedTrain.id
                        ),
                      }
                    : undefined,
                },
                { colors: path.colors, isSimulated: path.isSimulated }
              );
              return (
                <PathLayer
                  key={path.key}
                  path={path}
                  color={style.color}
                  level={style.level}
                  opacity={style.opacity}
                  border={style.outline}
                  label={style.label}
                  stop={style.stop}
                />
              );
            })}
            {rect && <ZoomRect {...rect} />}
            {workSchedules && (
              <WorkScheduleLayer
                workSchedules={workSchedules.map((ws) => ({
                  type: ws.type,
                  timeStart: new Date(ws.start_date_time),
                  timeEnd: new Date(ws.end_date_time),
                  spaceRanges: ws.path_position_ranges.map(({ start, end }) => [start, end]),
                }))}
                imageUrl={upward}
              />
            )}
            {isSimulationEnabled && (
              <>
                {settings.showConflicts && <ConflictLayer conflicts={cutConflicts} />}
                {settings.showSignalsStates && (
                  <OccupancyBlockLayer occupancyBlocks={occupancyBlocks} />
                )}
              </>
            )}
            <TimeRangeObserver onChange={setChartTimeRange} />
            {hourlyTimetableDuration && <PeriodicMarker duration={hourlyTimetableDuration.ms} />}
            {selectedPacedTrain && hourlyTimetableDuration && selectedPacedTrainColors && (
              <TrainInfoBar
                duration={selectedPacedTrain.paced.timeWindow.ms}
                name={selectedPacedTrain.name}
                intervalLabel={formatHourlyDuration(selectedPacedTrain.paced.timeWindow)}
                colors={selectedPacedTrainColors}
              />
            )}
          </SpaceTimeChart>
          {showCurvePanel && (
            <CurveSelectionSidePanel
              position={height / 2}
              panelSelectionMode={panelSelectionMode}
              onModeChange={handlePanelModeChange}
              counts={panelCounts}
              isFaded={!!draggingState}
            />
          )}
        </div>
      </div>
      <Slider
        containerClassName="space-time-h-slider-container"
        className="space-time-h-slider"
        width={122}
        value={xZoom}
        onChange={(e) => {
          handleXZoom(Number(e.target.value));
        }}
      />
      {draggingState &&
        dragOffsetMs !== null &&
        createPortal(
          // tooltip following the cursor with the drag's time offset
          <div className="drag-tooltip" style={{ left: mousePosition.x, top: mousePosition.y }}>
            {formatDragOffset(dragOffsetMs)}
          </div>,
          document.body
        )}
    </div>
    /* TODO use margin or absolute to align with handle */
  );
};

export default SpaceTimeChartWrapper;
