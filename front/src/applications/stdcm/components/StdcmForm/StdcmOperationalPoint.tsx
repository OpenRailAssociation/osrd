import { useEffect, useEffectEvent, useMemo, useState } from 'react';

import { ComboBox, Select } from '@osrd-project/ui-core';
import { useTranslation } from 'react-i18next';

import type { SearchResultItemOperationalPoint } from 'common/api/osrdEditoastApi';
import useSearchOperationalPoint from 'common/Map/Search/useSearchOperationalPoint';
import { useInfraID } from 'common/osrdContext';
import { updateStdcmPathStep } from 'reducers/osrdconf/stdcmConf';
import type { StdcmPathStep } from 'reducers/osrdconf/types';
import { useAppDispatch } from 'store';
import { normalized } from 'utils/strings';

type StdcmOp = NonNullable<StdcmPathStep['operationalPoint']>;

type StdcmOperationalPointProps = {
  operationalPoint?: StdcmOp;
  pathStepKey: string;
  disabled?: boolean;
  onItineraryChange: () => void;
};

const formatSecondaryLabel = (op: StdcmOp) =>
  (op.secondaryCode || 'BV') + (op.secondaryName ? ` - ${op.secondaryName}` : '');

const stdcmOpFromSearchResult = (searchResult: SearchResultItemOperationalPoint): StdcmOp => {
  if (!searchResult.uic) throw new Error(`Operational point ${searchResult.obj_id} has no UIC`);
  return {
    id: searchResult.obj_id,
    countryCode: searchResult.country_code,
    uic: searchResult.uic,
    mainCode: searchResult.main_code,
    secondaryCode: searchResult.secondary_code,
    secondaryName: searchResult.secondary_name,
    name: searchResult.name,
    coordinates: searchResult.geographic!.coordinates as [number, number],
  };
};

const extractChCodes = (searchResults: SearchResultItemOperationalPoint[], selectedCI: StdcmOp) =>
  searchResults
    .filter((op) => op.name === selectedCI.name)
    .reduce<StdcmOp[]>((acc, op) => {
      const newObject = stdcmOpFromSearchResult(op);
      const isDuplicate = acc.some((option) => option.secondaryCode === newObject.secondaryCode);
      if (!isDuplicate) acc.push(newObject);
      return acc;
    }, []);

const StdcmOperationalPoint = ({
  operationalPoint,
  pathStepKey,
  disabled,
  onItineraryChange,
}: StdcmOperationalPointProps) => {
  const { t } = useTranslation('stdcm');
  const dispatch = useAppDispatch();
  const infraId = useInfraID();

  const { searchTerm, setSearchTerm, searchResults, searchOperationalPointsByMainCode } =
    useSearchOperationalPoint({
      infraId,
      initialSearchTerm: operationalPoint?.name,
      initialSecondaryCodeFilter: operationalPoint?.secondaryCode,
      isStdcm: true,
    });

  const [chSuggestions, setChSuggestions] = useState<StdcmOp[]>([]);

  const ciSuggestions: StdcmOp[] = useMemo(
    () =>
      // Temporary filter added to show a more restrictive list of suggestions inside the stdcm app.
      searchResults
        .filter(
          (op) =>
            (normalized(op.name).includes(normalized(searchTerm)) ||
              op.main_code.includes(searchTerm.toUpperCase())) &&
            // TODO: Replace this temporary implementation with a permanent solution
            !normalized(op.name).includes(normalized('OVERTAKE'))
        )
        .reduce<StdcmOp[]>((acc, p) => {
          const newObject = stdcmOpFromSearchResult(p);
          const isDuplicate = acc.some(
            (pr) => pr.name === newObject.name && pr.mainCode === newObject.mainCode
          );
          if (!isDuplicate) acc.push(newObject);
          return acc;
        }, []),
    [searchResults, searchTerm]
  );

  const handleCiSelect = async (selectedSuggestion?: StdcmOp) => {
    const { secondaryCode: _, ...op } = selectedSuggestion ?? { secondaryCode: undefined };
    dispatch(
      updateStdcmPathStep({
        key: pathStepKey,
        updates: { operationalPoint: selectedSuggestion ? (op as StdcmOp) : undefined },
      })
    );
    onItineraryChange();
    if (!selectedSuggestion) {
      setChSuggestions([]);
      return;
    }
    const operationalPointParts = await searchOperationalPointsByMainCode(
      selectedSuggestion.mainCode
    );
    setChSuggestions(extractChCodes(operationalPointParts, selectedSuggestion));
  };

  const handleChSelect = (selectedChCode?: StdcmOp) => {
    if (selectedChCode) {
      dispatch(
        updateStdcmPathStep({
          key: pathStepKey,
          updates: {
            operationalPoint: selectedChCode,
          },
        })
      );
      onItineraryChange();
    }
  };

  const handleChSelectEffect = useEffectEvent(handleChSelect);

  const resetSuggestions = () => {
    if (searchTerm !== '' && !operationalPoint) {
      setSearchTerm('');
    }
  };

  useEffect(() => {
    if (operationalPoint) {
      setSearchTerm(operationalPoint.name);
      // Clear the list of CH suggestions if the location has changed to avoid showing outdated suggestions.
      if (
        !chSuggestions.some(
          (suggestion) =>
            suggestion.name === operationalPoint.name &&
            suggestion.mainCode === operationalPoint.mainCode &&
            suggestion.secondaryCode === operationalPoint.secondaryCode
        )
      ) {
        setChSuggestions([]);
      }
    } else {
      setSearchTerm('');
      setChSuggestions([]);
    }
    /* eslint-disable-next-line react-hooks/exhaustive-deps */
  }, [operationalPoint]);

  useEffect(() => {
    // If we start a new query with inputs (ch suggestions will be empty at load),
    // fetch the ch list again for the corresponding CI
    if (chSuggestions.length === 0 && operationalPoint && searchResults.length > 0) {
      const updatedChSuggestions = extractChCodes(searchResults, operationalPoint);
      if (updatedChSuggestions.length > 0) setChSuggestions(updatedChSuggestions);
    }
  }, [searchResults, operationalPoint, chSuggestions]);

  useEffect(() => {
    if (chSuggestions.length === 1) handleChSelectEffect(chSuggestions[0]);
  }, [chSuggestions]);

  return (
    <div className="location-line">
      <div className="ci-input">
        <ComboBox
          id={`${pathStepKey}-ci`}
          data-testid="operational-point-ci"
          testIdPrefix="suggestions"
          label={t('trainPath.ci')}
          value={operationalPoint}
          suggestions={ciSuggestions}
          onChange={setSearchTerm}
          getSuggestionLabel={(option) => [option.mainCode, option.name].join(' ')}
          onSelectSuggestion={handleCiSelect}
          resetSuggestions={resetSuggestions}
          disabled={disabled}
          autoComplete="off"
          narrow
        />
      </div>
      <div className="ch-input">
        <Select
          label={t('trainPath.ch')}
          id={`${pathStepKey}-ch`}
          data-testid="operational-point-secondary-code"
          value={operationalPoint?.secondaryCode ? operationalPoint : undefined}
          onChange={handleChSelect}
          options={chSuggestions}
          getOptionLabel={(option) => formatSecondaryLabel(option)}
          getOptionValue={(option) => option.secondaryCode ?? ''}
          disabled={disabled}
          narrow
        />
      </div>
    </div>
  );
};

export default StdcmOperationalPoint;
