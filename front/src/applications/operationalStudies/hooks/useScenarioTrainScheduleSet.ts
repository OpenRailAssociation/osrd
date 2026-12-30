import { useCallback, useMemo } from 'react';

import { useTranslation } from 'react-i18next';

import { useTimetableContext } from 'applications/operationalStudies/hooks/useTimetableContext';
import {
  osrdEditoastApi,
  type CatalogEntry,
  type Timetable,
  type TrainSchedule,
  type TrainScheduleResponse,
} from 'common/api/osrdEditoastApi';
import {
  createExceptions,
  createTrainSchedules,
} from 'modules/trainSchedule/helpers/updateTrainScheduleHelpers';
import type { TrainScheduleWithDetails } from 'modules/trainSchedule/types';
import { useAppDispatch, type AppDispatch } from 'store';

import type { TrainScheduleSetImportType } from '../views/Scenario/components/ImportTrainScheduleSets/types';
import {
  isTrainScheduleSet,
  sortTrainScheduleSets,
  type TrainScheduleSetTimetable,
} from '../views/Scenario/components/Timetable/utils';
import { useScenarioContext } from './useScenarioContext';

// The timetable type is not part of the form: a train schedule set inherits it from the timetable
// it is created in, and it can never be updated afterwards (a set must stay homogeneous).
export type TrainScheduleSetFormData = Pick<
  TrainScheduleSetTimetable,
  'name' | 'description' | 'published'
> & {
  catalog?: { id: number; type: 'selected' } | { name: string; type: 'create' };
};

export type ImportTrainScheduleSetsPayload = Array<{
  type: TrainScheduleSetImportType;
  trainScheduleSet: TrainScheduleSetTimetable;
}>;

export type TrainSchedulesByTrainScheduleSet = {
  trainScheduleSet: Timetable;
  trains: TrainScheduleWithDetails[];
  catalog?: CatalogEntry;
};

