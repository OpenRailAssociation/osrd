import { useMemo, useState } from 'react';

import {
  osrdEditoastApi,
  type OperationalPointReference,
  type RelatedOperationalPoint,
} from 'common/api/osrdEditoastApi';
import { useInfraID } from 'common/osrdContext';
import type { PathStep, PathStepMetadata } from 'reducers/osrdconf/types';

import {
  buildCustomOpSuggestion,
  buildOperationalPointSuggestionId,
  hasSameCountryAndMainCodes,
} from '../views/Scenario/components/ManageTrainSchedule/helpers/buildOpSuggestion';
import type { OperationalPointSuggestion } from '../views/Scenario/components/ManageTrainSchedule/Itinerary/ComboBoxCustomList/ListElementComponent';

type Params = {
  scenarioId: number;
  pathSteps: PathStep[];
  pathStepsMetadataByKey: Map<string, PathStepMetadata>;
  pageSize?: number;
};

export const useCustomOps = ({ scenarioId, pathSteps, pathStepsMetadataByKey }: Params) => {
  const infraId = useInfraID();
  const [matchOperationalPoints] =
    osrdEditoastApi.endpoints.postInfraByInfraIdMatchOperationalPoints.useLazyQuery();
  const [matchMacroNodes] =
    osrdEditoastApi.endpoints.postScenariosByScenarioIdMatchMacroNodes.useLazyQuery();

  const [customOps, setCustomOps] = useState<OperationalPointSuggestion[]>([]);
  // ids of the custom ops created from the path step subform, not persisted yet
  const [createdCustomOpIds, setCreatedCustomOpIds] = useState<Set<string>>(new Set());

  const upsertCustomOp = (customOp: OperationalPointSuggestion) => {
    setCustomOps((prev) => [...prev.filter((op) => op.id !== customOp.id), customOp]);
  };

  // custom ops are only relevant while a path step of the form uses them
  const [prevPathSteps, setPrevPathSteps] = useState(pathSteps);
  if (pathSteps !== prevPathSteps) {
    setPrevPathSteps(pathSteps);
    const usedIds = new Set(
      pathSteps.flatMap(({ location }) => {
        if (location?.type !== 'operational_point_part_reference') return [];
        const opRef = location.operational_point;
        if (opRef.type !== 'domestic') return [];
        return [buildOperationalPointSuggestionId(opRef.country_code, opRef.main_code)];
      })
    );
    setCustomOps((prev) =>
      prev.every((op) => usedIds.has(op.id)) ? prev : prev.filter((op) => usedIds.has(op.id))
    );
    setCreatedCustomOpIds((prev) => {
      const next = new Set([...prev].filter((id) => usedIds.has(id)));
      return next.size === prev.size ? prev : next;
    });
  }

  const addCreatedCustomOp = (customOp: OperationalPointSuggestion) => {
    upsertCustomOp(customOp);
    setCreatedCustomOpIds((prev) => new Set(prev).add(customOp.id));
  };

  const isCreatedCustomOp = (op: Pick<OperationalPointSuggestion, 'id'>) =>
    createdCustomOpIds.has(op.id);

  const isCreatedCustomOpLocation = (location: PathStep['location']) => {
    if (location?.type !== 'operational_point_part_reference') return false;
    const opRef = location.operational_point;
    if (opRef.type !== 'domestic') return false;
    return createdCustomOpIds.has(
      buildOperationalPointSuggestionId(opRef.country_code, opRef.main_code)
    );
  };

  const getCustomOpName = (location: PathStep['location']) => {
    if (location?.type !== 'operational_point_part_reference') return undefined;
    const opRef = location.operational_point;
    if (opRef.type !== 'domestic') return undefined;
    return customOps.find(
      (op) => op.countryCode === opRef.country_code && op.mainCode === opRef.main_code
    )?.name;
  };

  const setUnknownOpName = (stepKey: string, name: string) => {
    const location = pathSteps.find(({ key }) => key === stepKey)?.location;
    if (location?.type !== 'operational_point_part_reference') return;
    const opRef = location.operational_point;
    if (opRef.type !== 'domestic') return;

    const existingOp = customOps.find(
      (op) => op.countryCode === opRef.country_code && op.mainCode === opRef.main_code
    );
    upsertCustomOp(existingOp ? { ...existingOp, name } : buildCustomOpSuggestion(name, opRef));
  };

  const customOpSuggestions = useMemo(() => {
    const unknownOps = pathSteps
      .map(({ key, location }) => {
        const isInvalid = pathStepsMetadataByKey.get(key)?.validity === 'invalid';
        if (!isInvalid || location?.type !== 'operational_point_part_reference') return null;
        const opRef = location.operational_point;
        if (opRef.type !== 'domestic') return null;
        return buildCustomOpSuggestion('', opRef);
      })
      .filter((op) => op !== null)
      .filter((op) => !customOps.some((customOp) => hasSameCountryAndMainCodes(customOp, op)));

    const namedCustomOps = customOps.map((op) => ({ ...op, name: op.name || op.mainCode }));
    return [...namedCustomOps, ...unknownOps];
  }, [pathSteps, pathStepsMetadataByKey, customOps]);

  const findExistingOp = async (
    countryCode: string,
    mainCode: string,
    secondaryCode: string | null
  ) => {
    const isSameOp = (op: OperationalPointSuggestion) =>
      hasSameCountryAndMainCodes(op, { countryCode, mainCode });

    const customOp = customOpSuggestions.find(isSameOp);
    if (customOp) return customOp;

    const stepRef: OperationalPointReference = {
      type: 'domestic',
      country_code: countryCode,
      main_code: mainCode,
      secondary_code: secondaryCode ?? undefined,
    };

    const [{ related_operational_points: infraOps }, { related_operational_points: macroNodes }] =
      await Promise.all([
        infraId
          ? matchOperationalPoints({
              infraId,
              body: {
                operational_point_references: [stepRef],
              },
            }).unwrap()
          : Promise.resolve({
              related_operational_points: [] as RelatedOperationalPoint[],
            }),
        matchMacroNodes({
          scenarioId,
          body: {
            operational_point_references: [stepRef],
          },
        }).unwrap(),
      ]);
    const infraOpsSuggestions = infraOps.reduce<OperationalPointSuggestion[]>((acc, op) => {
      if (!op) return acc;
      acc.push({
        id: buildOperationalPointSuggestionId(op.country_code, op.main_code),
        name: op.name,
        mainCode: op.main_code,
        countryCode: op.country_code,
        secondaryCodeList: [{ code: op.secondary_code ?? null, name: null }],
      });
      return acc;
    }, []);
    const macroNodeSuggestions = macroNodes.reduce<OperationalPointSuggestion[]>((acc, node) => {
      if (!node) return acc;
      acc.push({
        id: buildOperationalPointSuggestionId(countryCode, mainCode),
        name: node.full_name ?? node.short_name ?? '',
        mainCode: mainCode,
        countryCode: countryCode,
        secondaryCodeList: [{ code: secondaryCode ?? null, name: null }],
      });
      return acc;
    }, []);
    return infraOpsSuggestions.at(0) ?? macroNodeSuggestions.at(0) ?? null;
  };

  return {
    customOpSuggestions,
    upsertCustomOp,
    addCreatedCustomOp,
    isCreatedCustomOp,
    isCreatedCustomOpLocation,
    setUnknownOpName,
    getCustomOpName,
    findExistingOp,
  };
};
