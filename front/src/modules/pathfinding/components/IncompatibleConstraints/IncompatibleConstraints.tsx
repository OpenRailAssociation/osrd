import { useEffect, useMemo, useState, useCallback } from 'react';

import { Info } from '@osrd-project/ui-icons';
import bbox from '@turf/bbox';
import { featureCollection, lineString } from '@turf/helpers';
import { length } from '@turf/length';
import lineSliceAlong from '@turf/line-slice-along';
import type { FeatureCollection, LineString } from 'geojson';
import { isArray } from 'lodash';
import { useTranslation } from 'react-i18next';
import { useMap, type MapLayerMouseEvent } from 'react-map-gl/maplibre';

import type {
  CorePropertyGeometryProjection,
  GeoJsonMultiLineString,
  CoreIncompatibleConstraints as IncompatibleConstraintsType,
} from 'common/api/osrdEditoastApi';
import Collapsable from 'common/Collapsable';
import { convertGeomTopoTrackOffset } from 'utils/geometry';
import { getMapMouseEventNearestFeature } from 'utils/mapHelper';

import IncompatibleConstraintsFilters from './IncompatibleConstrainstFilters';
import IncompatibleConstraintsLayer from './IncompatibleConstraintsLayer';
import IncompatibleConstraintsList from './IncompatibleConstraintsList';
import IncompatibleConstraintsMapFocus from './IncompatibleConstraintsMapFocus';
import {
  type FiltersConstrainstState,
  type IncompatibleConstraintEnhanced,
  type IncompatibleConstraintType,
} from './types';
import { getSegmentsConstraints, getSizeOfEnabledFilters } from './utils';

type IncompatibleConstraintsProps = {
  geometry?: GeoJsonMultiLineString;
  incompatibleConstraints?: IncompatibleConstraintsType;
  geometryProjection?: CorePropertyGeometryProjection;
};

