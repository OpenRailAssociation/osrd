import { useCallback, useMemo } from 'react';

import { useTranslation } from 'react-i18next';

import { useTimetableContext } from 'applications/operationalStudies/hooks/useTimetableContext';
import {
  osrdEditoastApi,
  type CatalogEntry,
  type TrainSchedule,
  type TrainScheduleResponse,
  type TrainScheduleSet,
} from 'common/api/osrdEditoastApi';
import {
  createExceptions,
  createTrainSchedules,
} from 'modules/trainSchedule/helpers/updateTrainScheduleHelpers';
import type { TrainScheduleWithDetails } from 'modules/trainSchedule/types';
import { useAppDispatch, type AppDispatch } from 'store';

import type { TrainScheduleSetImportType } from '../views/Scenario/components/ImportTrainScheduleSets/types';
import { sortTrainScheduleSets } from '../views/Scenario/components/Timetable/utils';
import { useScenarioContext } from './useScenarioContext';

// The timetable type is not part of the form: a train schedule set inherits it from the timetable
// it is created in, and it can never be updated afterwards (a set must stay homogeneous).
export type TrainScheduleSetFormData = Omit<
  TrainScheduleSet,
  'catalog_entry_id' | 'id' | 'type' | 'timetable_id'
> & {
  catalog?: { id: number; type: 'selected' } | { name: string; type: 'create' };
};

export type ImportTrainScheduleSetsPayload = Array<{
  type: TrainScheduleSetImportType;
  trainScheduleSet: TrainScheduleSet;
}>;

export type TrainSchedulesByTrainScheduleSet = {
  trainScheduleSet: TrainScheduleSet;
  trains: TrainScheduleWithDetails[];
  catalog?: CatalogEntry;
};

export type TrainScheduleSetManager = {
  createSet: (data: TrainScheduleSetFormData) => Promise<void>;
  publishSet: (trainScheduleSet: TrainScheduleSet, data: TrainScheduleSetFormData) => Promise<void>;
  getSetByCatalogAndName: (name: string, catalogId: number) => TrainScheduleSet | null;
  localCopySet: (trainScheduleSet: TrainScheduleSet) => Promise<void>;
  updateSet: (trainScheduleSet: TrainScheduleSet, data: TrainScheduleSetFormData) => Promise<void>;
  removeSet: (trainScheduleSet: TrainScheduleSet) => Promise<void>;
};

/**
 * Copy train schedules with their exceptions into a timetable.
 */
async function copyTrainSchedules(
  dispatch: AppDispatch,
  timetableId: number,
  sourceTrainSchedules: TrainScheduleResponse[]
): Promise<TrainScheduleResponse[]> {
  const trainsToCopy: TrainSchedule[] = sourceTrainSchedules.map(
    // Remove id and timetable_id from payload
    ({ id: _id, timetable_id: _timetable_id, ...train }) => train
  );

  const createdTrains = await createTrainSchedules(dispatch, timetableId, trainsToCopy);

  // The RTK response is frozen, so the trains with their exceptions go in a new array
  const copiedTrains: TrainScheduleResponse[] = [];

  // Copy exceptions
  for (const [i, createdTrain] of createdTrains.entries()) {
    if (!createdTrain.paced) {
      copiedTrains.push(createdTrain);
      continue;
    }

    const exceptions = trainsToCopy[i].paced?.exceptions ?? [];
    const createdException = await createExceptions(
      dispatch,
      exceptions.map(({ id: _exceptionId, ...exception }) => exception),
      createdTrain
    );

    copiedTrains.push({
      ...createdTrain,
      paced: {
        ...createdTrain.paced,
        exceptions: createdException.map(
          ({
            change_groups,
            train_schedule_id: _train_schedule_id,
            timetable_id: _timetable_id,
            ...rest
          }) => ({
            ...change_groups,
            ...rest,
            // TODO_EXCEPTION: remove this when drop key in the model
            key: '',
          })
        ),
      },
    });
  }

  return copiedTrains;
}

