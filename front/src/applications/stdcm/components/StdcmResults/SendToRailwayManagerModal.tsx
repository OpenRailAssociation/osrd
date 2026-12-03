import { useEffect, useMemo, useState, useCallback } from 'react';

import {
  Button,
  Checkbox,
  ComboBox,
  DatePicker,
  Input,
  Select,
  TextArea,
  useDefaultComboBox,
} from '@osrd-project/ui-core';
import { Download, CheckCircle, Info } from '@osrd-project/ui-icons';
import { Trans, useTranslation } from 'react-i18next';
import { useSelector } from 'react-redux';

import type {
  StdcmSimulationInputs,
  SimilarTrainWithSecondaryCode,
  StdcmResultsOutput,
  StdcmPathProperties,
} from 'applications/stdcm/types';
import { StdcmStopTypes } from 'applications/stdcm/types';
import { osrdEditoastApi, type SimulationResponseSuccess } from 'common/api/osrdEditoastApi';
import {
  osrdRailwayManagerApi,
  type RmiLoadingGaugeType,
  type PostSendLastMinuteRequestApiArg,
  type SimulationReport,
  type SendLastMinuteRequestResponse,
  type SimulatedStep,
  type StatisticalCategory,
} from 'common/api/osrdRailwayManagerApi';
import { useInfraID } from 'common/osrdContext';
import {
  createSimilarTrainPayload,
  getStopDurationAtPosition,
  getStopDurationTime,
  transformStepsToApiFormat,
  validateTolerance,
} from 'modules/SimulationReportSheet/utils/formatSimulationReportSheet';
import { interpolateValue } from 'modules/simulationResult/helpers/utils';
import { setFailure } from 'reducers/main';
import { getRailwayManagerInterfaceUrl } from 'reducers/main/mainSelector';
import type { StdcmPathStep } from 'reducers/osrdconf/types';
import { useAppDispatch } from 'store';
import { useDateTimeLocale } from 'utils/date';
import {
  addDurationToDate,
  Duration,
  minutesBetween,
  subtractDurationFromDate,
} from 'utils/duration';
import { castErrorToFailure } from 'utils/error';
import { kmhToMs, tToKg } from 'utils/physics';

type SendToRailwayManagerModalProps = {
  onSuccess: (isSuccessful: boolean, data: SendLastMinuteRequestResponse) => void;
  onClose: () => void;
  consist: StdcmSimulationInputs['consist'];
  stdcmResults: StdcmResultsOutput;
  linkedTrains: StdcmSimulationInputs['linkedTrains'];
  simulationReportSheetNumber: string;
  similarTrains: SimilarTrainWithSecondaryCode[];
  pdfBlob: Blob;
};

type Option = { value: string; label: string };
type SubstituteTrain = {
  trainName: string;
  date: string;
};

export type TimingContext = {
  originArrivalTime: Date;
  destinationArrivalTime?: Date;
  beforeTolerance: Duration;
  afterTolerance: Duration;
};

function simulatedStepsFromPathProperties(
  pathProperties: StdcmPathProperties,
  pathSteps: StdcmPathStep[],
  simulation: SimulationResponseSuccess
): SimulatedStep[] {
  const interp = (position: number): number =>
    Math.trunc(interpolateValue(simulation.final_output, position, 'times'));
  let remainingViaSteps = pathSteps
    .map((ps, index) =>
      ps.operationalPoint && ps.isVia
        ? {
            opId: ps.operationalPoint.id,
            matching_requested_step_index: index,
          }
        : null
    )
    .filter((ps) => ps !== null);
  const result = pathProperties.operational_points.map((op) => {
    const index = remainingViaSteps.findIndex((ps) => ps.opId === op.id);
    const matchingStep = remainingViaSteps[index] || null;

    if (index >= 0) {
      if (index !== 0) {
        console.error(
          'Could not match via path steps to operational points:',
          remainingViaSteps.slice(0, index)
        );
      }
      remainingViaSteps = remainingViaSteps.slice(index + 1);
    }
    return {
      op_id: op.id,
      local_track: op.part.local_track_name,
      stop_duration: getStopDurationAtPosition(op.position, simulation.final_output)?.ms,
      path_item_time: interp(op.position),
      path_item_position: op.position,
      matching_requested_step_index: matchingStep?.matching_requested_step_index,
    };
  });
  if (remainingViaSteps.length > 0) {
    console.error('Could not match via path steps to operational points:', remainingViaSteps);
  }
  return result;
}

