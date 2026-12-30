import {
  Direction,
  LabelRef,
  LinePatternRefs,
  HaltezeitFachCategories,
  PortAlignment,
  type PortDto,
  type TimeLockDto,
  type TrainrunDto,
  type TrainrunSectionDto,
  type TrainrunFrequency,
  type NetzgrafikDto,
  type LabelDto,
  type TrainrunCategory,
  type FreeFloatingTextDto,
  type TrafficSide,
  type FilterSettingDto,
  type FilterDataDto,
} from '@osrd-project/netzgrafik-frontend';
import type { TFunction } from 'i18next';
import { uniqBy } from 'lodash';

import type { TrainScheduleRoundTripGroups } from 'applications/operationalStudies/types';
import {
  getUniqueOpRefsFromTrainSchedules,
  addPathOpsToTrainSchedules,
  groupRoundTrips,
  checkRoundTripCompatible,
} from 'applications/operationalStudies/utils';
import {
  osrdEditoastApi,
  type ScheduleItem,
  type SubCategory,
  type MacroNoteResponse,
  type TrainScheduleResponse,
  type TimetableType,
  type PathItemLocation,
  type PathItem,
  type OperationalPointReferenceNode,
} from 'common/api/osrdEditoastApi';
import { parseStartTime } from 'modules/trainSchedule/helpers/formatTrainScheduleWithDetails';
import { computeHourlyTimetableDuration } from 'modules/trainSchedule/helpers/hourlyTimetable';
import { isPacedTrain } from 'modules/trainSchedule/helpers/pacedTrain';
import type { TrainScheduleWithPathOps } from 'reducers/osrdconf/types';
import type { AppDispatch } from 'store';
import { Duration, addDurationToStartTime, type StartTime } from 'utils/duration';

import {
  TRAINRUN_CATEGORY_HALTEZEITEN,
  NODE_LABEL_GROUP,
  TRAINRUN_LABEL_GROUP,
  NOTE_LABEL_GROUP,
  DEFAULT_TIME_LOCK,
  DEFAULT_TRAINRUN_TIME_CATEGORIES,
  OSRD_TRAINRUN_MAIN_CATEGORY_CODE_MAPPING,
} from './consts';
import MacroEditorState, { type NodeIndexed } from './MacroEditorState';
import {
  getDefaultTrainrunFrequencies,
  getNetzgrafikColors,
  getTrainrunCategoryId,
  getTrainrunFrequencyFromTrainSchedule,
  getTrainrunTimeCategoryFromFrequency,
  localStorageFilterSettingKey,
  storeTrainPathNodes,
} from './utils';

/**
 * Get the TrainrunFrequencies from the TrainSchedules.
 * We need to add the unknown frequencies from the PacedTrains.
 */
const getNgeTrainrunFrequencies = (
  trainSchedules: TrainScheduleResponse[],
  timetableType: TimetableType,
  t: TFunction<'operational-studies'>
): TrainrunFrequency[] => {
  // Get the default frequencies (TrainSchedule/30min/60min/120min)
  const trainrunFrequencies = getDefaultTrainrunFrequencies(timetableType, t);

  // Add the unknown frequencies from the PacedTrains
  trainSchedules.forEach((trainSchedule) => {
    if (isPacedTrain(trainSchedule)) {
      const intervalInMinutes = Duration.parse(trainSchedule.paced.interval).total('minute');
      if (!trainrunFrequencies.find((f) => f.frequency === intervalInMinutes)) {
        const newFrequency: TrainrunFrequency = {
          id: trainrunFrequencies.length + 1,
          order: 0, // temporary order
          frequency: intervalInMinutes,
          offset: 0,
          name: t('main.macroEditor.intervalXmin', {
            minutes: intervalInMinutes,
          }),
          shortName: `${intervalInMinutes}`,
          linePatternRef: LinePatternRefs.Freq60,
        };
        trainrunFrequencies.push(newFrequency);
      }
    }
  });

  // Sort and re-order the frequencies
  trainrunFrequencies.sort((a, b) => a.frequency - b.frequency);
  trainrunFrequencies.forEach((frequency, index) => {
    frequency.order = index + 1;
  });

  return trainrunFrequencies;
};

