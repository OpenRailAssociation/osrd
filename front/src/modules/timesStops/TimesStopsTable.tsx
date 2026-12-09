import React, { useCallback, Fragment, useMemo, useRef, useState } from 'react';

import { Checkbox } from '@osrd-project/ui-core';
import { Alert, Moon, TriangleDown } from '@osrd-project/ui-icons';
import {
  columnVisibilityFeature,
  createColumnHelper,
  flexRender,
  tableFeatures,
  useTable,
  type CellContext,
  type HeaderContext,
  type Row,
  type RowData,
  type TableFeatures,
} from '@tanstack/react-table';
import { useVirtualizer } from '@tanstack/react-virtual';
import cx from 'classnames';
import { useTranslation } from 'react-i18next';

import { useScenarioContext } from 'applications/operationalStudies/hooks/useScenarioContext';
import type { ReceptionSignal } from 'common/api/osrdEditoastApi';
import { SkeletonLoader } from 'common/Loaders';
import { NO_POWER_RESTRICTION } from 'modules/powerRestriction/consts';
import { useDateTimeLocale } from 'utils/date';
import { type Duration, type StartTime, startTimeToMs, subtractStartTime } from 'utils/duration';

import DistanceCell, { formatDisplayedDistance } from './DistanceCell';
import DurationCell, { type DurationCellHandle } from './DurationCell';
import { getRowsToUpdateFromSimulation } from './helpers/fillTimesFromSimulation';
import type { PowerRestrictionBlockInfo } from './helpers/powerRestrictionIncompatibility';
import { closedSignalToReceptionSignal, truncateStartTimeToDay } from './helpers/utils';
import MarginCell from './MarginCell';
import RequestedTimeColumnHeader from './RequestedTimeColumnHeader';
import StartTimeCell from './StartTimeCell';
import type { TimeCellHandle } from './TimeCell';
import type {
  MarginValue,
  PropagationMode,
  RequestedTimeField,
  StopPropagationMode,
  TimeFillMode,
  TimesStopsRow,
} from './types';

declare module '@tanstack/react-table' {
  // eslint-disable-next-line @typescript-eslint/consistent-type-definitions
  interface ColumnMeta<TFeatures extends TableFeatures, TData extends RowData, TValue> {
    className: string;
    tabbable?: boolean;
    title?: string;
    'data-testid'?: string;
  }
  // eslint-disable-next-line @typescript-eslint/consistent-type-definitions
  interface TableMeta<TFeatures extends TableFeatures, TData extends RowData> {
    allRows: TimesStopsRow[];
    isComputedDataPending?: boolean;
    availablePowerRestrictions: string[];
    powerRestrictionWarningCount: number;
    powerRestrictionBlocks: Map<string, PowerRestrictionBlockInfo>;
    onArrivalChange: (
      row: TimesStopsRow,
      arrival: StartTime | null,
      propagationMode: PropagationMode
    ) => void;
    onStopDurationChange: (
      row: TimesStopsRow,
      durationSeconds: number | null,
      propagationMode: StopPropagationMode
    ) => void;
    onDepartureChange: (
      row: TimesStopsRow,
      departure: StartTime | null,
      propagationMode: PropagationMode
    ) => void;
    onReceptionSignalChange: (row: TimesStopsRow, signal: ReceptionSignal | undefined) => void;
    onRequestedMarginChange: (row: TimesStopsRow, requestedMargin: MarginValue | null) => void;
    onPowerRestrictionChange: (row: TimesStopsRow, value: string | null) => void;
    onApplyTimesFromSimulation: (field: RequestedTimeField, mode: TimeFillMode) => void;
    onReferenceBaseArrivalChange: (row: TimesStopsRow, arrival: StartTime | null) => void;
    onReferencePositionChange: (row: TimesStopsRow, position: number | null) => void;
  }
}

const formatTime = (t: StartTime, locale: Intl.Locale) =>
  t instanceof Date
    ? t.toLocaleTimeString(locale, {
        hour: '2-digit',
        minute: '2-digit',
        second: '2-digit',
        hour12: false,
      })
    : t.toLocaleString(locale, { style: 'digital', hours: '2-digit' });

/**
 * Get the reference date for arrival editing.
 * The TimeCell bumps any typed time that falls before this date to the next day,
 * so returning the previous stop's time means "anything earlier than this is D+1".
 */
const getArrivalReferenceDate = (
  row: TimesStopsRow,
  allRows: TimesStopsRow[],
  startTime: StartTime
): Date | undefined => {
  if (!(startTime instanceof Date)) return undefined;

  const previousRow = allRows.findLast(
    (r) => r.opOnPathIndex < row.opOnPathIndex && (r.requestedDeparture || r.requestedArrival)
  );

  if (!previousRow) return truncateStartTimeToDay(startTime) as Date;

  const refDate = previousRow.requestedDeparture ?? previousRow.requestedArrival ?? startTime;
  if (!(refDate instanceof Date)) {
    throw new Error('requestedDeparture and requestedArrival must be a Date');
  }
  return refDate;
};

/**
 * Get the reference date for base arrival editing.
 * Uses the previous stop's base arrival, so anything earlier than it is D+1.
 * The first row displays its requested arrival as base arrival.
 */
