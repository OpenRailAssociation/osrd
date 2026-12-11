import { useCallback, useMemo, useRef, useState } from 'react';

import {
  Clock,
  Flame,
  KebabHorizontal,
  Manchette,
  Moon,
  Pencil,
  Play,
  Reverse,
  Skip,
  Trash,
} from '@osrd-project/ui-icons';
import cx from 'classnames';
import dayjs from 'dayjs';
import { omit } from 'lodash';
import { useTranslation } from 'react-i18next';
import { GiPathDistance } from 'react-icons/gi';
import { useSelector } from 'react-redux';

import AnchoredMenu from 'common/AnchoredMenu';
import type { SubCategory } from 'common/api/osrdEditoastApi';
import { SkeletonLoader } from 'common/Loaders';
import OSRDMenu, { type OSRDMenuItem } from 'common/OSRDMenu';
import RollingStock2Img from 'modules/rollingStock/components/RollingStock2Img';
import type { InvalidReason, Occurrence } from 'modules/trainSchedule/types';
import { updateHoveredTrainId } from 'reducers/simulationResults';
import { getTrainIdUsedForProjection } from 'reducers/simulationResults/selectors';
import { useAppDispatch } from 'store';
import { addElementAtIndex } from 'utils/array';
import { timeToLocaleStringRounded, useDateTimeLocale } from 'utils/date';
import { addDurationToStartTime } from 'utils/duration';
import {
  getExceptionType,
  isExceptionFromPathOrSimulation,
  isIndexedOccurrenceId,
} from 'utils/trainId';

import { formatTrainDuration } from '../utils';
import type useOccurrenceActions from './hooks/useOccurrenceActions';
import useStartTruncatedText from './hooks/useStartTruncatedText';
import OccurrenceIndicator from './OccurrenceIndicator';

const ConsecutiveDayDateDisplay = ({
  departureTime,
  nextDepartureTime,
}: {
  departureTime: Date;
  nextDepartureTime: Date;
}) => (
  <div className="consecutive-day-display">
    <div>
      <div className="date-display before-midnight">{dayjs(departureTime).format('DD')}</div>
      <div className="date-display after-midnight">{dayjs(nextDepartureTime).format('DD')}</div>
    </div>
    <div className="date-display">/{dayjs(nextDepartureTime).format('MM')}</div>
  </div>
);

type OccurrenceItemProps = {
  occurrence: Occurrence;
  isSelected: boolean;
  nextOccurrence?: Occurrence;
  occurrenceActions: ReturnType<typeof useOccurrenceActions>;
  subCategories?: SubCategory[];
  pacedTrainInvalidReason?: InvalidReason;
  pathUsedForProjectionIsException?: boolean;
};