const distance = (a: [number, number], b: [number, number]): number => {
  const dx = a[0] - b[0];
  const dy = a[1] - b[1];
  return Math.hypot(dx, dy);
};

const convertPathItemLocationToNodeLocation = (
  pathItemLocation: PathItemLocation
): OperationalPointReferenceNode => {
  if (pathItemLocation.type === 'track_offset') {
    return pathItemLocation;
  }
  return {
    operational_point: pathItemLocation.operational_point,
    type: 'operational_point_reference',
  };
};

type PositionedNodeIndexed = { nodeData: NodeIndexed; x: number; y: number };

const avoidNodesOverlaps = (
  nodes: PositionedNodeIndexed[],
  // Nodes that are not moved, but that the other nodes must not overlap
  persistedNodes: PositionedNodeIndexed[],
  // How close is too close?
  minDistance: number,
  // How much to push nodes away from each other?
  pushFactor: number
): PositionedNodeIndexed[] => {
  // Compute the center of all the nodes, persisted nodes included.
  const allNodes = [...persistedNodes, ...nodes];
  const xs = allNodes.map((m) => m.x);
  const ys = allNodes.map((m) => m.y);
  const minX = Math.min(...xs);
  const maxX = Math.max(...xs);
  const minY = Math.min(...ys);
  const maxY = Math.max(...ys);
  const centerX = (minX + maxX) / 2;
  const centerY = (minY + maxY) / 2;

  // Sort nodes by distance to the center.
  nodes.sort((a, b) => {
    const dA = distance([a.x, a.y], [centerX, centerY]);
    const dB = distance([b.x, b.y], [centerX, centerY]);
    return dA - dB;
  });

  // Persisted nodes are already placed. The other nodes are added once they are placed.
  const placedNodes = [...persistedNodes];
  const result: PositionedNodeIndexed[] = [];
  for (const node of nodes) {
    const { nodeData, x: positionX, y: positionY } = node;
    let newX = positionX;
    let newY = positionY;
    const centerToNewNorm = distance([centerX, centerY], [newX, newY]);
    const centerToNewX = newX - centerX;
    const centerToNewY = newY - centerY;
    const normalizedCenterToNewX = centerToNewNorm ? centerToNewX / centerToNewNorm : 0;
    const normalizedCenterToNewY = centerToNewNorm ? centerToNewY / centerToNewNorm : 0;

    // Check for overlaps with already placed nodes.
    // TODO: that order is somewhat flawed, we should use a
    // more efficient data structure to repeatedly check for close neighbors
    // A node at the center can't be moved, as there is no direction to move it to,
    // so the loop below would never end.
    if (centerToNewNorm) {
      // If the distance is too small, move the node away.
      // TODO: ideally this would compute actual overlaps, depending on the node size,
      // not just distances
      while (
        placedNodes.some(
          (placedNode) => distance([newX, newY], [placedNode.x, placedNode.y]) < minDistance
        )
      ) {
        newX += minDistance * pushFactor * normalizedCenterToNewX;
        newY += minDistance * pushFactor * normalizedCenterToNewY;
      }
    }
    const newNode = {
      nodeData,
      x: Math.round(newX),
      y: Math.round(newY),
    };
    placedNodes.push(newNode);
    result.push(newNode);
  }
  return result;
};

/**
 * Apply a layout on nodes and save the new position.
 * Nodes that are saved are fixed.
 */