const getBaseArrivalReferenceDate = (
  row: TimesStopsRow,
  allRows: TimesStopsRow[],
  startTime: StartTime
): Date | undefined => {
  const previousRow = allRows.findLast((r) => {
    if (r.opOnPathIndex >= row.opOnPathIndex) return false;
    return (
      (r.opOnPathIndex === allRows[0]?.opOnPathIndex
        ? r.requestedArrival
        : r.baseArrival) instanceof Date
    );
  });

  if (!previousRow) return truncateStartTimeToDay(startTime) as Date;

  const isPreviousFirstRow = previousRow.opOnPathIndex === allRows[0]?.opOnPathIndex;
  return (isPreviousFirstRow ? previousRow.requestedArrival : previousRow.baseArrival) as Date;
};

/**
 * Get the reference date for departure editing.
 * Uses the current row's arrival time since departure must be after arrival.
 */
const getDepartureReferenceDate = (row: TimesStopsRow, startTime: StartTime): Date | undefined => {
  if (!(startTime instanceof Date)) return undefined;
  const refDate = row.requestedArrival ?? row.computedArrival ?? startTime;
  if (!(refDate instanceof Date)) {
    throw new Error('requestedArrival and computedArrival must be a Date');
  }
  return refDate;
};

/**
 * Check if the OP is a scheduled OP.
 * Uses the requested departure, arrival time or stop time to determine scheduling.
 */
const isScheduledOP = (row: TimesStopsRow): boolean =>
  !!row.requestedDeparture || !!row.requestedArrival || !!row.stopDuration;

type TimesStopsTableProps = {
  rows: TimesStopsRow[];
  startTime: StartTime;
  isValid: boolean;
  pathFound: boolean;
  isComputedDataPending?: boolean;
  availablePowerRestrictions: string[];
  powerRestrictionWarningCount?: number;
  powerRestrictionBlocks?: Map<string, PowerRestrictionBlockInfo>;
  onArrivalChange: (
    row: TimesStopsRow,
    arrival: StartTime | null,
    propagationMode: PropagationMode
  ) => void;
  onStopDurationChange: (
    row: TimesStopsRow,
    durationSeconds: number | null,
    propagationMode: StopPropagationMode
  ) => void;
  onDepartureChange: (
    row: TimesStopsRow,
    departure: StartTime | null,
    propagationMode: PropagationMode
  ) => void;
  onReceptionSignalChange: (row: TimesStopsRow, signal: ReceptionSignal | undefined) => void;
  onRequestedMarginChange: (row: TimesStopsRow, value: MarginValue | null) => void;
  onPowerRestrictionChange: (row: TimesStopsRow, value: string | null) => void;
  onApplyTimesFromSimulation: (field: RequestedTimeField, mode: TimeFillMode) => void;
  onReferenceBaseArrivalChange: (row: TimesStopsRow, arrival: StartTime | null) => void;
  onReferencePositionChange: (row: TimesStopsRow, position: number | null) => void;
};

const tableFeatureSet = tableFeatures({ columnVisibilityFeature });
export type TimesStopsTableFeatures = typeof tableFeatureSet;
const columnHelper = createColumnHelper<TimesStopsTableFeatures, TimesStopsRow>();
const getTimeCellKey = (rowIndex: number, columnId: string) => `${rowIndex}-${columnId}`;
type TabbableCellColumnId = 'requestedArrival' | 'stopDuration' | 'requestedDeparture' | 'position';
type TabbableCellHandle = TimeCellHandle | DurationCellHandle;
type TimeCellTabEntry = {
  next: string | null;
  prev: string | null;
};

const HEADER_HEIGHT = 40;

/**
 * height: 47px + border-bottom: 1px (see _timesStopsTable.scss)
 */
const POWER_RESTRICTION_WARNING_HEIGHT = 48;

const ROW_HEIGHT = 40;
const DAY_CHANGE_BANNER_HEIGHT = 40;

