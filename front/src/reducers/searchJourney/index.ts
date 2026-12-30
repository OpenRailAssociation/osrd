import { createSlice, type PayloadAction } from '@reduxjs/toolkit';
import type { Draft } from 'immer';

import type { JourneyProposals, TrainSchedulePart } from 'common/api/osrdEditoastApi';

export type SearchJourneyOperationalPoint = {
  id: string;
  mainCode: string;
  countryCode: string;
  uic: number;
  /** Omitted when no CH was selected; null identifies a selected PR without a CH. */
  secondaryCode?: string | null;
  fallbackSecondaryCode?: string | null;
  name: string;
  coordinates: [number, number];
};

/** Time of day only (no date), matching the `start_ms` (ms since midnight) expected by the back-end. */
export type SearchJourneyStartTime = {
  hours: number;
  minutes: number;
};

/** A single journey proposal: an ordered list of train schedule segments. */
export type SearchJourneySolution = TrainSchedulePart[];

export type SearchJourneyState = {
  infraId?: number;
  timetableIds: number[];
  startTime: SearchJourneyStartTime;
  origin?: SearchJourneyOperationalPoint;
  destination?: SearchJourneyOperationalPoint;
  isExtendedSearch: boolean;
  journeys?: JourneyProposals;
  selectedSolutionKey?: { criterion: keyof JourneyProposals; index: number };
};

export const searchJourneyInitialState: SearchJourneyState = {
  infraId: undefined,
  timetableIds: [],
  startTime: { hours: 0, minutes: 0 },
  origin: undefined,
  destination: undefined,
  isExtendedSearch: false,
  journeys: undefined,
  selectedSolutionKey: undefined,
};

export const searchJourneySlice = createSlice({
  name: 'searchJourney',
  initialState: searchJourneyInitialState,
  reducers: {
    /** Set the environment (infra + timetables) returned by GET /search_journeys/search_environment */
    setSearchJourneyEnv(
      state: Draft<SearchJourneyState>,
      action: PayloadAction<{ infraId: number; timetableIds: number[] }>
    ) {
      state.infraId = action.payload.infraId;
      state.timetableIds = action.payload.timetableIds;
    },
    updateSearchJourneyStartTime(
      state: Draft<SearchJourneyState>,
      action: PayloadAction<SearchJourneyState['startTime']>
    ) {
      state.startTime = action.payload;
    },
    updateSearchJourneyOrigin(
      state: Draft<SearchJourneyState>,
      action: PayloadAction<SearchJourneyState['origin']>
    ) {
      state.origin = action.payload;
    },
    updateSearchJourneyDestination(
      state: Draft<SearchJourneyState>,
      action: PayloadAction<SearchJourneyState['destination']>
    ) {
      state.destination = action.payload;
    },
    /** Set the journeys returned by POST /search_journeys, selecting the first one by default. */
    setSearchJourneyResults(
      state: Draft<SearchJourneyState>,
      action: PayloadAction<{
        isExtendedSearch: boolean;
        journeys: JourneyProposals;
      }>
    ) {
      state.isExtendedSearch = action.payload.isExtendedSearch;
      state.journeys = action.payload.journeys;
      state.selectedSolutionKey =
        action.payload.journeys.closest.length > 0 ? { criterion: 'closest', index: 0 } : undefined;
    },
    selectSearchJourneySolution(
      state: Draft<SearchJourneyState>,
      action: PayloadAction<NonNullable<SearchJourneyState['selectedSolutionKey']>>
    ) {
      state.selectedSolutionKey = action.payload;
    },
    clearSearchJourneyResults(state: Draft<SearchJourneyState>) {
      state.journeys = undefined;
      state.isExtendedSearch = false;
      state.selectedSolutionKey = undefined;
    },
    resetSearchJourneyConfig() {
      return searchJourneyInitialState;
    },
  },
});

export const {
  setSearchJourneyEnv,
  updateSearchJourneyStartTime,
  updateSearchJourneyOrigin,
  updateSearchJourneyDestination,
  setSearchJourneyResults,
  selectSearchJourneySolution,
  clearSearchJourneyResults,
  resetSearchJourneyConfig,
} = searchJourneySlice.actions;

export type SearchJourneySlice = typeof searchJourneySlice;

export default searchJourneySlice.reducer;
