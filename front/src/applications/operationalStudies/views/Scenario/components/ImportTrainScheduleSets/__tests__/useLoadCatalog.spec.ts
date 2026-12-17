import { waitFor } from '@testing-library/react';
import { renderHookWithStore } from 'store/__tests__';
import { describe, it, expect, vi, beforeEach } from 'vitest';

import { mockOsrdEditoastEndpoints } from 'common/api/__mocks__/osrdEditoastApi';
import type { ApiError } from 'common/api/baseGeneratedApis';
import type { CatalogEntry, TimetableResponse } from 'common/api/osrdEditoastApi';

import useLoadCatalog from '../useLoadCatalog';

const TIMETABLE_ID = 100;

const { mockUseScenarioContext } = vi.hoisted(() => ({
  mockUseScenarioContext: vi.fn(),
}));

vi.mock('applications/operationalStudies/hooks/useScenarioContext', () => ({
  useScenarioContext: mockUseScenarioContext,
}));

const { getAllCatalogEntries, getAllTimetables, getTimetableById } = mockOsrdEditoastEndpoints;

const catalogEntryWithTrainScheduleSets: CatalogEntry = { id: 1, name: 'Catalog entry 1' };
const catalogEntryWithoutTrainScheduleSets: CatalogEntry = { id: 2, name: 'Catalog entry 2' };

const trainScheduleSet1: TimetableResponse = {
  id: 10,
  catalog_entry_id: catalogEntryWithTrainScheduleSets.id,
  description: 'TrainScheduleSet 1',
  name: 'TrainScheduleSet 1',
  is_train_schedule_set: true,
  published: true,
  type: 'CALENDAR',
  inners: [],
  train_schedules_count: 5,
};

const trainScheduleSet2: TimetableResponse = {
  id: 11,
  catalog_entry_id: catalogEntryWithTrainScheduleSets.id,
  description: 'TrainScheduleSet 2',
  name: 'TrainScheduleSet 2',
  is_train_schedule_set: true,
  published: true,
  type: 'CALENDAR',
  inners: [],
  train_schedules_count: 2,
};

const scenarioTimetable: TimetableResponse = {
  id: TIMETABLE_ID,
  description: 'Scenario Timetable',
  is_train_schedule_set: false,
  published: false,
  type: 'CALENDAR',
  inners: [],
  train_schedules_count: 0,
};

describe('useLoadCatalog', () => {
  beforeEach(() => {
    vi.clearAllMocks();

    mockUseScenarioContext.mockReturnValue({
      timetableId: TIMETABLE_ID,
      timetableType: 'CALENDAR',
    });

    getAllCatalogEntries.mockResolvedValue({
      data: [catalogEntryWithTrainScheduleSets, catalogEntryWithoutTrainScheduleSets],
    });
    getTimetableById.mockResolvedValue({ data: scenarioTimetable });

    getAllTimetables.mockImplementation(({ catalogEntryId }) => {
      if (catalogEntryId === catalogEntryWithTrainScheduleSets.id) {
        return { data: [trainScheduleSet1, trainScheduleSet2] };
      }
      return { data: [] };
    });
  });

  it('should build the catalog and train schedule sets maps, skipping entries with no train schedule set', async () => {
    const { result } = renderHookWithStore(() => useLoadCatalog());

    await waitFor(() => expect(result.current.data).not.toBeNull());

    expect(result.current.loading).toBe(false);

    expect(getAllTimetables).toHaveBeenCalledWith({
      isTrainScheduleSet: true,
      catalogEntryId: catalogEntryWithTrainScheduleSets.id,
      published: true,
      type: 'CALENDAR',
    });

    expect(getAllTimetables).toHaveBeenCalledWith({
      isTrainScheduleSet: true,
      catalogEntryId: catalogEntryWithoutTrainScheduleSets.id,
      published: true,
      type: 'CALENDAR',
    });

    // Entry with no train schedule sets should be skipped, so the catalog should only contain the entry with trains
    expect(result.current.data?.catalog.size).toBe(1);

    expect(result.current.data?.catalog.get(catalogEntryWithTrainScheduleSets.id)).toEqual({
      ...catalogEntryWithTrainScheduleSets,
      trainScheduleSetIds: [trainScheduleSet1.id, trainScheduleSet2.id],
    });

    expect(result.current.data?.catalog.has(catalogEntryWithoutTrainScheduleSets.id)).toBe(false);

    expect(result.current.data?.trainScheduleSets.get(trainScheduleSet1.id)).toEqual(
      trainScheduleSet1
    );

    expect(result.current.data?.trainScheduleSets.get(trainScheduleSet2.id)).toEqual(
      trainScheduleSet2
    );

    expect(result.current.error).toBeNull();
  });

  it('should only request train schedule sets matching the timetable type', async () => {
    mockUseScenarioContext.mockReturnValue({
      timetableId: TIMETABLE_ID,
      timetableType: 'HOURLY',
    });

    const { result } = renderHookWithStore(() => useLoadCatalog());

    await waitFor(() => expect(result.current.data).not.toBeNull());

    expect(getAllTimetables).toHaveBeenCalledWith({
      isTrainScheduleSet: true,
      catalogEntryId: catalogEntryWithTrainScheduleSets.id,
      published: true,
      type: 'HOURLY',
    });

    expect(getAllTimetables).not.toHaveBeenCalledWith(
      expect.objectContaining({ type: 'CALENDAR' })
    );
    expect(getAllTimetables).not.toHaveBeenCalledWith(
      expect.objectContaining({ isTrainScheduleSet: false })
    );
  });

  it('should mark train schedule sets already linked to the timetable as already imported', async () => {
    getTimetableById.mockResolvedValue({
      data: {
        ...scenarioTimetable,
        inners: [
          { timetable: trainScheduleSet1 },
          { timetable: { ...trainScheduleSet2, catalog_entry_id: null } },
        ],
      },
    });

    const { result } = renderHookWithStore(() => useLoadCatalog());

    await waitFor(() => expect(result.current.data).not.toBeNull());

    expect(result.current.trainScheduleSetsAlreadyImported.has(trainScheduleSet1.id)).toBe(true);

    expect(result.current.trainScheduleSetsAlreadyImported.has(trainScheduleSet2.id)).toBe(false);
  });

  it('should set an error and stop loading when fetching a train schedule set fails', async () => {
    const someApiError: ApiError = {
      status: 500,
      data: { type: 'InternalError', message: 'Api error', context: {} },
    };
    getAllTimetables.mockResolvedValue({ error: someApiError });

    const { result } = renderHookWithStore(() => useLoadCatalog());

    await waitFor(() => expect(result.current.error).not.toBeNull());

    expect(result.current.loading).toBe(false);

    expect(result.current.error).toEqual(someApiError);

    expect(result.current.data).toBeNull();
  });

  it('should early return if catalogData is undefined', async () => {
    // Never-resolving promise: catalogData stays undefined for the whole test
    getAllCatalogEntries.mockReturnValue(new Promise<never>(() => {}));

    const { result } = renderHookWithStore(() => useLoadCatalog());

    expect(getAllTimetables).not.toHaveBeenCalled();

    expect(result.current.loading).toBe(false);

    expect(result.current.data).toBeNull();
  });
});
