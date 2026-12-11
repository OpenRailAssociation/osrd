import { renderHook, waitFor } from '@testing-library/react';
import { describe, it, expect, vi, afterEach, beforeEach } from 'vitest';

import useScenario from '../useScenario';

const mocks = vi.hoisted(() => ({
  useParams: vi.fn(),
  dispatch: vi.fn(),
  updateInfraID: vi.fn((id: number | undefined) => ({
    type: 'operationalStudiesConf/updateInfraID',
    payload: id,
  })),
  updateTrainIdUsedForProjection: vi.fn((id: unknown) => ({
    type: 'simulationResults/updateTrainIdUsedForProjection',
    payload: id,
  })),
  useGetScenario: vi.fn(),
  useGetTimetableById: vi.fn(),
  postTimetable: vi.fn(),
  linkTrainScheduleSets: vi.fn(),
  getParamFromUrlOrStorage: vi.fn(),
  setParamsInUrlAndStorage: vi.fn(),
}));

vi.mock('react-router-dom', () => ({
  useParams: mocks.useParams,
}));

vi.mock('../useUrlOrStorageParam', () => ({
  default: () => ({
    getParamFromUrlOrStorage: mocks.getParamFromUrlOrStorage,
    setParamsInUrlAndStorage: mocks.setParamsInUrlAndStorage,
  }),
}));

vi.mock('store', () => ({
  useAppDispatch: () => mocks.dispatch,
}));

vi.mock('common/osrdContext', () => ({
  useOsrdConfActions: () => ({ updateInfraID: mocks.updateInfraID }),
}));

vi.mock('reducers/simulationResults', () => ({
  updateTrainIdUsedForProjection: mocks.updateTrainIdUsedForProjection,
}));

vi.mock('common/api/osrdEditoastApi', () => ({
  osrdEditoastApi: {
    endpoints: {
      getScenariosByScenarioId: { useQuery: mocks.useGetScenario },
      getTimetableById: { useQuery: mocks.useGetTimetableById },
      postTimetable: { useMutation: () => [mocks.postTimetable] },
      putTimetableByIdInners: { useMutation: () => [mocks.linkTrainScheduleSets] },
    },
  },
}));

const mockScenario = {
  id: 42,
  infra_id: 10,
  timetable_summaries: [{ id: 100, type: 'CALENDAR' }],
  name: 'Test Scenario',
};