const TimesStopsTable = ({
  rows,
  startTime,
  isValid,
  pathFound,
  isComputedDataPending,
  availablePowerRestrictions,
  powerRestrictionWarningCount = 0,
  powerRestrictionBlocks,
  onArrivalChange,
  onStopDurationChange,
  onDepartureChange,
  onReceptionSignalChange,
  onRequestedMarginChange,
  onPowerRestrictionChange,
  onApplyTimesFromSimulation,
  onReferenceBaseArrivalChange,
  onReferencePositionChange,
}: TimesStopsTableProps) => {
  const { t } = useTranslation('translation', { keyPrefix: 'timeStopTable' });
  const dateTimeLocale = useDateTimeLocale();
  const { timetableType } = useScenarioContext();
  const scheduleNotHonored = rows.some((row) => row.stepStatus === 'scheduleNotHonored');
  const cellHandlesRef = useRef<Map<string, TabbableCellHandle>>(new Map());
  const cellTabOrderRef = useRef<Map<string, TimeCellTabEntry>>(new Map());
  const startTimeCellType: 'time' | 'duration' = timetableType === 'CALENDAR' ? 'time' : 'duration';

  const [highlightedRowIds, setHighlightedRowIds] = useState<Set<string>>(new Set());
  const [mouseOverTimeField, setMouseOverTimeField] = useState<RequestedTimeField>();

  const registerTimeCellRef = useCallback(
    (rowIndex: number, columnId: string) => (handle: TabbableCellHandle | null) => {
      const key = getTimeCellKey(rowIndex, columnId);
      if (handle) {
        cellHandlesRef.current.set(key, handle);
      } else {
        cellHandlesRef.current.delete(key);
      }
    },
    []
  );

  const focusCellBelow = useCallback(
    (rowIndex: number, columnId: string) => {
      const targetRowIndex = rowIndex + 1;
      if (targetRowIndex >= rows.length) return;
      const key = getTimeCellKey(targetRowIndex, columnId);
      cellHandlesRef.current.get(key)?.focus();
    },
    [rows.length]
  );

  const focusRequestedCellOnTab = useCallback(
    (rowIndex: number, columnId: TabbableCellColumnId, direction: 'forward' | 'backward') => {
      const currentKey = getTimeCellKey(rowIndex, columnId);
      const entry = cellTabOrderRef.current.get(currentKey);
      if (!entry) return false;
      const key = direction === 'forward' ? entry.next : entry.prev;
      if (!key) return false;

      cellHandlesRef.current.get(key)?.focus();
      return true;
    },
    []
  );

  const returnMarginCell = ({
    info,
    showPolarity,
    editable,
    testIdPrefix,
  }: {
    info: CellContext<TimesStopsTableFeatures, TimesStopsRow, MarginValue | undefined>;
    showPolarity?: boolean;
    editable?: boolean;
    testIdPrefix: string;
  }) => {
    const { allRows } = info.table.options.meta!;
    const isLastRow = info.row.index === allRows.length - 1;
    if (info.table.options.meta!.isComputedDataPending && !isLastRow) {
      return <SkeletonLoader className="cell-loading-placeholder" />;
    }
    const marginValue = info.getValue() ?? null;
    return (
      <MarginCell
        data-testid={testIdPrefix}
        marginValue={marginValue}
        showPolarity={showPolarity}
        editable={editable}
      />
    );
  };

  const returnRequestTheoreticalMarginCell = useCallback(
    (info: CellContext<TimesStopsTableFeatures, TimesStopsRow, MarginValue | undefined>) => {
      const { allRows } = info.table.options.meta!;
      const row = info.row.original;
      const isFirstRow = info.row.index === 0;
      const isLastRow = info.row.index === allRows.length - 1;

      if (isLastRow) return null;

      const marginValue =
        isScheduledOP(row) || !!row.requestedTheoreticalMargin
          ? row.requestedTheoreticalMargin
          : null;
      const isSpecifiedMargin =
        (isFirstRow || row.isTheoreticalMarginBoundary) && !!row.requestedTheoreticalMargin;

      return (
        <div data-testid="requested-theoretical-margin">
          <MarginCell
            data-testid="margin-cell-editable"
            marginValue={marginValue ?? null}
            editable={!isLastRow}
            isInherited={!isSpecifiedMargin}
            isFirstRow={isFirstRow}
            onCommit={(value) => info.table.options.meta!.onRequestedMarginChange(row, value)}
          />
        </div>
      );
    },
    []
  );

  const returnShortSlipDistanceCell = (
    info: CellContext<TimesStopsTableFeatures, TimesStopsRow, boolean | undefined>
  ) => {
    const { closedSignal, shortSlipDistance } = info.row.original;
    const isDisabled = !closedSignal;

    return (
      <Checkbox
        id={`shortSlipDistance-${info.row.id}`}
        data-testid="short-slip-distance"
        small
        checked={!!shortSlipDistance}
        disabled={isDisabled}
        onChange={() => {
          if (!isDisabled) {
            const signal = closedSignalToReceptionSignal(closedSignal, !shortSlipDistance);
            info.table.options.meta!.onReceptionSignalChange(info.row.original, signal);
          }
        }}
      />
    );
  };

  const returnPowerRestrictionCell = useCallback(
    (info: CellContext<TimesStopsTableFeatures, TimesStopsRow, string | null>) => {
      const {
        availablePowerRestrictions: rawCodes,
        powerRestrictionBlocks: blocks,
        onPowerRestrictionChange: onRestrictionChange,
      } = info.table.options.meta!;
      const value = info.getValue();
      const row = info.row.original;

      const { allRows } = info.table.options.meta!;
      const isLastRow = info.row.index === allRows.length - 1;

      // On the first row of an incompatible block, display the propagated restriction
      // in a lighter style so the user can see which code is causing the warning and
      // edit it directly at the boundary.
      const blockInfo = blocks.get(row.id);
      const showPropagated =
        value === null && blockInfo?.isBlockStart && blockInfo.propagatedValue !== null;
      const displayedValue = showPropagated ? blockInfo.propagatedValue : value;

      const valueNotInCodes = // Happens if the power restriction is incompatible with the rs, for example after a rs change by user
        displayedValue &&
        displayedValue !== NO_POWER_RESTRICTION &&
        !rawCodes.includes(displayedValue);
      const codes = valueNotInCodes ? [...rawCodes, displayedValue] : rawCodes;

      if (isLastRow) {
        return <div className="power-restriction-disabled" title={t('powerRestrictionDisabled')} />;
      }

      return (
        <div
          className={cx('power-restriction-select-wrapper', {
            'power-restriction-propagated': showPropagated,
          })}
        >
          <select
            data-testid="power-restriction-select"
            value={displayedValue ?? ''}
            onChange={(e) => {
              const v = e.target.value;
              onRestrictionChange(row, v === '' ? null : v);
            }}
          >
            <option value="" data-testid="power-restriction-option-empty"></option>
            <option
              value={NO_POWER_RESTRICTION}
              data-testid={`power-restriction-option-${NO_POWER_RESTRICTION}`}
            >
              Ø
            </option>
            {codes.map((c) => (
              <option key={c} value={c} data-testid={`power-restriction-option-${c}`}>
                {c}
              </option>
            ))}
          </select>
          <TriangleDown className="power-restriction-arrow" />
        </div>
      );
    },
    [t]
  );

  const returnDepartureTimeCell = useCallback(
    (info: CellContext<TimesStopsTableFeatures, TimesStopsRow, StartTime | null>) => {
      const row = info.row.original;
      return (
        <StartTimeCell
          type={startTimeCellType}
          ref={registerTimeCellRef(info.row.index, 'requestedDeparture')}
          cellContext={info}
          referenceDate={getDepartureReferenceDate(row, startTime)}
          prefillValue={row.computedDeparture}
          clearButtonTitle={t('clearRequestedDepartureTime')}
          onEnterKeyDown={() => focusCellBelow(info.row.index, 'requestedDeparture')}
          onTabKeyDown={(direction) =>
            focusRequestedCellOnTab(info.row.index, 'requestedDeparture', direction)
          }
          onCommit={(date, propagationMode) =>
            info.table.options.meta!.onDepartureChange(row, date, propagationMode)
          }
        />
      );
    },
    [focusRequestedCellOnTab, registerTimeCellRef, t, focusCellBelow, startTimeCellType, startTime]
  );

  const returnReceptionOnCloseSignalCell = (
    info: CellContext<TimesStopsTableFeatures, TimesStopsRow, boolean | undefined>
  ) => {
    const { closedSignal, stopDuration, shortSlipDistance } = info.row.original;
    const isDisabled = !stopDuration;

    return (
      <Checkbox
        id={`closedSignal-${info.row.id}`}
        data-testid="signal-reception-closed"
        small
        checked={!!closedSignal}
        disabled={isDisabled}
        onChange={() => {
          if (!isDisabled) {
            const newClosedSignal = !closedSignal;
            // When unchecking closedSignal, also reset shortSlipDistance to false
            const signal = closedSignalToReceptionSignal(
              newClosedSignal,
              newClosedSignal ? shortSlipDistance : false
            );
            info.table.options.meta!.onReceptionSignalChange(info.row.original, signal);
          }
        }}
      />
    );
  };

  const returnStopDurationCell = useCallback(
    (info: CellContext<TimesStopsTableFeatures, TimesStopsRow, Duration | null>) => (
      <DurationCell
        ref={registerTimeCellRef(info.row.index, 'stopDuration')}
        clearButtonTitle={t('clearStopDuration')}
        {...info}
        onCommit={(seconds, propagationMode) => {
          // The stop duration menu doesn't offer these modes.
          if (propagationMode === 'shiftAllWaypoints' || propagationMode === 'atThisTime') return;
          info.table.options.meta!.onStopDurationChange(
            info.row.original,
            seconds,
            propagationMode
          );
        }}
      />
    ),
    [t, registerTimeCellRef]
  );

  const returnStepStatusCell = useCallback(
    (info: CellContext<TimesStopsTableFeatures, TimesStopsRow>) => {
      if (info.table.options.meta!.isComputedDataPending) {
        return <span data-testid="step-status">&nbsp;</span>;
      }

      const { stepStatus, computedArrival, requestedArrival, pathStepKey } = info.row.original;
      const isPathStep = Boolean(pathStepKey);

      const isSuccessSchedule =
        requestedArrival &&
        computedArrival &&
        !(stepStatus === 'marginNotHonored') &&
        !(stepStatus === 'scheduleNotHonored');

      const className = cx({
        'success-schedule': isPathStep && isSuccessSchedule,
        'warning-schedule': isPathStep && stepStatus === 'scheduleNotHonored',
        'warning-margin': isPathStep && stepStatus === 'marginNotHonored',
        'invalid-path-step': stepStatus === 'invalidPathStep',
      });

      let titleText: string;
      if (isPathStep && isSuccessSchedule) {
        titleText = t('statusMessage.timeConstraintMet');
      } else if (isPathStep && stepStatus === 'scheduleNotHonored') {
        titleText = t('statusMessage.scheduleNotMet');
      } else if (isPathStep && stepStatus === 'marginNotHonored') {
        titleText = t('statusMessage.marginNotMet');
      } else if (stepStatus === 'invalidPathStep') {
        titleText = t('statusMessage.unknown');
      } else {
        titleText = '';
      }

      return (
        <span data-testid="step-status" title={titleText} className={className}>
          &nbsp;
        </span>
      );
    },
    [t]
  );

  const returnOPCell = (info: CellContext<TimesStopsTableFeatures, TimesStopsRow, string>) => {
    const { name, secondaryCode, secondaryName, pathStepKey } = info.row.original;
    return (
      <div>
        {pathStepKey && <span className="requested-point-dot" data-testid="op-name-dot" />}
        <span
          className="op-full-name"
          data-testid="op-full-name"
          title={`${name}${secondaryCode ? ` ${secondaryCode}` : ''}`}
        >
          {name}
        </span>
        {secondaryCode && (
          <span
            className="secondary-code"
            data-testid="secondary-code"
            title={secondaryName ?? undefined}
          >
            {secondaryCode}
          </span>
        )}
      </div>
    );
  };

  const returnOPOnPathIndexCell = (info: CellContext<TimesStopsTableFeatures, TimesStopsRow>) => (
    <span data-testid="row-index">{info.row.original.opOnPathIndex + 1}</span>
  );

  const returnTrackNameCell = (
    info: CellContext<TimesStopsTableFeatures, TimesStopsRow, string>
  ) => {
    const { pathStepKey, hasRequestedTrack } = info.row.original;
    return (
      <>
        {pathStepKey && hasRequestedTrack && (
          <span className="requested-point-dot" data-testid="track-name-dot" />
        )}
        <span data-testid="track-name" title={info.getValue()}>
          {info.getValue() ?? ''}
        </span>
      </>
    );
  };

  const returnArrivalTimeCell = useCallback(
    (info: CellContext<TimesStopsTableFeatures, TimesStopsRow, StartTime | null>) => {
      const row = info.row.original;
      const { allRows, onArrivalChange: onArrival } = info.table.options.meta!;
      return (
        <StartTimeCell
          type={startTimeCellType}
          ref={registerTimeCellRef(info.row.index, 'requestedArrival')}
          cellContext={info}
          referenceDate={getArrivalReferenceDate(row, allRows, startTime)}
          prefillValue={row.computedArrival}
          clearButtonTitle={t('clearRequestedArrivalTime')}
          onEnterKeyDown={() => focusCellBelow(info.row.index, 'requestedArrival')}
          onTabKeyDown={(direction) =>
            focusRequestedCellOnTab(info.row.index, 'requestedArrival', direction)
          }
          onCommit={(date, propagationMode) => onArrival(row, date, propagationMode)}
          disableClear={info.row.index === 0}
        />
      );
    },
    [focusRequestedCellOnTab, registerTimeCellRef, focusCellBelow, t, startTimeCellType, startTime]
  );

  const returnCalculatedArrivalTimeCell = useCallback(
    (info: CellContext<TimesStopsTableFeatures, TimesStopsRow, StartTime | null>) => {
      if (info.table.options.meta!.isComputedDataPending) {
        return <SkeletonLoader className="cell-loading-placeholder" />;
      }
      const value = info.getValue();
      return (
        <span data-testid="computed-arrival">{value ? formatTime(value, dateTimeLocale) : ''}</span>
      );
    },
    [dateTimeLocale]
  );

  const returnCalculatedDepartureTimeCell = useCallback(
    (info: CellContext<TimesStopsTableFeatures, TimesStopsRow, StartTime | null>) => {
      if (info.table.options.meta!.isComputedDataPending) {
        return <SkeletonLoader className="cell-loading-placeholder" />;
      }
      const value = info.getValue();
      const isEmpty = !value;
      return (
        <span data-testid="computed-departure" className={cx({ 'cell-empty-dot': isEmpty })}>
          {isEmpty ? '•' : formatTime(value, dateTimeLocale)}
        </span>
      );
    },
    [dateTimeLocale]
  );

  const onMouseEnterTimeColumnMenu = (
    allRows: TimesStopsRow[],
    field: RequestedTimeField,
    mode: TimeFillMode
  ) => {
    const rowsToHighlight = getRowsToUpdateFromSimulation(allRows, field, mode);

    setHighlightedRowIds(new Set(rowsToHighlight.map((row) => row.id)));
    setMouseOverTimeField(field);
  };

  const returnRequestedTimeHeader = useCallback(
    (field: RequestedTimeField) => {
      const requestedTimeHeader = (
        info: HeaderContext<TimesStopsTableFeatures, TimesStopsRow, StartTime | null>
      ) => {
        const { allRows } = info.table.options.meta!;
        return (
          <RequestedTimeColumnHeader
            field={field}
            isSimulationValid={isValid}
            rows={allRows}
            onFillEmpty={() => info.table.options.meta!.onApplyTimesFromSimulation(field, 'fill')}
            onOverwriteAll={() =>
              info.table.options.meta!.onApplyTimesFromSimulation(field, 'overwrite')
            }
            onMouseEnterFillEmpty={() => onMouseEnterTimeColumnMenu(allRows, field, 'fill')}
            onMouseEnterOverwriteAll={() => onMouseEnterTimeColumnMenu(allRows, field, 'overwrite')}
            onMouseLeave={() => setHighlightedRowIds(new Set())}
          />
        );
      };
      requestedTimeHeader.displayName = 'RequestedTimeHeader';
      return requestedTimeHeader;
    },
    [isValid]
  );

  const returnBaseArrivalCell = useCallback(
    (info: CellContext<TimesStopsTableFeatures, TimesStopsRow, StartTime | null>) => {
      const row = info.row.original;
      const { allRows } = info.table.options.meta!;
      const isFirstRow = info.row.index === 0;

      if (isFirstRow) {
        return (
          <span data-testid="first-base-arrival">
            {row.requestedArrival ? formatTime(row.requestedArrival, dateTimeLocale) : ''}
          </span>
        );
      }

      if (!isValid) {
        return (
          <StartTimeCell
            type={startTimeCellType}
            ref={registerTimeCellRef(info.row.index, 'baseArrival')}
            cellContext={info}
            referenceDate={getBaseArrivalReferenceDate(row, allRows, startTime)}
            clearButtonTitle={t('clearRequestedBaseArrival')}
            onEnterKeyDown={() => focusCellBelow(info.row.index, 'baseArrival')}
            onCommit={(date) => info.table.options.meta!.onReferenceBaseArrivalChange(row, date)}
            disablePropagation
          />
        );
      }

      const value = info.getValue();
      return (
        <span data-testid="computed-base-arrival">
          {value ? formatTime(value, dateTimeLocale) : ''}
        </span>
      );
    },
    [startTime, registerTimeCellRef, dateTimeLocale, focusCellBelow, t, startTimeCellType, isValid]
  );

  const returnPositionCell = useCallback(
    (info: CellContext<TimesStopsTableFeatures, TimesStopsRow, number | null>) => {
      const isFirstRow = info.row.index === 0;
      const value = info.getValue();

      if (isFirstRow) {
        return (
          <span data-testid="first-position" className="distance-cell">
            <span className="value">0</span>
            <span className="unit">km</span>
          </span>
        );
      }

      if (!pathFound && !isFirstRow) {
        return (
          <DistanceCell
            ref={registerTimeCellRef(info.row.index, 'position')}
            distanceValue={value ?? undefined}
            onCommit={(v) => {
              info.table.options.meta!.onReferencePositionChange(info.row.original, v);
            }}
            onEnterKeyDown={() => focusCellBelow(info.row.index, 'position')}
            onTabKeyDown={(direction) =>
              focusRequestedCellOnTab(info.row.index, 'position', direction)
            }
          />
        );
      }

      return (
        <span data-testid="computed-position" title={value !== null ? `${value}km` : '-'}>
          {value !== null ? formatDisplayedDistance(value) + 'km' : '-'}
        </span>
      );
    },
    [pathFound, focusCellBelow, focusRequestedCellOnTab, registerTimeCellRef]
  );

  const columns = useMemo(
    () =>
      columnHelper.columns([
        columnHelper.display({
          id: 'opOnPathIndex',
          header: '',
          cell: returnOPOnPathIndexCell,
          meta: {
            className: 'col-index computed',
          },
        }),
        columnHelper.display({
          id: 'stepStatus',
          header: '',
          cell: returnStepStatusCell,
          meta: {
            className: 'col-step-status computed',
          },
        }),
        columnHelper.accessor('name', {
          header: () => t('operational_point'),
          cell: returnOPCell,
          meta: {
            className: 'col-name computed',
            title: t('operational_point'),
          },
        }),
        columnHelper.accessor('track', {
          header: () => t('trackName'),
          cell: returnTrackNameCell,
          meta: {
            className: 'col-track computed',
            title: t('trackName'),
          },
        }),
        columnHelper.accessor('requestedArrival', {
          header: returnRequestedTimeHeader('requestedArrival'),
          cell: returnArrivalTimeCell,
          meta: {
            className: 'col-requested-arrival col-with-clock-time',
            tabbable: true,
            title: t('requestedArrival'),
          },
        }),
        columnHelper.accessor('computedArrival', {
          header: () => t('calculatedArrivalTime'),
          cell: returnCalculatedArrivalTimeCell,
          meta: {
            className: 'col-computed-arrival col-with-clock-time computed',
            title: t('calculatedArrivalTime'),
          },
        }),
        columnHelper.accessor('stopDuration', {
          header: () => t('stopTime'),
          cell: returnStopDurationCell,
          meta: {
            className: 'col-stop-duration col-with-duration',
            tabbable: true,
            title: t('stopTime'),
          },
        }),
        columnHelper.accessor('requestedDeparture', {
          header: returnRequestedTimeHeader('requestedDeparture'),
          cell: returnDepartureTimeCell,
          meta: {
            className: 'col-requested-departure col-with-clock-time',
            tabbable: true,
            title: t('requestedDeparture'),
          },
        }),
        columnHelper.accessor('computedDeparture', {
          header: () => t('calculatedDepartureTime'),
          cell: returnCalculatedDepartureTimeCell,
          meta: {
            className: 'col-computed-departure col-with-clock-time computed',
            title: t('calculatedDepartureTime'),
          },
        }),
        columnHelper.accessor('closedSignal', {
          header: () => t('receptionOnClosedSignal'),
          cell: returnReceptionOnCloseSignalCell,
          meta: {
            className: 'col-closed-signal col-with-checkbox',
            title: t('receptionOnClosedSignalFull'),
          },
        }),
        columnHelper.accessor('shortSlipDistance', {
          header: () => t('shortSlipDistance'),
          cell: returnShortSlipDistanceCell,
          meta: {
            className: 'col-short-slip-distance col-with-checkbox',
            title: t('shortSlipDistance'),
          },
        }),
        columnHelper.accessor('powerRestriction', {
          header: () => t('powerRestriction'),
          cell: returnPowerRestrictionCell,
          meta: {
            className: 'col-power-restriction',
          },
        }),
        columnHelper.accessor('requestedTheoreticalMargin', {
          header: () => t('requestedTheoreticalMargin'),
          cell: returnRequestTheoreticalMarginCell,
          meta: {
            className: 'col-requested-theoretical-margin',
            title: t('requestedTheoreticalMargin'),
          },
        }),
        columnHelper.accessor('computedTheoreticalMarginSeconds', {
          header: () => t('computedTheoreticalMargin'),
          cell: (info) =>
            returnMarginCell({
              info,
              testIdPrefix: 'computed-theoretical-margin',
            }),
          meta: {
            className: 'col-computed-theoretical-margin computed computed-margin',
            title: t('computedTheoreticalMargin'),
          },
        }),
        columnHelper.accessor('realMargin', {
          header: () => t('realMargin'),
          cell: (info) =>
            returnMarginCell({ info, testIdPrefix: 'real-margin', showPolarity: !isValid }),
          meta: {
            className: 'col-real-margin computed computed-margin',
            title: t('realMargin'),
          },
        }),
        columnHelper.accessor('marginsDifference', {
          header: () => t('diffMargins'),
          cell: (info) =>
            returnMarginCell({
              info,
              showPolarity: true,
              testIdPrefix: 'margins-difference',
            }),
          meta: {
            className: 'col-margins-difference computed computed-margin',
            title: t('diffMargins'),
          },
        }),
        columnHelper.accessor('timeFromPreviousOp', {
          header: () => t('timeFromPreviousOp'),
          meta: {
            className: 'col-time-from-previous-op col-with-duration computed',
            'data-testid': 'time-from-previous-op',
          },
        }),
        columnHelper.accessor('totalTravelTime', {
          header: () => t('totalTravelTime'),
          meta: {
            className: 'col-total-travel-time col-with-duration computed',
            'data-testid': 'total-travel-time',
          },
        }),
        columnHelper.accessor('baseArrival', {
          header: () => t(isValid ? 'calculatedBaseArrival' : 'requestedBaseArrival'),
          cell: returnBaseArrivalCell,
          meta: {
            className: cx('col-reference-base-arrival col-with-clock-time', { computed: isValid }),
            title: t(isValid ? 'calculatedBaseArrival' : 'requestedBaseArrival'),
            'data-testid': 'reference-base-arrival-cell',
          },
        }),
        columnHelper.accessor('position', {
          header: () => t(pathFound ? 'calculatedPosition' : 'requestedPosition'),
          cell: returnPositionCell,
          meta: {
            className: cx('col-reference-position col-with-distance', { computed: pathFound }),
            tabbable: true,
            title: t(pathFound ? 'calculatedPosition' : 'requestedPosition'),
            'data-testid': 'reference-position',
          },
        }),
      ]),
    [
      returnDepartureTimeCell,
      returnCalculatedDepartureTimeCell,
      returnPowerRestrictionCell,
      returnStopDurationCell,
      returnCalculatedArrivalTimeCell,
      returnRequestedTimeHeader,
      returnArrivalTimeCell,
      returnRequestTheoreticalMarginCell,
      returnBaseArrivalCell,
      returnStepStatusCell,
      returnPositionCell,
      isValid,
      pathFound,
      t,
    ]
  );

  const table = useTable({
    data: rows,
    columns,
    features: tableFeatureSet,
    meta: {
      allRows: rows,
      isComputedDataPending,
      availablePowerRestrictions,
      powerRestrictionWarningCount,
      powerRestrictionBlocks: powerRestrictionBlocks ?? new Map(),
      onArrivalChange,
      onStopDurationChange,
      onDepartureChange,
      onReceptionSignalChange,
      onRequestedMarginChange,
      onPowerRestrictionChange,
      onApplyTimesFromSimulation,
      onReferenceBaseArrivalChange,
      onReferencePositionChange,
    },
  });

  const tabbableColumns = table
    .getAllColumns()
    .filter((column) => column.columnDef.meta?.tabbable)
    .map((column) => column.id as TabbableCellColumnId);

  const tabOrder = rows.flatMap((row, index) =>
    tabbableColumns
      .filter((columnId) => !(columnId === 'requestedDeparture' && row.opOnPathIndex === 0))
      .map((columnId) => getTimeCellKey(index, columnId))
  );

  cellTabOrderRef.current = new Map(
    tabOrder.map((key, i) => [
      key,
      { next: tabOrder[i + 1] ?? null, prev: tabOrder[i - 1] ?? null },
    ])
  );

  const computeDayOffset = (time: StartTime): number =>
    Math.round(
      subtractStartTime(truncateStartTimeToDay(time), truncateStartTimeToDay(startTime)).total(
        'day'
      )
    );

  const honouredAlong = (rowSequence: Row<TimesStopsTableFeatures, TimesStopsRow>[]) => {
    let honoured = true;
    return rowSequence.map(({ original: { requestedArrival, computedArrival } }) => {
      if (requestedArrival && computedArrival) {
        honoured = startTimeToMs(requestedArrival) === startTimeToMs(computedArrival);
      }
      return honoured;
    });
  };

  const tableRows = table.getRowModel().rows;

  /**
   * For each row, compute the effective day offset relative to the train start time.
   * Times are read from the simulation between two honoured requested times.
   * It is ignored otherwise.
   * The floor is the day the train leaves the previous row on,
   * so a row with no time inherits it and a stop crossing midnight moves what follows.
   */
  const honouredBefore = honouredAlong(tableRows);
  const honouredAfter = honouredAlong(tableRows.toReversed()).reverse();
  const readsSimulation = honouredBefore.map((before, i) => before && honouredAfter[i]);
  const effectiveDayOffsets: number[] = [];
  let floor = 0;

  for (const [index, { original }] of tableRows.entries()) {
    const {
      requestedArrival,
      computedArrival,
      requestedDeparture,
      computedDeparture,
      baseArrival,
    } = original;
    const arrival = readsSimulation[index]
      ? (computedArrival ?? requestedArrival)
      : requestedArrival;
    const departure = readsSimulation[index]
      ? (computedDeparture ?? requestedDeparture)
      : requestedDeparture;

    const arrivalOffset = Math.max(
      arrival ? computeDayOffset(arrival) : 0,
      baseArrival ? computeDayOffset(baseArrival) : 0
    );
    const offset = Math.max(arrivalOffset, floor);
    effectiveDayOffsets.push(offset);
    floor = departure ? Math.max(offset, computeDayOffset(departure)) : offset;
  }

  const virtualizedWrapperRef = React.useRef<HTMLDivElement>(null);

  // TODO: Replace this (punching-hole) query selector by a proper refactoring
  //       of our outer layout so we only rely on the scroll offset of the viewport,
  //       which would also allow us to use `useWindowVirtualizer`!
  const centerColumn = document.querySelector('.center-column');

  // eslint-disable-next-line react/incompatible-library
  const virtualizer = useVirtualizer({
    count: rows.length,
    overscan: 10,
    estimateSize: () => ROW_HEIGHT,
    getScrollElement: () => centerColumn,
    scrollMargin: virtualizedWrapperRef.current?.offsetTop,
    useFlushSync: false,
    measureElement: (element) =>
      (element.classList.contains('day-change-banner') ? DAY_CHANGE_BANNER_HEIGHT : 0) + ROW_HEIGHT,
  });

  if (rows.length === 0) {
    return (
      <div className="d-flex justify-content-center align-items-center h-100">
        <p className="pt-1 px-5">{t('noPathLoaded')}</p>
      </div>
    );
  }

  const virtualItems = virtualizer.getVirtualItems();

  let height = virtualizer.getTotalSize() + HEADER_HEIGHT;
  if (powerRestrictionWarningCount > 0) {
    height += POWER_RESTRICTION_WARNING_HEIGHT;
  }

  return (
    <div
      className={cx('times-stops-table-new', {
        'computed-data-pending': isComputedDataPending,
      })}
      data-testid="times-stops-table-new"
      ref={virtualizedWrapperRef}
      style={{ height: `${height}px` }}
    >
      <table className="table-container">
        {powerRestrictionWarningCount > 0 && (
          <caption className="power-restriction-warning">
            <div className="power-restriction-warning-content">
              <Alert variant="fill" />
              <span>
                {t('powerRestrictionIncompatibility', {
                  count: powerRestrictionWarningCount,
                })}
              </span>
            </div>
          </caption>
        )}
        <thead>
          {table.getHeaderGroups().map((headerGroup) => (
            <tr key={headerGroup.id}>
              {headerGroup.headers.map((header) => (
                <th
                  key={header.id}
                  className={header.column.columnDef.meta?.className}
                  title={header.column.columnDef.meta?.title}
                >
                  <div className="th-content">
                    {flexRender(header.column.columnDef.header, header.getContext())}
                  </div>
                </th>
              ))}
            </tr>
          ))}
        </thead>
        <tbody
          className={cx({
            invalid: !isValid || scheduleNotHonored,
          })}
        >
          {virtualItems.map((virtualRow) => {
            const rowIndex = virtualRow.index;
            const row = tableRows[rowIndex];

            const dayOffset = effectiveDayOffsets[rowIndex];
            const prevDayOffset = rowIndex > 0 ? effectiveDayOffsets[rowIndex - 1] : 0;
            const hasDayChanged = dayOffset > prevDayOffset;
            const nextDayOffset =
              rowIndex < tableRows.length - 1 ? effectiveDayOffsets[rowIndex + 1] : dayOffset;
            const nextHasDayChanged = nextDayOffset > dayOffset;

            const isCellHighlighted = (idx: number, field: string) =>
              mouseOverTimeField === field &&
              idx >= 0 &&
              idx < tableRows.length &&
              highlightedRowIds.has(tableRows[idx].original.id);

            let dayChangeLabel = null;
            if (hasDayChanged) {
              // Derived from the computed offset, not from the row time, which the offset may have outrun.
              if (startTime instanceof Date) {
                dayChangeLabel = new Date(
                  startTime.getFullYear(),
                  startTime.getMonth(),
                  startTime.getDate() + dayOffset
                ).toLocaleDateString(dateTimeLocale, {
                  day: 'numeric',
                  month: 'long',
                  year: 'numeric',
                });
              } else {
                dayChangeLabel = t('dayCounter', { count: dayOffset });
              }
            }

            const translateY = (virtualItems.at(0)?.start ?? 0) - virtualizer.options.scrollMargin;

            return (
              <Fragment key={row.id}>
                {hasDayChanged && (
                  <tr
                    className="day-change-banner"
                    data-testid="day-change-banner"
                    style={{
                      transform: `translateY(${translateY}px)`,
                    }}
                    data-index={rowIndex}
                    ref={virtualizer.measureElement}
                  >
                    <td colSpan={row.getVisibleCells().length}>
                      <div className="day-change-banner-content">
                        <Moon />
                        <span>{dayChangeLabel}</span>
                      </div>
                    </td>
                  </tr>
                )}
                <tr
                  className={cx({
                    'invalid-path-step': row.original.stepStatus === 'invalidPathStep',
                    'odd-row': rowIndex % 2 === 0,
                    'even-row': rowIndex % 2,
                    'first-row': rowIndex === 0,
                    'last-row': rowIndex === tableRows.length - 1,
                  })}
                  style={{
                    transform: `translateY(${translateY}px)`,
                  }}
                  data-index={rowIndex}
                  data-testid="times-stops-data-row"
                  ref={!hasDayChanged ? virtualizer.measureElement : undefined}
                >
                  {row.getVisibleCells().map((cell) => (
                    <td
                      key={cell.id}
                      className={cx(cell.column.columnDef.meta?.className, {
                        'power-restriction-incompatible':
                          cell.column.id === 'powerRestriction' &&
                          table.options.meta!.powerRestrictionBlocks.get(row.original.id)
                            ?.hasWarning,
                        'requested-cell-highlighted-arrival':
                          cell.column.id === 'requestedArrival' &&
                          highlightedRowIds.has(row.original.id) &&
                          mouseOverTimeField === 'requestedArrival',
                        'requested-cell-highlighted-departure':
                          cell.column.id === 'requestedDeparture' &&
                          highlightedRowIds.has(row.original.id) &&
                          mouseOverTimeField === 'requestedDeparture',
                        'requested-cell-highlighted--connect-top':
                          !hasDayChanged && isCellHighlighted(rowIndex - 1, cell.column.id),
                        'requested-cell-highlighted--connect-bottom':
                          !nextHasDayChanged && isCellHighlighted(rowIndex + 1, cell.column.id),
                      })}
                      data-testid={cell.column.columnDef.meta?.['data-testid']}
                    >
                      {flexRender(cell.column.columnDef.cell, cell.getContext())}
                    </td>
                  ))}
                </tr>
              </Fragment>
            );
          })}
        </tbody>
      </table>
    </div>
  );
};

export default TimesStopsTable;