const applyLayout = (state: MacroEditorState, trainSchedules: TrainScheduleResponse[]) => {
  const indexedNodes = uniqBy(
    trainSchedules.flatMap((trainSchedule) =>
      trainSchedule.path.map((pathItem) => convertPathItemLocationToNodeLocation(pathItem.location))
    ),
    MacroEditorState.getPathKeyByNodeLocation
  ).map((nodeLocation) => state.getNodeByLocation(nodeLocation)!);

  const geoNodes = indexedNodes.filter((n) => n.geocoord);
  const xCoords = geoNodes.map((n) => n.geocoord!.lng);
  const yCoords = geoNodes.map((n) => n.geocoord!.lat);
  const minX = Math.min(...xCoords);
  const minY = Math.min(...yCoords);
  const maxX = Math.max(...xCoords);
  const maxY = Math.max(...yCoords);

  const width = maxX - minX;
  const height = maxY - minY;

  // TODO: grab NGE component size
  const scaleX = 800;
  const scaleY = 500;
  const padding = 0.1;

  // Default positions: based on long/lat.
  const nodes: PositionedNodeIndexed[] = [];
  for (const n of indexedNodes) {
    if (!n.dbId) {
      if (n.geocoord === undefined) {
        nodes.push({ nodeData: n, x: n.position_x, y: n.position_y });
        continue;
      }
      const normalizedX = (n.geocoord.lng - minX) / (width || 1);
      const normalizedY = 1 - (n.geocoord.lat - minY) / (height || 1);
      const paddedX = normalizedX * (1 - 2 * padding) + padding;
      const paddedY = normalizedY * (1 - 2 * padding) + padding;
      const positionX = Math.round(scaleX * paddedX);
      const positionY = Math.round(scaleY * paddedY);
      nodes.push({ nodeData: n, x: positionX, y: positionY });
    }
  }

  // Persisted nodes are not moved. They can come from another timetable of the scenario,
  // so we look at all the nodes of the scenario, not only the ones of the timetable.
  const persistedNodes: PositionedNodeIndexed[] = [];
  for (const n of state.nodes) {
    if (n?.dbId) {
      persistedNodes.push({ nodeData: n, x: n.position_x, y: n.position_y });
    }
  }

  // Avoid overlaps.
  // TODO: fine-tune the parameters
  const nicerNodes = avoidNodesOverlaps(nodes, persistedNodes, 200, 2);

  // Update positions.
  for (const n of nicerNodes) {
    const { nodeData, x: positionX, y: positionY } = n;
    state.updateNodeDataByNodeLocation(nodeData.node_location, {
      position_x: positionX,
      position_y: positionY,
    });
  }
};

/**
 * Cast a node into NGE format.
 */
const castNodeToNge = (
  state: MacroEditorState,
  node: NodeIndexed,
  labels: LabelDto[]
): NetzgrafikDto['nodes'][0] => ({
  id: node.ngeId,
  betriebspunktName: node.short_name || '',
  fullName: node.full_name || '',
  positionX: node.position_x,
  positionY: node.position_y,
  ports: [],
  transitions: [],
  connections: [],
  resourceId: state.ngeResource.id,
  perronkanten: 10,
  connectionTime: null,
  trainrunCategoryHaltezeiten: TRAINRUN_CATEGORY_HALTEZEITEN,
  symmetryAxis: 0,
  warnings: [],
  labelIds: (node.labels || []).map((l) =>
    labels.findIndex((e) => e.label === l && e.labelGroupId === NODE_LABEL_GROUP.id)
  ),
  isCollapsed: node.is_collapsed,
});

export const isStopNode = (
  pathItem: PathItem,
  pathIndex: number,
  pathLength: number,
  schedule: ScheduleItem[] | null | undefined
): boolean => {
  const isStop = Boolean(
    schedule?.some((entry) => entry.at === pathItem.key && entry.stop_for !== null)
  );
  return pathIndex === 0 || pathIndex === pathLength - 1 || isStop;
};

export const getTrainrunCategories = (
  t: TFunction<'operational-studies'>,
  subCategories: SubCategory[]
): TrainrunCategory[] => {
  const subCategoriesFormatted = subCategories.map((subCat, i) => ({
    id: OSRD_TRAINRUN_MAIN_CATEGORY_CODE_MAPPING.size + i + 1,
    order: OSRD_TRAINRUN_MAIN_CATEGORY_CODE_MAPPING.size + i + 1,
    name: subCat.name,
    shortName: subCat.code,
    fachCategory: HaltezeitFachCategories.Uncategorized,
    colorRef: `sub_${subCat.code}`,
    minimalTurnaroundTime: 0,
    nodeHeadwayStop: 0,
    nodeHeadwayNonStop: 0,
    sectionHeadway: 0,
  }));

  const mainCategoriesFormatted = Array.from(
    OSRD_TRAINRUN_MAIN_CATEGORY_CODE_MAPPING.entries()
  ).map(([key, category]) => ({
    ...category,
    name: t(`main.macroEditor.trainCategory.${key}.name`),
    shortName: t(`main.macroEditor.trainCategory.${key}.shortName`),
  }));

  return [...mainCategoriesFormatted, ...subCategoriesFormatted];
};

