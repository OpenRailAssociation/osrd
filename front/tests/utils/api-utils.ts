import { request, type APIRequestContext, type APIResponse } from '@playwright/test';
import { v4 as uuidv4 } from 'uuid';

import type {
  ElectricalProfileSet,
  GetProjectsApiResponse,
  LightElectricalProfileSet,
  GetInfraApiResponse,
  ProjectWithStudies,
  StudyWithScenarios,
  ScenarioWithDetails,
  LightRollingStockWithLiveries,
  Project,
  Infra,
  Study,
  Scenario,
  LightRollingStock,
  StdcmSearchEnvironment,
  TowedRollingStock,
  PaginationStats,
  WorkerStatus,
  StdcmSearchEnvironmentCreateForm,
  GetStudiesApiResponse,
  GetScenariosApiResponse,
  GetAuthzUsersApiResponse,
  GrantBody,
  PostAuthzUsersInfoApiResponse,
  PostAuthzUsersApiArg,
  PostAuthzUsersApiResponse,
  StandardGrant,
} from 'common/api/osrdEditoastApi';

import {
  E2E_USER_IDENTITIES,
  E2E_USER_ROLES,
  E2E_USERS,
} from '../assets/constants/permission-const';
import {
  BASE_URL,
  globalProjectName,
  globalStudyName,
  infrastructureName,
} from '../assets/constants/project-const';
import { logger } from '../logging-fixture';
import { readJsonFile } from './file-utils';

/**
 * Initialize a new API request context with the base URL.
 *
 * @returns {Promise<APIRequestContext>} - The API request context.
 */
export const getApiContext = async (): Promise<APIRequestContext> =>
  request.newContext({
    baseURL: BASE_URL,
  });

/**
 * Handle API error responses by checking the status and throwing an error if the request failed.
 *
 * @param response - The response object from the API request.
 * @param errorMessage - Optional. The error message to throw if the request fails.
 * @throws {Error} - Throws an error if the response status is not OK.
 */
export function handleErrorResponse(response: APIResponse, errorMessage = 'API Request Failed') {
  if (response.ok()) return;

  throw new Error(`${errorMessage}: ${response.status()} ${response.statusText()}`);
}

/**
 * Send a GET request to the specified API endpoint with optional query parameters.
 *
 * @template T - Type of the response object.
 * @param url - The API endpoint URL.
 * @param params - Optional query parameters to include in the request.
 * @param errorMessage - Optional. Custom error message thrown if the request failed.
 */
export const getApiRequest = async <T>(
  url: string,
  params?: { [key: string]: string | number | boolean },
  errorMessage = `GET ${url} failed`
): Promise<T> => {
  const apiContext = await getApiContext();
  try {
    const response = await apiContext.get(url, { params });
    handleErrorResponse(response, errorMessage);
    return response.json() as T;
  } finally {
    await apiContext.dispose();
  }
};

/**
 * Send GET requests to the specified paginated listing API endpoint with optional query parameters.
 * This function will send as many requests as needed to get all pages, and return the aggregated full list of items.
 * To get a specific page, use getApiRequest with appropriate pagination parameters.
 *
 * @template T - Type of the listed item.
 * @param url - The API endpoint URL.
 * @param params - Optional query parameters to include in the request.
 */
export const listApiRequest = async <T>(
  url: string,
  params?: { [key: string]: string | number | boolean }
): Promise<T[]> => {
  const apiContext = await getApiContext();
  try {
    const itemList: T[] = [];
    let nextPage: number | null = 1;
    while (nextPage) {
      const response = await apiContext.get(url, {
        params: { page_size: 1000, ...params, page: nextPage },
      });
      const { results, next } = (await response.json()) as PaginationStats & {
        results: T[];
      };
      itemList.push(...results);
      nextPage = next;
    }
    return itemList;
  } finally {
    await apiContext.dispose();
  }
};

/**
 * Send a POST request to the specified API endpoint with optional data and query parameters.
 *
 * @template T - Type of the data payload.
 * @template U - Type of the response object.
 * @param url - The API endpoint URL.
 * @param data - Optional. The payload to send in the request body.
 * @param params - Optional query parameters to include in the request.
 * @param errorMessage - Optional. Custom error message for failed requests.
 * @param parseResponse - Whether to parse the response as JSON.
 */
export const postApiRequest = async <T, U>(
  url: string,
  data?: T,
  params?: { [key: string]: string | number | boolean },
  errorMessage?: string,
  parseResponse = true
): Promise<U> => {
  const apiContext = await getApiContext();
  try {
    const response = await apiContext.post(url, { data, params });
    handleErrorResponse(response, errorMessage);
    return parseResponse ? (response.json() as U) : (response as U);
  } finally {
    await apiContext.dispose();
  }
};

/**
 * Send a PUT request to the specified API endpoint with optional data.
 *
 * @template T - Type of the data payload.
 * @param url - The API endpoint URL.
 * @param data - Optional. The payload to send in the request body.
 * @param errorMessage - Optional. Custom error message for failed requests.
 * @returns {Promise<APIResponse>} - The API response.
 */
