import type { CatalogEntry, TimetableResponse } from 'common/api/osrdEditoastApi';

import type { TrainScheduleSetTimetable } from '../Timetable/utils';

export type TrainScheduleSetImportType = 'copy' | 'reference';

export type CartManagement = {
  cart: Array<{
    trainScheduleSetId: TrainScheduleSetTimetable['id'];
    importType: TrainScheduleSetImportType;
  }>;
  upsertToCart: (
    trainScheduleSetId: TrainScheduleSetTimetable['id'],
    importType: TrainScheduleSetImportType
  ) => void;
  removeFromCart: (trainScheduleSetId: TrainScheduleSetTimetable['id']) => void;
};

export type CatalogById = Map<
  CatalogEntry['id'],
  CatalogEntry & {
    trainScheduleSetIds: TrainScheduleSetTimetable['id'][];
  }
>;

export type TrainScheduleSetWithTrainsCount = TrainScheduleSetTimetable &
  Pick<TimetableResponse, 'train_schedules_count'>;

export type TrainScheduleSetById = Map<
  TrainScheduleSetTimetable['id'],
  TrainScheduleSetWithTrainsCount
>;