/**
 * Load & index the data of the trainSchedule for the given scenario.
 */
export const loadAndIndexNge = async (
  state: MacroEditorState,
  trainSchedules: TrainScheduleWithPathOps[],
  dispatch: AppDispatch,
  t: TFunction<'operational-studies'>,
  subCategories: SubCategory[],
  notes: MacroNoteResponse[]
): Promise<void> => {
  notes.forEach((note) => {
    state.setDbIdForNote(note.id, note.id);
    note.labels.forEach((label) => state.noteLabels.add(label));
  });

  // Load path items
  let nbNodesIndexed = 0;
  trainSchedules
    .flatMap((trainSchedule) => trainSchedule.path)
    .forEach((pathItem) => {
      const nodeLocation = convertPathItemLocationToNodeLocation(pathItem.location);
      if (!state.getNodeByLocation(nodeLocation)) {
        const macroNode: NodeIndexed = {
          ngeId: nbNodesIndexed,
          node_location: nodeLocation,
          short_name:
            pathItem.location.type === 'operational_point_part_reference' &&
            pathItem.location.operational_point.type === 'domestic'
              ? pathItem.location.operational_point.main_code
              : null,
          labels: [],
          // we put the nodes on a grid
          position_x: (nbNodesIndexed % 8) * 200,
          position_y: Math.trunc(nbNodesIndexed / 8),
          is_collapsed: false,
        };
        state.indexNodeByLocation(nodeLocation, macroNode);
        nbNodesIndexed += 1;
      }
    });

  const pathOps = trainSchedules
    .flatMap((trainSchedule) => trainSchedule.pathOps)
    .filter((op) => op !== null);
  for (const op of pathOps) {
    for (const nodeLocation of MacroEditorState.getNodeLocations(op)) {
      state.updateNodeDataByNodeLocation(nodeLocation, {
        full_name: op.name,
        short_name: MacroEditorState.encodeDomesticReference({ ...op, type: 'domestic' }),
        geocoord: op.geo ? { lng: op.geo.coordinates[0], lat: op.geo.coordinates[1] } : undefined,
      });
    }
  }

  // Only show stops nodes (origins, intermediate stop nodes, destinations)
  // and nodes that the user has explicitly expanded
  const stopNodeKeys = new Set<string>();
  for (const ts of trainSchedules) {
    ts.path.forEach((pathItem, i) => {
      const { location } = pathItem;
      if (isStopNode(pathItem, i, ts.path.length, ts.schedule)) {
        stopNodeKeys.add(
          MacroEditorState.getPathKeyByNodeLocation(convertPathItemLocationToNodeLocation(location))
        );
      }
    });
  }
  for (const n of state.nodes) {
    if (n && !stopNodeKeys.has(MacroEditorState.getPathKeyByNodeLocation(n.node_location))) {
      state.updateNodeDataByNodeLocation(n.node_location, { is_collapsed: true });
    }
  }

  // Load saved nodes and update the indexed nodes
  // If a saved node is not present in the trainSchedules, we delete it.
  // This can happen if we delete a trainSchedule on which a node was saved.
  const savedNodes = await dispatch(
    osrdEditoastApi.endpoints.getAllMacroNodes.initiate(
      { scenarioId: state.scenarioId },
      { subscribe: false }
    )
  ).unwrap();
  await Promise.all(
    savedNodes.map(async (n) => {
      if (state.getNodeByLocation(n.node_location) !== null) {
        state.updateNodeDataByNodeLocation(n.node_location, { ...n, dbId: n.id });
      } else {
        state.indexNodeByLocation(n.node_location, { ...n, dbId: n.id, ngeId: nbNodesIndexed });
        nbNodesIndexed += 1;
      }
    })
  );

  // Dedup nodes
  state.dedupNodes();

  // Index trainSchedules labels
  trainSchedules.forEach((trainSchedule) => {
    trainSchedule.labels?.forEach((l) => {
      state.trainrunLabels.add(l);
    });
  });

  state.hourlyTimetableDuration = computeHourlyTimetableDuration(trainSchedules);

  // Initialize TrainrunFrequencies
  state.trainrunFrequencies = getNgeTrainrunFrequencies(trainSchedules, state.timetableType, t);

  // Initialize TrainrunCategories
  state.trainrunCategories = getTrainrunCategories(t, subCategories);

  // Now that we have all nodes, we apply a layout
  applyLayout(state, trainSchedules);

  await storeTrainPathNodes(state, dispatch);
};

