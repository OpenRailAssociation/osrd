import { useCallback, useEffect, useMemo, useState } from 'react';

import { uniqBy } from 'lodash';
import { useSelector } from 'react-redux';

import {
  osrdEditoastApi,
  type SearchPayload,
  type SearchResultItemMacroNode,
  type SearchResultItemOperationalPoint,
} from 'common/api/osrdEditoastApi';
import { useInfraID } from 'common/osrdContext';
import { setFailure } from 'reducers/main';
import { getFeatureFlag } from 'reducers/user/userSelectors';
import { useAppDispatch } from 'store';
import { castErrorToFailure } from 'utils/error';
import { useDebounce } from 'utils/hooks/useDebounce';
import { splitTokens, toUpper } from 'utils/strings';

import { rankSuggestions, markSuggestions } from '../helpers/rankingSuggestions';
import {
  largePayload,
  exactTrigramPayload,
  multiPayloadFromTokens,
  macroNodePayload,
} from '../helpers/searchPayload';
import { selectSecondaryCode, shouldKeepMainCodeLock } from '../helpers/suggestionMatchers';
import {
  buildMacroNodeSuggestion,
  buildOpSuggestion,
} from '../views/Scenario/components/ManageTrainSchedule/helpers/buildOpSuggestion';
import type { OperationalPointSuggestion } from '../views/Scenario/components/ManageTrainSchedule/Itinerary/ComboBoxCustomList/ListElementComponent';
import { formatOpLabel } from '../views/Scenario/components/ManageTrainSchedule/Itinerary/utils';

export const useSearchMacroNodes = (scenarioId: number, pageSize: number) => {
  const dispatch = useAppDispatch();
  const [postSearch] = osrdEditoastApi.endpoints.postSearch.useLazyQuery();

  return useCallback(
    async (searchQuery: string) => {
      try {
        const results = (await postSearch(
          {
            searchPayload: macroNodePayload(scenarioId, searchQuery),
            pageSize,
          },
          true
        ).unwrap()) as SearchResultItemMacroNode[];
        const suggestions = results
          .map(buildMacroNodeSuggestion)
          .filter((suggestion) => suggestion !== null);
        const suggestionById = new Map<string, OperationalPointSuggestion>();
        for (const suggestion of suggestions) {
          const existing = suggestionById.get(suggestion.id);
          if (existing) existing.secondaryCodeList.push(...suggestion.secondaryCodeList);
          else suggestionById.set(suggestion.id, suggestion);
        }
        return [...suggestionById.values()];
      } catch (error) {
        dispatch(setFailure(castErrorToFailure(error)));
        return [];
      }
    },
    [scenarioId, postSearch, pageSize, dispatch]
  );
};

/**
 * Merges macro node suggestions sharing an id with an infra suggestion: missing secondary codes
 * are added to the infra suggestion and the macro node duplicate is dropped.
 */
export const mergeDuplicateSuggestions = (
  infraOpSuggestions: OperationalPointSuggestion[],
  macroNodeSuggestions: OperationalPointSuggestion[]
) => {
  const infraById = new Map(
    infraOpSuggestions.map((suggestion) => [
      suggestion.id,
      { ...suggestion, secondaryCodeList: [...suggestion.secondaryCodeList] },
    ])
  );
  const remainingMacroNodes: OperationalPointSuggestion[] = [];

  macroNodeSuggestions.forEach((macroNode) => {
    const infraOp = infraById.get(macroNode.id);
    if (!infraOp) {
      remainingMacroNodes.push(macroNode);
      return;
    }
    macroNode.secondaryCodeList.forEach((secondaryCode) => {
      if (!infraOp.secondaryCodeList.some(({ code }) => code === secondaryCode.code)) {
        infraOp.secondaryCodeList.push(secondaryCode);
      }
    });
  });

  return {
    infraOpSuggestions: infraOpSuggestions.map((suggestion) => infraById.get(suggestion.id)!),
    macroNodeSuggestions: remainingMacroNodes,
  };
};

type Params = {
  scenarioId: number;
  extraSuggestions: OperationalPointSuggestion[];
  pageSize?: number;
  minChars?: number;
  debounceMs?: number;
};

