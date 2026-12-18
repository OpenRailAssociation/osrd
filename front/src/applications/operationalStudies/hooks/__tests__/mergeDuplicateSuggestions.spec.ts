import { describe, it, expect } from 'vitest';

import type { OperationalPointSuggestion } from '../../views/Scenario/components/ManageTrainSchedule/Itinerary/ComboBoxCustomList/ListElementComponent';
import { mergeDuplicateSuggestions } from '../useOperationalPointSearch';

const makeSuggestion = (id: string, codes: (string | null)[]): OperationalPointSuggestion => ({
  id,
  mainCode: id,
  name: id,
  countryCode: 'FR',
  secondaryCodeList: codes.map((code) => ({ code, name: null })),
});

const codesOf = (suggestion: OperationalPointSuggestion) =>
  suggestion.secondaryCodeList.map(({ code }) => code);

describe('mergeDuplicateSuggestions', () => {
  it('keeps both lists untouched when there is no common id', () => {
    const infra = [makeSuggestion('A', ['BV'])];
    const macro = [makeSuggestion('B', ['00'])];

    const result = mergeDuplicateSuggestions(infra, macro);

    expect(result.infraOpSuggestions).toEqual(infra);
    expect(result.macroNodeSuggestions).toEqual(macro);
  });

  it('adds missing secondary codes to the infra suggestion and removes the macro node', () => {
    const infra = [makeSuggestion('A', ['BV']), makeSuggestion('C', ['00'])];
    const macro = [makeSuggestion('A', ['BV', 'Z1']), makeSuggestion('B', ['00'])];

    const result = mergeDuplicateSuggestions(infra, macro);

    expect(result.infraOpSuggestions.map(codesOf)).toEqual([['BV', 'Z1'], ['00']]);
    expect(result.macroNodeSuggestions.map(({ id }) => id)).toEqual(['B']);
  });

  it('removes the macro node without changing the infra codes when none is new', () => {
    const infra = [makeSuggestion('A', ['BV', 'Z1'])];
    const macro = [makeSuggestion('A', ['Z1'])];

    const result = mergeDuplicateSuggestions(infra, macro);

    expect(codesOf(result.infraOpSuggestions[0])).toEqual(['BV', 'Z1']);
    expect(result.macroNodeSuggestions).toEqual([]);
  });

  it('does not mutate the input suggestions', () => {
    const infra = [makeSuggestion('A', ['BV'])];
    const macro = [makeSuggestion('A', ['Z1'])];

    mergeDuplicateSuggestions(infra, macro);

    expect(codesOf(infra[0])).toEqual(['BV']);
    expect(macro).toHaveLength(1);
  });
});
