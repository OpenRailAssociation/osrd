import { createStoreWithoutMiddleware } from 'store/utils';
import { describe, it, expect } from 'vitest';

import {
  ArrivalTimeTypes,
  StdcmStopTypes,
  MarginType,
  type ConsistData,
  type LinkedTrains,
  type StdcmSimulation,
} from 'applications/stdcm/types';
import type { LoadingGaugeType } from 'common/api/osrdEditoastApi';
import {
  stdcmConfInitialState,
  stdcmConfSlice,
  resetStdcmConfig,
  updateGridMarginAfter,
  updateGridMarginBefore,
  updateInitialConsist,
  updateMaxSpeed,
  updateStandardAllowance,
  updateStdcmPathStep,
  updateTotalLength,
  updateTotalMass,
  updateTowedRollingStockID,
  retainSimulation,
  selectSimulation,
  addStdcmSimulations,
  updateLoadingGauge,
  reverseItinerary,
} from 'reducers/osrdconf/stdcmConf';
import type { OsrdStdcmConfState, StandardAllowance, StdcmPathStep } from 'reducers/osrdconf/types';
import { Duration } from 'utils/duration';

import testCommonConfReducers from '../osrdConfCommon/__tests__/utils';

const createStore = (initialStateExtra?: Partial<OsrdStdcmConfState>) =>
  createStoreWithoutMiddleware({
    [stdcmConfSlice.name]: {
      ...stdcmConfInitialState,
      ...initialStateExtra,
    },
  });

function stdcmConfTestDataBuilder() {
  return {
    buildPercentageStandardAllowance: (value: number): StandardAllowance => ({
      value,
      type: MarginType.PERCENTAGE,
    }),
    buildTimeStandardAllowance: (value: number): StandardAllowance => ({
      value,
      type: MarginType.TIME_PER_DISTANCE,
    }),
    buildLinkedTrains(value?: Partial<LinkedTrains>): LinkedTrains {
      return {
        anteriorTrain: {
          date: '2025-02-06',
          time: '12:00',
          trainName: 'anterior train',
          ...value?.anteriorTrain,
        },
        posteriorTrain: {
          date: '2025-02-08',
          time: '12:00',
          trainName: 'posterior train',
          ...value?.posteriorTrain,
        },
      };
    },
  };
}

const testDataBuilder = {
  ...stdcmConfTestDataBuilder(),
};

const stdcmPathSteps: StdcmPathStep[] = [
  {
    operationalPoint: {
      id: '0',
      countryCode: 'FR',
      uic: 1,
      mainCode: 'A',
      secondaryCode: 'BV',
      name: 'Brest',
      coordinates: [48.38819835024553, -4.478289762812405],
    },
    key: '0',
    isVia: false,
    arrivalType: ArrivalTimeTypes.PRECISE_TIME,
    tolerances: {
      before: new Duration({ seconds: 60 }),
      after: new Duration({ seconds: 60 }),
    },
  },
  {
    operationalPoint: {
      id: '1',
      countryCode: 'FR',
      uic: 2,
      mainCode: 'B',
      secondaryCode: 'BV',
      name: 'Rennes',
      coordinates: [48.10326700633057, -1.6719908615098822],
    },
    key: '1',
    isVia: true,
    stopType: StdcmStopTypes.PASSAGE_TIME,
    consistChange: undefined,
  },
  {
    operationalPoint: {
      id: '2',
      countryCode: 'FR',
      uic: 3,
      mainCode: 'C',
      secondaryCode: 'BV',
      name: 'Lemans',
      coordinates: [47.99542250806296, 0.1918181738752042],
    },
    key: '2',
    isVia: true,
    stopType: StdcmStopTypes.PASSAGE_TIME,
    consistChange: undefined,
  },
  {
    operationalPoint: {
      id: '3',
      countryCode: 'FR',
      uic: 4,
      mainCode: 'D',
      secondaryCode: 'BV',
      name: 'Paris',
      coordinates: [48.904852473668086, 2.4369545094357736],
    },
    key: '3',
    isVia: true,
    stopType: StdcmStopTypes.PASSAGE_TIME,
    consistChange: undefined,
  },
  {
    operationalPoint: {
      id: '4',
      countryCode: 'FR',
      uic: 5,
      mainCode: 'E',
      secondaryCode: 'BV',
      name: 'Strasbourg',
      coordinates: [48.58505541984412, 7.73387081978364],
    },
    key: '4',
    isVia: false,
    arrivalType: ArrivalTimeTypes.PRECISE_TIME,
    tolerances: {
      before: new Duration({ seconds: 60 }),
      after: new Duration({ seconds: 60 }),
    },
  },
];