const IncompatibleConstraints = ({
  geometry,
  incompatibleConstraints,
  geometryProjection,
}: IncompatibleConstraintsProps) => {
  const { t } = useTranslation('operational-studies', { keyPrefix: 'manageTrainSchedule' });
  const map = useMap();

  const [filtersConstraintState, setFiltersConstraintState] = useState<FiltersConstrainstState>({});
  const [selectedConstraint, setSelectedConstraint] = useState<Set<string>>(new Set([]));
  const [hoveredConstraint, setHoveredConstraint] = useState<Set<string>>(new Set([]));
  const [total, setTotal] = useState(0);
  const [constraints, setConstraints] = useState<IncompatibleConstraintEnhanced[]>([]);

  const toggleFilter = useCallback((name: string) => {
    setFiltersConstraintState((prev) => {
      const result = { ...prev };

      const filtersName = Object.keys(prev);

      const nbEnabledBefore = getSizeOfEnabledFilters(prev);

      // If everything is selected, then we only select the provided type
      if (filtersName.length === nbEnabledBefore) {
        filtersName.forEach((filterName) => {
          if (filterName !== name) {
            result[filterName].enabled = false;
          }
        });
      } else {
        result[name].enabled = !result[name].enabled;
      }

      // if on the result, nothing is selected, then everything is selected
      const nbEnabledAfter = getSizeOfEnabledFilters(result);
      if (nbEnabledAfter === 0) {
        filtersName.forEach((e) => {
          result[e].enabled = true;
        });
      }

      return result;
    });
  }, []);

  // Function when an item is hovered in the list
  const onListItemHover = useCallback(
    (itemId: string | null) => setHoveredConstraint(new Set(itemId ? [itemId] : [])),
    []
  );

  // Function to toggle the selection of an item
  const onListItemSelected = useCallback((itemId: string) => {
    setSelectedConstraint((prev) => new Set(prev.has(itemId) ? [] : [itemId]));
  }, []);

  // On map mounted, we listen some events
  useEffect(() => {
    const currentMap = map.current;
    const fnMouseMove = (e: MapLayerMouseEvent) => {
      if (currentMap?.getLayer('pathfinding-incompatible-constraints')) {
        const nearestResult = getMapMouseEventNearestFeature(e, {
          layersId: ['pathfinding-incompatible-constraints'],
        });
        if (nearestResult?.feature && nearestResult?.feature.properties.ids) {
          setHoveredConstraint(new Set(nearestResult.feature.properties.ids));
        } else {
          setHoveredConstraint(new Set([]));
        }
      }
    };
    currentMap?.on('mousemove', fnMouseMove);

    const fnMouseClick = (e: MapLayerMouseEvent) => {
      if (currentMap?.getLayer('pathfinding-incompatible-constraints')) {
        const nearestResult = getMapMouseEventNearestFeature(e, {
          layersId: ['pathfinding-incompatible-constraints'],
        });
        if (nearestResult?.feature && nearestResult?.feature.properties.ids) {
          setSelectedConstraint((prev) => {
            const nextSelected = nearestResult.feature.properties.ids;
            if (isArray(nextSelected)) {
              // if we click on the same selected value
              // => we clear the selection
              if (prev.size === nextSelected.length && nextSelected.every((s) => prev.has(s))) {
                return new Set([]);
              }
              // select the clicked elements
              return new Set(nextSelected as string[]);
            }
            return new Set([]);
          });
        }
      }
    };
    currentMap?.on('mousedown', fnMouseClick);

    return () => {
      currentMap?.off('mousemove', fnMouseMove);
      currentMap?.off('mousedown', fnMouseClick);
    };
  }, [map]);

  const lineStrings = useMemo(
    () => geometry?.coordinates.map((positions) => lineString(positions)) || [],
    [geometry]
  );

  const getSlicedLineStrings = (start: number, end: number) => {
    let totalLength = 0;
    const slicedLineStrings = lineStrings.map((ls) => {
      const lineStringLength = length(ls, {
        units: 'millimeters',
      });

      const lineStringStart = Math.max(0, start - totalLength);
      const lineStringEnd = Math.min(lineStringLength, end - totalLength);
      totalLength += lineStringLength;

      return lineSliceAlong(ls, lineStringStart, lineStringEnd, {
        units: 'millimeters',
      });
    });
    return featureCollection(slicedLineStrings);
  };

  // When pathProperties changes
  //  => reset state
  useEffect(() => {
    const data =
      geometry && incompatibleConstraints && geometryProjection
        ? incompatibleConstraints
        : undefined;

    const dataPairs = Object.entries(data || {});

    // Set filters (and remove constrainst without items)
    setFiltersConstraintState(
      dataPairs.reduce((acc, [key, value]) => {
        const count = value.length;
        if (count) return { ...acc, [key]: { count, enabled: true } };
        return acc;
      }, {})
    );

    const nextConstraints = dataPairs
      .map(([key, value]) =>
        value.map((e) => {
          const id = `${key}-${e.range.start}-${e.range.end}`;
          const start = geometryProjection
            ? convertGeomTopoTrackOffset(geometryProjection, e.range.start, 'topo_to_geom')
            : e.range.start;
          const end = geometryProjection
            ? convertGeomTopoTrackOffset(geometryProjection, e.range.end, 'topo_to_geom')
            : e.range.end;
          return {
            id,
            type: key as IncompatibleConstraintType,
            start,
            end,
            value: 'value' in e ? e.value : undefined,
            bbox: bbox(getSlicedLineStrings(start, end)) as [number, number, number, number],
          };
        })
      )
      .flat();
    setConstraints(nextConstraints);
    setTotal(nextConstraints.length);
    setSelectedConstraint(new Set([]));
    setHoveredConstraint(new Set([]));
    /* eslint-disable-next-line react-hooks/exhaustive-deps */
  }, [incompatibleConstraints]);

  const filteredConstraints = useMemo(
    () => constraints.filter((c) => filtersConstraintState[c.type]?.enabled),
    [constraints, filtersConstraintState]
  );

  const filteredFeatureCollections = useMemo<
    FeatureCollection<LineString, { ids: string[]; types?: string[] }>[]
  >(() => {
    if (!geometry || filteredConstraints.length === 0)
      return [featureCollection<LineString, { ids: string[] }>([])];
    return lineStrings.map((ls) => getSegmentsConstraints(ls.geometry, filteredConstraints));
  }, [geometry, filteredConstraints, lineStrings]);

  if (total === 0) return null;
  return (
    <>
      <Collapsable
        className="rounded p-1"
        collapsed={true}
        style={{
          zIndex: 2,
          position: 'absolute',
          bottom: '2em',
          right: '1em',
          backgroundColor: 'rgba(255,255,255,0.9)',
        }}
      >
        <>
          <div className="d-flex justify-content-between">
            <h5 className="flex-grow-1 mb-0">
              {filteredConstraints.length !== total
                ? t('incompatibleConstraints.title_on', {
                    count: filteredConstraints.length,
                    total,
                  })
                : t('incompatibleConstraints.title', { total })}
            </h5>
            <Info className="flex-grow-0 mx-2" title={t('incompatibleConstraints.info')} />
            {filteredFeatureCollections.map((filteredGeojson, idx) => (
              <IncompatibleConstraintsMapFocus
                key={`incompatible-constraints-map-focus-${idx}`}
                geojson={filteredGeojson}
              />
            ))}
          </div>
          <IncompatibleConstraintsFilters
            className="d-flex align-self-center"
            data={filtersConstraintState}
            toggleFilter={toggleFilter}
          />
        </>
        <div
          className="mt-2 pr-2"
          style={{ maxHeight: '30vh', maxWidth: '30vw', overflow: 'auto' }}
        >
          <IncompatibleConstraintsList
            data={filteredConstraints}
            hovered={hoveredConstraint}
            selected={selectedConstraint}
            onHover={onListItemHover}
            onSelect={onListItemSelected}
          />
        </div>
      </Collapsable>
      {geometry &&
        filteredFeatureCollections.map((filteredGeojson, idx) => (
          <IncompatibleConstraintsLayer
            key={`incompatible-constraints-layer-${idx}`}
            geojson={filteredGeojson}
            hovered={hoveredConstraint}
            selected={selectedConstraint}
          />
        ))}
    </>
  );
};

export default IncompatibleConstraints;
