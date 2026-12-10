import type { LightRollingStock, LightRollingStockWithLiveries } from 'common/api/osrdEditoastApi';

import { logger } from '../logging-fixture';
import { deleteApiRequest, getStudy, getScenario, getProject, listApiRequest } from './api-utils';

/**
 * Delete a project by name if it exists.
 *
 * @param projectName - The name of the project to delete.
 * @returns {Promise<void>} - A promise that resolves when the project is deleted or if not found.
 */
export async function deleteProject(projectName: string): Promise<void> {
  const project = await getProject(projectName);
  if (project) {
    await deleteApiRequest(`/api/projects/${project.id}`);
  } else {
    logger.warn(`Project "${projectName}" not found for deletion.`);
  }
}

/**
 * Delete a project by id, ignoring it if it was already deleted.
 *
 * @param projectId - The id of the project to delete.
 * @returns {Promise<void>} - A promise that resolves when the project is deleted or if not found.
 */
export async function deleteProjectById(projectId: number): Promise<void> {
  await deleteApiRequest(`/api/projects/${projectId}`, 'Failed to delete the project', true);
}

/**
 * Delete rolling stocks by their names if they exist.
 *
 * @param rollingStockNames - The list of rolling stock names to delete.
 * @returns {Promise<void>} - A promise that resolves when the matching rolling stocks are deleted or if none are found.
 */
export async function deleteRollingStocks(rollingStockNames: string[]): Promise<void> {
  const rollingStocks: LightRollingStockWithLiveries[] = await listApiRequest(
    '/api/light_rolling_stock'
  );

  // Find rolling stocks that match the provided names
  const rollingStockIds = rollingStocks
    .filter((r: LightRollingStock) => rollingStockNames.includes(r.name))
    .map((r: LightRollingStock) => r.id);

  if (rollingStockIds.length > 0) {
    // Delete each rolling stock by ID
    await Promise.all(
      rollingStockIds.map((id: number) => deleteApiRequest(`/api/rolling_stock/${id}`))
    );
  } else {
    logger.warn('No matching rolling stocks found for deletion.');
  }
}

/**
 * Deletes a study by name within a given project, if it exists.
 *
 * The function uses the provided `projectId` to retrieve all scenarios for that study,
 * finds the one matching `studyName`, and deletes it if found.
 * Logs a warning if no matching study is found.
 *
 * @param projectId - The ID of the project containing the study.
 * @param studyName - The name of the study to delete.
 * @returns {Promise<void>} - Resolves once the study is deleted or if not found.
 */
export async function deleteStudy(projectId: number, studyName: string): Promise<void> {
  const study = await getStudy(projectId, studyName);

  if (study) {
    await deleteApiRequest(`/api/studies/${study.id}`);
  } else {
    logger.warn(`Study "${studyName}" not found for deletion.`);
  }
}

/**
 * Deletes a scenario by name within a given study, if it exists.
 *
 * The function uses the provided `studyId` to retrieve all scenarios for that study,
 * finds the one matching `scenarioName`, and deletes it if found.
 * Logs a warning if no matching scenario is found.
 *
 * @param studyId - The ID of the study containing the scenario.
 * @param scenarioName - The name of the scenario to delete.
 * @returns {Promise<void>} - Resolves once the scenario is deleted or if not found.
 */
export async function deleteScenario(studyId: number, scenarioName: string): Promise<void> {
  const scenario = await getScenario(studyId, scenarioName);
  if (scenario?.id) {
    await deleteApiRequest(`/api/scenarios/${scenario.id}`);
  } else {
    logger.warn(`Scenario "${scenarioName}" not found for deletion.`);
  }
}
