import { useCallback, useRef, useState } from 'react';

import { useSelector } from 'react-redux';

import { osrdEditoastApi } from 'common/api/osrdEditoastApi';
import {
  clearSearchJourneyResults,
  setSearchJourneyResults,
  type SearchJourneyOperationalPoint,
} from 'reducers/searchJourney';
import {
  getSearchJourneyDestination,
  getSearchJourneyInfraId,
  getSearchJourneyOrigin,
  getSearchJourneyStartTime,
  getSearchJourneyTimetableIds,
} from 'reducers/searchJourney/selectors';
import { useAppDispatch } from 'store';
import { Duration } from 'utils/duration';

export const SEARCH_JOURNEY_REQUEST_STATUS = Object.freeze({
  idle: 'IDLE',
  pending: 'PENDING',
  success: 'SUCCESS',
  rejected: 'REJECTED',
  canceled: 'CANCELED',
});

// Fixed for now, per the implementation plan (no UI to configure it yet).
const TRANSFER_MS = 0;

// TODO: Remove this fallback once Editoast can search a CI without resolving a specific PR.
const getPayloadSecondaryCode = (point: SearchJourneyOperationalPoint) =>
  point.secondaryCode === undefined ? point.fallbackSecondaryCode : point.secondaryCode;

// Within a station, each CH identifies a single operational point.
const hasDifferentCh = (requested: SearchJourneyOperationalPoint, opId?: string) =>
  opId !== undefined && requested.id !== opId;

/**
 * Builds and sends the `/search_journeys` payload from the searchJourney store.
 */
export default function useSearchJourney() {
  const dispatch = useAppDispatch();
  const infraId = useSelector(getSearchJourneyInfraId);
  const timetableIds = useSelector(getSearchJourneyTimetableIds);
  const origin = useSelector(getSearchJourneyOrigin);
  const destination = useSelector(getSearchJourneyDestination);
  const startTime = useSelector(getSearchJourneyStartTime);

  const [postSearchJourneys] = osrdEditoastApi.endpoints.postSearchJourneys.useMutation();
  const currentRequestRef = useRef<ReturnType<typeof postSearchJourneys> | null>(null);

  const [requestStatus, setRequestStatus] = useState<
    (typeof SEARCH_JOURNEY_REQUEST_STATUS)[keyof typeof SEARCH_JOURNEY_REQUEST_STATUS]
  >(SEARCH_JOURNEY_REQUEST_STATUS.idle);
  const [error, setError] = useState<Error | null>(null);

  const isFormComplete = Boolean(infraId && origin && destination);

  const launchSearchJourneyRequest = useCallback(async () => {
    if (!infraId || !origin || !destination) return;

    setRequestStatus(SEARCH_JOURNEY_REQUEST_STATUS.pending);
    setError(null);
    dispatch(clearSearchJourneyResults());
    const hasMissingSelectedCh =
      origin.secondaryCode === undefined || destination.secondaryCode === undefined;
    const searchJourney = (searchWholeStations: boolean) => {
      const request = postSearchJourneys({
        journeySearchQuery: {
          infra_id: infraId,
          timetable_ids: timetableIds,
          origin: {
            operational_point: {
              type: 'domestic',
              main_code: origin.mainCode,
              country_code: origin.countryCode,
              secondary_code: getPayloadSecondaryCode(origin),
            },
          },
          destination: {
            operational_point: {
              type: 'domestic',
              main_code: destination.mainCode,
              country_code: destination.countryCode,
              secondary_code: getPayloadSecondaryCode(destination),
            },
          },
          search_whole_stations: searchWholeStations,
          start_ms: new Duration(startTime).ms,
          transfer_ms: TRANSFER_MS,
        },
      });
      currentRequestRef.current = request;
      return (
        request
          .unwrap()
          // Only the best journey of each criterion is displayed for now
          .then(({ closest, fastest, fewest_transfers }) =>
            [closest, fastest, fewest_transfers].flatMap((journeys) => journeys.slice(0, 1))
          )
      );
    };
    try {
      let journeys = await searchJourney(hasMissingSelectedCh);
      if (!hasMissingSelectedCh && journeys.length === 0) {
        journeys = await searchJourney(true);
      }
      const [journey] = journeys;
      dispatch(
        setSearchJourneyResults({
          journeys,
          hasSecondaryCodeMismatch:
            hasDifferentCh(origin, journey.at(0)?.from.op_id) ||
            hasDifferentCh(destination, journey.at(-1)?.to.op_id),
        })
      );
      setRequestStatus(SEARCH_JOURNEY_REQUEST_STATUS.success);
    } catch (e) {
      if ((e as Error).name === 'AbortError') {
        setRequestStatus(SEARCH_JOURNEY_REQUEST_STATUS.canceled);
      } else {
        setError(e as Error);
        setRequestStatus(SEARCH_JOURNEY_REQUEST_STATUS.rejected);
      }
    } finally {
      currentRequestRef.current = null;
    }
  }, [postSearchJourneys, dispatch, infraId, timetableIds, origin, destination, startTime]);

  const cancelSearchJourneyRequest = useCallback(() => {
    currentRequestRef.current?.abort();
  }, []);

  return {
    launchSearchJourneyRequest,
    cancelSearchJourneyRequest,
    requestStatus,
    error,
    isFormComplete,
  };
}
