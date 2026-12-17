import { useCallback, useEffect, useMemo, useRef, useState } from 'react';

import type { NetzgrafikDto, Operation } from '@osrd-project/netzgrafik-frontend';
import { useTranslation } from 'react-i18next';

import {
  ItineraryModalContext,
  type ItineraryModalContextType,
  type TrainScheduleToEditData,
} from 'applications/operationalStudies/hooks/useItineraryModalContext';
import useMacroNoteEvents from 'applications/operationalStudies/hooks/useMacroNoteEvents';
import { useScenarioContext } from 'applications/operationalStudies/hooks/useScenarioContext';
import useScenarioData from 'applications/operationalStudies/hooks/useScenarioData';
import {
  TimetableContext,
  type TimetableContextType,
} from 'applications/operationalStudies/hooks/useTimetableContext';
import type { Board } from 'applications/operationalStudies/types';
import SimulationResults from 'applications/operationalStudies/views/Scenario/components/SimulationResults';
import type { MacroNoteResponse, TrainScheduleResponse } from 'common/api/osrdEditoastApi';
import { Loader } from 'common/Loaders';
import Conflicts from 'modules/conflict/components/Conflicts';
import useConflictsFilter from 'modules/conflict/hooks/useConflictsFilter';
import ScenarioLoaderMessage from 'modules/scenario/components/ScenarioLoaderMessage';
import ChronogramWrapper from 'modules/simulationResult/components/Chronogram/ChronogramWrapper';
import type { PanelSelectionMode } from 'modules/simulationResult/components/SpaceTimeChartWrapper/CurveSelectionSidePanel';
import { setFailure } from 'reducers/main';
import type { TrainId } from 'reducers/osrdconf/types';
import { updateHoveredTrainId } from 'reducers/simulationResults';
import { useAppDispatch } from 'store';
import { Duration, type StartTime } from 'utils/duration';
import { castErrorToFailure } from 'utils/error';
import { usePrevious } from 'utils/hooks/state';

import BoardWrapper from './BoardWrapper';
import MacroEditorState from './MacroEditor/MacroEditorState';
import { handleOperation } from './MacroEditor/ngeToOsrd';
import { getNgeNote, loadNgeDto } from './MacroEditor/osrdToNge';
import ItineraryModal from './ManageTrainSchedule/Itinerary/ItineraryModal';
import NGE, { type NGEEndpoints } from './NGE';
import { HIDDEN_CHART_TOP_HEIGHT } from './SimulationResults/SimulationResults';
import TimetableBoardWrapper from './Timetable/TimetableBoardWrapper';
import { computeLatestMidnight } from './Timetable/utils';

type ScenarioContentProps = {
  activeBoards: Set<Board>;
  toggleBoard: (board: Board) => void;
};

const MACRO_EDITOR_HEIGHT = 776; // px
const MACRO_MIN_HEIGHT = 500;
const CHRONOGRAM_INITIAL_HEIGHT = 492;
const CHRONOGRAM_MIN_HEIGHT = 398;

const now = new Date();

