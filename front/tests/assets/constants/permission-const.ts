import type { Role } from 'common/api/osrdEditoastApi';

import { readJsonFile } from '../../utils/file-utils';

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
  projectOwner: buildE2EUser('Project Owner', ['OperationalStudies']),
  projectMember: buildE2EUser('Project Member', ['OperationalStudies']),
  projectOutsider: buildE2EUser('Project Outsider', ['OperationalStudies']),
  stdcmOnly: buildE2EUser('Stdcm Only', ['Stdcm']),
  noRole: buildE2EUser('No Role', []),
  owner: buildE2EUser('Resource Owner', ALL_ROLES),
  writer: buildE2EUser('Writer', ALL_ROLES),
  reader: buildE2EUser('Reader', ALL_ROLES),
  limited: buildE2EUser('Limited', ALL_ROLES),
  stranger: buildE2EUser('Stranger', ALL_ROLES),
  groupMember: buildE2EUser('Group Member', ['OperationalStudies'], [E2E_GROUP]),
};

const {
  authorization: { grants, yourGrant, permission },
  common: {
    success: { save },
  },
} = readJsonFile<{
  authorization: { grants: Record<string, string>; yourGrant: string; permission: string };
  common: { success: { save: { title: string } } };
}>('public/locales/fr/translation.json');

export const PERMISSION_DENIED_TOAST_TITLE = permission;

export const SAVE_SUCCESS_TOAST_TITLE = save.title;

export const GRANT_LABELS = {
  none: grants.none,
  restrictedRead: grants.restricted_read,
  read: grants.read,
  write: grants.edit,
  full: grants.full,
};

export const SHAREABLE_GRANT_LABELS = {
  reader: [GRANT_LABELS.restrictedRead, GRANT_LABELS.read],
  writer: [GRANT_LABELS.restrictedRead, GRANT_LABELS.read, GRANT_LABELS.write],
};

export const getUserGrantText = (grantLabel: string) => yourGrant.replace('{{grant}}', grantLabel);

export type RollingStockPermissions = {
  grantLabel: string;
  canSeeFullInformation: boolean;
  canEdit: boolean;
  canDuplicate: boolean;
  canDelete: boolean;
};

export const COMMON_DETAIL_FIELDS = ['loading-gauge', 'base-power-class', 'primary-category'];

export const FULL_DETAIL_FIELDS = [
  'startup-time',
  'startup-acceleration',
  'comfort-acceleration',
  'inertia-coefficient',
  'const-gamma',
  'rolling-resistance-a',
  'rolling-resistance-b',
  'rolling-resistance-c',
];

export const ROLLING_STOCK_PERMISSIONS = {
  restrictedReader: {
    grantLabel: GRANT_LABELS.restrictedRead,
    canSeeFullInformation: false,
    canEdit: false,
    canDuplicate: false,
    canDelete: false,
  },
  reader: {
    grantLabel: GRANT_LABELS.read,
    canSeeFullInformation: true,
    canEdit: false,
    canDuplicate: true,
    canDelete: false,
  },
  writer: {
    grantLabel: GRANT_LABELS.write,
    canSeeFullInformation: true,
    canEdit: true,
    canDuplicate: true,
    canDelete: false,
  },
  owner: {
    grantLabel: GRANT_LABELS.full,
    canSeeFullInformation: true,
    canEdit: true,
    canDuplicate: true,
    canDelete: true,
  },
};

export const EDITED_ROLLING_STOCK = {
  inputs: [
    { id: 'startupTime', value: 7 },
    { id: 'startupAcceleration', value: 0.05 },
    { id: 'comfortAcceleration', value: 0.2 },
    { id: 'inertiaCoefficient', value: 1.2 },
    { id: 'constGamma', value: 0.8 },
    { id: 'basePowerClass', value: 5 },
    { id: 'rollingResistanceA-input', value: 2, isNumeric: true },
    { id: 'rollingResistanceB-input', value: 0.01, isNumeric: true },
    { id: 'rollingResistanceC-input', value: 0.0005, isNumeric: true },
  ],
  primaryCategory: 'HIGH_SPEED_TRAIN',
  expectedValues: [
    { id: 'startupTime', value: '7s' },
    { id: 'startupAcceleration', value: '0.05m/s²' },
    { id: 'comfortAcceleration', value: '0.2m/s²' },
    { id: 'inertiaCoefficient', value: '1.2' },
    { id: 'constGamma', value: '0.8m/s²' },
    { id: 'basePowerClass', value: '5' },
    { id: 'rollingResistanceA', value: '2kN' },
    { id: 'rollingResistanceB', value: '0.01kN/(km/h)' },
    { id: 'rollingResistanceC', value: '0.0005kN/(km/h)²' },
    { id: 'primaryCategory', value: 'HIGH_SPEED_TRAIN', isTranslated: true },
  ],
};

export const RESTRICTED_READER_TRAIN_NAME = 'Limited train';

export type InfraPermissions = {
  grantLabel: string;
  canExport: boolean;
  canClone: boolean;
  canRename: boolean;
  canLock: boolean;
  canDelete: boolean;
};

export const INFRA_PERMISSIONS = {
  restrictedReader: {
    grantLabel: GRANT_LABELS.restrictedRead,
    canExport: false,
    canClone: false,
    canRename: false,
    canLock: false,
    canDelete: false,
  },
  reader: {
    grantLabel: GRANT_LABELS.read,
    canExport: true,
    canClone: true,
    canRename: false,
    canLock: false,
    canDelete: false,
  },
  writer: {
    grantLabel: GRANT_LABELS.write,
    canExport: true,
    canClone: true,
    canRename: true,
    canLock: true,
    canDelete: false,
  },
  owner: {
    grantLabel: GRANT_LABELS.full,
    canExport: true,
    canClone: true,
    canRename: true,
    canLock: true,
    canDelete: true,
  },
} satisfies Record<string, InfraPermissions>;

export const EDITED_SIGNAL = {
  objType: 'Signal',
  id: 'SI0',
  inputLabel: 'Label',
  initialLabel: 'SI0',
  editedLabel: 'SI0-e2e',
};

const {
  main: {
    timetable: { invalid: invalidTrainReasons },
  },
} = readJsonFile<{
  main: { timetable: { invalid: Record<string, string> } };
}>('public/locales/fr/operational-studies.json');

export const UNAUTHORIZED_ROLLING_STOCK_REASON = invalidTrainReasons.unauthorized_rolling_stock;

const {
  editoast: {
    authorization: { ForbiddenRevokeLastOwner },
  },
} = readJsonFile<{
  editoast: { authorization: { ForbiddenRevokeLastOwner: string } };
}>('public/locales/fr/errors.json');

export const REVOKE_LAST_OWNER_ERROR = ForbiddenRevokeLastOwner;

export const PROJECT_MEMBER_TRAIN_NAME = 'Project member train';
