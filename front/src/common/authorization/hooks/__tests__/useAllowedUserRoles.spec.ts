import { act } from '@testing-library/react';
import { renderHookWithStore } from 'store/__tests__';
import { describe, it, expect, vi, beforeEach } from 'vitest';

import type { Role } from 'common/api/osrdEditoastApi';
import { updateAuthzUser } from 'reducers/user';

import useAllowedUserRoles from '../useAllowedUserRoles';

describe('useAllowedUserRoles', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  const exampleUserId = 44;

  // TODO: searchJourneyAllowed is temporarily admin only, add a case for the dedicated PERform
  // role once it exists (#20114)
  const cases: {
    caseName: string;
    userRoles: Role[];
    expectedAllowedViews: {
      adminDashboardAllowed: boolean;
      operationalStudiesAllowed: boolean;
      stdcmAllowed: boolean;
      infraEditorAllowed: boolean;
      rollingStockEditorAllowed: boolean;
      mapAllowed: boolean;
      searchJourneyAllowed: boolean;
    };
  }[] = [
    {
      caseName: 'stdcm users',
      userRoles: ['Stdcm'],
      expectedAllowedViews: {
        adminDashboardAllowed: false,
        operationalStudiesAllowed: false,
        stdcmAllowed: true,
        infraEditorAllowed: false,
        rollingStockEditorAllowed: false,
        mapAllowed: false,
        searchJourneyAllowed: false,
      },
    },
    {
      caseName: 'operational studies users',
      userRoles: ['OperationalStudies'],
      expectedAllowedViews: {
        adminDashboardAllowed: false,
        operationalStudiesAllowed: true,
        stdcmAllowed: false,
        infraEditorAllowed: true,
        rollingStockEditorAllowed: true,
        mapAllowed: true,
        searchJourneyAllowed: false,
      },
    },
    {
      caseName: 'users with multiple roles',
      userRoles: ['OperationalStudies', 'Stdcm'],
      expectedAllowedViews: {
        adminDashboardAllowed: false,
        operationalStudiesAllowed: true,
        stdcmAllowed: true,
        infraEditorAllowed: true,
        rollingStockEditorAllowed: true,
        mapAllowed: true,
        searchJourneyAllowed: false,
      },
    },
    {
      caseName: 'super users',
      userRoles: ['Admin'],
      expectedAllowedViews: {
        adminDashboardAllowed: true,
        operationalStudiesAllowed: true,
        stdcmAllowed: true,
        infraEditorAllowed: true,
        rollingStockEditorAllowed: true,
        mapAllowed: true,
        searchJourneyAllowed: true,
      },
    },
    {
      caseName: 'users with no roles',
      userRoles: [],
      expectedAllowedViews: {
        adminDashboardAllowed: false,
        operationalStudiesAllowed: false,
        stdcmAllowed: false,
        infraEditorAllowed: false,
        rollingStockEditorAllowed: false,
        mapAllowed: false,
        searchJourneyAllowed: false,
      },
    },
  ];

  it.each(cases)(
    'should allow expected views for $caseName',
    ({ userRoles, expectedAllowedViews: expected }) => {
      const { result: allowedUserRoles, store } = renderHookWithStore(() => useAllowedUserRoles());

      act(() => {
        store.dispatch(
          updateAuthzUser({
            userRoles,
            userId: exampleUserId,
          })
        );
      });

      expect(allowedUserRoles.current).toEqual(expected);
    }
  );

  it('should allow no views when no user is provided', () => {
    const { result: allowedUserRoles } = renderHookWithStore(() => useAllowedUserRoles());

    expect(allowedUserRoles.current).toEqual({
      adminDashboardAllowed: false,
      operationalStudiesAllowed: false,
      stdcmAllowed: false,
      infraEditorAllowed: false,
      rollingStockEditorAllowed: false,
      mapAllowed: false,
      searchJourneyAllowed: false,
    });
  });
});
