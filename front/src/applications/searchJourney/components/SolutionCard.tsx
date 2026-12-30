import cx from 'classnames';
import { useTranslation } from 'react-i18next';

import type { SearchJourneySolution } from 'reducers/searchJourney';
import { msSinceMidnightToTime } from 'utils/date';

type SolutionCardProps = {
  index: number;
  solution: SearchJourneySolution;
  selected: boolean;
  onClick: () => void;
  trainNames: Record<number, string>;
  operationalPointNames: Record<string, string>;
};

const SolutionCard = ({
  index,
  solution,
  selected,
  onClick,
  trainNames,
  operationalPointNames,
}: SolutionCardProps) => {
  const { t } = useTranslation('search-journey');

  return (
    <button
      type="button"
      className={cx('search-journey-solution-card', { selected })}
      data-testid="search-journey-solution-card"
      onClick={onClick}
    >
      <span className="search-journey-solution-card__index">{index}</span>
      <span className="search-journey-solution-card__segments">
        {solution.map((part, partIndex) => (
          <span key={partIndex} className="search-journey-solution-card__segment">
            <span className="search-journey-solution-card__endpoints">
              <span
                className={cx('search-journey-solution-card__endpoint', {
                  'search-journey-solution-card__endpoint--highlighted': partIndex === 0,
                })}
              >
                <span>{msSinceMidnightToTime(part.from.time_ms)}</span>
                <span>{operationalPointNames[part.from.op_id] ?? part.from.op_id}</span>
              </span>
              <span
                className={cx('search-journey-solution-card__endpoint', {
                  'search-journey-solution-card__endpoint--highlighted':
                    partIndex === solution.length - 1,
                })}
              >
                <span>{msSinceMidnightToTime(part.to.time_ms)}</span>
                <span>{operationalPointNames[part.to.op_id] ?? part.to.op_id}</span>
              </span>
            </span>
            <span className="search-journey-solution-card__train">
              {t('results.trainPathPrefix')}
              {trainNames[part.train_schedule_id] ?? '...'}
            </span>
          </span>
        ))}
      </span>
    </button>
  );
};

export default SolutionCard;