/**
 * Translate the TrainSchedules of OSRD into NGE Trainruns.
 */
const getNgeTrainruns = (
  state: MacroEditorState,
  groupedTrainSchedules: (readonly [TrainScheduleResponse, TrainScheduleResponse | null])[],
  labels: LabelDto[]
): TrainrunDto[] =>
  groupedTrainSchedules
    .map(([a, b]) => ({ ...a, returnId: b?.id ?? null }))
    .filter((trainSchedule) => trainSchedule.path.length >= 2)
    .map((trainSchedule, index) => {
      state.trainScheduleIdByNgeId.set(index + 1, [trainSchedule.id, trainSchedule.returnId]);
      const trainrunFrequency = getTrainrunFrequencyFromTrainSchedule(trainSchedule, state);

      return {
        id: index + 1,
        name: trainSchedule.train_name,
        categoryId: getTrainrunCategoryId(state.trainrunCategories, trainSchedule.category),
        frequencyId: trainrunFrequency.id,
        trainrunTimeCategoryId: getTrainrunTimeCategoryFromFrequency(trainrunFrequency).id,
        labelIds: (trainSchedule.labels || []).map((l) =>
          labels.findIndex((e) => e.label === l && e.labelGroupId === TRAINRUN_LABEL_GROUP.id)
        ),
        direction: trainSchedule.returnId ? Direction.ROUND_TRIP : Direction.ONE_WAY,
      };
    });

const startTimeMinuteOfHour = (startTime: StartTime) =>
  startTime instanceof Duration
    ? Math.floor(startTime.total('minute')) % 60
    : startTime.getMinutes();

export const createTimeLock = (time: Duration, startTime: StartTime): TimeLockDto => ({
  time: startTimeMinuteOfHour(addDurationToStartTime(startTime, time)),
  consecutiveTime: time.total('minute'),
  lock: false,
  warning: undefined,
  timeFormatter: undefined,
});

const createArrivalTimeLock = (scheduleItem: ScheduleItem | undefined, startTime: StartTime) => {
  if (!scheduleItem?.arrival) {
    return { ...DEFAULT_TIME_LOCK };
  }
  const arrival = Duration.parse(scheduleItem.arrival);
  return createTimeLock(arrival, startTime);
};

const createDepartureTimeLock = (scheduleItem: ScheduleItem | undefined, startTime: StartTime) => {
  if (!scheduleItem?.arrival) {
    return { ...DEFAULT_TIME_LOCK };
  }
  const arrival = Duration.parse(scheduleItem.arrival);
  const stopFor = scheduleItem.stop_for ? Duration.parse(scheduleItem.stop_for) : Duration.zero;
  return createTimeLock(arrival.add(stopFor), startTime);
};

const createFirstDepartureTimeLock = (
  scheduleItem: ScheduleItem | undefined,
  startTime: StartTime
) => {
  const stopFor = scheduleItem?.stop_for ? Duration.parse(scheduleItem.stop_for) : Duration.zero;

  return createTimeLock(stopFor, startTime);
};

/**
 * Translate the TrainScheduleResponse in NGE "TrainrunSection" & "Nodes".
 * It is needed to return the nodes as well, because we add ports & transitions on them.
 */
