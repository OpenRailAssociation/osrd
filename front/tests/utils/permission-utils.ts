import type {
  GetAuthzGroupsApiResponse,
  GetAuthzMeApiResponse,
  GetAuthzUsersApiResponse,
  GrantBody,
  PostAuthzUsersApiArg,
  PostAuthzUsersApiResponse,
  PostAuthzUsersInfoApiArg,
  PostAuthzUsersInfoApiResponse,
  PutAuthzGroupsApiArg,
  PutAuthzGroupsApiResponse,
  ResourceType,
  StandardGrant,
} from 'common/api/osrdEditoastApi';

import { E2E_GROUP, E2E_USERS, type E2EUser } from '../assets/constants/permission-const';
import { logger } from '../logging-fixture';
import {
  deleteApiRequest,
  getApiContext,
  getApiRequest,
  handleErrorResponse,
  postApiRequest,
} from './api-utils';

const ALL_E2E_USERS = Object.values(E2E_USERS);

const RENAMED_E2E_USER_IDENTITIES = ['e2e/owner'];

type SubjectGrant = {
  /** An e2e user, or the name of a group */
  subject: E2EUser | string;
  grant: StandardGrant;
};

async function getUserSubjectId({ identity }: E2EUser): Promise<number> {
  const [user] = await postApiRequest<
    PostAuthzUsersInfoApiArg['body'],
    PostAuthzUsersInfoApiResponse
  >(
    '/api/authz/users/info',
    { ids: [], identities: [identity] },
    undefined,
    `User "${identity}" not found, it should have been created by the global setup`
  );
  return user.id;
}

async function getGroupSubjectId(groupName: string): Promise<number> {
  const groups = await getApiRequest<GetAuthzGroupsApiResponse>('/api/authz/groups');
  const group = groups.find(({ name }) => name === groupName);
  if (!group) throw new Error(`Group "${groupName}" not found`);
  return group.id;
}

export async function addGrants(
  resourceType: ResourceType,
  resourceIds: number | number[],
  grants: SubjectGrant[]
): Promise<void> {
  const ids = Array.isArray(resourceIds) ? resourceIds : [resourceIds];
  const subjectGrants = await Promise.all(
    grants.map(async ({ subject, grant }) => ({
      grant,
      subject_id:
        typeof subject === 'string'
          ? await getGroupSubjectId(subject)
          : await getUserSubjectId(subject),
    }))
  );
  const grantBodies: GrantBody[] = ids.flatMap((resourceId) =>
    subjectGrants.map(({ grant, subject_id }) => ({
      grant,
      subject_id,
      resource_id: resourceId,
      resource_type: resourceType,
    }))
  );
  await postApiRequest(
    '/api/authz/grants',
    { grant: grantBodies },
    undefined,
    `Failed to give grants on ${resourceType} ${ids.join(', ')}`,
    false
  );
}

export async function revokeAdminGrant(
  resourceType: ResourceType,
  resourceId: number
): Promise<void> {
  const admin = await getApiRequest<GetAuthzMeApiResponse>('/api/authz/me');
  await postApiRequest(
    '/api/authz/grants',
    {
      revoke: [{ subject_id: admin.id, resource_id: resourceId, resource_type: resourceType }],
    },
    undefined,
    `Failed to revoke the admin grant on ${resourceType} ${resourceId}`,
    false
  );
}

// Users are matched by name as well as by identity
export async function deleteE2EUsersAndGroup(): Promise<void> {
  const e2eNames = new Set(ALL_E2E_USERS.map(({ name }) => name));
  const e2eIdentities = new Set([
    ...ALL_E2E_USERS.map(({ identity }) => identity),
    ...RENAMED_E2E_USER_IDENTITIES,
  ]);
  const [users, groups] = await Promise.all([
    getApiRequest<GetAuthzUsersApiResponse>(
      '/api/authz/users',
      undefined,
      'Failed to list the users'
    ),
    getApiRequest<GetAuthzGroupsApiResponse>(
      '/api/authz/groups',
      undefined,
      'Failed to list the groups'
    ),
  ]);
  const usersToDelete = users.filter(
    ({ name, identities }) =>
      e2eNames.has(name) || identities.some((identity) => e2eIdentities.has(identity))
  );
  const groupsToDelete = groups.filter(({ name }) => name === E2E_GROUP);
  await Promise.all([
    ...usersToDelete.map(({ id, name }) =>
      deleteApiRequest(`/api/authz/users/${id}`, `Failed to delete the e2e user "${name}"`)
    ),
    ...groupsToDelete.map(({ id, name }) =>
      deleteApiRequest(`/api/authz/groups/${id}`, `Failed to delete the e2e group "${name}"`)
    ),
  ]);
  if (usersToDelete.length) logger.info(`Deleted ${usersToDelete.length} e2e user(s)`);
  if (groupsToDelete.length) logger.info(`Deleted ${groupsToDelete.length} e2e group(s)`);
}

export async function createE2EUsersAndGroup(): Promise<void> {
  const apiContext = await getApiContext();
  let group: PutAuthzGroupsApiResponse;
  try {
    const body: PutAuthzGroupsApiArg['body'] = { name: E2E_GROUP, roles: [] };
    const response = await apiContext.put('/api/authz/groups', { data: body });
    handleErrorResponse(response, `Failed to create the e2e group "${E2E_GROUP}"`);
    group = (await response.json()) as PutAuthzGroupsApiResponse;
  } finally {
    await apiContext.dispose();
  }
  const groupIds: Record<string, number> = { [group.name]: group.id };

  await Promise.all(
    ALL_E2E_USERS.map(({ name, identity, roles, groups = [] }) =>
      postApiRequest<PostAuthzUsersApiArg['body'], PostAuthzUsersApiResponse>(
        '/api/authz/users',
        {
          name,
          identities: [identity],
          roles,
          groups: groups.map((groupName) => groupIds[groupName]),
        },
        undefined,
        `Failed to create the e2e user "${name}"`
      )
    )
  );
}