const initialStateSTDCMConfig = {
  rollingStockID: 10,
  speedLimitByTag: 'init-tag',
  stdcmPathSteps,
};

describe('stdcmConfReducers', () => {
  it('should return initial state', () => {
    const store = createStore();
    const state = store.getState()[stdcmConfSlice.name];
    expect(state).toEqual(stdcmConfInitialState);
  });

  describe('should handle margins update', () => {
    it('should handle updateStandardAllowance', () => {
      const initialTimeStandardAllowance = testDataBuilder.buildTimeStandardAllowance(10);
      const store = createStore({
        margins: { standardAllowance: initialTimeStandardAllowance },
      });

      const stateBefore = store.getState()[stdcmConfSlice.name];
      expect(stateBefore.margins.standardAllowance).toBe(initialTimeStandardAllowance);

      const newStandardAllowance = testDataBuilder.buildPercentageStandardAllowance(5);
      store.dispatch(updateStandardAllowance(newStandardAllowance));

      const stateAfter = store.getState()[stdcmConfSlice.name];
      expect(stateAfter.margins.standardAllowance).toBe(newStandardAllowance);
    });

    it('should handle updateGridMarginBefore', () => {
      const newGridMarginBefore = new Duration({ seconds: 5 });
      const store = createStore(initialStateSTDCMConfig);
      store.dispatch(updateGridMarginBefore(newGridMarginBefore));
      const state = store.getState()[stdcmConfSlice.name];
      expect(state.margins.gridMarginBefore).toStrictEqual(newGridMarginBefore);
    });

    it('should handle updateGridMarginAfter', () => {
      const newGridMarginAfter = new Duration({ seconds: 5 });
      const store = createStore(initialStateSTDCMConfig);
      store.dispatch(updateGridMarginAfter(newGridMarginAfter));
      const state = store.getState()[stdcmConfSlice.name];
      expect(state.margins.gridMarginAfter).toStrictEqual(newGridMarginAfter);
    });
  });

  it('should handle resetStdcmConfig', () => {
    const store = createStore(initialStateSTDCMConfig);
    store.dispatch(resetStdcmConfig());

    const state = store.getState()[stdcmConfSlice.name];
    expect(state.rollingStockID).toBe(stdcmConfInitialState.rollingStockID);
    expect(state.stdcmPathSteps).toBe(stdcmConfInitialState.stdcmPathSteps);
    expect(state.speedLimitByTag).toBe(stdcmConfInitialState.speedLimitByTag);
  });

  describe('Consist updates', () => {
    const store = createStore();
    it('should handle totalMass', () => {
      store.dispatch(updateTotalMass(345));
      const state = store.getState()[stdcmConfSlice.name];
      expect(state.totalMass).toEqual(345);
    });

    it('should handle totalLength', () => {
      store.dispatch(updateTotalLength(345));
      const state = store.getState()[stdcmConfSlice.name];
      expect(state.totalLength).toEqual(345);
    });
    it('should handle maxSpeed', () => {
      store.dispatch(updateMaxSpeed(110));
      const state = store.getState()[stdcmConfSlice.name];
      expect(state.maxSpeed).toEqual(110);
    });
    it('should handle towedRollingStockID', () => {
      store.dispatch(updateTowedRollingStockID(11));
      const state = store.getState()[stdcmConfSlice.name];
      expect(state.towedRollingStockID).toEqual(11);
    });
    it('should handle loadingGauge', () => {
      store.dispatch(updateLoadingGauge('GB'));
      const state = store.getState()[stdcmConfSlice.name];
      expect(state.loadingGauge).toEqual('GB');
    });
  });

  describe('should handle updateInitialConsist', () => {
    it('should update all consist fields', () => {
      const consist: ConsistData = {
        rollingStockID: 1,
        towedRollingStockID: 2,
        totalMass: 500,
        totalLength: 400,
        maxSpeed: 160,
        loadingGauge: 'GB',
        speedLimitByTag: 'some-tag',
      };
      const store = createStore();
      store.dispatch(updateInitialConsist(consist));
      const state = store.getState()[stdcmConfSlice.name];
      expect(state.rollingStockID).toBe(1);
      expect(state.towedRollingStockID).toBe(2);
      expect(state.totalMass).toBe(500);
      expect(state.totalLength).toBe(400);
      expect(state.maxSpeed).toBe(160);
      expect(state.loadingGauge).toBe('GB');
      expect(state.speedLimitByTag).toBe('some-tag');
    });

    it('should reset consist fields to undefined when payload fields are undefined', () => {
      const store = createStore({
        rollingStockID: 10,
        towedRollingStockID: 20,
        totalMass: 500,
        totalLength: 400,
        maxSpeed: 160,
        speedLimitByTag: 'old-tag',
      });
      store.dispatch(
        updateInitialConsist({
          rollingStockID: undefined,
          towedRollingStockID: undefined,
          totalMass: undefined,
          totalLength: undefined,
          maxSpeed: undefined,
          loadingGauge: undefined,
          speedLimitByTag: undefined,
        })
      );
      const state = store.getState()[stdcmConfSlice.name];
      expect(state.rollingStockID).toBeUndefined();
      expect(state.towedRollingStockID).toBeUndefined();
      expect(state.totalMass).toBeUndefined();
      expect(state.totalLength).toBeUndefined();
      expect(state.maxSpeed).toBeUndefined();
      expect(state.loadingGauge).toBeUndefined();
      expect(state.speedLimitByTag).toBeUndefined();
    });

    it('should not affect pathSteps or margins', () => {
      const store = createStore(initialStateSTDCMConfig);
      const stateBefore = store.getState()[stdcmConfSlice.name];
      store.dispatch(
        updateInitialConsist({ rollingStockID: 99, totalMass: 200, totalLength: 150 })
      );
      const stateAfter = store.getState()[stdcmConfSlice.name];
      expect(stateAfter.stdcmPathSteps).toEqual(stateBefore.stdcmPathSteps);
      expect(stateAfter.margins).toEqual(stateBefore.margins);
    });
  });

  describe('StdcmPathStep updates', () => {
    const store = createStore(initialStateSTDCMConfig);

    it('should handle origin update', () => {
      const origin = store.getState()[stdcmConfSlice.name].stdcmPathSteps.at(0)!;
      expect(origin.isVia).toBe(false);
      const updates = {
        arrivalType: ArrivalTimeTypes.ASAP,
        arrival: new Date('2024-08-12T15:45:00.000+02:00'),
        tolerances: {
          before: new Duration({ seconds: 60 }),
          after: new Duration({ seconds: 60 }),
        },
      };

      store.dispatch(updateStdcmPathStep({ key: origin.key, updates }));
      const state = store.getState()[stdcmConfSlice.name];
      expect(state.stdcmPathSteps.at(0)).toEqual({ ...origin, ...updates });
    });

    it('should handle via update', () => {
      const via = store.getState()[stdcmConfSlice.name].stdcmPathSteps.at(1)!;
      expect(via.isVia).toBe(true);
      const updates = {
        stopType: StdcmStopTypes.DRIVER_SWITCH,
        stopFor: new Duration({ minutes: 1 }),
      };

      store.dispatch(updateStdcmPathStep({ key: via.key, updates }));
      const state = store.getState()[stdcmConfSlice.name];
      expect(state.stdcmPathSteps.at(1)).toEqual({ ...via, ...updates });
    });

    it('should handle destination update', () => {
      const destination = store.getState()[stdcmConfSlice.name].stdcmPathSteps.at(-1)!;
      expect(destination.isVia).toBe(false);
      const updates = {
        arrivalType: ArrivalTimeTypes.ASAP,
        arrival: new Date('2024-08-12T15:45:00.000+02:00'),
        tolerances: {
          before: new Duration({ seconds: 60 }),
          after: new Duration({ seconds: 60 }),
        },
      };

      store.dispatch(updateStdcmPathStep({ key: destination.key, updates }));
      const state = store.getState()[stdcmConfSlice.name];
      expect(state.stdcmPathSteps.at(-1)).toEqual({ ...destination, ...updates });
    });
  });

  describe('reverseItinerary', () => {
    const initialConsist = {
      rollingStockID: 10,
      towedRollingStockID: 20,
      totalMass: 500,
      totalLength: 400,
    };
    const initialConsistNames = {
      rollingStockName: 'initial rs',
      towedRollingStockName: 'initial towed rs',
    };
    const firstConsistChange: ConsistData = {
      rollingStockID: 11,
      rollingStockName: 'first rs',
      towedRollingStockID: 21,
      towedRollingStockName: 'first towed rs',
      totalMass: 600,
      totalLength: 450,
    };
    const secondConsistChange: ConsistData = {
      rollingStockID: 12,
      rollingStockName: 'second rs',
      towedRollingStockID: 22,
      towedRollingStockName: 'second towed rs',
      totalMass: 700,
      totalLength: 500,
    };

    const withConsistChanges = (changes: Record<string, ConsistData>): StdcmPathStep[] =>
      stdcmPathSteps.map((step) =>
        step.isVia && changes[step.key] ? { ...step, consistChange: changes[step.key] } : step
      );

    const getConsistChanges = (steps: StdcmPathStep[]) =>
      steps.map((step) => (step.isVia ? step.consistChange : undefined));

    it('should swap origin and destination and reverse vias order', () => {
      const store = createStore({ ...initialConsist, stdcmPathSteps });
      store.dispatch(reverseItinerary(initialConsistNames));
      const state = store.getState()[stdcmConfSlice.name];

      expect(state.stdcmPathSteps.map((step) => step.key)).toEqual(['0', '3', '2', '1', '4']);
      expect(state.stdcmPathSteps.map((step) => step.operationalPoint?.name)).toEqual([
        'Strasbourg',
        'Paris',
        'Lemans',
        'Rennes',
        'Brest',
      ]);
    });

    it('should not reverse anything when origin and destination have no operational point', () => {
      const steps = withConsistChanges({ '2': firstConsistChange });
      const pathStepsWithoutExtremities = [
        { ...steps[0], operationalPoint: undefined },
        ...steps.slice(1, -1),
        { ...steps.at(-1)!, operationalPoint: undefined },
      ];
      const store = createStore({
        ...initialConsist,
        stdcmPathSteps: pathStepsWithoutExtremities,
      });
      store.dispatch(reverseItinerary(initialConsistNames));
      const state = store.getState()[stdcmConfSlice.name];

      expect(state.stdcmPathSteps).toEqual(pathStepsWithoutExtremities);
      expect(state).toMatchObject(initialConsist);
    });

    it('should still reverse when only the origin has an operational point', () => {
      const store = createStore({
        ...initialConsist,
        stdcmPathSteps: [
          ...stdcmPathSteps.slice(0, -1),
          { ...stdcmPathSteps.at(-1)!, operationalPoint: undefined },
        ],
      });
      store.dispatch(reverseItinerary(initialConsistNames));
      const state = store.getState()[stdcmConfSlice.name];

      expect(state.stdcmPathSteps.map((step) => step.operationalPoint?.name)).toEqual([
        undefined,
        'Paris',
        'Lemans',
        'Rennes',
        'Brest',
      ]);
    });

    it('should clear linked trains', () => {
      const linkedTrain = { date: '12/08/24', time: '15:45', trainName: 'linked train' };
      const store = createStore({
        stdcmPathSteps,
        linkedTrains: { anteriorTrain: linkedTrain, posteriorTrain: linkedTrain },
      });
      store.dispatch(reverseItinerary(initialConsistNames));
      const state = store.getState()[stdcmConfSlice.name];

      expect(state.linkedTrains.anteriorTrain).toBeUndefined();
      expect(state.linkedTrains.posteriorTrain).toBeUndefined();
    });

    it('should leave consist untouched when there is no consist change', () => {
      const store = createStore({ ...initialConsist, stdcmPathSteps });
      store.dispatch(reverseItinerary(initialConsistNames));
      const state = store.getState()[stdcmConfSlice.name];

      expect(state.rollingStockID).toBe(initialConsist.rollingStockID);
      expect(state.towedRollingStockID).toBe(initialConsist.towedRollingStockID);
      expect(state.totalMass).toBe(initialConsist.totalMass);
      expect(state.totalLength).toBe(initialConsist.totalLength);
      expect(getConsistChanges(state.stdcmPathSteps).every((c) => c === undefined)).toBe(true);
    });

    it('should swap ASAP destination and precise time origin', () => {
      const originArrival = new Date('2024-08-12T15:45:00.000+02:00');
      const originTolerances = {
        before: new Duration({ minutes: 10 }),
        after: new Duration({ minutes: 20 }),
      };
      const [origin, ...rest] = stdcmPathSteps;
      const destination = rest.pop()!;
      const store = createStore({
        stdcmPathSteps: [
          {
            ...origin,
            arrivalType: ArrivalTimeTypes.PRECISE_TIME,
            arrival: originArrival,
            tolerances: originTolerances,
          },
          ...rest,
          { ...destination, arrivalType: ArrivalTimeTypes.ASAP },
        ] as StdcmPathStep[],
      });
      store.dispatch(reverseItinerary(initialConsistNames));
      const state = store.getState()[stdcmConfSlice.name];

      const newOrigin = state.stdcmPathSteps.at(0)!;
      const newDestination = state.stdcmPathSteps.at(-1)!;
      expect(newOrigin).toMatchObject({
        arrivalType: ArrivalTimeTypes.RESPECT_DESTINATION_SCHEDULE,
        arrival: undefined,
      });
      expect(newDestination).toMatchObject({
        arrivalType: ArrivalTimeTypes.PRECISE_TIME,
        arrival: originArrival,
        tolerances: originTolerances,
      });
    });

    it('should swap initial consist and a single consist change', () => {
      const store = createStore({
        ...initialConsist,
        stdcmPathSteps: withConsistChanges({ '2': firstConsistChange }),
      });
      store.dispatch(reverseItinerary(initialConsistNames));
      const state = store.getState()[stdcmConfSlice.name];

      expect(state.rollingStockID).toBe(firstConsistChange.rollingStockID);
      expect(state.towedRollingStockID).toBe(firstConsistChange.towedRollingStockID);
      expect(state.totalMass).toBe(firstConsistChange.totalMass);
      expect(state.totalLength).toBe(firstConsistChange.totalLength);
      expect(getConsistChanges(state.stdcmPathSteps)).toEqual([
        undefined,
        undefined,
        { ...initialConsist, ...initialConsistNames },
        undefined,
        undefined,
      ]);
    });

    it('should shift consist changes when there are several of them', () => {
      const store = createStore({
        ...initialConsist,
        stdcmPathSteps: withConsistChanges({
          '1': firstConsistChange,
          '3': secondConsistChange,
        }),
      });
      store.dispatch(reverseItinerary(initialConsistNames));
      const state = store.getState()[stdcmConfSlice.name];

      // Reversed order is [origin, 3, 2, 1, destination]
      expect(state.rollingStockID).toBe(secondConsistChange.rollingStockID);
      expect(state.towedRollingStockID).toBe(secondConsistChange.towedRollingStockID);
      expect(state.totalMass).toBe(secondConsistChange.totalMass);
      expect(state.totalLength).toBe(secondConsistChange.totalLength);
      expect(getConsistChanges(state.stdcmPathSteps)).toEqual([
        undefined,
        firstConsistChange,
        undefined,
        { ...initialConsist, ...initialConsistNames },
        undefined,
      ]);
    });

    it('should not change loading gauge, max speed and speed limit by tag', () => {
      const store = createStore({
        ...initialConsist,
        maxSpeed: 120,
        loadingGauge: 'GB',
        speedLimitByTag: 'init-tag',
        stdcmPathSteps: withConsistChanges({ '2': firstConsistChange }),
      });
      store.dispatch(reverseItinerary(initialConsistNames));
      const state = store.getState()[stdcmConfSlice.name];

      expect(state.maxSpeed).toBe(120);
      expect(state.loadingGauge).toBe('GB');
      expect(state.speedLimitByTag).toBe('init-tag');
    });
  });

  describe('StdcmResults updates', () => {
    const simulationInputs = {
      pathSteps: stdcmPathSteps,
      linkedTrains: { anteriorTrain: undefined, posteriorTrain: undefined },
      consist: {
        totalMass: 100,
        totalLength: 50,
        maxSpeed: 25,
        loadingGauge: 'GA' as LoadingGaugeType,
        speedLimitByTag: 'new-tag',
      },
    };

    const simulation = {
      index: 0,
      creationDate: new Date(),
      inputs: simulationInputs,
    };

    it('should add a new simulation', () => {
      const store = createStore({ simulations: [simulation] });
      const { simulations } = store.getState()[stdcmConfSlice.name];
      expect(simulations.length).toBe(1);

      const newSimulation: StdcmSimulation = {
        ...simulation,
        inputs: {
          ...simulation.inputs,
          consist: {
            totalMass: 75,
            totalLength: 20,
            maxSpeed: 10,
            loadingGauge: 'GA',
            speedLimitByTag: 'new-tag',
          },
        },
      };

      store.dispatch(addStdcmSimulations([newSimulation]));
      const state = store.getState()[stdcmConfSlice.name];
      expect(state.simulations.length).toEqual(2);
      expect(state.simulations[1].inputs).toEqual(newSimulation.inputs);
      expect(state.simulations[1].index).toEqual(1);
    });

    it('should handle selecting a simulation', () => {
      const store = createStore({ simulations: [simulation] });
      store.dispatch(selectSimulation(0));
      const state = store.getState()[stdcmConfSlice.name];
      expect(state.selectedSimulationIndex).toEqual(0);
      expect(state.totalLength).toEqual(simulation.inputs.consist.totalLength);
      expect(state.totalMass).toEqual(simulation.inputs.consist.totalMass);
      expect(state.maxSpeed).toEqual(simulation.inputs.consist.maxSpeed);
      expect(state.speedLimitByTag).toEqual(simulation.inputs.consist.speedLimitByTag);
      expect(state.stdcmPathSteps).toEqual(simulation.inputs.pathSteps);
    });

    it('should handle retaining a simulation', () => {
      const store = createStore({ simulations: [simulation] });
      store.dispatch(retainSimulation(0));
      const state = store.getState()[stdcmConfSlice.name];
      expect(state.retainedSimulationIndex).toEqual(0);
    });
  });

  testCommonConfReducers(stdcmConfSlice);
});
