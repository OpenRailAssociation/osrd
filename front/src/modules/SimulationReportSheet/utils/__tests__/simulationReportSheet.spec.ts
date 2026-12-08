import { describe, it, expect } from 'vitest';

import type { OperationalPointStop } from 'common/api/osrdEditoastApi';
import { Duration } from 'utils/duration';

import {
  generateCodeNumber,
  getStopDurationTime,
  getStopDurationAtPosition,
  findAllStops,
  insertMissingStopsInOperationalPointsWithTimes,
} from '../formatSimulationReportSheet';

describe('generateCodeNumber', () => {
  it('should return a formatted string', () => {
    const codeNumber = generateCodeNumber();
    expect(codeNumber).toMatch(/^\d{2}\d{2}-\d{3}-\d{3}$/);
  });
});

describe('getStopDurationTime', () => {
  it('should return correct time format', () => {
    expect(getStopDurationTime(new Duration({ seconds: 120 }))).toBe('2 min');
  });
});

describe('getStopDurationBetweenTwoPositions', () => {
  it('should return stop duration correctly', () => {
    const train = {
      positions: [1, 2, 2, 3, 4, 5],
      times: [0, 120000, 180000, 200000, 220000, 230000],
      speeds: [0, 0, 2, 0, 2, 0],
      departureTime: new Date(2026, 0, 1, 1, 2),
    };
    expect(getStopDurationAtPosition(1, train)).toBeNull(); // departure
    expect(getStopDurationAtPosition(2, train)).toEqual(new Duration({ milliseconds: 60000 })); // standard stop
    expect(getStopDurationAtPosition(3, train)).toEqual(new Duration({ milliseconds: 0 })); // zero duration stop
    expect(getStopDurationAtPosition(4, train)).toBeNull(); // non stop
    expect(getStopDurationAtPosition(5, train)).toBeNull(); // arrival
  });
});

describe('findAllStops', () => {
  it('should return all stop positions', () => {
    const positions = [0, 1, 2, 2, 3, 4, 4, 4, 5, 6, 7, 7, 8];
    const speeds = [5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5];
    expect(findAllStops(positions, speeds)).toStrictEqual([2, 4, 7, 8]);
    const positions2 = [0, 0, 1, 2, 3, 4, 5, 5, 5, 6, 7, 8, 9, 10];
    const speeds2 = [5, 5, 5, 0, 5, 5, 0, 0, 0, 5, 5, 0, 5, 0];
    expect(findAllStops(positions2, speeds2)).toStrictEqual([0, 2, 5, 8, 10]);
  });
});

