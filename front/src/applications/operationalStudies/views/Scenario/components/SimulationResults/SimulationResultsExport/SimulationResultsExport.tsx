import { Button } from '@osrd-project/ui-core';
import { Download, File } from '@osrd-project/ui-icons';
import { pdf } from '@react-pdf/renderer';
import type { TFunction } from 'i18next';
import { useTranslation } from 'react-i18next';
import html2canvas from 'html2canvas';

import type {
  OperationalPointWithTimeAndSpeed,
  PathPropertiesFormatted,
} from 'applications/operationalStudies/types';
import type {
  CorePathfindingResult,
  LightRollingStockWithLiveries,
  SimulationResponseSuccess,
} from 'common/api/osrdEditoastApi';
import SimulationReportSheet from 'modules/SimulationReportSheet';
import type { Train } from 'reducers/osrdconf/types';

import exportTrainCSV from './exportTrainCSV';
import useFormattedOperationalPoints from './useFormattedOperationalPoints';

const exportTrainPDF = async (
  path: CorePathfindingResult,
  scenarioData: { name: string; infraName: string },
  train: Train,
  simulation: SimulationResponseSuccess,
  rollingStock: LightRollingStockWithLiveries,
  operationalPoints: OperationalPointWithTimeAndSpeed[],
  t: TFunction<'stdcm'>,
  mapId?: string
) => {
  let mapCanvas: string | undefined;
  if (mapId) {
    const mapElement = document.getElementById(mapId)!;
    const canvas = await html2canvas(mapElement);
    mapCanvas = canvas.toDataURL();
  }

  const doc = (
    <SimulationReportSheet
      path={path}
      scenarioData={scenarioData}
      trainData={{
        trainName: train.train_name,
        departure_time: '',
        simulation,
        creationDate: new Date(),
        rollingStock,
        speedLimitByTag: train.speed_limit_tag,
      }}
      operationalPointsList={operationalPoints}
      mapCanvas={mapCanvas}
      t={t}
    />
  );

  const blob = await pdf(doc).toBlob();
  const url = URL.createObjectURL(blob);

  // Create a temporary link element for better browser compatibility
  const link = document.createElement('a');
  link.href = url;
  link.target = '_blank';
  link.rel = 'noreferrer';
  link.click();

  // Keep the blob alive so Chrome viewer can download it later
  const onPageHide = () => URL.revokeObjectURL(url);
  window.addEventListener('pagehide', onPageHide, { once: true });
};

type SimulationResultsExportProps = {
  path: CorePathfindingResult;
  scenarioData: { name: string; infraName: string };
  train: Train;
  simulation: SimulationResponseSuccess;
  pathProperties: PathPropertiesFormatted;
  rollingStock: LightRollingStockWithLiveries;
  mapId?: string;
};

const SimulationResultsExport = ({
  path,
  scenarioData,
  train,
  simulation,
  pathProperties,
  rollingStock,
  mapId,
}: SimulationResultsExportProps) => {
  const { t } = useTranslation('operational-studies');
  const { t: tSimulationReportSheet } = useTranslation('stdcm');

  const operationalPoints = useFormattedOperationalPoints(train, simulation, pathProperties);

  return (
    <div className="simulation-sheet-container times-stops-table-footer">
      <Button
        onClick={() =>
          exportTrainPDF(
            path,
            scenarioData,
            train,
            simulation,
            rollingStock,
            operationalPoints,
            tSimulationReportSheet,
            mapId
          )
        }
        variant="Quiet"
        label={t('simulationResults.simulationSheet')}
        size="medium"
        leadingIcon={<File />}
      />

      <Button
        onClick={() =>
          exportTrainCSV(simulation, operationalPoints, pathProperties.electrifications, train)
        }
        variant="Quiet"
        label=".csv"
        size="medium"
        leadingIcon={<Download />}
      />
    </div>
  );
};

export default SimulationResultsExport;
