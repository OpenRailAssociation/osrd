import { useEffect, useMemo, useState } from 'react';

import { skipToken } from '@reduxjs/toolkit/query';
import { useParams } from 'react-router-dom';

import { osrdEditoastApi, type TimetableType } from 'common/api/osrdEditoastApi';
import { useOsrdConfActions } from 'common/osrdContext';
import { updateTrainIdUsedForProjection } from 'reducers/simulationResults';
import { useAppDispatch } from 'store';
import { parseNumber } from 'utils/strings';

import { isSandbox } from '../views/Scenario/components/Timetable/utils';
import useUrlOrStorageParam from './useUrlOrStorageParam';

type SimulationParams = {
  scenarioId: string;
};

const useScenario = () => {
  const dispatch = useAppDispatch();
  const { updateInfraID } = useOsrdConfActions();

  const { scenarioId: urlScenarioId } = useParams() as SimulationParams;

  // The sandbox is stored per timetable, so that we never use the sandbox of another timetable
  // while the one of the active timetable is loading
  const [sandboxIdByTimetableId, setSandboxIdByTimetableId] = useState<
    Partial<Record<number, number>>
  >({});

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
  const sandboxId = currentTimetable ? sandboxIdByTimetableId[currentTimetable.id] : undefined;

  const { currentData: timetable } = osrdEditoastApi.endpoints.getTimetableById.useQuery(
    currentTimetable
      ? {
          id: currentTimetable.id,
        }
      : skipToken
  );
  const [postTimetable] = osrdEditoastApi.endpoints.postTimetable.useMutation();
  const [linkTrainscheduleSetToTimetable] =
    osrdEditoastApi.endpoints.putTimetableByIdInners.useMutation();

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

  // Ensure a sandbox train schedule set exists and is linked to the timetable
  useEffect(() => {
    const saveSandboxId = (timetableId: number, id: number) =>
      setSandboxIdByTimetableId((prev) => ({ ...prev, [timetableId]: id }));

    const checkAndCreateSandbox = async (timetableId: number, type: TimetableType) => {
      const sandbox = await postTimetable({
        timetableForm: {
          is_train_schedule_set: true,
          name: null, // sandbox never has a name
          description: '',
          published: false,
          type,
        },
      }).unwrap();

      saveSandboxId(timetableId, sandbox.id);

      await linkTrainscheduleSetToTimetable({
        id: timetableId,
        body: { inner_timetable_ids: [sandbox.id] },
      }).unwrap();
    };

    if (!timetable || !currentTimetable) return;

    const sandbox = timetable.inners.find(({ timetable: inner }) => isSandbox(inner));

    if (sandbox) {
      saveSandboxId(currentTimetable.id, sandbox.timetable.id);
      return;
    }

    void checkAndCreateSandbox(currentTimetable.id, currentTimetable.type);
    /* eslint-disable-next-line react-hooks/exhaustive-deps */
  }, [timetable, currentTimetable?.id, currentTimetable?.type]);

  return { scenario, timetable: currentTimetable, sandboxId };
};

export default useScenario;
