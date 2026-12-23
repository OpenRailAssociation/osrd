import type {
  SearchResultItemMacroNode,
  SearchResultItemOperationalPoint,
} from 'common/api/osrdEditoastApi';

import type {
  OpSecondaryCode,
  OperationalPointSuggestion,
} from '../Itinerary/ComboBoxCustomList/ListElementComponent';
import type { DomesticOperationalPointReference } from '../Itinerary/PathStepSubForm';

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

type OpCodes = Pick<OperationalPointSuggestion, 'countryCode' | 'mainCode'>;

export const hasSameCountryAndMainCodes = (a: OpCodes, b: OpCodes) =>
  a.countryCode === b.countryCode && a.mainCode === b.mainCode;

export const buildCustomOpSuggestion = (
  name: string,
  opRef: DomesticOperationalPointReference,
  existingOp?: OperationalPointSuggestion
  // TODO: on pourra enlever ce param
): OperationalPointSuggestion => {
  console.log('todo');
  const secondaryCode = opRef.secondary_code ?? null;
  const secondaryCodeList = existingOp?.secondaryCodeList ?? [];

  return {
    id: buildOperationalPointSuggestionId(opRef.country_code, opRef.main_code),
    name: name || opRef.main_code,
    mainCode: opRef.main_code,
    countryCode: opRef.country_code,
    secondaryCodeList:
      existingOp && secondaryCode === null
        ? secondaryCodeList
        : [...secondaryCodeList, { code: secondaryCode, name: null, source: 'pending' }],
  };
};

/** Suggestion of an op from an imported path step that the infra doesn't recognize */
export const buildUnknownOpSuggestion = (
  name: string,
  opRef: DomesticOperationalPointReference
): OperationalPointSuggestion => {
  const op = buildCustomOpSuggestion(name, opRef);
  return {
    ...op,
    secondaryCodeList: op.secondaryCodeList.map((sc) => ({ ...sc, source: 'unknown' })),
  };
};

export const buildOpSuggestion = (
  results: SearchResultItemOperationalPoint[]
): OperationalPointSuggestion[] => {
  const map = new Map<string, OperationalPointSuggestion>();

  for (const r of results) {
    const key = buildOperationalPointSuggestionId(r.country_code, r.main_code);
    const existing = map.get(key);
    const secondaryCode = r.secondary_code ?? null;
    const secondaryEntry: OpSecondaryCode = {
      code: secondaryCode,
      name: r.secondary_name ?? null,
      source: 'infra',
    };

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

export const buildMacroNodeSuggestion = (
  node: SearchResultItemMacroNode
): OperationalPointSuggestion | null => {
  // TODO: also suggest macro nodes with a non-domestic or a track offset location
  if (node.node_location.type !== 'operational_point_reference') return null;
  const opRef = node.node_location.operational_point;
  if (opRef.type !== 'domestic') return null;

  return {
    id: buildOperationalPointSuggestionId(opRef.country_code, opRef.main_code),
    name: node.full_name ?? node.short_name ?? '',
    mainCode: opRef.main_code,
    countryCode: opRef.country_code,
    secondaryCodeList: [{ code: opRef.secondary_code ?? null, name: null, source: 'macro' }],
  };
};