export const putApiRequest = async <T>(
  url: string,
  data?: T,
  errorMessage?: string
): Promise<APIResponse> => {
  const apiContext = await getApiContext();
  try {
    const response = await apiContext.put(url, { data });
    handleErrorResponse(response, errorMessage);
    return response;
  } finally {
    await apiContext.dispose();
  }
};

/**
 * Send a DELETE request to the specified API endpoint.
 *
 * @param url - The API endpoint URL.
 * @returns {Promise<Response>} - The API response.
 */
export const deleteApiRequest = async (
  url: string,
  errorMessage?: string
): Promise<APIResponse> => {
  const apiContext = await getApiContext();
  try {
    const response = await apiContext.delete(url);
    handleErrorResponse(response, errorMessage);
    return response;
  } finally {
    await apiContext.dispose();
  }
};

/**
 * Retrieve infrastructure data by name.
 *
 * @param infraName - The name of the infrastructure to retrieve.
 * @returns {Promise<Infra>} - The matching infrastructure data.
 */
export const getInfra = async (infraName = infrastructureName): Promise<Infra> => {
  const infras: GetInfraApiResponse = await getApiRequest('/api/infra');
  const infra = infras.results.find((i: Infra) => i.name === infraName);
  return infra!;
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
 * Retrieve project data by name.
 *
 * @param projectName - The name of the project to retrieve.
 * @returns {Promise<Project>} - The matching project data.
 */
export const getProject = async (projectName = globalProjectName): Promise<Project> => {
  const projects: GetProjectsApiResponse = await getApiRequest('/api/projects');
  const project = projects.results.find((p: ProjectWithStudies) => p.name === projectName);
  return project as Project;
};

/**
 * Retrieve study data by project ID and study name.
 *
 * @param projectId - The ID of the project.
 * @param studyName - The name of the study to retrieve.
 * @returns {Promise<Study>} - The matching study data.
 */
export const getStudy = async (projectId: number, studyName = globalStudyName): Promise<Study> => {
  const studies: GetStudiesApiResponse = await getApiRequest(
    `/api/studies?project_id=${projectId}`
  );
  const study = studies.results.find((s: StudyWithScenarios) => s.name === studyName);
  return study as Study;
};

/**
 * Retrieve scenario data by study ID, and scenario name.
 *
 * @param studyId - The ID of the study.
 * @param scenarioName - The name of the scenario to retrieve.
 * @returns {Promise<Scenario>} - The matching scenario data.
 */
export const getScenario = async (studyId: number, scenarioName: string): Promise<Scenario> => {
  const scenarios: GetScenariosApiResponse = await getApiRequest(
    `/api/scenarios?study_id=${studyId}`
  );
  const scenario = scenarios.results.find((s: ScenarioWithDetails) => s.name === scenarioName);
  return scenario as Scenario;
};

/**
 * Retrieve rolling stock data by name.
 *
 * @param rollingStockName - The name of the rolling stock to retrieve.
 * @returns {Promise<RollingStock>} - The matching rolling stock data.
 */
export const getRollingStock = async (rollingStockName: string): Promise<LightRollingStock> => {
  const rollingStock: LightRollingStockWithLiveries = await getApiRequest(
    `api/light_rolling_stock/name/${encodeURIComponent(rollingStockName)}`
  );
  return rollingStock;
};

/**
 * Retrieve electrical profile data by name.
 *
 * @param electricalProfileName - The name of the electrical profile to retrieve.
 * @returns {Promise<ElectricalProfileSet>} - The matching electrical profile data.
 */
export const getElectricalProfile = async (
  electricalProfileName: string
): Promise<LightElectricalProfileSet> => {
  const electricalProfiles: LightElectricalProfileSet[] = await getApiRequest(
    `/api/electrical_profile_set`
  );
  const electricalProfile = electricalProfiles.find(
    (e: LightElectricalProfileSet) => e.name === electricalProfileName
  );
  return electricalProfile!;
};

/**
 * Set a new electrical profile.
 */
export const setElectricalProfile = async (): Promise<ElectricalProfileSet> => {
  const electricalProfileSet = readJsonFile(
    'tests/assets/operation-studies/simulation-settings/electrical-profiles/electrical-profile.json'
  );
  const electricalProfile = await postApiRequest(
    `/api/electrical_profile_set`,
    {
      ...electricalProfileSet,
    },
    { name: `small infra ${uuidv4()}` }
  );
  return electricalProfile as ElectricalProfileSet;
};

/**
 * Fetch the latest enabled STDCM search environment.
 */
export async function retrieveLatestStdcmEnvironment(): Promise<StdcmSearchEnvironment | null> {
  try {
    const apiContext = await getApiContext();
    const response = await apiContext.get('api/stdcm/search_environment');

    if (response.status() === 200) {
      return (await response.json()) as StdcmSearchEnvironment;
    }

    logger.warn(`STDCM environment not configured. HTTP status: ${response.status()}`);
    return null;
  } catch (error) {
    logger.error('Failed to fetch STDCM environment:', error);
    return null;
  }
}

/**
 * Create a STDCM search environment with the provided data.
 *
 * @param stdcmEnvironment -The stdcm search environment to use.
 */
export async function createStdcmEnvironment(
  stdcmEnvironment: StdcmSearchEnvironmentCreateForm
): Promise<void> {
  await postApiRequest(
    '/api/stdcm/search_environment',
    stdcmEnvironment,
    undefined,
    'Failed to update STDCM configuration environment'
  );
}

/**
 * List the STDCM environments.
 */
export async function listStdcmEnvironment(): Promise<StdcmSearchEnvironment[]> {
  return listApiRequest('/api/stdcm/search_environment/list');
}

/**
 * Delete the STDCM environment with the provided id.
 *
 * @param stdcmSearchEnvId -The id of the stdcm search environment to delete.
 */
export async function deleteStdcmEnvironment(stdcmSearchEnvId: number): Promise<void> {
  await deleteApiRequest(
    `/api/stdcm/search_environment/${stdcmSearchEnvId}`,
    `Failed to delete the STDCM search environment with id ${stdcmSearchEnvId}`
  );
}

/**
 * Delete the e2e test users using the editoast API.
 * Users are matched by name as well as by identity.
 */
export async function deleteE2eUsers(): Promise<void> {
  const e2eNames = new Set<string>(Object.values(E2E_USERS));
  const e2eIdentities = new Set<string>(Object.values(E2E_USER_IDENTITIES));
  const users: GetAuthzUsersApiResponse = await getApiRequest(
    '/api/authz/users',
    undefined,
    'Failed to list the users'
  );
  const e2eUsers = users.filter(
    ({ name, identities }) =>
      e2eNames.has(name) || identities.some((identity) => e2eIdentities.has(identity))
  );
  await Promise.all(
    e2eUsers.map(({ id, name }) =>
      deleteApiRequest(`/api/authz/users/${id}`, `Failed to delete the e2e user "${name}"`)
    )
  );
  if (e2eUsers.length) logger.info(`Deleted ${e2eUsers.length} e2e user(s)`);
}

export async function createE2eUsers(): Promise<void> {
  const userKeys = Object.keys(E2E_USERS) as (keyof typeof E2E_USERS)[];
  await Promise.all(
    userKeys.map((key) =>
      postApiRequest<PostAuthzUsersApiArg['body'], PostAuthzUsersApiResponse>(
        '/api/authz/users',
        {
          name: E2E_USERS[key],
          identities: [E2E_USER_IDENTITIES[key]],
          roles: E2E_USER_ROLES[key],
          groups: [],
        },
        undefined,
        `Failed to create the e2e user "${E2E_USERS[key]}"`
      )
    )
  );
}

/**
 * Grant an infrastructure and a list of rolling stocks to a user, in a single request.
 *
 * @param userIdentity - The identity of the user to grant the resources to.
 * @param infraId - The ID of the infrastructure to grant.
 * @param rollingStockIds - The IDs of the rolling stocks to grant.
 * @param infraGrant - The grant given on the infrastructure.
 * @param rollingStockGrant - The grant given on the rolling stocks.
 */
export async function grantInfraAndRollingStocksToUser(
  userIdentity: string,
  infraId: number,
  rollingStockIds: number[],
  infraGrant: StandardGrant = 'RESTRICTED_READER',
  rollingStockGrant: StandardGrant = 'READER'
): Promise<void> {
  const [user]: PostAuthzUsersInfoApiResponse = await postApiRequest(
    '/api/authz/users/info',
    { ids: [], identities: [userIdentity] },
    undefined,
    `User "${userIdentity}" not found, it should have been created by the global setup`
  );

  const userGrants: GrantBody[] = [
    {
      resource_type: 'infra',
      resource_id: infraId,
      subject_id: user.id,
      grant: infraGrant,
    },
    ...rollingStockIds.map((rollingStockId): GrantBody => ({
      resource_type: 'rolling_stock',
      resource_id: rollingStockId,
      subject_id: user.id,
      grant: rollingStockGrant,
    })),
  ];
  await postApiRequest(
    '/api/authz/grants',
    { grant: userGrants },
    undefined,
    `Failed to grant the infrastructure and the rolling stocks to "${userIdentity}"`,
    false
  );
}

/**
 * Retrieve a towed rolling stock by name.
 *
 * @param towedRollingStockName - The name of the towed rolling stock to retrieve.
 * @returns {Promise<TowedRollingStock >} - The matching towed rolling stock data .
 */
export const getTowedRollingStockByName = async (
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

  // Check if the towed rolling stock already exists
  const existingTowedRollingStock = await getTowedRollingStockByName(towedRollingStockData.name);
  if (existingTowedRollingStock) {
    logger.info(`Towed rolling stock with name "${towedRollingStockData.name}" already exists.`);
    return existingTowedRollingStock;
  }

  // Create the towed rolling stock
  const createdTowedRollingStock = await postApiRequest(
    '/api/towed_rolling_stock',
    towedRollingStockData,
    undefined,
    'Failed to create towed rolling stock'
  );

  return createdTowedRollingStock as TowedRollingStock;
}
