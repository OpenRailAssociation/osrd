import type { SearchResultItemOperationalPoint } from 'common/api/osrdEditoastApi';

import type {
  OpSecondaryCode,
  OperationalPointSuggestion,
} from '../Itinerary/ComboBoxCustomList/ListElementComponent';

const sortSecondaryCodeList = (secondaryCodeList: OpSecondaryCode[]) => {
  const priority: Record<string, number> = { BV: 0, '00': 1 };

  // BV and 00 first, then other codes alphabetically, then the op without secondary code
  const getPriority = (code: string | null) => (code === null ? 100 : (priority[code] ?? 99));

  secondaryCodeList.sort((a, b) => {
    const pa = getPriority(a.code);
    const pb = getPriority(b.code);

    if (pa !== pb) return pa - pb;
    return (a.code ?? '').localeCompare(b.code ?? '');
  });
};

// TODO custom ops : build the id also with the name to handle cases like the overtake ops
// Wait for the merge of #19363 because editing the name in the subform can lead to inconsistencies
export const buildOperationalPointSuggestionId = (countryCode: string, mainCode: string) =>
  `${countryCode}-${mainCode}`;

export const buildOpSuggestion = (
  results: SearchResultItemOperationalPoint[]
): OperationalPointSuggestion[] => {
  const map = new Map<string, OperationalPointSuggestion>();

  for (const r of results) {
    const key = buildOperationalPointSuggestionId(r.country_code, r.main_code);
    const existing = map.get(key);
    const secondaryCode = r.secondary_code ?? null;
    const secondaryEntry: OpSecondaryCode = { code: secondaryCode, name: r.secondary_name ?? null };

    if (!existing) {
      map.set(key, {
        id: key,
        mainCode: r.main_code,
        uic: r.uic,
        name: r.name,
        countryCode: r.country_code,
        secondaryCodeList: [secondaryEntry],
      });
    } else if (!existing.secondaryCodeList.some((c) => c.code === secondaryCode)) {
      existing.secondaryCodeList.push(secondaryEntry);
    }
  }

  for (const suggestion of map.values()) {
    sortSecondaryCodeList(suggestion.secondaryCodeList);
  }

  return [...map.values()];
};