describe('insertsMissingStopsInOperationalPointsWithTimes', () => {
  const opA = {
    opId: 'A',
    positionOnPath: 0,
    time: new Date(2026, 0, 1, 10),
    stopDuration: null,
    stopEndTime: new Date(2026, 0, 1, 10),
    stopRequested: false,
    weight: 10,
  };
  const opB = {
    opId: 'B',
    positionOnPath: 50,
    time: new Date(2026, 0, 1, 10, 10),
    stopDuration: null,
    stopEndTime: new Date(2026, 0, 1, 10, 10),
    stopRequested: false,
    weight: 10,
  };
  const opC = {
    opId: 'C',
    positionOnPath: 100,
    time: new Date(2026, 0, 1, 10, 20),
    stopDuration: null,
    stopEndTime: new Date(2026, 0, 1, 10, 20),
    stopRequested: false,
    weight: 10,
  };
  const opD = {
    opId: 'D',
    positionOnPath: 150,
    time: new Date(2026, 0, 1, 10, 30),
    stopDuration: null,
    stopEndTime: new Date(2026, 0, 1, 10, 30),
    stopRequested: false,
    weight: 10,
  };
  const opAwStop = {
    ...opA,
    stopRequested: true,
    stopDuration: new Duration({ seconds: 60 }),
    stopEndTime: new Date(2026, 0, 1, 10, 1, 2),
  };
  const opCwStop = {
    ...opC,
    stopRequested: true,
    stopDuration: new Duration({ seconds: 180 }),
    stopEndTime: new Date(2026, 0, 1, 10, 23, 2),
  };
  const opDwStop = {
    ...opD,
    stopRequested: true,
    stopDuration: new Duration({ seconds: 120 }),
    stopEndTime: new Date(2026, 0, 1, 10, 32),
  };
  const opAwStopNotDone = { ...opA, stopRequested: true };
  const opCwStopNotDone = { ...opC, stopRequested: true };
  const opDwStopNotDone = { ...opD, stopRequested: true };

  it('should ignore stops already present in ops', () => {
    const stopPositions = [0, 100, 150];
    const train = {
      positions: [0, 0, 50, 100, 100, 150, 150],
      times: [0, 60000, 600000, 1200000, 1380000, 1800000, 1920000],
      speeds: [0, 2, 2, 0, 2, 2, 0],
      departureTime: new Date(2026, 0, 1, 10),
    };
    const result = insertMissingStopsInOperationalPointsWithTimes(
      [opAwStop, opB, opCwStop, opDwStop],
      stopPositions,
      train
    );
    expect(result).toEqual([opAwStop, opB, opCwStop, opDwStop]);
  });

  it('should edit stop duration of ops when their planned stop actually occurs between it and the next op', () => {
    const stopPositions = [2, 101, 154];
    const train = {
      positions: [0, 2, 2, 50, 100, 101, 101, 150, 154, 154],
      times: [0, 2000, 62000, 600000, 1200000, 1202000, 1382000, 1800000, 1840000, 2140000],
      speeds: [0, 0, 2, 2, 2, 0, 2, 2, 2, 0],
      departureTime: new Date(2026, 0, 1, 10),
    };
    const result = insertMissingStopsInOperationalPointsWithTimes(
      [opAwStopNotDone, opB, opCwStopNotDone, opDwStopNotDone],
      stopPositions,
      train
    );
    expect(result).toEqual([
      opAwStop,
      opB,
      opCwStop,
      {
        ...opDwStop,
        stopDuration: new Duration({ seconds: 300 }),
        stopEndTime: new Date(2026, 0, 1, 10, 35, 40),
      },
    ]);
  });

  describe('with forced stops', () => {
    const trainLength = 0.05; // the train length is in meters, whereas the positions are in mm
    const forcedOpStops: OperationalPointStop[] = [{ id: 'B', stop_type: 'INFRA_FORCED_STOP' }];

    it('should edit stop duration of forced stop ops when the stop occurs within the train length after them', () => {
      const stopPositions = [90];
      const train = {
        positions: [0, 50, 90, 90, 150],
        times: [0, 600000, 900000, 960000, 1800000],
        speeds: [0, 2, 0, 2, 0],
        departureTime: new Date(2026, 0, 1, 10),
      };
      const result = insertMissingStopsInOperationalPointsWithTimes(
        [opA, opB, opC],
        stopPositions,
        train,
        forcedOpStops,
        trainLength
      );
      expect(result).toEqual([
        opA,
        {
          ...opB,
          stopDuration: new Duration({ seconds: 60 }),
          stopEndTime: new Date(2026, 0, 1, 10, 16),
        },
        opC,
      ]);
    });

    it('should create a new op when the stop of a forced stop op occurs further than the train length', () => {
      const stopPositions = [120];
      const train = {
        positions: [0, 50, 120, 120, 150],
        times: [0, 600000, 900000, 960000, 1800000],
        speeds: [0, 2, 0, 2, 0],
        departureTime: new Date(2026, 0, 1, 10),
      };
      const result = insertMissingStopsInOperationalPointsWithTimes(
        [opA, opB, opD],
        stopPositions,
        train,
        forcedOpStops,
        trainLength
      );
      expect(result).toEqual([
        opA,
        opB,
        {
          opId: 'unplanned_stop_at_120',
          positionOnPath: 120,
          stopDuration: new Duration({ seconds: 60 }),
          time: new Date(2026, 0, 1, 10, 15),
          stopEndTime: new Date(2026, 0, 1, 10, 16),
          stopRequested: false,
          weight: null,
        },
        opD,
      ]);
    });
  });

  it('should create and insert unplanned stops as new ops', () => {
    const stopPositions = [75, 100, 125];
    const train = {
      positions: [0, 50, 75, 75, 100, 125, 125, 150],
      times: [0, 600000, 900000, 960000, 1200000, 1500000, 1560000, 1800000],
      speeds: [0, 2, 0, 2, 0, 0, 2, 0],
      departureTime: new Date(2026, 0, 1, 10),
    };
    const result = insertMissingStopsInOperationalPointsWithTimes(
      [opA, opB, opCwStop, opD],
      stopPositions,
      train
    );
    expect(result).toEqual([
      opA,
      opB,
      {
        opId: 'unplanned_stop_at_75',
        positionOnPath: 75,
        stopDuration: new Duration({ seconds: 60 }),
        time: new Date(2026, 0, 1, 10, 15),
        stopEndTime: new Date(2026, 0, 1, 10, 16),
        stopRequested: false,
        weight: null,
      },
      opCwStop,
      {
        opId: 'unplanned_stop_at_125',
        positionOnPath: 125,
        stopDuration: new Duration({ seconds: 60 }),
        time: new Date(2026, 0, 1, 10, 25),
        stopEndTime: new Date(2026, 0, 1, 10, 26),
        stopRequested: false,
        weight: null,
      },
      opD,
    ]);
  });
});
