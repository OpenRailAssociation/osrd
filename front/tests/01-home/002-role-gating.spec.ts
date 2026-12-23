import { expect } from '@playwright/test';

import { HOME_URLS, INFRA_EDITOR_URL, MAP_URL } from '../assets/constants/homepage-const';
import { E2E_USERS } from '../assets/constants/permission-const';
import { electricRollingStockName, infrastructureName } from '../assets/constants/project-const';
import { STDCM_URL } from '../assets/constants/stdcm/stdcm-const';
import { PROJECT_URLS } from '../assets/operation-studies/project-const';
import test from '../page-object-fixture';
import { getInfra, waitForInfraStateToBeCached } from '../utils/infra-utils';

test.describe('Role gating', { tag: ['@home', '@permissions'] }, () => {
  /** *************** Test 1 **************** */
  test('A user without role has every application greyed out', async ({ page, homePage }) => {
    await homePage.impersonateUser(E2E_USERS.noRole);

    await expect(page).toHaveURL(HOME_URLS.home);
    for (const tile of homePage.appTiles) {
      await homePage.expectTileDisabled(tile);
    }
  });

  /** *************** Test 2 **************** */
  test('A Stdcm only user is only offered STDCM', async ({ page, homePage, stdcmPage }) => {
    await homePage.impersonateUser(E2E_USERS.stdcmOnly);
    await expect(page).toHaveURL(HOME_URLS.stdcm);
    await waitForInfraStateToBeCached((await getInfra()).id);
    await stdcmPage.expectStdcmPageLoaded();

    await page.goto(PROJECT_URLS.list);
    await homePage.expectAccessDeniedPage();
  });

  /** *************** Test 3 **************** */
  test('A Stdcm only user cannot open the rolling stock editor, map and the infrastructure editor', async ({
    page,
    homePage,
    rollingStockEditorPage,
  }) => {
    await homePage.impersonateUser(E2E_USERS.stdcmOnly);

    await rollingStockEditorPage.navigateToRollingStockPage();
    await homePage.expectAccessDeniedPage();

    await page.goto(INFRA_EDITOR_URL);
    await homePage.expectAccessDeniedPage();

    await page.goto(MAP_URL);
    await homePage.expectAccessDeniedPage();
  });

  /** *************** Test 4 **************** */
  test('An Operational Studies only user can open its applications but not STDCM or PERform', async ({
    page,
    homePage,
    projectPage,
    rollingStockEditorPage,
    infraSelectorModal,
  }) => {
    await homePage.impersonateUser(E2E_USERS.projectOutsider);

    // TODO: PERform is temporarily restricted to admins, add a PERform role gating test once
    // the dedicated role exists (#20114)
    const forbiddenTiles = [homePage.stdcmTile, homePage.performTile];
    for (const tile of forbiddenTiles) {
      await homePage.expectTileDisabled(tile);
    }
    for (const tile of homePage.appTiles.filter((appTile) => !forbiddenTiles.includes(appTile))) {
      await homePage.expectTileEnabled(tile);
    }

    await projectPage.openProjectListAndCheckItIsDisplayed();
    await rollingStockEditorPage.openRollingStockEditorAndCheckRollingStockIsListed(
      electricRollingStockName
    );
    for (const appUrl of [INFRA_EDITOR_URL, MAP_URL]) {
      await infraSelectorModal.openInfraSelector(appUrl);
      await infraSelectorModal.searchInfra(infrastructureName);
    }

    await page.goto(STDCM_URL);
    await homePage.expectAccessDeniedPage();
  });
});
