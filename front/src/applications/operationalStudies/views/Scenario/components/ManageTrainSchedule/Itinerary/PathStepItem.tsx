import { useMemo, useState } from 'react';

import { ComboBox, SegmentedControl } from '@osrd-project/ui-core';
import {
  AddedLocation,
  AddLocation,
  ArrowRight,
  FocusLocation,
  Infrastructure,
  InfrastructureInvalid,
  InfrastructureValid,
  KebabHorizontal,
  Square,
  TrackOffset,
  TriangleRight,
  TriangleDown,
  X,
} from '@osrd-project/ui-icons';
import bbox from '@turf/bbox';
import cx from 'classnames';
import { useTranslation } from 'react-i18next';
import { useSelector } from 'react-redux';

import type { CategoryColors } from 'applications/operationalStudies/types';
import { computeBBoxViewport } from 'common/Map/WarpedMap/core/helpers';
import { useMapSettings, useMapSettingsActions } from 'reducers/commonMap';
import type { PathStepMetadata, PathStep } from 'reducers/osrdconf/types';
import { getFeatureFlag } from 'reducers/user/userSelectors';
import { useAppDispatch } from 'store';
import { Duration } from 'utils/duration';

import {
  ListElementComponent,
  type OperationalPointSuggestion,
} from './ComboBoxCustomList/ListElementComponent';
import PathStepSubForm, {
  type FindExistingOp,
  type OnCustomOpCreation,
  type OnSubFormHasErrors,
} from './PathStepSubForm';
import {
  computePathStepCoordinates,
  formatOpLabel,
  getUnrecognizedOpLabel,
  isOpRefMetadata,
} from './utils';

type SegmentedControlOption = { value: string; label: string; icon: React.ReactNode };

type StatusIconProps = {
  pathStep: PathStep;
  isOpValid: boolean;
  isInvalid: boolean;
  isPathStepNameEmpty: boolean;
};

const StatusIcon = ({ pathStep, isOpValid, isInvalid, isPathStepNameEmpty }: StatusIconProps) => {
  const { t } = useTranslation('operational-studies', {
    keyPrefix: 'manageTrainSchedule.itineraryModal',
  });
  const loc = pathStep.location;
  const icon = !loc ? (
    <Infrastructure size="lg" />
  ) : loc.type === 'track_offset' ? (
    <TrackOffset
      size="lg"
      title={
        isOpValid
          ? t('waypointStatus.recognizedTrackOffset')
          : t('waypointStatus.unrecognizedTrackOffset')
      }
    />
  ) : isOpValid ? (
    <InfrastructureValid size="lg" title={t('waypointStatus.recognizedOperationalPoint')} />
  ) : (
    <InfrastructureInvalid size="lg" title={t('waypointStatus.unrecognizedOperationalPoint')} />
  );

  return (
    <span
      className={cx('path-step-op-status-icon', {
        valid: isOpValid,
        invalid: isInvalid,
        placeholder: !loc, // isOpValid and isInvalid are both false in this case
        'empty-placeholder': !loc && isPathStepNameEmpty,
      })}
    >
      {icon}
    </span>
  );
};

type PathStepProps = {
  pathStep: PathStep;
  setPathSteps?: React.Dispatch<React.SetStateAction<PathStep[]>>;
  pathStepMetadata: PathStepMetadata | undefined;
  index: number;
  hidePathfindingLine: boolean;
  categoryColors: CategoryColors;
  onOpInputChange: (value: string) => void;
  customTracks: { trackId: string; trackName: string }[];
  onAddCustomTrack: (track: { trackId: string; trackName: string }) => void;
  onTrackNameChange: (trackName: string) => void;
  onAddCustomOp: () => void;
  onCustomOpCreation: OnCustomOpCreation;
  findExistingOp: FindExistingOp;
  onSubFormHasErrors: OnSubFormHasErrors;
  customOpName: string | undefined;
  isCustomOpStep: boolean;
  onSubFormNameChange: (name: string) => void;
  onOpFocus: () => void;
  onOpBlur: () => void;
  inputValue: string | undefined;
  opSuggestions: Array<OperationalPointSuggestion | string>;
  onSelectOpSuggestion: (
    suggestion: OperationalPointSuggestion,
    secondaryCode?: string | null
  ) => void;
  resetOpSuggestions: () => void;
  onChevronClick: (queryValue: string) => void;
  isInvalid: boolean;
  connectorLong: boolean;
  onDelete: () => void;
  onOpClear: () => void;
  isTrailingPlaceHolder: boolean;
  isOnlyStep: boolean;
  isSubFormExpanded: boolean;
  isPreviousSubFormExpanded: boolean;
  onSubFormToggled: () => void;
  isMapSelectionMode?: boolean;
  isDestination?: boolean;
  onStartMapSelection?: () => void;
  onCancelMapSelection?: () => void;
};

