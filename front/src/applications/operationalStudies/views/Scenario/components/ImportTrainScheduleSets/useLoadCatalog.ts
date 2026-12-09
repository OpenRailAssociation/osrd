import { useCallback, useEffect, useState } from 'react';

import { useScenarioContext } from 'applications/operationalStudies/hooks/useScenarioContext';
import type { ApiError } from 'common/api/baseGeneratedApis';
import { osrdEditoastApi } from 'common/api/osrdEditoastApi';

import { isTrainScheduleSet } from '../Timetable/utils';
import type { CatalogById, TrainScheduleSetById } from './types';

/**
 * Loads the train schedule set catalog for the scenario's timetable.
 *
 * For each catalog entry, fetches its published train schedule sets matching the timetable type;
 * entries with none are dropped from the result. A timetable can only import train schedule sets
 * of its own type, so a calendar timetable never sees hourly train schedule sets and vice versa.
 * Also exposes the set of train schedule set ids already imported into the timetable from the catalog.
 */
export default function useLoadCatalog() {
  const [loading, setLoading] = useState<boolean>(false);
  const [error, setError] = useState<ApiError | null>(null);
  const [data, setData] = useState<{
    catalog: CatalogById;
    trainScheduleSets: TrainScheduleSetById;
  } | null>(null);

  const { timetableId, timetableType } = useScenarioContext();

  const { currentData: catalogData } = osrdEditoastApi.endpoints.getAllCatalogEntries.useQuery({});

  const [getAllTimetables] = osrdEditoastApi.endpoints.getAllTimetables.useLazyQuery();

  const { data: timetable } = osrdEditoastApi.endpoints.getTimetableById.useQuery({
    id: timetableId,
  });

  const trainScheduleSetsAlreadyImported = new Set(
    timetable?.inners
      .filter(({ timetable: inner }) => inner.catalog_entry_id && isTrainScheduleSet(inner))
      .map(({ timetable: inner }) => inner.id)
  );

  const loadCatalog = useCallback(async () => {
    if (!catalogData) return;

    setLoading(true);
    try {
      const catalog: CatalogById = new Map();
      const trainScheduleSets: TrainScheduleSetById = new Map();

      const entriesTss = await Promise.all(
        catalogData.map((catalogEntry) =>
          getAllTimetables({
            isTrainScheduleSet: true,
            catalogEntryId: catalogEntry.id,
            published: true,
            type: timetableType,
          }).unwrap()
        )
      );

      catalogData.forEach((catalogEntry, index) => {
        const entryTss = entriesTss[index].filter(isTrainScheduleSet);

        if (entryTss.length > 0) {
          catalog.set(catalogEntry.id, {
            ...catalogEntry,
            trainScheduleSetIds: entryTss.map((tss) => tss.id),
          });

          for (const tss of entryTss) {
            trainScheduleSets.set(tss.id, tss);
          }
        }
      });

      setData({
        catalog,
        trainScheduleSets,
      });
    } catch (e) {
      setError(e as ApiError);
    } finally {
      setLoading(false);
    }
  }, [catalogData, getAllTimetables, timetableType]);

  /**
   * When hook is mounted
   * => load the catalog
   */
  useEffect(() => {
    /* eslint-disable-next-line react/set-state-in-effect */
    void loadCatalog();
  }, [loadCatalog]);

  return { loading, error, data, trainScheduleSetsAlreadyImported };
}