describe('useScenario', () => {
  beforeEach(() => {
    mocks.useParams.mockReturnValue({ scenarioId: '42' });
    mocks.useGetScenario.mockReturnValue({
      data: undefined,
      isError: false,
      error: undefined,
    });
    mocks.useGetTimetableById.mockReturnValue({ currentData: undefined });
    mocks.postTimetable.mockReturnValue({
      unwrap: vi.fn().mockResolvedValue({ id: 1999 }),
    });
    mocks.linkTrainScheduleSets.mockReturnValue({
      unwrap: vi.fn().mockResolvedValue({}),
    });
  });

  afterEach(() => {
    vi.clearAllMocks();
  });

  it('should return the scenario and dispatch updateInfraID with the infra_id', () => {
    mocks.useGetScenario.mockReturnValue({
      data: mockScenario,
      isError: false,
      error: undefined,
    });
    mocks.useGetTimetableById.mockReturnValue({ currentData: { id: 100, inners: [] } });

    const { result } = renderHook(() => useScenario());

    expect(result.current.scenario).toEqual(mockScenario);
    expect(mocks.dispatch).toHaveBeenCalledWith({
      type: 'operationalStudiesConf/updateInfraID',
      payload: mockScenario.infra_id,
    });
  });

  it('should return existing sandboxId when a nameless train schedule set exists', () => {
    const sandbox = { id: 155, is_train_schedule_set: true, name: null };
    mocks.useGetScenario.mockReturnValue({
      data: mockScenario,
      isError: false,
      error: undefined,
    });
    mocks.useGetTimetableById.mockReturnValue({
      currentData: { id: 100, inners: [{ timetable: sandbox }] },
    });

    const { result } = renderHook(() => useScenario());

    expect(result.current.sandboxId).toBe(155);
    expect(mocks.postTimetable).not.toHaveBeenCalled();
  });

  it('should create a new sandbox and link it to the timetable when none exists', async () => {
    const namedTss = { id: 110, is_train_schedule_set: true, name: 'Named set' };
    mocks.useGetScenario.mockReturnValue({
      data: mockScenario,
      isError: false,
      error: undefined,
    });
    mocks.useGetTimetableById.mockReturnValue({
      currentData: { id: 100, inners: [{ timetable: namedTss }] },
    });

    const { result } = renderHook(() => useScenario());

    await waitFor(() => expect(result.current.sandboxId).toBe(1999));
    expect(mocks.postTimetable).toHaveBeenCalledWith({
      timetableForm: {
        is_train_schedule_set: true,
        name: null,
        description: '',
        published: false,
        type: 'CALENDAR',
      },
    });
    expect(mocks.linkTrainScheduleSets).toHaveBeenCalledWith({
      id: mockScenario.timetable_summaries[0].id,
      body: { inner_timetable_ids: [1999] },
    });
  });

  it('should create the sandbox with the timetable type of the scenario', async () => {
    mocks.useGetScenario.mockReturnValue({
      data: { ...mockScenario, timetable_summaries: [{ id: 100, type: 'HOURLY' }] },
      isError: false,
      error: undefined,
    });
    mocks.useGetTimetableById.mockReturnValue({
      currentData: {
        id: 100,
        inners: [{ timetable: { id: 110, is_train_schedule_set: true, name: 'Named set' } }],
      },
    });

    const { result } = renderHook(() => useScenario());

    await waitFor(() => expect(result.current.sandboxId).toBe(1999));
    expect(mocks.postTimetable).toHaveBeenCalledWith({
      timetableForm: expect.objectContaining({ type: 'HOURLY', is_train_schedule_set: true }),
    });
  });

  it('should only sync the timetable in the URL when the active timetable id changes', () => {
    mocks.useGetScenario.mockReturnValue({
      data: mockScenario,
      isError: false,
      error: undefined,
    });

    const { rerender } = renderHook(() => useScenario());

    expect(mocks.setParamsInUrlAndStorage).toHaveBeenCalledOnce();
    expect(mocks.setParamsInUrlAndStorage).toHaveBeenCalledWith('timetable', '100');

    // Refetched scenario: same timetable, but a new object
    mocks.useGetScenario.mockReturnValue({
      data: { ...mockScenario, timetable_summaries: [{ id: 100, type: 'CALENDAR' }] },
      isError: false,
      error: undefined,
    });
    rerender();

    expect(mocks.setParamsInUrlAndStorage).toHaveBeenCalledOnce();

    // Another timetable becomes the active one
    mocks.useGetScenario.mockReturnValue({
      data: { ...mockScenario, timetable_summaries: [{ id: 200, type: 'HOURLY' }] },
      isError: false,
      error: undefined,
    });
    rerender();

    expect(mocks.setParamsInUrlAndStorage).toHaveBeenCalledTimes(2);
    expect(mocks.setParamsInUrlAndStorage).toHaveBeenLastCalledWith('timetable', '200');
  });

  it('should reset infraID and trainIdUsedForProjection when no scenario is loaded', () => {
    mocks.useGetScenario.mockReturnValue({
      data: undefined,
      isError: false,
      error: undefined,
    });
    mocks.useGetTimetableById.mockReturnValue({ currentData: undefined });

    renderHook(() => useScenario());

    expect(mocks.dispatch).toHaveBeenCalledWith({
      type: 'operationalStudiesConf/updateInfraID',
      payload: undefined,
    });
    expect(mocks.dispatch).toHaveBeenCalledWith({
      type: 'simulationResults/updateTrainIdUsedForProjection',
      payload: undefined,
    });
  });

  it('should throw when scenarioId is missing from route params', () => {
    mocks.useParams.mockReturnValue({ scenarioId: undefined });
    mocks.useGetScenario.mockReturnValue({
      data: undefined,
      isError: false,
      error: undefined,
    });

    expect(() => renderHook(() => useScenario())).toThrow('Missing scenarioId');
  });

  it('should throw when the scenario API call returns an error', () => {
    const apiError = new Error('Network error');
    mocks.useGetScenario.mockReturnValue({
      data: undefined,
      isError: true,
      error: apiError,
    });

    expect(() => renderHook(() => useScenario())).toThrow('Network error');
  });
});