const PathStepItem = ({
  pathStep,
  setPathSteps,
  pathStepMetadata,
  index,
  hidePathfindingLine,
  categoryColors,
  onOpInputChange,
  customTracks,
  onAddCustomTrack,
  onTrackNameChange,
  onAddCustomOp,
  onCustomOpCreation,
  findExistingOp,
  onSubFormHasErrors,
  customOpName,
  isCustomOpStep,
  onSubFormNameChange,
  onOpFocus,
  onOpBlur,
  inputValue,
  opSuggestions,
  onSelectOpSuggestion,
  resetOpSuggestions,
  onChevronClick,
  isInvalid,
  connectorLong,
  onDelete,
  onOpClear,
  isTrailingPlaceHolder,
  isOnlyStep,
  isSubFormExpanded,
  isPreviousSubFormExpanded,
  onSubFormToggled,
  isMapSelectionMode,
  isDestination,
  onStartMapSelection,
  onCancelMapSelection,
}: PathStepProps) => {
  const { t } = useTranslation('operational-studies', {
    keyPrefix: 'manageTrainSchedule.itineraryModal',
  });
  const { t: tMain } = useTranslation('operational-studies', { keyPrefix: 'main' });
  const dispatch = useAppDispatch();
  const mapSettings = useMapSettings();
  const { updateViewport } = useMapSettingsActions();
  const unrecognizedWaypointsActivated = useSelector(getFeatureFlag('unrecognizedWaypoints'));

  const [trackNameQuery, setTrackNameQuery] = useState('');
  const [localSubFormName, setSubFormName] = useState('');
  // The name of a custom op is shared by all the steps using it
  const subFormName = customOpName ?? localSubFormName;

  const [hasTypedOpName, setHasTypedOpName] = useState(false);
  const canAddCustomOp = unrecognizedWaypointsActivated && hasTypedOpName;

  const blurActiveElement = () => {
    requestAnimationFrame(() => {
      (document.activeElement as HTMLElement | null)?.blur();
    });
  };
  const isIndexed = !isTrailingPlaceHolder;

  const shouldShowInvalidMessage = !!isInvalid && !isMapSelectionMode;

  const getInvalidMessage = () => {
    let message = t('invalidOP');

    const { location } = pathStep;

    if (location?.type === 'track_offset') {
      return (message += t('requestedPoint'));
    }

    if (location?.operational_point.type === 'id') {
      return (message += t('opId'));
    }

    const secondaryCodeInfo =
      pathStepMetadata && isOpRefMetadata(pathStepMetadata) && pathStepMetadata.secondaryCode
        ? `/${pathStepMetadata.secondaryCode}`
        : '';

    if (location?.operational_point.type === 'domestic') {
      message += t('mainCode') + ' ' + location.operational_point.main_code;
    }

    if (location?.operational_point.type === 'uic') {
      message += t('uic') + ' ' + location.operational_point.uic;
    }

    return message + secondaryCodeInfo;
  };

  const trackNameSuggestions = useMemo(() => {
    let allTrackNames: string[];
    if (isOpRefMetadata(pathStepMetadata)) {
      // Combine tracks from:
      // 1. pathStepMetadata.parts — contains both 'valid' (from infra) and 'custom' (from timetable)
      // 2. customTracks — tracks added by the user in the current form session
      allTrackNames = [
        ...pathStepMetadata.parts.map((p) => p.trackName),
        ...customTracks.map((track) => track.trackName),
      ];
    } else {
      const timetableNames =
        pathStepMetadata?.validity !== 'valid' ? (pathStepMetadata?.customTrackNames ?? []) : [];
      // Combine tracks from:
      // 1. pathStepMetadata.customTrackNames — track names used by other trains in the timetable
      // 2. customTracks — tracks added by the user in the current form session
      allTrackNames = [...timetableNames, ...customTracks.map((track) => track.trackName)];
    }

    if (allTrackNames.length === 0) return [];

    const allTrackNamesSet = new Set<string>();
    const sortedSuggestions = allTrackNames
      // Deduplicate by trackName
      .filter((name) => {
        if (allTrackNamesSet.has(name)) return false;
        allTrackNamesSet.add(name);
        return true;
      })
      // Sort with numbers first in ascending order, then alphabetically
      .sort((a, b) => {
        const aIsNum = !isNaN(Number(a));
        const bIsNum = !isNaN(Number(b));
        if (aIsNum && bIsNum) return parseInt(a, 10) - parseInt(b, 10);
        if (aIsNum) return -1;
        if (bIsNum) return 1;
        return a.localeCompare(b);
      })
      .map((name, trackIndex) => ({ label: name, id: `${name}-${trackIndex}` }));
    return [{ label: '', id: '' }, ...sortedSuggestions];
  }, [pathStepMetadata, customTracks]);

  const filteredTrackSuggestions = useMemo(() => {
    const input = trackNameQuery.toLowerCase();
    if (!input) return trackNameSuggestions;
    return trackNameSuggestions.filter((s) => s.label.toLowerCase().includes(input));
  }, [trackNameSuggestions, trackNameQuery]);

  const selectedTrackNameOption = useMemo(() => {
    // When OP is invalid but has a local_track_name, show it
    if (pathStepMetadata?.validity !== 'valid' && pathStepMetadata?.localTrackName) {
      return { label: pathStepMetadata.localTrackName, id: pathStepMetadata.localTrackName };
    }

    // No track should be selected if the path step is invalid or has no secondary code
    // or is a step added by map click
    if (!isOpRefMetadata(pathStepMetadata) || !pathStepMetadata.trackName) {
      return undefined;
    }

    return (
      trackNameSuggestions.find((track) => track.label === pathStepMetadata.trackName) || {
        label: pathStepMetadata.trackName,
        id: pathStepMetadata.trackName,
      }
    );
  }, [pathStepMetadata, trackNameSuggestions]);

  const canFocusOnMap = useMemo(() => {
    if (!pathStepMetadata) return false;
    const coordinates = computePathStepCoordinates(pathStepMetadata);
    return coordinates.length > 0;
  }, [pathStepMetadata]);

  const handleFocusClick = (e: React.MouseEvent) => {
    e.stopPropagation();
    if (!pathStepMetadata) return;

    const coordinates = computePathStepCoordinates(pathStepMetadata);
    if (coordinates.length === 0) return;
    const viewport =
      coordinates.length === 1
        ? { longitude: coordinates[0][0], latitude: coordinates[0][1], zoom: 16 }
        : computeBBoxViewport(bbox({ type: 'MultiPoint', coordinates }), mapSettings.viewport);
    if (viewport) dispatch(updateViewport(viewport));
  };

  const segmentedControlOptions: SegmentedControlOption[] = [
    { value: 'pass', label: t('pass'), icon: <ArrowRight size="sm" /> },
    { value: 'stop', label: t('stop'), icon: <Square size="sm" variant="fill" /> },
  ];

  const toggleType = (option: { value: string; label: string }) => {
    if (!pathStep || !setPathSteps || index === undefined) return;
    const newPathStep = { ...pathStep };
    if (option.value === 'stop') {
      newPathStep.stopFor = isDestination
        ? new Duration({ seconds: 0 })
        : new Duration({ seconds: 60 });
    } else {
      newPathStep.stopFor = null;
    }
    setPathSteps((prevSteps) => {
      const updatedSteps = [...prevSteps];
      updatedSteps[index - 1] = newPathStep;
      return updatedSteps;
    });
  };
  const isTrackOffset = !!(pathStep?.location && pathStep.location.type === 'track_offset');

  const trackOffsetLabel = useMemo(() => {
    if (!isTrackOffset) return '';
    if (index === 1) return tMain('requestedOrigin');
    if (isDestination) return tMain('requestedDestination');
    return tMain('requestedPoint', { count: index });
  }, [isTrackOffset, index, isDestination, tMain]);

  const isUnknownTrack =
    isOpRefMetadata(pathStepMetadata) &&
    pathStepMetadata.trackName &&
    !pathStepMetadata.isValidLocalTrackName;

  const isOpValid = pathStepMetadata?.validity === 'valid';

  let subFormToggleLabel = t('expandSubForm');
  if (!pathStep.location) subFormToggleLabel = t('subFormToggleDisabled');
  else if (isSubFormExpanded) subFormToggleLabel = t('collapseSubForm');

  const comboBoxValue = useMemo(() => {
    if (isTrackOffset) {
      return unrecognizedWaypointsActivated && subFormName ? subFormName : trackOffsetLabel;
    }
    if (shouldShowInvalidMessage && !unrecognizedWaypointsActivated) {
      return '';
    }
    if (shouldShowInvalidMessage && pathStep.location?.type === 'operational_point_part_reference')
      return getUnrecognizedOpLabel(pathStep.location.operational_point, subFormName);

    if (inputValue !== undefined) return inputValue;

    if (isOpRefMetadata(pathStepMetadata)) {
      return formatOpLabel(pathStepMetadata.name, pathStepMetadata.secondaryCode);
    }

    return undefined;
  }, [
    inputValue,
    pathStepMetadata,
    isTrackOffset,
    trackOffsetLabel,
    shouldShowInvalidMessage,
    unrecognizedWaypointsActivated,
    pathStep.location,
    subFormName,
  ]);

  const maxVisibleSuggestions = 8;
  const visibleSuggestions = opSuggestions.slice(0, maxVisibleSuggestions);
  const hasMore = opSuggestions.length > maxVisibleSuggestions;
  const numberOfSuggestionsToShow = hasMore
    ? visibleSuggestions.length + 1
    : visibleSuggestions.length;

  const handleKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (e.key !== 'Enter') return;

    const activeSuggestion = e.currentTarget.querySelector('.suggestion-item.active');
    if (activeSuggestion) return;

    e.preventDefault();
    e.stopPropagation();

    const firstSuggestion = visibleSuggestions[0];

    if (!firstSuggestion) {
      onOpInputChange('');
      resetOpSuggestions();
      blurActiveElement();
      return;
    }

    if (firstSuggestion && typeof firstSuggestion !== 'string') {
      const defaultSecondaryCode =
        firstSuggestion.secondaryCodeList.find((sc) => sc.isBestSuggestion)?.code ??
        firstSuggestion.secondaryCodeList[0]?.code;

      setSubFormName(firstSuggestion.name);
      setHasTypedOpName(false);
      onSelectOpSuggestion(firstSuggestion, defaultSecondaryCode);
      resetOpSuggestions();
      blurActiveElement();
      return;
    }

    resetOpSuggestions();
    blurActiveElement();
  };

  // TODO: find a better way to handle the counter link so its length is inherited from the elements height
  const counterLinkSize = isPreviousSubFormExpanded
    ? connectorLong
      ? '186px'
      : '166px'
    : connectorLong
      ? '44px'
      : '24px';

  return (
    <div
      className={cx('path-step-wrapper', {
        'is-placeholder': isTrailingPlaceHolder,
        'map-selection-active': isMapSelectionMode,
        'is-invalid': isInvalid,
        'unknown-track': isUnknownTrack,
      })}
      data-testid={isTrailingPlaceHolder ? 'trailing-placeholder' : 'path-step-wrapper'}
    >
      <div
        className={cx('path-step', {
          'requested-point': isTrackOffset,
          'map-selection-mode': isMapSelectionMode,
          'unrecognized-waypoints-activated': unrecognizedWaypointsActivated,
        })}
      >
        <button
          type="button"
          tabIndex={-1}
          className={cx('path-step-counter', {
            invalid: isInvalid || isUnknownTrack,
            'is-only-step': isOnlyStep,
            'is-trailing-placeholder': isTrailingPlaceHolder,
            index: isIndexed,
            'pathfinding-line': !hidePathfindingLine,
            origin: index === 1,
            empty: !pathStep.location,
          })}
          style={{
            borderColor: !isInvalid
              ? isIndexed
                ? categoryColors.surface
                : categoryColors.base
              : '',
            // @ts-expect-error: variable CSS custom property to be used to style ::before
            '--pathBackground': isTrailingPlaceHolder ? 'var(--black20)' : categoryColors.base,
            '--counterLink': counterLinkSize,
          }}
          onClick={(e) => {
            e.stopPropagation();
            onDelete();
          }}
        >
          <span className="counter" data-testid="path-step-counter">
            {!isTrailingPlaceHolder && index}
          </span>
          {!isOnlyStep && (
            <span className="remove-path-step-icon" data-testid="delete-path-step-button">
              <X />
            </span>
          )}
        </button>

        {isMapSelectionMode ? (
          <div className="map-selection-message">
            <span className="map-selection-text">
              {t(pathStep.location ? 'movePointOnMap' : 'addPointOnMap')}
            </span>
            <button
              type="button"
              className="cancel-map-selection-button"
              onClick={(e) => {
                e.stopPropagation();
                onCancelMapSelection?.();
              }}
            >
              {t('cancelMapSelection')}
            </button>
          </div>
        ) : (
          <>
            {unrecognizedWaypointsActivated && (
              <button
                type="button"
                className="path-step-subform-toggle"
                // aria-disabled instead of disabled: a disabled button swallows mouse events, so the
                // sub form outside click (which displays the form errors) would never be triggered
                aria-disabled={!pathStep.location}
                onClick={(e) => {
                  e.stopPropagation();
                  if (!pathStep.location) return;
                  onSubFormToggled();
                }}
                title={subFormToggleLabel}
                aria-expanded={isSubFormExpanded}
                aria-label={subFormToggleLabel}
                aria-describedby={
                  !pathStep.location && isSubFormExpanded
                    ? `path-step-subform-errors-${pathStep.key}`
                    : undefined
                }
                data-testid="path-step-subform-toggle"
              >
                {isSubFormExpanded ? <TriangleDown size="lg" /> : <TriangleRight size="lg" />}
              </button>
            )}
            <div
              role="button"
              tabIndex={-1}
              className={cx('path-step-op-name', {
                invalid: isInvalid,
              })}
              data-testid="path-step-op-name"
              onKeyDownCapture={handleKeyDown}
              onMouseDownCapture={(e) => {
                const target = e.target as HTMLElement | null;
                if (target?.closest('.chevron-icon')) {
                  onChevronClick(comboBoxValue ?? '');
                }
              }}
            >
              <ComboBox
                id={`pathStep-name-${pathStep.key}`}
                data-testid="path-step-combo-box"
                leadingContent={
                  unrecognizedWaypointsActivated && (
                    <StatusIcon
                      pathStep={pathStep}
                      isOpValid={isOpValid}
                      isInvalid={isInvalid}
                      isPathStepNameEmpty={!comboBoxValue}
                    />
                  )
                }
                value={comboBoxValue}
                numberOfSuggestionsToShow={numberOfSuggestionsToShow}
                suggestions={visibleSuggestions}
                getSuggestionLabel={(op) => {
                  if (!op) return '';
                  if (typeof op === 'string') return op;

                  return formatOpLabel(op.name, op.secondaryCodeList[0]?.code);
                }}
                onSelectSuggestion={(op) => {
                  if (!op) {
                    onOpClear();
                    resetOpSuggestions();
                    return;
                  }

                  if (typeof op === 'string') {
                    onOpInputChange(op);
                    return;
                  }

                  setSubFormName(op.name);
                  setHasTypedOpName(false);
                  onSelectOpSuggestion(op);
                  resetOpSuggestions();
                  blurActiveElement();
                }}
                resetSuggestions={resetOpSuggestions}
                renderListElementComponent={({
                  suggestion,
                  index: suggestionIndex,
                  isActive,
                  isSelected,
                }) => {
                  if (typeof suggestion === 'string') return suggestion;

                  return (
                    <ListElementComponent
                      suggestion={suggestion}
                      index={suggestionIndex}
                      isActive={isActive}
                      isSelected={isSelected}
                      onSelect={(op, secondaryCode) => {
                        setSubFormName(op.name);
                        setHasTypedOpName(false);
                        onSelectOpSuggestion(op, secondaryCode);
                        resetOpSuggestions();
                        blurActiveElement();
                      }}
                    />
                  );
                }}
                renderFooterItem={
                  hasMore
                    ? () => (
                        // eslint-disable-next-line jsx-a11y/no-noninteractive-element-interactions
                        <li
                          className="suggestion-item suggestion-item--more"
                          onMouseDown={(e) => {
                            e.preventDefault();
                            e.stopPropagation();
                          }}
                          onClick={(e) => {
                            e.preventDefault();
                            e.stopPropagation();
                          }}
                        >
                          <span className="op-suggestion-kebab">
                            <KebabHorizontal size="sm" />
                          </span>
                        </li>
                      )
                    : undefined
                }
                allowCustomValue={canAddCustomOp}
                addCustomValueLabel={t('addCustomOp')}
                onAddCustomValue={
                  canAddCustomOp
                    ? (value) => {
                        setSubFormName(value);
                        onAddCustomOp();
                      }
                    : undefined
                }
                small
                narrow
                onFocusCapture={() => {
                  setHasTypedOpName(false);
                  onOpFocus();
                }}
                onBlurCapture={onOpBlur}
                onChange={(value) => {
                  setHasTypedOpName(value !== '');
                  if (value === '') {
                    setSubFormName('');
                    onOpClear();
                  }
                  onOpInputChange(value);
                }}
              />
            </div>
            {isTrackOffset ? (
              <div className="requested-point-block" />
            ) : (
              <div
                className={cx('track-name', {
                  invalid: isInvalid,
                  'unknown-track': isUnknownTrack,
                })}
                data-testid="path-step-track-name"
              >
                <ComboBox
                  id={`pathStep-status-${pathStep.key}`}
                  value={selectedTrackNameOption}
                  suggestions={filteredTrackSuggestions}
                  getSuggestionLabel={(option) => option.label}
                  onChange={setTrackNameQuery}
                  onSelectSuggestion={(option) => onTrackNameChange(option?.label ?? '')}
                  resetSuggestions={() => setTrackNameQuery('')}
                  allowCustomValue
                  addCustomValueLabel={t('addCustomTrackName', { trackName: trackNameQuery })}
                  onAddCustomValue={(value) => {
                    onTrackNameChange(value);
                    onAddCustomTrack({ trackId: value, trackName: value });
                  }}
                  small
                  narrow
                  data-testid="track-name"
                />
              </div>
            )}
          </>
        )}
        <SegmentedControl
          options={segmentedControlOptions}
          getOptionLabel={(option: SegmentedControlOption) => option.label}
          getOptionValue={(option: SegmentedControlOption) => option.value}
          getOptionIcon={(option: SegmentedControlOption) => option.icon}
          value={pathStep?.stopFor ? segmentedControlOptions[1] : segmentedControlOptions[0]}
          onChange={(option) => {
            toggleType(option);
          }}
          small
          data-testid="stop-pass-segmented-control"
        />
        <div className="map-interactions">
          <button
            type="button"
            tabIndex={-1}
            className={cx('select-location-button', { active: isMapSelectionMode })}
            disabled={!pathStep}
            onClick={(e) => {
              e.stopPropagation();
              if (isMapSelectionMode) {
                onCancelMapSelection?.();
              } else {
                onStartMapSelection?.();
              }
            }}
          >
            {isTrackOffset ? (
              <AddedLocation
                size="lg"
                variant={isMapSelectionMode ? 'fill' : undefined}
                className={isMapSelectionMode ? 'location-icon' : undefined}
                title={t('moveLocationOnMap')}
                aria-label={t('moveLocationOnMap')}
              />
            ) : (
              <AddLocation
                size="lg"
                variant={isMapSelectionMode ? 'fill' : undefined}
                className={isMapSelectionMode ? 'location-icon' : undefined}
                title={t('addLocationOnMap')}
                aria-label={t('addLocationOnMap')}
              />
            )}
          </button>
          <button
            type="button"
            tabIndex={-1}
            className={cx('focus-map-icon', { empty: !canFocusOnMap })}
            disabled={!canFocusOnMap}
            onClick={handleFocusClick}
          >
            <FocusLocation
              size="lg"
              title={t('focusLocationOnMap')}
              aria-label={t('focusLocationOnMap')}
            />
          </button>
        </div>
        {shouldShowInvalidMessage && !unrecognizedWaypointsActivated && (
          <div className="invalid-step-message" data-testid="invalid-step-message">
            {getInvalidMessage()}
          </div>
        )}
      </div>

      <PathStepSubForm
        pathStep={pathStep}
        pathStepMetadata={pathStepMetadata}
        isSubFormExpanded={isSubFormExpanded}
        isOpValid={isOpValid}
        isCustomOpStep={isCustomOpStep}
        name={subFormName}
        onNameChange={(name) => {
          setSubFormName(name);
          onSubFormNameChange(name);
        }}
        onCustomOpCreation={(name, opRef) => {
          setSubFormName(name);
          onCustomOpCreation(name, opRef);
        }}
        findExistingOp={findExistingOp}
        onSubFormHasErrors={onSubFormHasErrors}
      />
    </div>
  );
};

export default PathStepItem;
