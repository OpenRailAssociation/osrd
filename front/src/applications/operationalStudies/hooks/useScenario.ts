import { useEffect, useMemo } from 'react';

import { skipToken } from '@reduxjs/toolkit/query';
import { useParams } from 'react-router-dom';

import { osrdEditoastApi } from 'common/api/osrdEditoastApi';
import { useOsrdConfActions } from 'common/osrdContext';
import { updateTrainIdUsedForProjection } from 'reducers/simulationResults';
import { useAppDispatch } from 'store';
import { parseNumber } from 'utils/strings';

import useUrlOrStorageParam from './useUrlOrStorageParam';

type SimulationParams = {
  scenarioId: string;
};

const useScenario = () => {
  const dispatch = useAppDispatch();
  const { updateInfraID } = useOsrdConfActions();

  const { scenarioId: urlScenarioId } = useParams() as SimulationParams;

  const scenarioId = useMemo(() => parseNumber(urlScenarioId), [urlScenarioId]);

  const { getParamFromUrlOrStorage, setParamsInUrlAndStorage } = useUrlOrStorageParam('timetable');

  const {
    data: scenario,
    isError: isScenarioError,
    error: errorScenario,
  } = osrdEditoastApi.endpoints.getScenariosByScenarioId.useQuery(
    scenarioId
      ? {
          scenarioId: scenarioId,
        }
      : skipToken
  );

  // The active timetable is the one from the URL, or else from the local storage, or else the first one.
  const savedTimetableId = getParamFromUrlOrStorage('timetable');
  const currentTimetable =
    scenario?.timetable_summaries.find(({ id }) => id.toString() === savedTimetableId) ??
    scenario?.timetable_summaries.at(0);

  useEffect(() => {
    if (scenario) {
      dispatch(updateInfraID(scenario.infra_id));
    } else {
      dispatch(updateInfraID(undefined));
      dispatch(updateTrainIdUsedForProjection(undefined));
    }
    /* eslint-disable-next-line react-hooks/exhaustive-deps */
  }, [scenario]);

  const currentTimetableId = currentTimetable?.id;
  useEffect(() => {
    if (currentTimetableId !== undefined) {
      void setParamsInUrlAndStorage('timetable', currentTimetableId.toString());
    }
    /* eslint-disable-next-line react-hooks/exhaustive-deps */
  }, [currentTimetableId]);

  useEffect(() => {
    if (isScenarioError && errorScenario) throw errorScenario;
  }, [isScenarioError, errorScenario]);

  useEffect(() => {
    if (!scenarioId) {
      throw new Error('Missing scenarioId');
    }
  }, [scenarioId]);

  return { scenario, timetable: currentTimetable };
};

export default useScenario;
