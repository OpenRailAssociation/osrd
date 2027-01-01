import { describe, it, expect } from 'vitest';

import type { OperationalPointSuggestion } from '../../views/Scenario/components/ManageTrainSchedule/Itinerary/ComboBoxCustomList/ListElementComponent';
import { mergeDuplicateSuggestions } from '../useOperationalPointSearch';

const makeSuggestion = (
  id: string,
  codes: [string | null, source: 'pending' | 'infra' | 'macro'][]
): OperationalPointSuggestion => ({
  id,
  mainCode: id,
  name: id,
  countryCode: 'FR',
  secondaryCodeList: codes.map(([code, source]) => ({ code, name: null, source })),
});

const codesOf = (suggestion: OperationalPointSuggestion) =>
  suggestion.secondaryCodeList.map(({ code }) => code);

describe('mergeDuplicateSuggestions', () => {
  it('keeps all the suggestions untouched when there is no common id', () => {
    const infra = [makeSuggestion('A', [['BV', 'infra']])];
    const macro = [makeSuggestion('B', [['00', 'macro']])];

    expect(mergeDuplicateSuggestions(infra, macro)).toEqual([...infra, ...macro]);
  });

  it('adds missing secondary codes to the infra suggestion and removes the macro node', () => {
    const infra = [makeSuggestion('A', [['BV', 'infra']]), makeSuggestion('C', [['00', 'infra']])];
    const macro = [
      makeSuggestion('A', [
        ['BV', 'macro'],
        ['Z1', 'macro'],
      ]),
      makeSuggestion('B', [['00', 'macro']]),
    ];

    const result = mergeDuplicateSuggestions(infra, macro);

    expect(result.map(({ id }) => id)).toEqual(['A', 'C', 'B']);
    expect(result.map(codesOf)).toEqual([['BV', 'Z1'], ['00'], ['00']]);
  });

  it('removes the macro node without changing the infra codes when none is new', () => {
    const infra = [
      makeSuggestion('A', [
        ['BV', 'infra'],
        ['Z1', 'infra'],
      ]),
    ];
    const macro = [makeSuggestion('A', [['Z1', 'macro']])];

    const result = mergeDuplicateSuggestions(infra, macro);

    expect(result).toHaveLength(1);
    expect(codesOf(result[0])).toEqual(['BV', 'Z1']);
  });

  it('does not mutate the input suggestions', () => {
    const infra = [makeSuggestion('A', [['BV', 'infra']])];
    const macro = [makeSuggestion('A', [['Z1', 'macro']])];

    mergeDuplicateSuggestions(infra, macro);

    expect(codesOf(infra[0])).toEqual(['BV']);
    expect(macro).toHaveLength(1);
  });
});