const getNgeTrainrunSectionsWithNodes = (
  state: MacroEditorState,
  groupedTrainSchedules: (readonly [TrainScheduleResponse, TrainScheduleResponse | null])[],
  labels: LabelDto[]
) => {
  let portId = 1;
  const createPort = (trainrunSectionId: number) => {
    const port = {
      id: portId,
      trainrunSectionId,
      positionIndex: 0,
      positionAlignment: PortAlignment.Top,
    };
    portId += 1;
    return port;
  };

  let transitionId = 1;
  const createTransition = (port1Id: number, port2Id: number) => {
    const transition = {
      id: transitionId,
      port1Id,
      port2Id,
      isNonStopTransit: false,
    };
    transitionId += 1;
    return transition;
  };

  // Track nge nodes
  const ngeNodesByPathKey: Record<string, NetzgrafikDto['nodes'][0]> = {};
  for (const node of state.nodes) {
    if (!node) continue;
    ngeNodesByPathKey[MacroEditorState.getPathKeyByNodeLocation(node.node_location)] =
      castNodeToNge(state, node, labels);
  }

  let trainrunSectionId = 0;
  const trainrunSections: TrainrunSectionDto[] = groupedTrainSchedules.flatMap(
    ([trainSchedule, returnTrainSchedule], index) => {
      // Figure out the primary node key for each path item
      const pathNodeKeys = trainSchedule.path.map((pathItem) => {
        const nodeLocation = convertPathItemLocationToNodeLocation(pathItem.location);
        const node = state.getNodeByLocation(nodeLocation)!;
        return MacroEditorState.getPathKeyByNodeLocation(node.node_location);
      });

      const startTime = parseStartTime(trainSchedule.start_time, state.timetableType);
      const returnStartTime = returnTrainSchedule
        ? parseStartTime(returnTrainSchedule.start_time, state.timetableType)
        : null;

      // OSRD describes the path in terms of nodes, NGE describes it in terms
      // of sections between nodes. Iterate over path items two-by-two to
      // convert them.
      let prevPort: PortDto | null = null;
      return pathNodeKeys.slice(0, -1).map((sourceNodeKey, i) => {
        // returnTrainSchedule contains the same path as trainSchedule but in
        // reverse order. `trainSchedule.path.length - 1` is the index of the
        // last path item, subtracting `i` will iterate from the end of the
        // list to the start.
        const returnIndex = trainSchedule.path.length - 1 - i;

        const sourceNode = ngeNodesByPathKey[sourceNodeKey];
        const targetNodeKey = pathNodeKeys[i + 1];
        const targetNode = ngeNodesByPathKey[targetNodeKey];

        // Adding port
        const sourcePort = createPort(trainrunSectionId);
        sourceNode.ports.push(sourcePort);
        const targetPort = createPort(trainrunSectionId);
        targetNode.ports.push(targetPort);

        // Adding schedule
        const sourceScheduleEntry = trainSchedule.schedule!.find(
          (entry) => entry.at === trainSchedule.path[i].key
        );
        const targetScheduleEntry = trainSchedule.schedule!.find(
          (entry) => entry.at === trainSchedule.path[i + 1].key
        );
        const returnSourceScheduleEntry = returnTrainSchedule?.schedule?.find(
          (entry) => entry.at === returnTrainSchedule.path[returnIndex].key
        );
        const returnTargetScheduleEntry = returnTrainSchedule?.schedule?.find(
          (entry) => entry.at === returnTrainSchedule.path[returnIndex - 1].key
        );

        // Create a transition between the previous section and the one we're creating
        if (prevPort) {
          const transition = createTransition(prevPort.id, sourcePort.id);
          transition.isNonStopTransit = !sourceScheduleEntry?.stop_for;
          sourceNode.transitions.push(transition);
        }
        prevPort = targetPort;

        let sourceDeparture;
        if (i === 0) {
          sourceDeparture = createFirstDepartureTimeLock(sourceScheduleEntry, startTime);
        } else {
          sourceDeparture = createDepartureTimeLock(sourceScheduleEntry, startTime);
        }

        const targetArrival = createArrivalTimeLock(targetScheduleEntry, startTime);

        let targetDeparture = { ...DEFAULT_TIME_LOCK };
        if (returnStartTime) {
          if (returnIndex === 1) {
            targetDeparture = createTimeLock(Duration.zero, returnStartTime);
          } else {
            targetDeparture = createDepartureTimeLock(returnTargetScheduleEntry, returnStartTime);
          }
        } else if (returnIndex === 1) {
          targetDeparture = createTimeLock(Duration.zero, startTime);
        }

        let sourceArrival = { ...DEFAULT_TIME_LOCK };
        if (returnStartTime) {
          sourceArrival = createArrivalTimeLock(returnSourceScheduleEntry, returnStartTime);
        }

        const travelTime = { ...DEFAULT_TIME_LOCK };
        if (targetArrival.consecutiveTime !== null && sourceDeparture.consecutiveTime !== null) {
          travelTime.time = targetArrival.consecutiveTime - sourceDeparture.consecutiveTime;
          travelTime.consecutiveTime = travelTime.time;
        }

        const backwardTravelTime = { ...DEFAULT_TIME_LOCK };
        if (sourceArrival.consecutiveTime !== null && targetDeparture.consecutiveTime !== null) {
          backwardTravelTime.time = sourceArrival.consecutiveTime - targetDeparture.consecutiveTime;
          backwardTravelTime.consecutiveTime = backwardTravelTime.time;
        }

        // Minute symmetry
        const sourceSymmetry = Boolean(
          sourceDeparture.time &&
          sourceArrival.time &&
          (sourceDeparture.time + sourceArrival.time) % 60 === 0
        );
        const targetSymmetry = Boolean(
          targetDeparture.time &&
          targetArrival.time &&
          (targetDeparture.time + targetArrival.time) % 60 === 0
        );

        const trainrunSection = {
          id: trainrunSectionId,
          sourceNodeId: sourceNode.id,
          sourcePortId: sourcePort.id,
          targetNodeId: targetNode.id,
          targetPortId: targetPort.id,
          travelTime,
          backwardTravelTime,
          sourceDeparture,
          sourceArrival,
          targetDeparture,
          targetArrival,
          sourceSymmetry,
          targetSymmetry,
          numberOfStops: 0,
          trainrunId: index + 1,
          resourceId: state.ngeResource.id,
          path: {
            path: [],
            textPositions: [],
          },
          specificTrainrunSectionFrequencyId: 0,
          warnings: [],
        };

        trainrunSectionId += 1;
        return trainrunSection;
      });
    }
  );

  return {
    trainrunSections,
    nodes: Object.values(ngeNodesByPathKey),
  };
};

