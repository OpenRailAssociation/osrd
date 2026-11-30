import type { TowedRollingStock } from 'common/api/osrdEditoastApi';

import { logger } from '../logging-fixture';
import { deleteApiRequest, listApiRequest, postApiRequest } from './api-utils';
import { readJsonFile } from './file-utils';

export async function forceDeleteRollingStock(rollingStockId: number): Promise<void> {
  await deleteApiRequest(
    `/api/rolling_stock/${rollingStockId}`,
    'Failed to delete the rolling stock',
    { params: { force: true }, ignoreNotFound: true }
  );
}

/**
 * Retrieve a towed rolling stock by name.
 *
 * @param towedRollingStockName - The name of the towed rolling stock to retrieve.
 * @returns {Promise<TowedRollingStock >} - The matching towed rolling stock data .
 */
const getTowedRollingStockByName = async (
  towedRollingStockName: string
): Promise<TowedRollingStock | undefined> => {
  const towedRollingStocks: TowedRollingStock[] = await listApiRequest('/api/towed_rolling_stock', {
    page_size: 50,
  });
  const towedRollingStock = towedRollingStocks.find(
    (t: TowedRollingStock) => t.name === towedRollingStockName
  );
  return towedRollingStock;
};

/**
 * Create a towed rolling stock using predefined data from the imported JSON file.
 *
 * @returns {Promise<TowedRollingStock>} - The created towed rolling stock.
 */
export async function setTowedRollingStock(): Promise<TowedRollingStock> {
  const towedRollingStockData: { name: string } = readJsonFile(
    'tests/assets/stdcm/towed-rolling-stock/towed-rolling-stock.json'
  );

  const existingTowedRollingStock = await getTowedRollingStockByName(towedRollingStockData.name);
  if (existingTowedRollingStock) {
    logger.info(`Towed rolling stock with name "${towedRollingStockData.name}" already exists.`);
    return existingTowedRollingStock;
  }

  const createdTowedRollingStock = await postApiRequest(
    '/api/towed_rolling_stock',
    towedRollingStockData,
    undefined,
    'Failed to create towed rolling stock'
  );

  return createdTowedRollingStock as TowedRollingStock;
}
