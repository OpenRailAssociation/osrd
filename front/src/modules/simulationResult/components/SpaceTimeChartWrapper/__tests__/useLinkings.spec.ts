import { act } from '@testing-library/react';
import { renderHookWithStore } from 'store/__tests__';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { mockOsrdEditoastEndpoints } from 'common/api/__mocks__/osrdEditoastApi';
import {
  osrdEditoastApi,
  type PostTrainSchedulesLinkingsApiResponse,
} from 'common/api/osrdEditoastApi';
import { formatEditoastIdToTrainScheduleId } from 'utils/trainId';

import useLinkings from '../useLinkings';

const {
  getTimetableByIdConflicts,
  postTimetableByIdTrainScheduleLinkings,
  postTrainSchedulesLinkings,
  postTrainSchedulesLinkingsDelete,
} = mockOsrdEditoastEndpoints;

const TIMETABLE_ID = 1;
const TRAIN_SCHEDULE_IDS = [1, 2];
const LINKING: PostTrainSchedulesLinkingsApiResponse[number] = {
  id: 42,
  source: { type: 'unique', train_schedule_id: 1 },
  target: { type: 'unique', train_schedule_id: 2 },
};

/** Renders the hook next to the conflicts query, as the scenario view does. */
const renderLinkingsWithConflicts = async (
  existingLinkings: PostTrainSchedulesLinkingsApiResponse
) => {
  postTrainSchedulesLinkings.mockResolvedValue({ data: existingLinkings });

  const { result } = renderHookWithStore(() => {
    osrdEditoastApi.endpoints.getTimetableByIdConflicts.useQuery({ id: TIMETABLE_ID, infraId: 1 });
    return useLinkings({ timetableId: TIMETABLE_ID, trainScheduleIds: TRAIN_SCHEDULE_IDS });
  });

  await vi.waitFor(() => {
    expect(result.current.linkings).toHaveLength(existingLinkings.length);
    expect(getTimetableByIdConflicts).toHaveBeenCalledTimes(1);
  });
  return result;
};

describe('useLinkings', () => {
  beforeEach(() => {
    vi.resetAllMocks();
    getTimetableByIdConflicts.mockResolvedValue({ data: [] });
  });

  it('should compute the conflicts again once a linking is deleted', async () => {
    postTrainSchedulesLinkingsDelete.mockResolvedValue({ data: null });
    const result = await renderLinkingsWithConflicts([LINKING]);

    await act(() => result.current.deleteLinking(LINKING.id));

    expect(postTrainSchedulesLinkingsDelete).toHaveBeenCalledExactlyOnceWith({
      body: [LINKING.id],
    });
    await vi.waitFor(() => expect(getTimetableByIdConflicts).toHaveBeenCalledTimes(2));
  });

  it('should compute the conflicts again once a linking is created', async () => {
    postTimetableByIdTrainScheduleLinkings.mockResolvedValue({ data: [LINKING] });
    const result = await renderLinkingsWithConflicts([]);

    await act(() =>
      result.current.createLinking(
        formatEditoastIdToTrainScheduleId(1),
        formatEditoastIdToTrainScheduleId(2)
      )
    );

    expect(postTimetableByIdTrainScheduleLinkings).toHaveBeenCalledOnce();
    await vi.waitFor(() => expect(getTimetableByIdConflicts).toHaveBeenCalledTimes(2));
  });
});
