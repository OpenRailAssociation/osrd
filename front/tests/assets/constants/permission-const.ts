import type { Role } from 'common/api/osrdEditoastApi';

export const E2E_GROUP = 'e2e-group';

export type E2EUser = {
  name: string;
  identity: string;
  roles: Role[];
  groups?: string[];
};

const ALL_ROLES: Role[] = ['OperationalStudies', 'Stdcm'];

const buildE2EUser = (label: string, roles: Role[], groups?: string[]): E2EUser => ({
  name: `E2E ${label}`,
  identity: `e2e/${label.toLowerCase().replaceAll(' ', '-')}`,
  roles,
  groups,
});

export const E2E_USERS = {
  projectOutsider: buildE2EUser('Project Outsider', ['OperationalStudies']),
  stdcmOnly: buildE2EUser('Stdcm Only', ['Stdcm']),
  noRole: buildE2EUser('No Role', []),
  owner: buildE2EUser('Owner', ALL_ROLES),
  writer: buildE2EUser('Writer', ALL_ROLES),
  reader: buildE2EUser('Reader', ALL_ROLES),
  limited: buildE2EUser('Limited', ALL_ROLES),
  stranger: buildE2EUser('Stranger', ALL_ROLES),
  groupMember: buildE2EUser('Group Member', ['OperationalStudies'], [E2E_GROUP]),
};
