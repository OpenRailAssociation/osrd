import { useEffect, useRef, useState } from 'react';

import { useSelector } from 'react-redux';

import { osrdEditoastApi } from 'common/api/osrdEditoastApi';
import type { SearchJourneySolution } from 'reducers/searchJourney';
import { getSearchJourneyInfraId } from 'reducers/searchJourney/selectors';
import { useAppDispatch } from 'store';

/**
 * For the given journeys, fetches each segment's train name (sillon) and operational point names.
 */
export default function useSearchJourneyNames(journeys?: SearchJourneySolution[]) {
  const infraId = useSelector(getSearchJourneyInfraId);
  const dispatch = useAppDispatch();

  const [trainNames, setTrainNames] = useState<Record<number, string>>({});
  const [operationalPointNames, setOperationalPointNames] = useState<Record<string, string>>({});
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<Error | null>(null);
  const dataJourneysRef = useRef<SearchJourneySolution[] | undefined>(undefined);

  useEffect(() => {
    if (!infraId || !journeys) {
      /* eslint-disable-next-line react/set-state-in-effect */
      setTrainNames({});
      setOperationalPointNames({});
      dataJourneysRef.current = journeys;
      return undefined;
    }

    let cancelled = false;

    void (async () => {
      setLoading(true);
      setError(null);
      try {
        const parts = journeys.flat();
        const trainIds = [...new Set(parts.map((part) => part.train_schedule_id))];
        const opIds = [...new Set(parts.flatMap((part) => [part.from.op_id, part.to.op_id]))];

        const [trainSchedules, { related_operational_points: relatedOps }] = await Promise.all([
          Promise.all(
            trainIds.map((id) =>
              dispatch(
                osrdEditoastApi.endpoints.getTrainSchedulesById.initiate(
                  { id },
                  { subscribe: false }
                )
              ).unwrap()
            )
          ),
          dispatch(
            osrdEditoastApi.endpoints.postInfraByInfraIdMatchOperationalPoints.initiate(
              {
                infraId,
                body: {
                  operational_point_references: opIds.map((opId) => ({
                    type: 'id' as const,
                    operational_point: opId,
                  })),
                },
              },
              { subscribe: false }
            )
          ).unwrap(),
        ]);

        const newTrainNames = Object.fromEntries(
          trainIds.map((id, index) => [id, trainSchedules[index].train_name])
        );
        const newOperationalPointNames = Object.fromEntries(
          opIds.flatMap((opId, index) => {
            const relatedOp = relatedOps[index];
            if (!relatedOp) return [];
            const name = relatedOp.secondary_code
              ? `${relatedOp.name} ${relatedOp.secondary_code}`
              : relatedOp.name;
            return [[opId, name]];
          })
        );

        if (!cancelled) {
          setTrainNames(newTrainNames);
          setOperationalPointNames(newOperationalPointNames);
          dataJourneysRef.current = journeys;
        }
      } catch (e) {
        if (!cancelled) {
          setError(e as Error);
          setTrainNames({});
          setOperationalPointNames({});
          dataJourneysRef.current = journeys;
        }
      } finally {
        if (!cancelled) setLoading(false);
      }
    })();

    return () => {
      cancelled = true;
    };
  }, [infraId, journeys, dispatch]);

  return {
    trainNames,
    operationalPointNames,
    /* eslint-disable-next-line react/refs */
    loading: loading || journeys !== dataJourneysRef.current,
    error,
  };
}