const Tooltip = ({
  id,
  message,
  className,
}: {
  id: string;
  message: string;
  className?: string;
}) => (
  <div role="tooltip" id={id} className={`tooltip-content ${className || ''}`}>
    {message}
  </div>
);

const SendToRailwayManagerModal = ({
  consist,
  onSuccess,
  onClose,
  stdcmResults,
  linkedTrains,
  simulationReportSheetNumber,
  similarTrains,
  pdfBlob,
}: SendToRailwayManagerModalProps) => {
  const { t } = useTranslation('stdcm', { keyPrefix: 'simulation.results' });
  const { t: mainT, i18n } = useTranslation('translation');
  const { t: consistT } = useTranslation('stdcm', { keyPrefix: 'consist' });
  const dateTimeLocale = useDateTimeLocale();
  const railwayManagerUrl = useSelector(getRailwayManagerInterfaceUrl);
  const dispatch = useAppDispatch();
  const infraId = useInfraID();

  const { data: userGroups } = osrdEditoastApi.endpoints.getAuthzMeGroups.useQuery();
  const railwayCompanyName = userGroups?.[0]?.name;

  const { data: statisticalCategories } =
    osrdRailwayManagerApi.endpoints.getStatisticalCategories.useQuery();
  const statisticalCategorySuggestions = useMemo(
    () => statisticalCategories?.results ?? [],
    [statisticalCategories?.results]
  );

  const DEFAULT_TRAIN_CATEGORY = { value: '', label: t('modal.noCategory') };
  const stdcmData = stdcmResults.results;

  const [pathType, setPathType] = useState<Option>();
  const [trainCategory, setTrainCategory] = useState<Option>(DEFAULT_TRAIN_CATEGORY);
  const [comment, setComment] = useState('');
  const [substituteTrain, setSubstituteTrain] = useState<SubstituteTrain>({
    trainName: '',
    date: stdcmData.departure_time,
  });
  const [isHazardousMaterials, setIsHazardousMaterials] = useState(false);
  const [isInternationalTrain, setIsInternationalTrain] = useState(false);
  const [anteriorTrainName, setAnteriorTrainName] = useState(
    linkedTrains.anteriorTrain?.trainName ?? ''
  );
  const [posteriorTrainName, setPosteriorTrainName] = useState(
    linkedTrains.posteriorTrain?.trainName ?? ''
  );
  const [pathTypeError, setPathTypeError] = useState(false);

  const [statisticalCategory, setStatisticalCategory] = useState<StatisticalCategory>();
  const [statisticalCategoryError, setStatisticalCategoryError] = useState(false);
  const {
    suggestions: filteredStatisticalCategorySuggestions,
    onChange: onStatisticalCategoryChange,
    resetSuggestions: resetStatisticalCategorySuggestions,
  } = useDefaultComboBox(
    statisticalCategorySuggestions,
    (statisticalCategorySuggestion) => statisticalCategorySuggestion.code
  );

  const { simulationPathSteps: steps } = stdcmData;

  const firstStep = steps[0] as Extract<StdcmPathStep, { isVia: false }>;
  const lastStep = steps[steps.length - 1] as Extract<StdcmPathStep, { isVia: false }>;
  const intermediatePoints = useMemo(() => steps.slice(1, -1), [steps]);

  const constraintOnDeparture = firstStep.arrivalType === 'preciseTime';
  const realDepartureTime = useMemo(
    () => new Date(stdcmData.departure_time),
    [stdcmData.departure_time]
  );
  const tripDuration = stdcmData.simulation.final_output.times.at(-1)!;
  const selectableSlot = useMemo(() => {
    const dateBeforeDepartureTime = new Date(realDepartureTime);
    dateBeforeDepartureTime.setDate(dateBeforeDepartureTime.getDate() - 1);
    const dateAfterDepartureTime = new Date(realDepartureTime);
    dateAfterDepartureTime.setDate(dateAfterDepartureTime.getDate() + 1);
    return {
      start: dateBeforeDepartureTime,
      end: dateAfterDepartureTime,
    };
  }, [realDepartureTime]);

  const realConstraintTime = constraintOnDeparture
    ? realDepartureTime
    : new Date(realDepartureTime.getTime() + tripDuration);
  const constraintTime = constraintOnDeparture
    ? new Date(firstStep.arrival!)
    : new Date(lastStep.arrival!);

  const diffMinutes = minutesBetween(realConstraintTime, constraintTime);

  const { tolerances } = constraintOnDeparture ? firstStep : lastStep;

  const [beforeTolerance, setBeforeTolerance] = useState<Duration>(
    tolerances.before.add(diffMinutes)
  );
  const [afterTolerance, setAfterTolerance] = useState<Duration>(tolerances.after.sub(diffMinutes));

  const afterDate = addDurationToDate(realConstraintTime, afterTolerance);
  const beforeDate = subtractDurationFromDate(realConstraintTime, beforeTolerance);

  const [
    sendLastMinuteRequest,
    { isLoading, isSuccess, data: sendLMRResponse, error: lastMinuteRequestError },
  ] = osrdRailwayManagerApi.endpoints.postSendLastMinuteRequest.useMutation();

  const convoyDetails = useMemo(
    () => [
      {
        label: t('modal.compositionCode'),
        value: consist.speedLimitByTag ?? '-',
      },
      {
        label: t('modal.totalTonnage'),
        value: consist.totalMass ? `${consist.totalMass} t` : '-',
      },
      {
        label: t('modal.rollingStock'),
        value: consist.towedRollingStock?.name ?? consistT('noTowedRollingStock'),
      },
      {
        label: t('modal.referenceEngine'),
        value: stdcmData.rollingStock.name ?? '-',
      },
      {
        label: t('modal.maxSpeed'),
        value: typeof consist.maxSpeed === 'number' ? `${consist.maxSpeed} km/h` : '-',
      },
      {
        label: t('modal.totalLength'),
        value: typeof consist.totalLength === 'number' ? `${consist.totalLength} m` : '-',
      },
      { label: t('modal.gauge'), value: consist.loadingGauge ?? '-' },
    ],
    [consist, stdcmData.rollingStock.name, t, consistT]
  );

  const pathTypeOptions = [
    { value: 'LongFRET', label: t('modal.LongFRET') },
    { value: 'Autre', label: t('modal.other') },
  ];

  const trainCategoryOptions = [
    DEFAULT_TRAIN_CATEGORY,
    { value: 'A', label: 'A' },
    { value: 'B', label: 'B' },
  ];

  const handleCommentChange = (e: React.ChangeEvent<HTMLTextAreaElement>) => {
    const transformedValue = e.target.value
      .replace(/&/g, 'et') // replace "&" with "et"
      .replace(/</g, '('); // replace "<" with "("

    setComment(transformedValue);
  };

  const handleBeforeChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const value = new Duration({ minutes: Number(e.currentTarget.value) });
    if (!validateTolerance(value)) return;
    setBeforeTolerance(value);
  };

  const handleAfterChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const value = new Duration({ minutes: Number(e.currentTarget.value) });
    if (!validateTolerance(value)) return;
    setAfterTolerance(value);
  };

  const showPathTypeError = useCallback(() => {
    setPathTypeError(true);
    setTimeout(() => setPathTypeError(false), 500);
  }, []);

  const showStatisticalCategoryError = useCallback(() => {
    setStatisticalCategoryError(true);
    setTimeout(() => setStatisticalCategoryError(false), 500);
  }, []);

  const handleCreate = async () => {
    if (!pathType) {
      showPathTypeError();
      return;
    }

    if (!statisticalCategory) {
      showStatisticalCategoryError();
      return;
    }

    const filename = `Last Minute Request-${simulationReportSheetNumber}`;

    const formData = new FormData();

    const normalizedDate = new Date(realDepartureTime);
    normalizedDate.setSeconds(0);
    normalizedDate.setMilliseconds(0);

    const similarTrain = createSimilarTrainPayload(similarTrains);
    const substitute_train = substituteTrain.trainName
      ? { path_date: substituteTrain.date, name: substituteTrain.trainName }
      : null;

    if (
      !consist.tractionEngine?.name ||
      !consist.loadingGauge ||
      !consist.speedLimitByTag ||
      consist.totalMass === undefined ||
      consist.maxSpeed === undefined ||
      consist.totalLength === undefined ||
      !['GA', 'GB'].includes(consist.loadingGauge)
    ) {
      dispatch(
        setFailure({
          name: mainT('common.error'),
          message: t('modal.errorMissingConsist'),
        })
      );
      return;
    }

    const timingContext: TimingContext = {
      originArrivalTime: realDepartureTime,
      destinationArrivalTime: constraintOnDeparture ? undefined : realConstraintTime,
      beforeTolerance,
      afterTolerance,
    };

    const simulationReport: SimulationReport = {
      rolling_stock: consist.tractionEngine.name,
      towed_rolling_stock: consist.towedRollingStock?.name,
      loading_gauge_type: consist.loadingGauge as RmiLoadingGaugeType,
      speed_limit_tags: consist.speedLimitByTag,
      total_mass: tToKg(consist.totalMass),
      max_speed: kmhToMs(consist.maxSpeed),
      total_length: consist.totalLength,
      infra_id: infraId!,
      simulated_steps: simulatedStepsFromPathProperties(
        stdcmResults.pathProperties,
        stdcmResults.results.simulationPathSteps,
        stdcmData.simulation
      ),
      requested_steps: transformStepsToApiFormat(
        steps,
        timingContext,
        stdcmData.pathfinding_result.backtrack_path_items
      ),
      departure_time: normalizedDate.toISOString(),
      user_message: comment,
      similar_train: similarTrain,
      course_type: pathType.value,
      statistical_category: statisticalCategory.code,
      demand_category: trainCategory.value || null,
      hazardous_materials: isHazardousMaterials,
      anterior_train_name: anteriorTrainName || null,
      posterior_train_name: posteriorTrainName || null,
      substitute_train,
      track_section_ranges: stdcmData.pathfinding_result.path.track_section_ranges,
      is_international: isInternationalTrain,
    };

    formData.append('simulation_report', JSON.stringify(simulationReport));
    formData.append(
      'simulation_report_sheet',
      new File([pdfBlob], filename, { type: 'application/pdf' })
    );

    try {
      await sendLastMinuteRequest({
        body: formData as unknown as PostSendLastMinuteRequestApiArg['body'],
      });
    } catch (err) {
      console.error('Error sending last minute request:', err);
    }
  };

  useEffect(() => {
    if (lastMinuteRequestError) {
      dispatch(
        setFailure(
          castErrorToFailure(lastMinuteRequestError, {
            name: mainT('common.error'),
            message: t('modal.errorRailwayManager'),
          })
        )
      );
    }
  }, [lastMinuteRequestError, t, mainT, dispatch]);

  useEffect(() => {
    if (isSuccess) {
      onSuccess(isSuccess, sendLMRResponse);
    }
    /* eslint-disable-next-line react-hooks/exhaustive-deps */
  }, [isSuccess, sendLMRResponse]);

  return (
    <div className="send-to-railway-manager">
      <header className="modal-header">
        <h2>{t('modal.newRailManagerRequest')}</h2>
        {railwayCompanyName && <span className="railway-company-name">{railwayCompanyName}</span>}
      </header>
      <div className="modal-contents">
        <p>{t('modal.verifyParameters')}</p>
        <section className="convoy-section">
          <h3>{t('modal.convoy')}</h3>
          <div className="convoy-details">
            {convoyDetails.map((detail, index) => (
              <div key={index} className="detail-item">
                <span>{detail.label}</span>
                <span>{detail.value}</span>
              </div>
            ))}
          </div>
        </section>

        <div className="route-and-simulation">
          <section className="requested-route">
            <h3>{t('modal.requestedRoute')}</h3>
            <ul className="requested-route-content">
              <li>
                {`${t('modal.date')} : ${realDepartureTime.toLocaleDateString(dateTimeLocale, {
                  day: '2-digit',
                  month: '2-digit',
                  year: 'numeric',
                })}`}
              </li>
              {firstStep && (
                <li>
                  {t('modal.departurePoint', {
                    departureAt: `${firstStep.operationalPoint?.name} ${firstStep.operationalPoint?.secondaryCode}`,
                  })}
                </li>
              )}

              {intermediatePoints.map((step) => {
                if (!step.isVia) return null;
                const stopType = step.consistChange ? StdcmStopTypes.CONSIST_CHANGE : step.stopType;
                return (
                  <li key={step.key}>
                    {t('modal.stop', {
                      minutes: getStopDurationTime(step.stopFor),
                      stopAt: `${step.operationalPoint?.name} ${step.operationalPoint?.secondaryCode}`,
                      stopType: t(`modal.stopType.${stopType}`),
                    })}
                    {step.consistChange && (
                      <ul className="consist-change">
                        <li>
                          {t('modal.consistChange.rsEngine', {
                            rsEngine: step.consistChange?.rollingStockName,
                          })}
                        </li>
                        <li>
                          {t('modal.consistChange.towedRs', {
                            towedRs: step.consistChange?.towedRollingStockName,
                          })}
                        </li>
                        <li>
                          {t('modal.consistChange.mass', {
                            mass: step.consistChange?.totalMass,
                          })}
                        </li>
                        <li>
                          {t('modal.consistChange.length', {
                            length: step.consistChange?.totalLength,
                          })}
                        </li>
                      </ul>
                    )}
                  </li>
                );
              })}

              {lastStep && (
                <li>
                  {t('modal.arrivalPoint', {
                    arrivalAt: `${lastStep.operationalPoint?.name} ${lastStep.operationalPoint?.secondaryCode}`,
                  })}
                </li>
              )}
            </ul>
          </section>

          <section className="simulation">
            <h3>{t('modal.retainedSimulation')}</h3>
            <div>
              <div
                className="pdf-download"
                style={{ cursor: 'pointer' }}
                onClick={() => {
                  if (!pdfBlob) return;
                  const url = URL.createObjectURL(pdfBlob);
                  window.open(url, '_blank');
                  setTimeout(() => URL.revokeObjectURL(url), 1000);
                }}
                role="button"
                tabIndex={0}
              >
                <Download className="pdf-icon" size="lg" iconColor="var(--grey40)" />
                <span className="pdf-badge">{t('modal.pdf')}</span>
              </div>
            </div>
          </section>
        </div>

        <section className="time-constraints-section">
          <h3>{constraintOnDeparture ? t('modal.departureTiming') : t('modal.arrivalTiming')}</h3>
          <div className="time-constraints">
            <div className="tolerance-before">
              <Input
                id="tolerance-before"
                type="number"
                value={beforeTolerance.total('minute')}
                onChange={handleBeforeChange}
                label={t('modal.toleranceBefore')}
                leadingContent="-"
              />
              <span>
                {beforeDate.toLocaleTimeString(dateTimeLocale, {
                  hour: 'numeric',
                  minute: 'numeric',
                })}
              </span>
            </div>
            <div className="constraint-time">
              <span className="constraint-time-label">
                {constraintOnDeparture ? t('modal.departureTime') : t('modal.arrivalTime')}
              </span>
              <div className="constraint-time-value">
                {realConstraintTime.toLocaleTimeString(dateTimeLocale, {
                  hour: 'numeric',
                  minute: 'numeric',
                })}
              </div>
            </div>
            <div className="tolerance-after">
              <Input
                id="tolerance-after"
                type="number"
                value={afterTolerance.total('minute')}
                onChange={handleAfterChange}
                label={t('modal.toleranceAfter')}
                leadingContent="+"
              />
              <span>
                {afterDate.toLocaleTimeString(dateTimeLocale, {
                  hour: 'numeric',
                  minute: 'numeric',
                })}
              </span>
            </div>
          </div>
        </section>

        <section className="additional-info">
          <h3>{t('modal.additionalInformation')}</h3>
          <div className="info-fields">
            <div className={`left-side ${pathTypeError ? 'wiggle' : ''}`}>
              <Select
                id="path-type"
                options={pathTypeOptions}
                placeholder={t('modal.selectPathType')}
                onChange={(selectedOption) => setPathType(selectedOption)}
                value={pathType}
                getOptionLabel={(option) => option.label}
                getOptionValue={(option) => option.value}
                label={t('modal.pathType')}
                required
                aria-invalid={pathTypeError}
              />
              <Select
                id="train-category"
                options={trainCategoryOptions}
                onChange={(selectedOption) => setTrainCategory(selectedOption!)}
                value={trainCategory}
                getOptionLabel={(option) => option.label}
                getOptionValue={(option) => option.value}
                label={t('modal.trainCategory')}
                required
              />
              <div id="hazardous-materials">
                <Checkbox
                  label={t('modal.hazardousMaterials')}
                  checked={isHazardousMaterials}
                  onChange={() => setIsHazardousMaterials(!isHazardousMaterials)}
                />
              </div>
              <div id="international-train">
                <Checkbox
                  label={t('modal.internationalTrain')}
                  checked={isInternationalTrain}
                  onChange={() => setIsInternationalTrain(!isInternationalTrain)}
                />
              </div>
            </div>
            <div className={`cs-code ${statisticalCategoryError ? 'wiggle' : ''}`}>
              <div className="cs-code-combobox">
                <ComboBox
                  id="cs-code"
                  data-testid="cs-code"
                  testIdPrefix="cs-code-suggestions"
                  label={t('modal.csCode')}
                  value={statisticalCategory}
                  suggestions={filteredStatisticalCategorySuggestions}
                  onChange={onStatisticalCategoryChange}
                  getSuggestionLabel={(option) => option.code}
                  onSelectSuggestion={(codeStatisticalCategory) =>
                    setStatisticalCategory(codeStatisticalCategory)
                  }
                  resetSuggestions={resetStatisticalCategorySuggestions}
                  required
                  aria-describedby="cs-code-tooltip"
                />
                <div className="cs-info">
                  <Info />
                </div>
                <Tooltip
                  id="cs-code-tooltip"
                  message={
                    statisticalCategory?.label ?? t('modal.placeholderInfoStatisticalCategory')
                  }
                  className="cs-tooltip"
                />
              </div>
              <Input
                id="train-to-be-substituted"
                value={substituteTrain?.trainName}
                onChange={(e) =>
                  setSubstituteTrain({
                    ...substituteTrain,
                    trainName: e.target.value,
                  })
                }
                label={t('modal.trainToBeSubstituted')}
              />
              <DatePicker
                inputProps={{
                  id: 'train-to-be-substituted-date',
                  name: 'op-date',
                  narrow: true,
                }}
                selectableSlot={selectableSlot}
                value={new Date(substituteTrain.date)}
                onDateChange={(date) => {
                  if (date) {
                    setSubstituteTrain({
                      ...substituteTrain,
                      date: date.toISOString(),
                    });
                  }
                }}
                calendarPickerProps={{ locale: i18n.language }}
              />
            </div>
            <div className="linked-trains">
              <Input
                id="anterior-train"
                value={anteriorTrainName}
                onChange={(e) => setAnteriorTrainName(e.target.value)}
                label={t('modal.anteriorTrain')}
              />
              <Input
                id="posterior-train"
                value={posteriorTrainName}
                onChange={(e) => setPosteriorTrainName(e.target.value)}
                label={t('modal.posteriorTrain')}
              />
            </div>
            <div className="comment">
              <TextArea
                id="comment"
                type="textarea"
                value={comment}
                onChange={handleCommentChange}
                placeholder={t('modal.addComment')}
                label={t('modal.comment')}
                maxLength={800}
              />
            </div>
          </div>
          {isHazardousMaterials && (
            <div className="warning-section">
              <div className="warning-message">
                <p>{t('modal.warnings.hazardousMaterialsBold')}</p>
                <p>{t('modal.warnings.hazardousMaterialsNormal')}</p>
              </div>
            </div>
          )}
        </section>
      </div>

      <div className="modal-actions">
        <p>{t('modal.followUpMessage')}</p>
        <div className="actions">
          {isSuccess && (
            <div className="success-message">
              <span>
                <Trans
                  components={{
                    requestNumber: sendLMRResponse.created_request_url ? (
                      <a
                        href={sendLMRResponse.created_request_url}
                        target="_blank"
                        rel="noopener noreferrer"
                        className="request-link"
                      >
                        {sendLMRResponse.request_identifier}
                      </a>
                    ) : (
                      // eslint-disable-next-line react/jsx-no-useless-fragment
                      <>{sendLMRResponse.request_identifier}</>
                    ),
                  }}
                >
                  {t('modal.successMessage')}
                </Trans>
              </span>
              <CheckCircle className="success-icon" variant="fill" />
            </div>
          )}
          <Button
            label={t(isSuccess ? 'modal.close' : 'modal.cancel')}
            variant={isSuccess ? 'Normal' : 'Cancel'}
            onClick={onClose}
          />
          {!isSuccess && (
            <Button
              label={t('modal.createRailManagerRequest')}
              isDisabled={!railwayManagerUrl}
              onClick={handleCreate}
              isLoading={isLoading}
            />
          )}
        </div>
      </div>
    </div>
  );
};

export default SendToRailwayManagerModal;