export type TrainScheduleSetManager = {
  createSet: (data: TrainScheduleSetFormData) => Promise<void>;
  publishSet: (
    trainScheduleSet: TrainScheduleSetTimetable,
    data: TrainScheduleSetFormData
  ) => Promise<void>;
  getSetByCatalogAndName: (name: string, catalogId: number) => TrainScheduleSetTimetable | null;
  localCopySet: (trainScheduleSet: TrainScheduleSetTimetable) => Promise<void>;
  updateSet: (
    trainScheduleSet: TrainScheduleSetTimetable,
    data: TrainScheduleSetFormData
  ) => Promise<void>;
  removeSet: (trainScheduleSet: TrainScheduleSetTimetable) => Promise<void>;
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

  const { currentData: timetable } = osrdEditoastApi.endpoints.getTimetableById.useQuery({
    id: timetableId,
  });

  const innerTimetableIds = useMemo(
    () => timetable?.inners.map(({ timetable: inner }) => inner.id),
    [timetable]
  );

  const trainScheduleSets = useMemo(
    () => timetable?.inners.map(({ timetable: inner }) => inner).filter(isTrainScheduleSet),
    [timetable]
  );

  const { currentData: catalogEntries } = osrdEditoastApi.endpoints.getAllCatalogEntries.useQuery(
    {}
  );

  const dispatch = useAppDispatch();

  const [createCatalogEntryMutation] = osrdEditoastApi.endpoints.postCatalogEntries.useMutation();

  const [createTrainScheduleSetMutation] = osrdEditoastApi.endpoints.postTimetable.useMutation();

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
        timetableForm: {
          ...trainScheduleSetData,
          is_train_schedule_set: true,
          catalog_entry_id: catalogEntryId,
          type: timetableType,
        },
      }).unwrap();

      // When linking tss to a timetable, we need to provide the full list of already linked inner timetable ids
      // otherwise the missing ones are unlinked (needed when removing a local tss from a timetable)
      await linkTrainScheduleSetToTimetable({
        id: timetableId,
        body: {
          inner_timetable_ids: [...(innerTimetableIds ?? []), newTss.id],
        },
      }).unwrap();
    },
    [
      createTrainScheduleSetMutation,
      createCatalogEntryMutation,
      linkTrainScheduleSetToTimetable,
      timetableId,
      innerTimetableIds,
      timetableType,
    ]
  );

  const removeTrainScheduleSet = useCallback(
    async ({ id: timetableToRemoveId }: TrainScheduleSetTimetable): Promise<void> => {
      // When linking train schedule sets to a timetable, the backend expects the full list of inner timetables IDs.
      // Any ID not provided is automatically unlinked, so when removing one train schedule set
      // we must explicitly send all remaining IDs to avoid unlinking the others.
      await linkTrainScheduleSetToTimetable({
        id: timetableId,
        body: {
          inner_timetable_ids:
            innerTimetableIds?.filter((innerId) => innerId !== timetableToRemoveId) ?? [],
        },
      }).unwrap();

      // The train schedules are kept in a local state, so the ones of the unlinked set must be
      // dropped explicitly, otherwise they stay displayed until the page is reloaded.
      removeTrainSchedules(
        [...trainSchedules.values()]
          .filter((trainSchedule) => trainSchedule.timetable_id === timetableToRemoveId)
          .map((trainSchedule) => trainSchedule.id)
      );
    },
    [
      timetableId,
      innerTimetableIds,
      linkTrainScheduleSetToTimetable,
      trainSchedules,
      removeTrainSchedules,
    ]
  );

  const updateTrainScheduleSet = useCallback(
    async (
      trainScheduleSet: TrainScheduleSetTimetable,
      data: TrainScheduleSetFormData
    ): Promise<void> => {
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
        id: trainScheduleSet.id,
        timetablePatchForm: {
          ...trainScheduleSetData,
          catalog_entry_id: catalogEntryId,
        },
      }).unwrap();
    },
    [updateTrainScheduleSetMutation, createCatalogEntryMutation]
  );

  const localCopyTrainScheduleSet = useCallback(
    async (trainScheduleSet: TrainScheduleSetTimetable) => {
      // create a copy of the published train schedule set as unpublished
      const { id: _id, ...tssWithoutId } = trainScheduleSet;
      const newTss = await createTrainScheduleSetMutation({
        timetableForm: { ...tssWithoutId, published: false },
      }).unwrap();

      // link the new tss to the timetable and unlink the old published one
      await linkTrainScheduleSetToTimetable({
        id: timetableId,
        body: {
          inner_timetable_ids: [
            ...(innerTimetableIds?.filter((innerId) => innerId !== trainScheduleSet.id) ?? []),
            newTss.id,
          ],
        },
      }).unwrap();

      // copy all the trains that were attached to the old published tss
      const sourceTrainSchedules = [...trainSchedules.values()].filter(
        (trainSchedule) => trainSchedule.timetable_id === trainScheduleSet.id
      );

      // create the trains and attach them to the new local tss
      const createdTrains = await copyTrainSchedules(dispatch, newTss.id, sourceTrainSchedules);

      upsertTrainSchedules(createdTrains);
    },
    [
      createTrainScheduleSetMutation,
      linkTrainScheduleSetToTimetable,
      timetableId,
      innerTimetableIds,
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
      return found ?? null;
    },
    [trainScheduleSets]
  );

  const publishTrainScheduleSet = useCallback(
    async (
      trainScheduleSet: TrainScheduleSetTimetable,
      data: TrainScheduleSetFormData
    ): Promise<void> => {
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
      if (!innerTimetableIds) {
        throw new Error('Timetable train schedule sets not loaded');
      }

      const existingIds = innerTimetableIds;

      const newIds = [];
      const allTrainsToUpsert = [];

      for (const item of data) {
        if (item.type === 'reference') {
          // For reference imports, just link the existing train schedule set
          if (!existingIds.includes(item.trainScheduleSet.id)) {
            newIds.push(item.trainScheduleSet.id);
          }

          const referencedTrainSchedules = await getAllTimetableTrainSchedules({
            timetableId: item.trainScheduleSet.id,
          }).unwrap();

          allTrainsToUpsert.push(...referencedTrainSchedules);
        } else {
          // For copy imports, create a new train schedule set and copy the trains
          const sourceTrainSchedules = await getAllTimetableTrainSchedules({
            timetableId: item.trainScheduleSet.id,
          }).unwrap();

          const newTss = await createTrainScheduleSetMutation({
            timetableForm: {
              is_train_schedule_set: true,
              name: item.trainScheduleSet.name,
              catalog_entry_id: item.trainScheduleSet.catalog_entry_id,
              published: false,
              description: item.trainScheduleSet.description,
              type: timetableType,
            },
          }).unwrap();

          newIds.push(newTss.id);

          const createdTrains = await copyTrainSchedules(dispatch, newTss.id, sourceTrainSchedules);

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
      innerTimetableIds,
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
    if (!timetable || !trainScheduleSets) return null;

    // The sandbox is the timetable itself, holding the trains which are in no train schedule set
    const { inners: _inners, train_schedules_count: _count, ...sandbox } = timetable;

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

    const catalogEntriesIndex = new Map<number, CatalogEntry>();
    if (catalogEntries) {
      for (const catalogEntry of catalogEntries) {
        catalogEntriesIndex.set(catalogEntry.id, catalogEntry);
      }
    }

    return [sandbox, ...trainScheduleSets]
      .sort((a, b) => sortTrainScheduleSets(a, b, catalogEntriesIndex))
      .map((trainScheduleSet): TrainSchedulesByTrainScheduleSet => ({
        trainScheduleSet,
        trains: trainsByTimetableId.get(trainScheduleSet.id) || [],
        catalog: trainScheduleSet.catalog_entry_id
          ? catalogEntriesIndex.get(trainScheduleSet.catalog_entry_id)
          : undefined, // can happen if it's the sandbox
      }));
  }, [timetable, trainScheduleSets, catalogEntries, trainSchedulesWithDetails]);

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
