import cx from 'classnames';
import { useTranslation } from 'react-i18next';
import { useSelector } from 'react-redux';

import type { JourneyProposals } from 'common/api/osrdEditoastApi';
import { selectSearchJourneySolution } from 'reducers/searchJourney';
import { getSearchJourneySelectedSolutionKey } from 'reducers/searchJourney/selectors';
import { useAppDispatch } from 'store';

const SOLUTION_TITLE_KEYS = {
  closest: 'results.solutionTitles.closest',
  fastest: 'results.solutionTitles.fastest',
  fewest_transfers: 'results.solutionTitles.fewestTransfers',
} as const;

const SearchJourneySolutionNavigator = () => {
  const { t } = useTranslation('search-journey');
  const dispatch = useAppDispatch();
  const selectedSolutionKey = useSelector(getSearchJourneySelectedSolutionKey);

  return (
    <div className="search-journey-solution-navigator">
      {(Object.keys(SOLUTION_TITLE_KEYS) as (keyof JourneyProposals)[]).map((criterion) => (
        <button
          key={criterion}
          type="button"
          data-testid="search-journey-solution-tab"
          className={cx('search-journey-solution-navigator__tab', {
            selected: selectedSolutionKey?.criterion === criterion,
          })}
          onClick={() => dispatch(selectSearchJourneySolution({ criterion, index: 0 }))}
        >
          {t(SOLUTION_TITLE_KEYS[criterion])}
        </button>
      ))}
    </div>
  );
};

export default SearchJourneySolutionNavigator;