const ScenarioContent = ({ activeBoards, toggleBoard }: ScenarioContentProps) => {
  const { t, i18n } = useTranslation('operational-studies');
  const dispatch = useAppDispatch();
  const { scenario, sandboxId } = useScenarioContext();

  const { infraId, timetableId, timetableType, isInfraLoaded } = useScenarioContext();

  const [trainScheduleToEditData, setTrainScheduleToEditData] = useState<TrainScheduleToEditData>();
  const [macroBoardHeight, setMacroBoardHeight] = useState<number>(MACRO_EDITOR_HEIGHT);
  const [chronogramHeight, setChronogramHeight] = useState<number>(CHRONOGRAM_INITIAL_HEIGHT);
  const [itineraryModalOpen, setItineraryModalOpen] = useState<boolean>(false);

  const itineraryModalContext = useMemo(
    (): ItineraryModalContextType => ({
      openItineraryModalToCreate() {
        setTrainScheduleToEditData(undefined);
        setItineraryModalOpen(true);
        dispatch(updateHoveredTrainId(undefined));
      },
      openItineraryModalToEdit(editData) {
        setTrainScheduleToEditData(editData);
        setItineraryModalOpen(true);
        dispatch(updateHoveredTrainId(undefined));
      },
      closeItineraryModal() {
        setItineraryModalOpen(false);
        setTrainScheduleToEditData(undefined);
      },
      isItineraryModalOpen: itineraryModalOpen,
      trainScheduleToEditData,
    }),
    [
      itineraryModalOpen,
      setItineraryModalOpen,
      trainScheduleToEditData,
      setTrainScheduleToEditData,
      dispatch,
    ]
  );

  const {
    trainSchedulesWithDetails,
    isTrainSchedulesLoading,
    trainSchedulesById,
    projectionData,
    conflicts,
    isConflictsLoading,
    hourlyTimetableDuration,
    upsertTrainSchedules,
    removeTrainSchedules,
    updateTrainScheduleDepartureTime,
    selectedTrainScheduleIds,
    setSelectedTrainScheduleIds,
  } = useScenarioData();

  const {
    showOnlySelectedTrain,
    handleToggleConflictsFilter,
    selectedTrainName,
    totalConflictsCount,
    selectedTrainConflictsCount,
    displayedConflicts,
  } = useConflictsFilter(trainSchedulesById, conflicts, isConflictsLoading);

  const macroEditorState = useRef<MacroEditorState>(null);
  const ngeRef = useRef<NGEEndpoints>(null);
  const lastNgeOperationPromise = useRef(Promise.resolve());
  const [ngeDto, setNgeDto] = useState<NetzgrafikDto>();
  const [ngeIsLoading, setNGEIsLoading] = useState(true);
  const [isScrollingToTimeStopsTable, setIsScrollingToTimeStopsTable] = useState(false);

  const openAndScrollToTableBoard = useCallback(() => {
    if (!activeBoards.has('table')) {
      toggleBoard('table');
    }
    setIsScrollingToTimeStopsTable(true);
  }, [activeBoards, toggleBoard]);

  const refreshNge = useCallback(async () => {
    if (!activeBoards.has('macro')) return;
    const state = new MacroEditorState(infraId, scenario.id, timetableId, timetableType);

    const dto = await loadNgeDto(state, timetableId, dispatch, t);
    macroEditorState.current = state;
    setNgeDto(dto);
  }, [dispatch, infraId, scenario.id, timetableId, timetableType, activeBoards, t]);

  const upsertTrainSchedulesWithNge = useCallback(
    (updatedTrainSchedules: TrainScheduleResponse[]) => {
      upsertTrainSchedules(updatedTrainSchedules);
      void refreshNge();
    },
    [upsertTrainSchedules, refreshNge]
  );

  const removeTrainSchedulesWithNge = useCallback(
    (trainScheduleIds: number[]) => {
      removeTrainSchedules(trainScheduleIds);
      void refreshNge();
    },
    [removeTrainSchedules, refreshNge]
  );

  const updateTrainScheduleDepartureTimeWithNge = useCallback(
    async (
      draggedTrainId: TrainId,
      newDeparture: StartTime,
      panelSelectionMode?: PanelSelectionMode
    ) => {
      await updateTrainScheduleDepartureTime(draggedTrainId, newDeparture, panelSelectionMode);
      void refreshNge();
    },
    [updateTrainScheduleDepartureTime, refreshNge]
  );

  const timetableContext = useMemo(
    (): TimetableContextType => ({
      trainSchedules: trainSchedulesById,
      upsertTrainSchedules: upsertTrainSchedulesWithNge,
      removeTrainSchedules: removeTrainSchedulesWithNge,
      updateTrainScheduleDepartureTime: updateTrainScheduleDepartureTimeWithNge,
    }),
    [
      trainSchedulesById,
      upsertTrainSchedulesWithNge,
      removeTrainSchedulesWithNge,
      updateTrainScheduleDepartureTimeWithNge,
    ]
  );

  const simulationResultBoards: Board[] = ['std', 'table', 'sdd', 'map'];
  const isBoardSimulationResultsActive = simulationResultBoards.some((board) =>
    activeBoards.has(board)
  );

  const prevMacroActive = usePrevious(activeBoards.has('macro'));

  useEffect(() => {
    if (activeBoards.has('macro')) {
      if (!prevMacroActive) setNGEIsLoading(true);
      void refreshNge();
    }
    /* eslint-disable-next-line react-hooks/exhaustive-deps */
  }, [activeBoards.has('macro'), i18n.language, refreshNge]);

  const handleNGEOperation = (operation: Operation, netzgrafikDto: NetzgrafikDto) => {
    // Wait for the previous handler to complete before starting the next one
    lastNgeOperationPromise.current = lastNgeOperationPromise.current.then(async () => {
      try {
        await handleOperation({
          operation,
          netzgrafikDto,
          tssTimetableId: sandboxId,
          infraId,
          state: macroEditorState.current!,
          dispatch,
          addUpsertedTrainSchedules: upsertTrainSchedules,
          addDeletedTrainScheduleIds: removeTrainSchedules,
        });
      } catch (err) {
        console.error(err);
        dispatch(setFailure(castErrorToFailure(err)));
      }
    });
  };

  const handleNGELoad = useCallback(() => setNGEIsLoading(false), []);

  // TODO: temporary workaround until events carry a client id and our own echoes can be ignored
  // (see https://github.com/OpenRailAssociation/osrd/issues/20141).
  // Notes events go through the same queue as the NGE operations: the echo of a note created
  // from this client is then handled once its NGE and DB ids have been mapped.
  const enqueueNgeTask = (task: () => void) => {
    lastNgeOperationPromise.current = lastNgeOperationPromise.current.then(() => {
      try {
        task();
      } catch (err) {
        console.error(err);
      }
    });
  };

  const handleNoteUpsert = (note: MacroNoteResponse) =>
    enqueueNgeTask(() => {
      const state = macroEditorState.current;
      const nge = ngeRef.current;
      if (!state || !nge) return;

      const ngeNote = getNgeNote(note, state);
      const ngeId = state.getNgeIdForNote(note.id);
      if (ngeId !== undefined) {
        nge.updateNote({ ...ngeNote, id: ngeId });
      } else {
        // NGE allocates the id of a created note
        const { id: _id, ...ngeNoteFields } = ngeNote;
        state.setDbIdForNote(nge.createNote(ngeNoteFields).id, note.id);
      }
    });

  const handleNoteDelete = (noteId: number) =>
    enqueueNgeTask(() => {
      const state = macroEditorState.current;
      const nge = ngeRef.current;
      const ngeId = state?.getNgeIdForNote(noteId);
      // No NGE id: the note was already deleted from this client
      if (!state || !nge || ngeId === undefined) return;

      nge.deleteNote(ngeId);
      state.removeNoteMapping(ngeId);
    });

  useMacroNoteEvents({
    enabled: activeBoards.has('macro'),
    onUpsert: handleNoteUpsert,
    onDelete: handleNoteDelete,
  });

  const defaultStartTime = useMemo(
    () =>
      timetableType === 'CALENDAR'
        ? computeLatestMidnight([...trainSchedulesById.values()], now)
        : Duration.zero,
    [timetableType, trainSchedulesById]
  );

  return (
    <TimetableContext.Provider value={timetableContext}>
      <ItineraryModalContext.Provider value={itineraryModalContext}>
        <main className="scenario scenario-content-v2">
          {itineraryModalOpen && (
            <ItineraryModal
              onTrainCreated={openAndScrollToTableBoard}
              trainScheduleToEditData={trainScheduleToEditData}
              defaultStartTime={defaultStartTime}
            />
          )}
          <div
            data-testid="scenario-left-column"
            className="left-column"
            style={{ display: activeBoards.has('trains') ? 'block' : 'none' }}
          >
            <div className="scenario-sidemenu">
              <TimetableBoardWrapper
                trainSchedulesWithDetails={trainSchedulesWithDetails}
                isTrainSchedulesLoading={isTrainSchedulesLoading}
                refreshNge={refreshNge}
                projectingOnSimulatedPathException={
                  projectionData?.projectingOnSimulatedPathException
                }
                selectedTrainScheduleIds={selectedTrainScheduleIds}
                setSelectedTrainScheduleIds={setSelectedTrainScheduleIds}
              />
            </div>
          </div>
          <div className="center-column">
            {!isInfraLoaded && !itineraryModalOpen && <ScenarioLoaderMessage />}
            <div className="scenario-results" data-testid="scenario-results">
              {/* STD / TABLES / SDD / MAP */}
              {isInfraLoaded && isBoardSimulationResultsActive && (
                <SimulationResults
                  scenarioData={{ name: scenario.name, infraName: scenario.infra_name }}
                  projectionData={projectionData}
                  conflicts={conflicts}
                  trainSchedulesWithDetails={trainSchedulesWithDetails}
                  activeBoards={activeBoards}
                  hourlyTimetableDuration={hourlyTimetableDuration}
                  isScrollingToTimeStopsTable={isScrollingToTimeStopsTable}
                  setIsScrollingToTimeStopsTable={setIsScrollingToTimeStopsTable}
                />
              )}
              {/* MACRO */}
              {activeBoards.has('macro') && (
                <BoardWrapper
                  name={t('boards.macro')}
                  resizable={{
                    height: macroBoardHeight,
                    setHeight: setMacroBoardHeight,
                    minHeight: MACRO_MIN_HEIGHT,
                  }}
                >
                  <div className="osrd-simulation-container">
                    <div
                      data-testid="macro-editor"
                      className="chart-container"
                      style={{
                        height: `${macroBoardHeight - HIDDEN_CHART_TOP_HEIGHT}px`,
                      }}
                    >
                      {(!ngeDto || ngeIsLoading) && (
                        <Loader
                          msg={t('main.loadingMacroEditor')}
                          className="scenario-loader"
                          childClass="scenario-loader-msg"
                        />
                      )}
                      <NGE
                        ref={ngeRef}
                        activeFilterSettingId={ngeDto?.filterData.filterSettings.at(0)?.id}
                        dto={ngeDto}
                        onOperation={handleNGEOperation}
                        onLoad={handleNGELoad}
                      />
                    </div>
                  </div>
                </BoardWrapper>
              )}
              {/* CHRONOGRAM */}
              {timetableType === 'CALENDAR' &&
                isInfraLoaded &&
                trainSchedulesWithDetails.length > 0 && (
                  <BoardWrapper
                    hidden={!activeBoards.has('chronogram')}
                    name={t('boards.chronogram')}
                    resizable={{
                      height: chronogramHeight,
                      setHeight: setChronogramHeight,
                      minHeight: CHRONOGRAM_MIN_HEIGHT,
                    }}
                    withFooter
                  >
                    <div data-testid="chronogram" className="simulation-chronogram">
                      <ChronogramWrapper
                        timetableId={timetableId}
                        trainSchedulesWithDetails={trainSchedulesWithDetails}
                        chronogramHeight={chronogramHeight}
                      />
                    </div>
                  </BoardWrapper>
                )}
            </div>
          </div>
          {/* CONFLICTS */}
          <div
            className="right-column"
            data-testid="conflicts-list"
            style={{ display: activeBoards.has('conflicts') ? 'block' : 'none' }}
          >
            <BoardWrapper
              hidden={!activeBoards.has('conflicts')}
              name={t('main.conflicts.conflictsCount', { count: totalConflictsCount })}
              withFooter
            >
              <div className="conflicts-wrapper">
                {isConflictsLoading && (
                  <Loader
                    msg={t('main.loadingConflicts')}
                    className="scenario-loader"
                    childClass="scenario-loader-msg"
                  />
                )}
                <Conflicts
                  showOnlySelectedTrain={showOnlySelectedTrain}
                  onToggleFilter={handleToggleConflictsFilter}
                  selectedTrainName={selectedTrainName}
                  conflictsCount={selectedTrainConflictsCount}
                  displayedConflicts={displayedConflicts}
                />
              </div>
            </BoardWrapper>
          </div>
        </main>
      </ItineraryModalContext.Provider>
    </TimetableContext.Provider>
  );
};

export default ScenarioContent;
