import { renderHook } from '@testing-library/react';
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

    const { result } = renderHook(() => useScenario());

    expect(result.current.scenario).toEqual(mockScenario);
    expect(mocks.dispatch).toHaveBeenCalledWith({
      type: 'operationalStudiesConf/updateInfraID',
      payload: mockScenario.infra_id,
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
