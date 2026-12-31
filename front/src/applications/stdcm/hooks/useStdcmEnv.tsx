import { useCallback, useEffect, useState } from 'react';

import { useDispatch } from 'react-redux';

import { osrdEditoastApi } from 'common/api/osrdEditoastApi';
import { resetStdcmSimulations, updateStdcmEnvironment } from 'reducers/osrdconf/stdcmConf';

export const NO_CONFIG_FOUND_MSG = 'No configuration found';

const normalizeAllowedTracks = (allowedTracks: Record<string, string[]> | null) => {
  if (!allowedTracks) return undefined;

  // TODO: Remove support for legacy GA/GB keys once the osrd-data rename is deployed.
  const {
    'default-lmr': defaultLmr,
    'contractual-gb': contractualGb,
    ...tracksByGauge
  } = allowedTracks;

  if (defaultLmr) tracksByGauge.GA = defaultLmr;
  if (contractualGb) tracksByGauge.GB = contractualGb;
  return tracksByGauge;
};

export default function useStdcmEnvironment() {
  const dispatch = useDispatch();
  const [getStdcmSearchEnvironment] =
    osrdEditoastApi.endpoints.getStdcmSearchEnvironment.useLazyQuery();

  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<null | Error>(null);

  const loadStdcmEnvironment = useCallback(async () => {
    try {
      setError(null);
      setLoading(true);
      const { data } = await getStdcmSearchEnvironment();
      if (!data) throw new Error(NO_CONFIG_FOUND_MSG);

      dispatch(resetStdcmSimulations());
      dispatch(
        updateStdcmEnvironment({
          infraID: data.infra_id,
          timetableID: data.timetable_id,
          electricalProfileSetId: data.electrical_profile_set_id ?? undefined,
          workScheduleGroupId: data.work_schedule_group_id ?? undefined,
          temporarySpeedLimitGroupId: data.temporary_speed_limit_group_id ?? undefined,
          searchDatetimeWindow: {
            begin: new Date(data.search_window_begin),
            end: new Date(data.search_window_end),
          },
          operationalPoints: data.operational_points ?? undefined,
          trackSectionIdsByLoadingGauge: normalizeAllowedTracks(data.allowed_tracks),
          speedLimitsByTag: data.speed_limits?.speed_limit_tags ?? {},
          defaultSpeedLimitTag: data.speed_limits?.default_speed_limit_tag ?? undefined,
          operationalPointsIdFiltered: data.operational_points_id_filtered ?? undefined,
          forcedOpStops: data.forced_op_stops ?? undefined,
        })
      );
    } catch (e) {
      setError(e as Error);
    } finally {
      setLoading(false);
    }
  }, [getStdcmSearchEnvironment, dispatch]);

  useEffect(() => {
    /* eslint-disable-next-line react/set-state-in-effect */
    void loadStdcmEnvironment();
  }, [loadStdcmEnvironment]);

  return { loading, error, loadStdcmEnvironment };
}
