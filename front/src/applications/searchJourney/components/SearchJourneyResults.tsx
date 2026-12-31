import { useTranslation } from 'react-i18next';
import { useSelector } from 'react-redux';

import Banner from 'common/Banner';
import { selectSearchJourneySolution } from 'reducers/searchJourney';
import {
  getSearchJourneyIsExtendedSearch,
  getSearchJourneyJourneys,
  getSearchJourneySelectedSolutionKey,
} from 'reducers/searchJourney/selectors';
import { useAppDispatch } from 'store';

import SolutionCard from './SolutionCard';

type SearchJourneyResultsProps = {
  trainNames: Record<number, string>;
  operationalPointNames: Record<string, string>;
};

const SearchJourneyResults = ({ trainNames, operationalPointNames }: SearchJourneyResultsProps) => {
  const { t } = useTranslation('search-journey');
  const dispatch = useAppDispatch();
  const journeys = useSelector(getSearchJourneyJourneys);
  const isExtendedSearch = useSelector(getSearchJourneyIsExtendedSearch);
  const selectedSolutionKey = useSelector(getSearchJourneySelectedSolutionKey);
  const selectedCriterion = selectedSolutionKey?.criterion ?? 'closest';

  if (!journeys) return null;

  if (journeys.closest.length === 0) {
    return (
      <div className="search-journey-results search-journey-results--empty">
        {t('results.noResult')}
      </div>
    );
  }

  return (
    <>
      {isExtendedSearch && <Banner type="warning" message={t('results.extendedSearchWarning')} />}
      <div className="search-journey-results">
        <div className="search-journey-results__solutions">
          {journeys[selectedCriterion].map((solution, index) => (
            <SolutionCard
              key={index}
              index={index + 1}
              solution={solution}
              selected={selectedSolutionKey?.index === index}
              onClick={() =>
                dispatch(selectSearchJourneySolution({ criterion: selectedCriterion, index }))
              }
              trainNames={trainNames}
              operationalPointNames={operationalPointNames}
            />
          ))}
        </div>
      </div>
    </>
  );
};

export default SearchJourneyResults;
