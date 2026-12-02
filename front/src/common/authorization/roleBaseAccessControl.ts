import type { Role } from 'common/api/osrdEditoastApi';

export type RequiredUserRolesFor = {
  VIEWS: {
    OPERATIONAL_STUDIES: Role[];
    STDCM: Role[];
    INFRA_EDITOR: Role[];
    MAP: Role[];
    ROLLING_STOCK_EDITOR: Role[];
    ADMIN_DASHBOARD: Role[];
    SEARCH_JOURNEY: Role[];
  };
  USER_PROFILE: {
    STDCM: Role[];
    OPERATIONAL_STUDIES: Role[];
  };
  FEATURES: {
    ACCESS_STDCM_DEBUG: Role[];
    CREATE_NEW_PROJECT_STUDY_SCENARIO: Role[];
  };
};

export const REQUIRED_USER_ROLES_FOR: RequiredUserRolesFor = {
  VIEWS: {
    STDCM: ['Stdcm'],
    OPERATIONAL_STUDIES: ['OperationalStudies'],
    INFRA_EDITOR: ['OperationalStudies'],
    MAP: ['OperationalStudies'],
    ROLLING_STOCK_EDITOR: ['OperationalStudies'],
    ADMIN_DASHBOARD: ['Admin'],
    // TODO: replace with the dedicated PERform role once it exists (#20114)
    SEARCH_JOURNEY: ['Admin'],
  },
  USER_PROFILE: {
    STDCM: ['Stdcm'],
    OPERATIONAL_STUDIES: ['OperationalStudies'],
  },
  FEATURES: {
    ACCESS_STDCM_DEBUG: ['DebugStdcm'],
    CREATE_NEW_PROJECT_STUDY_SCENARIO: ['OperationalStudies'],
  },
};