const getNgeLabels = (state: MacroEditorState): LabelDto[] =>
  [
    ...Array.from(state.nodeLabels).map((l) => ({
      label: l,
      labelGroupId: NODE_LABEL_GROUP.id,
      labelRef: LabelRef.Node,
    })),
    ...Array.from(state.trainrunLabels).map((l) => ({
      label: l,
      labelGroupId: TRAINRUN_LABEL_GROUP.id,
      labelRef: LabelRef.Trainrun,
    })),
    ...Array.from(state.noteLabels).map((l) => ({
      label: l,
      labelGroupId: NOTE_LABEL_GROUP.id,
      labelRef: LabelRef.Note,
    })),
  ].map((l, i) => ({ ...l, id: i }));

const getNoteLabelIds = (labelTexts: string[], state: MacroEditorState): number[] => {
  const labels = getNgeLabels(state);
  return labelTexts
    .map((text) => labels.find((label) => label.label === text)?.id)
    .filter((id): id is number => id !== undefined);
};

export const getNgeNote = (
  note: MacroNoteResponse,
  state: MacroEditorState
): FreeFloatingTextDto => ({
  id: note.id,
  x: note.x,
  y: note.y,
  width: 200,
  height: 100,
  title: note.title,
  text: note.text,
  backgroundColor: '#ffffff',
  textColor: '#000000',
  labelIds: getNoteLabelIds(note.labels, state),
});

/**
 * Return a compatible object for NGE.
 */