export default function useScenarioTrainScheduleSet(
  trainSchedulesWithDetails: TrainScheduleWithDetails[]
) {
  const { t } = useTranslation('operational-studies', {
    keyPrefix: 'main.timetable.trainScheduleSets.error',
  });

  const { timetableId, timetableType } = useScenarioContext();
  const { trainSchedules, upsertTrainSchedules, removeTrainSchedules } = useTimetableContext();

  const { currentData: trainScheduleSets } =
    osrdEditoastApi.endpoints.getTimetableByIdTrainScheduleSets.useQuery({ id: timetableId });

  const { currentData: catalogEntries } = osrdEditoastApi.endpoints.getAllCatalogEntries.useQuery(
    {}
  );

  const dispatch = useAppDispatch();

  const [createCatalogEntryMutation] = osrdEditoastApi.endpoints.postCatalogEntries.useMutation();

  const [createTrainScheduleSetMutation] =
    osrdEditoastApi.endpoints.postTrainScheduleSets.useMutation();

  const [updateTrainScheduleSetMutation] =
    osrdEditoastApi.endpoints.patchTimetableById.useMutation();

  const [linkTrainScheduleSetToTimetable] =
    osrdEditoastApi.endpoints.putTimetableByIdInners.useMutation();

  const [getAllTimetableTrainSchedules] =
    osrdEditoastApi.endpoints.getAllTimetableByIdTrainSchedules.useLazyQuery();

  const createTrainScheduleSet = useCallback(
    async (data: TrainScheduleSetFormData): Promise<void> => {
      let catalogEntryId: number | undefined;

      const { catalog, ...trainScheduleSetData } = data;

      if (catalog) {
        if (catalog.type === 'selected') {
          catalogEntryId = catalog.id;
        }

        if (catalog.type === 'create') {
          const newCatalog = await createCatalogEntryMutation({
            catalogEntryForm: { name: catalog.name },
          }).unwrap();
          catalogEntryId = newCatalog.id;
        }
      }

      const newTss = await createTrainScheduleSetMutation({
        trainScheduleSetForm: {
          ...trainScheduleSetData,
          catalog_entry_id: catalogEntryId,
          type: timetableType,
        },
      }).unwrap();

      // When linking tss to a timetable, we need to provide the full list of tss ids otherwise
      // the missing ones are unlinked (needed when removing a local tss from a timetable)
      await linkTrainScheduleSetToTimetable({
        id: timetableId,
        body: {
          inner_timetable_ids: [
            ...(trainScheduleSets?.map((tss) => tss.timetable_id) ?? []),
            newTss.timetable_id,
          ],
        },
      }).unwrap();
    },
    [
      createTrainScheduleSetMutation,
      createCatalogEntryMutation,
      linkTrainScheduleSetToTimetable,
      timetableId,
      trainScheduleSets,
      timetableType,
    ]
  );

  const removeTrainScheduleSet = useCallback(
    async ({ timetable_id }: TrainScheduleSet): Promise<void> => {
      // When linking train schedule sets to a timetable, the backend expects the full list of IDs.
      // Any ID not provided is automatically unlinked, so when removing one train schedule set
      // we must explicitly send all remaining IDs to avoid unlinking the others.
      await linkTrainScheduleSetToTimetable({
        id: timetableId,
        body: {
          inner_timetable_ids:
            trainScheduleSets
              ?.map((tss) => tss.timetable_id)
              .filter((tssTimetableId) => tssTimetableId !== timetable_id) ?? [],
        },
      }).unwrap();

      // The train schedules are kept in a local state, so the ones of the unlinked set must be
      // dropped explicitly, otherwise they stay displayed until the page is reloaded.
      removeTrainSchedules(
        [...trainSchedules.values()]
          .filter((trainSchedule) => trainSchedule.timetable_id === timetable_id)
          .map((trainSchedule) => trainSchedule.id)
      );
    },
    [
      timetableId,
      trainScheduleSets,
      linkTrainScheduleSetToTimetable,
      trainSchedules,
      removeTrainSchedules,
    ]
  );

  const updateTrainScheduleSet = useCallback(
    async (trainScheduleSet: TrainScheduleSet, data: TrainScheduleSetFormData): Promise<void> => {
      let catalogEntryId = trainScheduleSet.catalog_entry_id;

      const { catalog, ...trainScheduleSetData } = data;

      if (catalog) {
        if (catalog.type === 'selected') {
          catalogEntryId = catalog.id;
        }

        if (catalog.type === 'create') {
          const newCatalog = await createCatalogEntryMutation({
            catalogEntryForm: { name: catalog.name },
          }).unwrap();

          catalogEntryId = newCatalog.id;
        }
      }

      await updateTrainScheduleSetMutation({
        id: trainScheduleSet.timetable_id,
        timetablePatchForm: {
          ...trainScheduleSetData,
          catalog_entry_id: catalogEntryId,
        },
      }).unwrap();
    },
    [updateTrainScheduleSetMutation, createCatalogEntryMutation]
  );

  const localCopyTrainScheduleSet = useCallback(
    async (trainScheduleSet: TrainScheduleSet) => {
      // create a copy of the published train schedule set as unpublished
      const { id: _id, ...tssWithoutId } = trainScheduleSet;
      const newTss = await createTrainScheduleSetMutation({
        trainScheduleSetForm: { ...tssWithoutId, published: false },
      }).unwrap();

      // link the new tss to the timetable and unlink the old published one
      await linkTrainScheduleSetToTimetable({
        id: timetableId,
        body: {
          inner_timetable_ids: [
            ...(trainScheduleSets
              ?.filter((tss) => tss.timetable_id !== trainScheduleSet.timetable_id)
              .map((tss) => tss.timetable_id) ?? []),
            newTss.timetable_id,
          ],
        },
      }).unwrap();

      // copy all the trains that were attached to the old published tss
      const sourceTrainSchedules = [...trainSchedules.values()].filter(
        (trainSchedule) => trainSchedule.timetable_id === trainScheduleSet.timetable_id
      );

      // create the trains and attach them to the new local tss
      const createdTrains = await copyTrainSchedules(
        dispatch,
        newTss.timetable_id,
        sourceTrainSchedules
      );

      upsertTrainSchedules(createdTrains);
    },
    [
      createTrainScheduleSetMutation,
      linkTrainScheduleSetToTimetable,
      timetableId,
      trainScheduleSets,
      trainSchedules,
      dispatch,
      upsertTrainSchedules,
    ]
  );

  const getTrainScheduleSetByCatalogAndName = useCallback(
    (name: string, catalogId: number) => {
      const found = trainScheduleSets?.find(
        (tss) => tss.catalog_entry_id === catalogId && tss.name === name && tss.published
      );
      return found || null;
    },
    [trainScheduleSets]
  );

  const publishTrainScheduleSet = useCallback(
    async (trainScheduleSet: TrainScheduleSet, data: TrainScheduleSetFormData): Promise<void> => {
      // Do some checks
      if (trainScheduleSet.published) {
        throw new Error(t('alreadyPublished'));
      }

      if (!data.catalog) {
        throw new Error(t('catalogEntryRequired'));
      }

      if (!data.name) {
        throw new Error(t('nameRequired'));
      }

      if ('id' in data.catalog) {
        const foundSameName = getTrainScheduleSetByCatalogAndName(data.name, data.catalog.id);

        if (foundSameName && foundSameName.id !== trainScheduleSet.id) {
          throw new Error(t('tssNameDuplicate', { name: data.name, catalogId: data.catalog.id }));
        }
      }

      await updateTrainScheduleSet(trainScheduleSet, { ...data, published: true });
    },
    [t, getTrainScheduleSetByCatalogAndName, updateTrainScheduleSet]
  );

  const importTrainScheduleSets = useCallback(
    async (data: ImportTrainScheduleSetsPayload) => {
      if (!trainScheduleSets) {
        throw new Error('Timetable train schedule sets not loaded');
      }

      const existingIds = trainScheduleSets.map((tss) => tss.timetable_id);

      const newIds = [];
      const allTrainsToUpsert = [];

      for (const item of data) {
        if (item.type === 'reference') {
          // For reference imports, just link the existing train schedule set
          if (!existingIds.includes(item.trainScheduleSet.timetable_id)) {
            newIds.push(item.trainScheduleSet.timetable_id);
          }

          const referencedTrainSchedules = await getAllTimetableTrainSchedules({
            timetableId: item.trainScheduleSet.timetable_id,
          }).unwrap();

          allTrainsToUpsert.push(...referencedTrainSchedules);
        } else {
          // For copy imports, create a new train schedule set and copy the trains
          const sourceTrainSchedules = await getAllTimetableTrainSchedules({
            timetableId: item.trainScheduleSet.timetable_id,
          }).unwrap();

          const newTss = await createTrainScheduleSetMutation({
            trainScheduleSetForm: {
              name: item.trainScheduleSet.name,
              catalog_entry_id: item.trainScheduleSet.catalog_entry_id,
              published: false,
              description: item.trainScheduleSet.description,
              type: timetableType,
            },
          }).unwrap();

          newIds.push(newTss.timetable_id);

          const createdTrains = await copyTrainSchedules(
            dispatch,
            newTss.timetable_id,
            sourceTrainSchedules
          );

          allTrainsToUpsert.push(...createdTrains);
        }
      }

      const mergedIds = [...existingIds, ...newIds];

      await linkTrainScheduleSetToTimetable({
        id: timetableId,
        body: {
          inner_timetable_ids: mergedIds,
        },
      }).unwrap();

      if (allTrainsToUpsert.length > 0) {
        upsertTrainSchedules(allTrainsToUpsert);
      }
    },
    [
      trainScheduleSets,
      getAllTimetableTrainSchedules,
      createTrainScheduleSetMutation,
      linkTrainScheduleSetToTimetable,
      timetableId,
      upsertTrainSchedules,
      timetableType,
      dispatch,
    ]
  );

  const trainSchedulesByTrainScheduleSets = useMemo(() => {
    if (!trainScheduleSets) return null;

    // We group trains by the timetable of their trainScheduleSet
    const trainsByTimetableId = new Map<number, TrainScheduleWithDetails[]>();
    for (const trainSchedule of trainSchedulesWithDetails) {
      const trainScheduleInIndex = trainsByTimetableId.get(trainSchedule.timetable_id);
      if (!trainScheduleInIndex) {
        trainsByTimetableId.set(trainSchedule.timetable_id, [trainSchedule]);
      } else {
        trainsByTimetableId.set(trainSchedule.timetable_id, [
          ...trainScheduleInIndex,
          trainSchedule,
        ]);
      }
    }

    const trainScheduleSetsById = new Map<number, TrainScheduleSet>();
    for (const trainScheduleSet of trainScheduleSets) {
      trainScheduleSetsById.set(trainScheduleSet.id, trainScheduleSet);
    }

    const catalogEntriesIndex = new Map<number, CatalogEntry>();
    if (catalogEntries) {
      for (const catalogEntry of catalogEntries) {
        catalogEntriesIndex.set(catalogEntry.id, catalogEntry);
      }
    }

    return Array.from(trainScheduleSetsById.values())
      .sort((a, b) => sortTrainScheduleSets(a, b, catalogEntriesIndex))
      .map((trainScheduleSet): TrainSchedulesByTrainScheduleSet => ({
        trainScheduleSet,
        trains: trainsByTimetableId.get(trainScheduleSet.timetable_id) || [],
        catalog: trainScheduleSet.catalog_entry_id
          ? catalogEntriesIndex.get(trainScheduleSet.catalog_entry_id)
          : undefined, // can happen if it's the sandbox
      }));
  }, [trainScheduleSets, catalogEntries, trainSchedulesWithDetails]);

  const manageTrainScheduleSet = useMemo(
    (): TrainScheduleSetManager => ({
      createSet: createTrainScheduleSet,
      publishSet: publishTrainScheduleSet,
      getSetByCatalogAndName: getTrainScheduleSetByCatalogAndName,
      localCopySet: localCopyTrainScheduleSet,
      updateSet: updateTrainScheduleSet,
      removeSet: removeTrainScheduleSet,
    }),
    [
      createTrainScheduleSet,
      publishTrainScheduleSet,
      getTrainScheduleSetByCatalogAndName,
      localCopyTrainScheduleSet,
      updateTrainScheduleSet,
      removeTrainScheduleSet,
    ]
  );

  return {
    catalogEntries: catalogEntries ?? [],
    trainSchedulesByTrainScheduleSets,
    manageTrainScheduleSet,
    importTrainScheduleSets,
  } satisfies {
    catalogEntries?: CatalogEntry[];
    trainSchedulesByTrainScheduleSets: TrainSchedulesByTrainScheduleSet[] | null;
    manageTrainScheduleSet: TrainScheduleSetManager;
    importTrainScheduleSets: (data: ImportTrainScheduleSetsPayload) => Promise<void>;
  };
}
