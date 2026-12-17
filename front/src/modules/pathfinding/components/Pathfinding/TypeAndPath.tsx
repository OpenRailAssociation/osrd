import { useMemo, useRef, useState } from 'react';

import { Rocket } from '@osrd-project/ui-icons';
import cx from 'classnames';
import { useTranslation } from 'react-i18next';
import { v4 as uuidV4 } from 'uuid';

import type {
  PostSearchApiArg,
  SearchPayload,
  SearchResultItemOperationalPoint,
} from 'common/api/osrdEditoastApi';
import { osrdEditoastApi } from 'common/api/osrdEditoastApi';
import { useInfraID } from 'common/osrdContext';
import type { PathStep } from 'reducers/osrdconf/types';
import { useDebouncedEffect } from 'utils/hooks/useDebounce';
import {
  isCursorSurroundedBySpace,
  findCurrentWord,
  replaceCurrentWord,
} from 'utils/inputManipulation';

type SearchConstraintType = (string | number | string[])[];

const monospaceOneCharREMWidth = 0.6225;

type TypeAndPathProps = {
  onSubmit: (pathSteps: PathStep[]) => void;
};

const TypeAndPath = ({ onSubmit }: TypeAndPathProps) => {
  const [inputText, setInputText] = useState('');
  const [opList, setOpList] = useState<SearchResultItemOperationalPoint[]>([]);
  const infraId = useInfraID();
  const [postSearch] = osrdEditoastApi.endpoints.postSearch.useLazyQuery();

  const { t } = useTranslation('operational-studies', { keyPrefix: 'manageTrainSchedule' });

  const [searchResults, setSearchResults] = useState<SearchResultItemOperationalPoint[]>([]);
  const inputRef = useRef<HTMLInputElement>(null);

  const handleInput = (text: string, newCursorPosition: number) => {
    setInputText(text);
    if (isCursorSurroundedBySpace(text, newCursorPosition)) {
      setSearchResults([]);
    }
  };

  const searchOperationalPoints = async (
    searchTerm: string
  ): Promise<SearchResultItemOperationalPoint[]> => {
    if (searchTerm === '') {
      return [];
    }

    const searchQuery = ['search', ['name'], searchTerm];
    const query =
      infraId === undefined ? searchQuery : ['and', searchQuery, ['=', ['infra_id'], infraId]];

    const payload: SearchPayload = {
      object: 'operationalpoint',
      query,
    };

    return await postSearch({
      searchPayload: payload,
      pageSize: 101,
    })
      .unwrap()
      .then((results) => {
        const filteredResults = (results as SearchResultItemOperationalPoint[]).filter(
          (result) => result.name && result.is_passenger_station
        );
        filteredResults.sort((a, b) => a.name.localeCompare(b.name));
        return filteredResults;
      })
      .catch(() => []);
  };

  async function getOpNames(text: string): Promise<SearchResultItemOperationalPoint[]> {
    if (!infraId) {
      return [];
    }

    const opMainCodes = text.toUpperCase().trim().split(' ');
    const constraint = opMainCodes.reduce(
      (res, mainCode) => [...res, ['=', ['main_code'], mainCode]],
      ['or'] as (string | SearchConstraintType)[]
    );
    const payload: PostSearchApiArg = {
      searchPayload: {
        object: 'operationalpoint',
        query: [
          'and',
          constraint,
          ['=', ['infra_id'], infraId],
          ['=', ['is_passenger_station'], true],
        ],
      },
      pageSize: 100,
    };

    const results = await postSearch(payload).unwrap();

    const operationalPoints = [...results] as SearchResultItemOperationalPoint[];

    // TODO: the cast into SearchResultItemOperationalPoint is suspicious, as it's missing mandatory fields
    return opMainCodes.map(
      (mainCode) =>
        operationalPoints.find((op) => op.main_code === mainCode) ||
        ({
          main_code: mainCode,
        } as SearchResultItemOperationalPoint)
    );
  }

  const isInvalid = useMemo(() => opList.some((op) => !op.name && op.main_code !== ''), [opList]);

  const handleSubmit = async (event: React.SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (infraId && opList.length > 0) {
      const pathSteps: PathStep[] = opList
        .filter((op) => op.main_code !== '')
        .map(({ main_code, secondary_code, country_code }) => ({
          key: uuidV4(),
          location: {
            type: 'operational_point_part_reference',
            operational_point: {
              main_code,
              secondary_code,
              country_code,
              type: 'domestic',
            },
          },
          arrival: null,
          stopFor: null,
          theoreticalMargin: null,
          receptionSignal: null,
          referenceBaseArrival: null,
          referencePosition: null,
        }));

      onSubmit(pathSteps);
      setInputText('');
    }
  };

  const onResultClick = (result: SearchResultItemOperationalPoint) => {
    const cursorPosition = inputRef.current!.selectionStart!;
    const [newText, newCursorPosition] = replaceCurrentWord(
      inputText,
      cursorPosition,
      result.main_code
    );

    setInputText(newText);
    setSearchResults([]);

    setTimeout(() => {
      if (inputRef.current) {
        inputRef.current.focus();
        inputRef.current.selectionStart = newCursorPosition;
        inputRef.current.selectionEnd = newCursorPosition;
      }
    }, 0);
  };

  useDebouncedEffect(
    300,
    () => {
      const cursorPosition = inputRef.current?.selectionStart ?? 0;
      const currentWord = findCurrentWord(inputText, cursorPosition) ?? '';

      let cancelled = false;

      void (async () => {
        const newSearchResults = await searchOperationalPoints(currentWord);
        if (!cancelled) setSearchResults(newSearchResults);
      })();
      void (async () => {
        const newOpNames = await getOpNames(inputText);
        if (!cancelled) setOpList(newOpNames);
      })();

      return () => {
        cancelled = true;
      };
    },
    [inputText]
  );

  return (
    <form
      className="type-and-path mb-2 quick-entry-visual"
      style={{ minWidth: `${monospaceOneCharREMWidth * inputText.length + 5.5}rem` }}
      data-testid="type-and-path-container"
      onSubmit={handleSubmit}
    >
      <div className="input-wrapper">
        <div className="d-flex align-items-center">
          <div
            className={cx('form-control-container', 'flex-grow-1', 'mr-2', {
              'is-invalid': isInvalid,
            })}
          >
            <input
              ref={inputRef}
              className="form-control quick-entry-visual"
              type="text"
              value={inputText}
              onChange={(e) => handleInput(e.target.value, e.target.selectionStart!)}
              placeholder={t('inputOPMainCodesExample')}
              /* eslint-disable-next-line jsx-a11y/no-autofocus */
              autoFocus
              data-testid="type-and-path-input"
            />
          </div>
          <button
            className="btn btn-success"
            type="submit"
            aria-label={t('launchPathFinding')}
            title={t('launchPathFinding')}
            disabled={isInvalid || opList.length < 2}
            data-testid="submit-search-by-main-code"
          >
            <Rocket />
          </button>
        </div>
      </div>
      {searchResults.length > 0 && (
        <div className="results-container">
          <div className="station-results p-2 quick-entry-visual">
            {searchResults.map((result) => (
              <button
                id={`main-code-button-${result.name}`}
                type="button"
                onClick={() => onResultClick(result)}
                key={result.obj_id}
                className="op-suggestion"
                title={`${result.name} ${result.secondary_code}`}
              >
                <span className="op-suggestion-main-code">{result.main_code}</span>
                <span className="op-suggestion-name">{result.name}</span>
              </button>
            ))}
            {searchResults.length > 8 && (
              <div className="ellipsis-placeholder" title={t('refineSearchForMoreResults')}>
                ...
              </div>
            )}
          </div>
        </div>
      )}
    </form>
  );
};

export default TypeAndPath;
