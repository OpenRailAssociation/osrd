import type { Role } from 'common/api/osrdEditoastApi';

export const E2E_GROUP = 'e2e-group';

export type E2EUser = {
  name: string;
  identity: string;
  roles: Role[];
  groups?: string[];
};

const ALL_ROLES: Role[] = ['OperationalStudies', 'Stdcm'];

const buildE2eUser = (label: string, roles: Role[], groups?: string[]): E2EUser => ({
  name: `E2E ${label}`,
  identity: `e2e/${label.toLowerCase().replaceAll(' ', '-')}`,
  roles,
  groups,
});

export const E2E_USERS = {
  projectOutsider: buildE2eUser('Project Outsider', ['OperationalStudies']),
  stdcmOnly: buildE2eUser('Stdcm Only', ['Stdcm']),
  noRole: buildE2eUser('No Role', []),
  owner: buildE2eUser('Owner', ALL_ROLES),
  writer: buildE2eUser('Writer', ALL_ROLES),
  reader: buildE2eUser('Reader', ALL_ROLES),
  limited: buildE2eUser('Limited', ALL_ROLES),
  stranger: buildE2eUser('Stranger', ALL_ROLES),
  groupMember: buildE2eUser('Group Member', ['OperationalStudies'], [E2E_GROUP]),
};
