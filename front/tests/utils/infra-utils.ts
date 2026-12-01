import type { Infra, WorkerStatus } from 'common/api/osrdEditoastApi';

import { infrastructureName } from '../assets/constants/project-const';
import { logger } from '../logging-fixture';
import { deleteApiRequest, listApiRequest, postApiRequest } from './api-utils';

export const findInfraByName = async (infraName: string): Promise<Infra | undefined> => {
  const infras = await listApiRequest<Infra>('/api/infra');
  return infras.find((infra) => infra.name === infraName);
};

/**
 * Retrieve infrastructure data by name.
 *
 * @param infraName - The name of the infrastructure to retrieve.
 * @throws {Error} - Throws an error if no infrastructure has this name.
 * @returns {Promise<Infra>} - The matching infrastructure data.
 */
export const getInfra = async (infraName = infrastructureName): Promise<Infra> => {
  const infra = await findInfraByName(infraName);
  if (!infra) throw new Error(`Infrastructure "${infraName}" not found`);
  return infra;
};

/**
 * Check the status of the infrastructure worker.
 *
 * @param infraId - The ID of the infrastructure to load.
 * @returns {Promise<Status>} - The status of the corresponding worker.
 */
export const getWorkerStatus = async (infraId: number): Promise<WorkerStatus> => {
  try {
    const response = await postApiRequest(`/api/worker_load/`, {
      infra_id: infraId,
    });
    return response as WorkerStatus;
  } catch (error) {
    throw new Error(`Failed to retrieve worker with infra ID ${infraId}`, { cause: error });
  }
};

/**
 * Waits until the infrastructure state becomes 'CACHED' before proceeding to the next step.
 * The function polls the `workerStatus` every second, up to a total of 60 seconds.
 * Displays the total time taken for the state to reach 'CACHED'.
 *
 * @param infraId - The ID of the infrastructure to retrieve and check.
 * @throws {Error} - Throws an error if the state does not become 'CACHED' within 60 seconds.
 * @returns {Promise<void>} - Resolves when the state is 'CACHED'.
 */
export const waitForInfraStateToBeCached = async (infraId: number): Promise<void> => {
  const maxRetries = 60; // Total attempts (60 seconds / 1 second)
  const delay = 1000; // Delay in milliseconds (1 second)
  const startTime = Date.now(); // Record start time

  for (let attempt = 0; attempt < maxRetries; attempt += 1) {
    try {
      const status = await getWorkerStatus(infraId);
      if (status === 'READY') {
        const totalTime = Date.now() - startTime;
        logger.info(
          `Infrastructure state is 'CACHED'. Total time taken: ${totalTime / 1000} seconds.`
        );
        return;
      }
      logger.info(
        `Attempt ${attempt + 1}: Infrastructure current state is '${status}', waiting...`
      );
    } catch (error) {
      logger.info(
        `Attempt ${attempt + 1}: worker_load request failed (${(error as Error).message}), retrying...`
      );
    }
    await new Promise((resolve) => {
      setTimeout(resolve, delay);
    });
  }

  throw new Error("Infrastructure state did not reach 'CACHED' within the allotted 60 seconds.");
};

/**
 * Clone the shared e2e infrastructure, so that a test can modify, lock or delete its own copy.
 *
 * @returns {Promise<number>} - The id of the cloned infrastructure.
 */
export async function cloneTestInfra(name: string): Promise<number> {
  const { id } = await getInfra();
  return postApiRequest<undefined, number>(
    `/api/infra/${id}/clone`,
    undefined,
    { name },
    `Failed to clone the infrastructure ${id}`
  );
}

export const getInfraCloneName = (infraName: string) => `${infraName}_copy`;

export async function deleteInfra(infraId: number): Promise<void> {
  await deleteApiRequest(`/api/infra/${infraId}`, `Failed to delete the infrastructure ${infraId}`);
}

export async function deleteInfraIfExists(infraId: number): Promise<void> {
  const infras = await listApiRequest<Infra>('/api/infra');
  if (infras.some((infra) => infra.id === infraId)) await deleteInfra(infraId);
}