export const getNgeDto = (
  state: MacroEditorState,
  groupedTrainSchedules: (readonly [TrainScheduleResponse, TrainScheduleResponse | null])[],
  subCategories: SubCategory[],
  notes: MacroNoteResponse[]
): NetzgrafikDto => {
  const labels = getNgeLabels(state);

  const freeFloatingTexts = notes.map((note) => getNgeNote(note, state));

  const storedFilter = localStorage.getItem(localStorageFilterSettingKey(state.scenarioId));
  const filterSettings = storedFilter ? [JSON.parse(storedFilter) as FilterSettingDto] : [];
  const filterData: FilterDataDto = {
    filterSettings,
  };

  return {
    ...getNgeTrainrunSectionsWithNodes(state, groupedTrainSchedules, labels),
    trainruns: getNgeTrainruns(state, groupedTrainSchedules, labels),
    resources: [state.ngeResource],
    metadata: {
      netzgrafikColors: getNetzgrafikColors(subCategories),
      trainrunCategories: state.trainrunCategories,
      trainrunFrequencies: state.trainrunFrequencies,
      trainrunTimeCategories: DEFAULT_TRAINRUN_TIME_CATEGORIES,
      trafficSide:
        (localStorage.getItem('trafficSideNetworkGraph') as TrafficSide | undefined) ?? 'leftHand',
    },
    freeFloatingTexts,
    labels,
    labelGroups: [NODE_LABEL_GROUP, TRAINRUN_LABEL_GROUP, NOTE_LABEL_GROUP],
    filterData,
  };
};

const fetchTrainSchedulePathOps = async (
  infraId: number,
  trainSchedules: TrainScheduleResponse[],
  dispatch: AppDispatch
): Promise<TrainScheduleWithPathOps[]> => {
  const opRefs = getUniqueOpRefsFromTrainSchedules(trainSchedules);
  const ops = await dispatch(
    osrdEditoastApi.endpoints.matchAllOperationalPoints.initiate(
      {
        infraId,
        opRefs,
      },
      { subscribe: false }
    )
  ).unwrap();
  return addPathOpsToTrainSchedules(trainSchedules, opRefs, ops);
};

const groupCompatibleRoundTrips = (
  roundTripGroups: TrainScheduleRoundTripGroups
): (readonly [TrainScheduleWithPathOps, TrainScheduleWithPathOps | null])[] => {
  const incompatible = [];
  const compatible = [];
  for (const [a, b] of roundTripGroups.roundTrips) {
    if (checkRoundTripCompatible(a, b)) {
      compatible.push([a, b] as const);
    } else {
      incompatible.push(a, b);
    }
  }
  const oneWays = [...roundTripGroups.oneWays, ...roundTripGroups.others, ...incompatible].map(
    (trainSchedule) => [trainSchedule, null] as const
  );
  return [...oneWays, ...compatible];
};

export const loadNgeDto = async (
  state: MacroEditorState,
  timetableId: number,
  dispatch: AppDispatch,
  t: TFunction<'operational-studies'>
): Promise<NetzgrafikDto> => {
  const notesResult = await dispatch(
    osrdEditoastApi.endpoints.getMacroNotes.initiate(
      {
        scenarioId: state.scenarioId,
      },
      { subscribe: false }
    )
  ).unwrap();

  const notes = notesResult.results;

  const trainSchedulesPromise = dispatch(
    osrdEditoastApi.endpoints.getAllTimetableByIdTrainSchedules.initiate(
      { timetableId },
      { subscribe: false }
    )
  );
  const rawTrainSchedules = (await trainSchedulesPromise.unwrap()).filter(
    (trainSchedule) => trainSchedule.path.length >= 2
  );

  const trainSchedules = await fetchTrainSchedulePathOps(
    state.infraId,
    rawTrainSchedules,
    dispatch
  );

  const trainSchedulesById = new Map(
    trainSchedules.map((trainSchedule) => [trainSchedule.id, trainSchedule])
  );

  const trainScheduleRoundTripsPromise = dispatch(
    osrdEditoastApi.endpoints.getTimetableByIdRoundTrips.initiate(
      { id: timetableId },
      { subscribe: false }
    )
  );
  const { results: trainScheduleRoundTrips } = await trainScheduleRoundTripsPromise.unwrap();
  const roundTripGroups = groupRoundTrips(trainSchedulesById, trainScheduleRoundTrips);
  const groupedTrainSchedules = groupCompatibleRoundTrips(roundTripGroups);

  const { results: subCategories } = await dispatch(
    osrdEditoastApi.endpoints.getSubCategory.initiate({ page: 1 }, { subscribe: false })
  ).unwrap();

  await loadAndIndexNge(state, trainSchedules, dispatch, t, subCategories, notes);
  return getNgeDto(state, groupedTrainSchedules, subCategories, notes);
};