export const useOperationalPointSearch = ({
  scenarioId,
  extraSuggestions,
  pageSize = 1000,
  minChars = 2,
  debounceMs = 300,
}: Params) => {
  const unrecognizedWaypointsActivated = useSelector(getFeatureFlag('unrecognizedWaypoints'));
  const [postSearch] = osrdEditoastApi.endpoints.postSearch.useLazyQuery();
  const [activeStepKey, setActiveStepKey] = useState<string | null>(null);
  const [draftByStepKey, setDraftByStepKey] = useState<Record<string, string>>({});
  const [displayByStepKey, setDisplayByStepKey] = useState<Record<string, string>>({});
  const [isEditingByStepKey, setIsEditingByStepKey] = useState<Record<string, boolean>>({});
  const activeDraft = activeStepKey ? (draftByStepKey[activeStepKey] ?? '') : '';
  const isEditingActive = activeStepKey ? (isEditingByStepKey[activeStepKey] ?? true) : true;
  const rawActiveInput = isEditingActive ? activeDraft : '';
  const debouncedRawInput = useDebounce(rawActiveInput, debounceMs);
  const debouncedTrimmedInput = debouncedRawInput.trim();
  const setInputForStep = useCallback((stepKey: string, value: string) => {
    setIsEditingByStepKey((prev) => ({ ...prev, [stepKey]: true }));
    setDraftByStepKey((prev) => ({ ...prev, [stepKey]: value }));
  }, []);

  const getInputForStep = useCallback(
    (stepKey: string) => {
      const isEditing = isEditingByStepKey[stepKey] ?? true;
      return isEditing ? draftByStepKey[stepKey] : displayByStepKey[stepKey];
    },
    [draftByStepKey, displayByStepKey, isEditingByStepKey]
  );

  const [opSuggestions, setOpSuggestions] = useState<OperationalPointSuggestion[]>([]);

  const query = rawActiveInput.trim().toLowerCase();
  const mergedOpSuggestions = useMemo(() => {
    const matchingExtraSuggestions = query
      ? extraSuggestions.filter(
          (op) => op.name.toLowerCase().includes(query) || op.mainCode.toLowerCase().includes(query)
        )
      : [];
    return uniqBy([...matchingExtraSuggestions, ...opSuggestions], 'id');
  }, [query, extraSuggestions, opSuggestions]);

  const [searchTrigger, setSearchTrigger] = useState(0);

  const infraId = useInfraID();

  const reopenSuggestionsForStep = useCallback(
    (stepKey: string, queryValue = '') => {
      setActiveStepKey(stepKey);

      setIsEditingByStepKey((prev) => ({ ...prev, [stepKey]: true }));

      setDraftByStepKey((prev) => {
        const currentDraft = prev[stepKey] ?? '';
        if (currentDraft !== '') return prev;

        const display = displayByStepKey[stepKey] ?? '';
        const next = display !== '' ? display : queryValue;

        return { ...prev, [stepKey]: next };
      });

      setSearchTrigger((n) => n + 1);
    },
    [displayByStepKey]
  );

  const resetOpSuggestions = useCallback(() => setOpSuggestions([]), []);

  const commitSelectionForStep = useCallback((stepKey: string, display: string) => {
    setDisplayByStepKey((prev) => ({ ...prev, [stepKey]: display }));
    setDraftByStepKey((prev) => ({ ...prev, [stepKey]: '' }));
    setIsEditingByStepKey((prev) => ({ ...prev, [stepKey]: false }));
    setOpSuggestions([]);
  }, []);

  const startEditingForStep = useCallback((stepKey: string) => {
    setIsEditingByStepKey((prev) => ({ ...prev, [stepKey]: true }));
  }, []);

  const chooseSecondaryCodeForSuggestion = useCallback(
    (
      stepKey: string,
      suggestion: OperationalPointSuggestion,
      forcedSecondaryCode?: string | null
    ) => {
      const rawInput = draftByStepKey[stepKey] ?? '';
      return selectSecondaryCode(suggestion, rawInput, forcedSecondaryCode);
    },
    [draftByStepKey]
  );

  const formatChosenValue = useCallback(
    (s: OperationalPointSuggestion, secondaryCode: string | null) =>
      formatOpLabel(s.name, secondaryCode),
    []
  );

  const searchMacroNodesToBuildSuggestions = useSearchMacroNodes(scenarioId, pageSize);

  useEffect(() => {
    if (!activeStepKey) return;

    if (!debouncedTrimmedInput || debouncedTrimmedInput.length < minChars) {
      /* eslint-disable-next-line react/set-state-in-effect */
      resetOpSuggestions();
      return;
    }

    let cancelled = false;

    const tokens = splitTokens(debouncedTrimmedInput);
    const firstTokenUpper = toUpper(tokens[0] ?? '');

    const apply = (sugs: OperationalPointSuggestion[]) => {
      const ranked = rankSuggestions(sugs, debouncedRawInput);
      const marked = markSuggestions(ranked, debouncedRawInput);
      setOpSuggestions(marked);
    };

    const search = async (searchPayload: SearchPayload) =>
      (await postSearch(
        {
          searchPayload,
          pageSize,
        },
        true
      ).unwrap()) as SearchResultItemOperationalPoint[];

    const searchOps = async () => {
      // 1) Large call on the entire query
      const largeRes = await search(largePayload(infraId, debouncedTrimmedInput));
      if (cancelled) return [];

      const suggestionsLarge = buildOpSuggestion(largeRes);

      // 2) We try to lock trigram from the "large" call
      if (firstTokenUpper) {
        const keptFromLarge = suggestionsLarge.filter(
          (s) => toUpper(s.mainCode) === firstTokenUpper && shouldKeepMainCodeLock(s, tokens)
        );

        if (keptFromLarge.length > 0) {
          return suggestionsLarge;
        }
      }

      // 3) Fallback: exact trigram via a dedicated call (when the large one doesn't return it)
      // We "lock" only if the rest is coherent, otherwise we relaunch a normal call.
      if (firstTokenUpper) {
        const exactRes = await search(exactTrigramPayload(infraId, firstTokenUpper));
        if (cancelled) return [];

        if (exactRes.length > 0) {
          const suggestionsExact = buildOpSuggestion(exactRes);
          const keptExact = suggestionsExact.filter((s) => shouldKeepMainCodeLock(s, tokens));

          if (keptExact.length > 0) {
            return uniqBy([...keptExact, ...suggestionsExact, ...suggestionsLarge], 'id');
          }
        }
      }

      if (tokens.length > 1) {
        const multiRes = await search(multiPayloadFromTokens(infraId, tokens));
        if (cancelled) return [];

        if (multiRes) {
          const multiSuggestions = buildOpSuggestion(multiRes);
          return uniqBy([...suggestionsLarge, ...multiSuggestions], 'id');
        }
      }

      return suggestionsLarge;
    };

    const searchAll = async () => {
      const [rawInfraOpSuggestions, rawMacroNodeSuggestions] = await Promise.all([
        searchOps(),
        unrecognizedWaypointsActivated
          ? searchMacroNodesToBuildSuggestions(debouncedTrimmedInput)
          : [],
      ]);
      if (cancelled) return;

      const { infraOpSuggestions, macroNodeSuggestions } = mergeDuplicateSuggestions(
        rawInfraOpSuggestions,
        rawMacroNodeSuggestions
      );

      apply(uniqBy([...infraOpSuggestions, ...macroNodeSuggestions], 'id'));
    };

    void searchAll();

    return () => {
      cancelled = true;
    };
  }, [
    activeStepKey,
    debouncedRawInput,
    debouncedTrimmedInput,
    infraId,
    searchMacroNodesToBuildSuggestions,
    unrecognizedWaypointsActivated,
    postSearch,
    pageSize,
    minChars,
    resetOpSuggestions,
    /* oxlint-disable-next-line react/exhaustive-effect-dependencies */
    searchTrigger,
  ]);

  return {
    activeStepKey,
    setActiveStepKey,
    getInputForStep,
    setInputForStep,
    opSuggestions: mergedOpSuggestions,
    resetOpSuggestions,
    formatChosenValue,
    commitSelectionForStep,
    startEditingForStep,
    chooseSecondaryCodeForSuggestion,
    reopenSuggestionsForStep,
  };
};