const OccurrenceItem = ({
  occurrence,
  isSelected,
  nextOccurrence,
  occurrenceActions: {
    toggleOccurrenceSelection,
    selectOccurrenceForProjection,
    editOccurrence,
    updateOccurrenceStatus,
    resetOccurrenceExceptions,
    deleteAddedException,
  },
  subCategories,
  pacedTrainInvalidReason,
  pathUsedForProjectionIsException,
}: OccurrenceItemProps) => {
  const { t } = useTranslation('operational-studies', { keyPrefix: 'main' });
  const dispatch = useAppDispatch();
  const menuRef = useRef<HTMLDivElement>(null);
  const menuButtonRef = useRef<HTMLButtonElement>(null);
  const [isMenuOpen, setIsMenuOpen] = useState(false);

  const dateTimeLocale = useDateTimeLocale();

  const trainIdUsedForProjection = useSelector(getTrainIdUsedForProjection);

  const { trainName, rollingStock, disabled, exception, summary } = occurrence;
  const { ref: nameRef, displayedText: displayedTrainName } = useStartTruncatedText(trainName);
  const startTime = occurrence.startTime;
  const exceptionChangeGroups = exception?.exceptionChangeGroups;

  const arrivalTime = summary?.isValid
    ? addDurationToStartTime(startTime, summary.duration)
    : undefined;

  // Crossing midnight is a calendar-timetable concept only: an hourly timetable's start
  // time is an offset from the timetable start, not tied to any real day.
  const startTimeAsDate = startTime instanceof Date ? startTime : undefined;
  const arrivalTimeAsDate = arrivalTime instanceof Date ? arrivalTime : undefined;
  const nextStartTimeAsDate =
    nextOccurrence?.startTime instanceof Date ? nextOccurrence.startTime : undefined;

  const isAfterMidnight =
    !!startTimeAsDate &&
    !!arrivalTimeAsDate &&
    dayjs(arrivalTimeAsDate).isAfter(startTimeAsDate, 'day');
  const isNextAfterMidnight =
    !!startTimeAsDate &&
    !!nextStartTimeAsDate &&
    dayjs(nextStartTimeAsDate).isAfter(startTimeAsDate, 'day');
  const isStartTimeException = !!exceptionChangeGroups?.start_time;

  const closeMenu = useCallback(() => {
    setIsMenuOpen(false);
  }, []);

  // TODO exceptions : add action to menu buttons
  const menuItems: Record<string, OSRDMenuItem> = useMemo(
    () => ({
      disable: {
        title: t('occurrenceMenu.disable'),
        icon: <Skip />,
        onClick: async () => {
          closeMenu();
          await updateOccurrenceStatus(occurrence, 'disabled');
        },
        testIdPrefix: 'occurrence-disable-button',
      },
      enable: {
        title: t('occurrenceMenu.enable'),
        icon: <Play />,
        onClick: async () => {
          closeMenu();
          await updateOccurrenceStatus(occurrence, 'enable');
        },
        testIdPrefix: 'occurrence-enable-button',
      },
      edit: {
        title: t('occurrenceMenu.edit'),
        icon: <Pencil />,
        onClick: async () => {
          closeMenu();
          await editOccurrence(occurrence);
        },
        testIdPrefix: 'occurrence-edit-button',
      },
      restore: {
        title: t('occurrenceMenu.restore'),
        icon: <Reverse />,
        onClick: async () => {
          closeMenu();
          // TODO: handle errors gracefully with a toast
          await resetOccurrenceExceptions(occurrence.id);
        },
        testIdPrefix: 'occurrence-restore-button',
      },
      project: {
        title: t('occurrenceMenu.project'),
        icon: <GiPathDistance />,
        onClick: () => {
          selectOccurrenceForProjection(occurrence.id);
          closeMenu();
        },
        testIdPrefix: 'occurrence-project-button',
      },
      delete: {
        title: t('occurrenceMenu.delete'),
        icon: <Trash />,
        onClick: async () => {
          closeMenu();
          // TODO: handle errors gracefully with a toast
          await deleteAddedException(occurrence.id);
        },
        testIdPrefix: 'occurrence-delete-button',
      },
    }),
    [
      selectOccurrenceForProjection,
      occurrence,
      editOccurrence,
      resetOccurrenceExceptions,
      deleteAddedException,
      updateOccurrenceStatus,
      t,
      closeMenu,
    ]
  );

  // TODO exceptions : filter menu items depending on the occurrence status
  const filteredMenuItems = useMemo(() => {
    const { disable, enable, delete: deleteItem, edit, restore, project } = menuItems;

    if (disabled) {
      return [enable];
    }
    const items = [getExceptionType(occurrence) === 'added' ? deleteItem : disable, edit, project];

    if (
      exceptionChangeGroups &&
      (Object.keys(
        isIndexedOccurrenceId(occurrence.id)
          ? exceptionChangeGroups
          : omit(exceptionChangeGroups, 'start_time')
      ).length ?? 0) > 0
    ) {
      return addElementAtIndex(items, 2, restore);
    }
    return items;
  }, [menuItems, exceptionChangeGroups, occurrence, disabled]);

  const occurrenceMenu = (
    <AnchoredMenu anchorRef={menuButtonRef} onDismiss={closeMenu}>
      {isMenuOpen && (
        <OSRDMenu menuRef={menuRef} items={filteredMenuItems} className="occurrence-menu" />
      )}
    </AnchoredMenu>
  );

  return (
    <div
      data-testid="occurrence-item"
      data-train-id={occurrence.id}
      className={cx('occurrence-item', {
        'after-midnight': isAfterMidnight,
        'next-after-midnight': isNextAfterMidnight,
        selected: isSelected,
        disabled,
        invalid: summary && !summary.isValid,
      })}
      role="button"
      tabIndex={0}
      onMouseEnter={() => dispatch(updateHoveredTrainId(occurrence.id))}
      onMouseLeave={() => dispatch(updateHoveredTrainId(undefined))}
      onClick={() => {
        if (isMenuOpen || disabled) return;
        toggleOccurrenceSelection(occurrence.id);
      }}
    >
      <div
        className={cx('main', {
          invalid: !disabled && summary && !summary.isValid,
          warning: !disabled && summary && (!summary.isValid || !!summary.notHonoredReason),
          'not-honored': !disabled && summary?.isValid && !!summary.notHonoredReason,
        })}
      >
        <div className="title-img">
          <div className="indicator-title">
            {trainIdUsedForProjection === occurrence.id && pathUsedForProjectionIsException && (
              <div className="occurrence-projected">
                <Manchette iconColor="var(--white100)" />
              </div>
            )}
            <OccurrenceIndicator occurrence={occurrence} subCategories={subCategories} />

            <div className="label">
              <div
                data-testid="occurrence-item-name"
                className={cx('occurrence-item-name', {
                  'start-time-exception': isStartTimeException,
                })}
              >
                <span ref={nameRef} className="occurrence-name" title={trainName}>
                  <span className="occurrence-name-sizer" aria-hidden data-text={trainName} />
                  <span className="occurrence-name-text">{displayedTrainName}</span>
                </span>
              </div>
            </div>
          </div>
          <div className="rolling-stock" data-testid="rolling-stock">
            {rollingStock && <RollingStock2Img rollingStock={rollingStock} />}
          </div>
        </div>

        <div className="occurrence-item-horaries">
          <div className="status-icon after-midnight">
            {isAfterMidnight && <Moon iconColor="rgba(33, 100, 130, 0.7)" />}
          </div>
          <div className="occurrence-item-time departure-time" data-testid="departure-time">
            {timeToLocaleStringRounded(startTime, dateTimeLocale)}
          </div>
          <div
            className={cx('status-icon', {
              'not-honored-or-too-fast': summary?.isValid && summary.notHonoredReason,
            })}
          >
            {!occurrence.disabled &&
              summary?.isValid &&
              summary.notHonoredReason &&
              (summary.notHonoredReason === 'scheduleNotHonored' ? <Clock /> : <Flame />)}
          </div>
          <div className="occurrence-item-time arrival-time" data-testid="arrival-time">
            {arrivalTime && timeToLocaleStringRounded(arrivalTime, dateTimeLocale)}
            {!summary && (
              <SkeletonLoader className="arrival-time-loader" data-testid="arrival-time-loader" />
            )}
          </div>
        </div>

        {isNextAfterMidnight && startTimeAsDate && nextStartTimeAsDate && (
          <ConsecutiveDayDateDisplay
            departureTime={startTimeAsDate}
            nextDepartureTime={nextStartTimeAsDate}
          />
        )}
      </div>

      {summary && !summary.isValid && summary.invalidReason !== pacedTrainInvalidReason && (
        <div className="invalid-reason">
          <span title={t(`timetable.invalid.${summary.invalidReason}`)}>
            {t(`timetable.invalid.${summary.invalidReason}`)}
          </span>
        </div>
      )}

      {summary?.isValid && !disabled && isExceptionFromPathOrSimulation(occurrence) && (
        <div className="more-info">
          <div className="more-info-left">
            {/* TODO : add a category span in https://github.com/OpenRailAssociation/osrd/issues/11542 */}
            <span className="more-info-item">
              {t('timetable.stopsCount', { count: occurrence.stopsCount })}
            </span>
            <span className="more-info-item">{summary.pathLength}</span>
            <span className="more-info-item m-0" data-testid="allowance-energy-consumed">
              {summary.mechanicalEnergyConsumed}&nbsp;kWh
            </span>
          </div>
          <div className="duration-time">
            <span data-testid="train-duration">{formatTrainDuration(summary.duration)}</span>
          </div>
        </div>
      )}
      <button
        ref={menuButtonRef}
        type="button"
        data-testid="occurrence-item-menu-btn"
        className={cx('occurrence-item-menu-btn', {
          'show-menu': isMenuOpen,
        })}
        title={t('occurrenceMenu.occurrenceMenuButton')}
        onClick={(e) => {
          e.stopPropagation();
          setIsMenuOpen(true);
        }}
      >
        <KebabHorizontal />
      </button>
      {occurrenceMenu}
    </div>
  );
};

export default OccurrenceItem;
