import type { RollingStock } from 'common/api/osrdEditoastApi';

import { ROCKET_SEARCH_INPUT } from '../02-operational-studies/itineraryModal/itinerary-modal.consts';
import {
  E2E_GROUP,
  E2E_USERS,
  type E2EUser,
  EDITED_ROLLING_STOCK,
  GRANT_LABELS,
  RESTRICTED_READER_TRAIN_NAME,
  REVOKE_LAST_OWNER_ERROR,
  ROLLING_STOCK_PERMISSIONS,
  SHAREABLE_GRANT_LABELS,
} from '../assets/constants/permission-const';
import {
  CI_SUGGESTIONS,
  DEFAULT_DETAILS,
  FAST_ROLLING_STOCK_PREFILLED_VALUES,
  LIGHT_DESTINATION_DETAILS,
  LIGHT_ORIGIN_DETAILS,
  STDCM_TRANSLATIONS,
  STDCM_URL,
} from '../assets/constants/stdcm/stdcm-const';
import test from '../page-object-fixture';
import type HomePage from '../pages/home-page';
import type RollingStockEditorPage from '../pages/rolling-stock/rolling-stock-editor-page';
import { generateUniqueName } from '../utils';
import { readJsonFile } from '../utils/file-utils';
import { getInfra, waitForInfraStateToBeCached } from '../utils/infra-utils';
import { addGrants } from '../utils/permission-utils';
import { forceDeleteRollingStock } from '../utils/rolling-stock-utils';
import { createScenarioOwnedBy } from '../utils/setup-utils';
import { deleteProjectById } from '../utils/teardown-utils';

const rollingStockJson = readJsonFile<object>(
  './tests/assets/rolling-stock/fast_rolling_stock.json'
);

test.describe('Rolling stock permissions', { tag: ['@rs-editor', '@permissions'] }, () => {
  let rollingStock: RollingStock;
  let createdRollingStockIds: number[];
  let createdProjectIds: number[];

  async function openRollingStockGrants(
    homePage: HomePage,
    rollingStockEditorPage: RollingStockEditorPage,
    user: E2EUser
  ) {
    await homePage.impersonateUser(user);
    await rollingStockEditorPage.openRollingStockEditorAndSelectRollingStock(rollingStock.name);
    await rollingStockEditorPage.openGrantsDetails();
  }

  test.beforeEach(async ({ homePage, rollingStockEditorPage }) => {
    createdRollingStockIds = [];
    createdProjectIds = [];

    await test.step('Owner user imports a new rolling stock in the rolling stock editor', async () => {
      await homePage.impersonateUser(E2E_USERS.owner);
      await rollingStockEditorPage.navigateToRollingStockPage();
      rollingStock = await rollingStockEditorPage.importRollingStock({
        ...rollingStockJson,
        name: generateUniqueName('RS-e2e'),
      });
      createdRollingStockIds.push(rollingStock.id);
      await homePage.stopImpersonation();
    });

    await test.step('Give a READER grant to Reader, WRITER to Writer and RESTRICTED_READER to Limited', async () => {
      await addGrants('rolling_stock', rollingStock.id, [
        { subject: E2E_USERS.reader, grant: 'READER' },
        { subject: E2E_USERS.writer, grant: 'WRITER' },
        { subject: E2E_USERS.limited, grant: 'RESTRICTED_READER' },
      ]);
    });
  });

  test.afterEach(async () => {
    await Promise.all([
      ...createdProjectIds.map(deleteProjectById),
      ...createdRollingStockIds.map((id) => forceDeleteRollingStock(id)),
    ]);
  });

  /** *************** Test 1 **************** */
  test('A user without any grant on a rolling stock does not find it in any rolling stock search', async ({
    page,
    homePage,
    rollingStockEditorPage,
    consistSection,
    scenarioTimetableSection,
    itineraryModalPage,
  }) => {
    const { project, scenarioUrl, infraId } = await createScenarioOwnedBy(
      E2E_USERS.stranger,
      generateUniqueName('project-rs-permissions')
    );
    createdProjectIds.push(project.id);

    await homePage.impersonateUser(E2E_USERS.stranger);

    const strangerRollingStock =
      await test.step('Stranger imports its own rolling stock, whose name contains the shared one', async () => {
        await rollingStockEditorPage.navigateToRollingStockPage();
        const importedRollingStock = await rollingStockEditorPage.importRollingStock({
          ...rollingStockJson,
          name: `${rollingStock.name}-stranger`,
        });
        createdRollingStockIds.push(importedRollingStock.id);
        return importedRollingStock;
      });
    const expectedListing = {
      listed: [strangerRollingStock.name],
      notListed: [rollingStock.name],
    };

    await test.step('Rolling stock editor search lists only the Stranger rolling stock', async () => {
      await rollingStockEditorPage.navigateToRollingStockPage();
      await rollingStockEditorPage.searchRollingStockAndCheckResults(
        rollingStock.name,
        expectedListing
      );
    });

    await test.step('Train form rolling stock combobox suggests only the Stranger rolling stock', async () => {
      await scenarioTimetableSection.goToScenarioAndOpenItineraryModal(scenarioUrl, infraId);
      await itineraryModalPage.searchRollingStockAndCheckSuggestions(
        rollingStock.name,
        expectedListing
      );
    });

    await test.step('STDCM traction engine combobox suggests only the Stranger rolling stock', async () => {
      await page.goto(STDCM_URL);
      await consistSection.searchTractionEngineAndCheckSuggestions(
        rollingStock.name,
        expectedListing
      );
    });
  });

  /** *************** Test 2 **************** */
  test('READER sees the full rolling stock details while RESTRICTED_READER only sees the common ones', async ({
    homePage,
    rollingStockEditorPage,
  }) => {
    await test.step('Reader sees full details, can duplicate but cannot edit or delete', async () => {
      await homePage.impersonateUser(E2E_USERS.reader);
      await rollingStockEditorPage.openRollingStockEditorAndSelectRollingStock(rollingStock.name);
      await rollingStockEditorPage.expectRollingStockPermissions(ROLLING_STOCK_PERMISSIONS.reader);
      await homePage.stopImpersonation();
    });

    await test.step('Limited sees common details only and cannot export, edit, duplicate or delete', async () => {
      await homePage.impersonateUser(E2E_USERS.limited);
      await rollingStockEditorPage.openRollingStockEditorAndSelectRollingStock(rollingStock.name);
      await rollingStockEditorPage.expectRollingStockPermissions(
        ROLLING_STOCK_PERMISSIONS.restrictedReader
      );
    });
  });

  /** *************** Test 3 **************** */
  test('A RESTRICTED_READER grant is enough to use the rolling stock in a STDCM simulation', async ({
    page,
    homePage,
    consistSection,
    originSection,
    destinationSection,
    stdcmPage,
    stdcmSimulationResultPage,
  }) => {
    await homePage.impersonateUser(E2E_USERS.limited);

    await test.step('Limited user fills the consist with the rolling stock, an origin and a destination', async () => {
      await page.goto(STDCM_URL);
      await waitForInfraStateToBeCached((await getInfra()).id);
      await consistSection.fillAndVerifyConsistDetails({
        consistFields: { tractionEngine: rollingStock.name },
        defaultMaxSpeed: DEFAULT_DETAILS.maxSpeed,
        tractionEnginePrefilledValues: {
          expectedTonnage: FAST_ROLLING_STOCK_PREFILLED_VALUES.tonnage,
          expectedLength: FAST_ROLLING_STOCK_PREFILLED_VALUES.length,
        },
      });
      await originSection.fillOriginDetailsLight({
        originDetails: { ...LIGHT_ORIGIN_DETAILS, suggestionText: CI_SUGGESTIONS.north[2] },
        expectedSuggestions: CI_SUGGESTIONS.north,
        expectedCiValue: CI_SUGGESTIONS.north[2],
      });
      await destinationSection.fillDestinationDetailsLight({
        destinationDetails: {
          ...LIGHT_DESTINATION_DETAILS,
          expectedCiValue: CI_SUGGESTIONS.south[1],
        },
        southSuggestions: CI_SUGGESTIONS.south,
        suggestionText: CI_SUGGESTIONS.south[1],
      });
    });

    await test.step('Launch the STDCM simulation and check a single result is found', async () => {
      await stdcmPage.verifyValidSimulationLaunch(
        STDCM_TRANSLATIONS.simulation.results.status.completed
      );
      await stdcmSimulationResultPage.verifySingleSimulationResult();
    });
  });

  /** *************** Test 4 **************** */
  test('A RESTRICTED_READER grant is enough to use the rolling stock for a train in a scenario', async ({
    homePage,
    scenarioTimetableSection,
    itineraryModalPage,
    opSimulationResultPage,
  }) => {
    const { project, scenarioUrl, infraId } = await createScenarioOwnedBy(
      E2E_USERS.limited,
      generateUniqueName('project-rs-permissions')
    );
    createdProjectIds.push(project.id);

    await homePage.impersonateUser(E2E_USERS.limited);

    await test.step('Limited user adds a train using the rolling stock in its own scenario', async () => {
      await scenarioTimetableSection.goToScenarioAndOpenItineraryModal(scenarioUrl, infraId);
      await itineraryModalPage.createTrainWithRocketSearch({
        rollingStockName: rollingStock.name,
        trainName: RESTRICTED_READER_TRAIN_NAME,
        rocketSearchInput: ROCKET_SEARCH_INPUT,
      });
    });

    await test.step('Check the new train is valid and its simulation results are displayed', async () => {
      await scenarioTimetableSection.verifyTrainIsValidByName(RESTRICTED_READER_TRAIN_NAME);
      await scenarioTimetableSection.selectUniqueTrainModel();
      await opSimulationResultPage.verifySimulationResultsVisibility();
    });
  });

  /** *************** Test 5 **************** */
  test('A WRITER grant allows editing and saving the rolling stock but not deleting it', async ({
    homePage,
    rollingStockEditorPage,
  }) => {
    await test.step('Writer sees full details, can edit and duplicate but cannot delete', async () => {
      await homePage.impersonateUser(E2E_USERS.writer);
      await rollingStockEditorPage.openRollingStockEditorAndSelectRollingStock(rollingStock.name);
      await rollingStockEditorPage.expectRollingStockPermissions(ROLLING_STOCK_PERMISSIONS.writer);
    });

    await test.step('Writer edits several fields, saves, reloads and finds the new values', async () => {
      await rollingStockEditorPage.editRollingStockAndCheckSaved(
        rollingStock.name,
        EDITED_ROLLING_STOCK
      );
      await rollingStockEditorPage.expectUserGrantAndDetailsButton(GRANT_LABELS.write);
    });
  });

  /** *************** Test 6 **************** */
  test('An OWNER grant allows deleting the rolling stock, which then disappears for other users', async ({
    homePage,
    rollingStockEditorPage,
  }) => {
    await test.step('Owner has every permission and deletes the rolling stock', async () => {
      await homePage.impersonateUser(E2E_USERS.owner);
      await rollingStockEditorPage.openRollingStockEditorAndSelectRollingStock(rollingStock.name);
      await rollingStockEditorPage.expectRollingStockPermissions(ROLLING_STOCK_PERMISSIONS.owner);
      await rollingStockEditorPage.deleteRollingStock(rollingStock.name);
      await rollingStockEditorPage.searchRollingStock(rollingStock.name, false);
      await homePage.stopImpersonation();
    });

    await test.step('Reader no longer finds the deleted rolling stock', async () => {
      await homePage.impersonateUser(E2E_USERS.reader);
      await rollingStockEditorPage.navigateToRollingStockPage();
      await rollingStockEditorPage.searchRollingStock(rollingStock.name, false);
    });
  });

  /** *************** Test 7 **************** */
  test('A group member gets the highest of its direct grant and its group grant', async ({
    homePage,
    rollingStockEditorPage,
  }) => {
    await homePage.impersonateUser(E2E_USERS.groupMember);

    await test.step('With a direct READER grant only, the group member has read access', async () => {
      await addGrants('rolling_stock', rollingStock.id, [
        { subject: E2E_USERS.groupMember, grant: 'READER' },
      ]);
      await rollingStockEditorPage.openRollingStockEditorAndSelectRollingStock(rollingStock.name);
      await rollingStockEditorPage.expectRollingStockPermissions(ROLLING_STOCK_PERMISSIONS.reader);
    });

    await test.step('Adding a WRITER grant to its group raises the group member to write access', async () => {
      await addGrants('rolling_stock', rollingStock.id, [{ subject: E2E_GROUP, grant: 'WRITER' }]);
      await rollingStockEditorPage.openRollingStockEditorAndSelectRollingStock(rollingStock.name);
      await rollingStockEditorPage.expectRollingStockPermissions(ROLLING_STOCK_PERMISSIONS.writer);
    });
  });

  /** *************** Test 8 **************** */
  test('An owner raises a READER to WRITER, who can then edit the rolling stock', async ({
    homePage,
    rollingStockEditorPage,
  }) => {
    await test.step('Owner changes the Reader grant from read to write', async () => {
      await openRollingStockGrants(homePage, rollingStockEditorPage, E2E_USERS.owner);
      await rollingStockEditorPage.changeSubjectGrant(E2E_USERS.reader.name, GRANT_LABELS.write);
    });

    await test.step('Reader can now edit the rolling stock', async () => {
      await homePage.switchUser(E2E_USERS.reader);
      await rollingStockEditorPage.openRollingStockEditorAndSelectRollingStock(rollingStock.name);
      await rollingStockEditorPage.expectRollingStockPermissions(ROLLING_STOCK_PERMISSIONS.writer);
    });
  });

  /** *************** Test 9 **************** */
  test('An owner revokes a WRITER, who then no longer finds the rolling stock', async ({
    homePage,
    rollingStockEditorPage,
  }) => {
    await test.step('Owner sets the Writer grant to no access', async () => {
      await openRollingStockGrants(homePage, rollingStockEditorPage, E2E_USERS.owner);
      await rollingStockEditorPage.changeSubjectGrant(E2E_USERS.writer.name, GRANT_LABELS.none);
    });

    await test.step('Writer no longer finds the rolling stock', async () => {
      await homePage.switchUser(E2E_USERS.writer);
      await rollingStockEditorPage.navigateToRollingStockPage();
      await rollingStockEditorPage.searchRollingStock(rollingStock.name, false);
    });
  });

  /** *************** Test 10 **************** */
  test('An owner gives full access to a WRITER, then takes it back', async ({
    homePage,
    rollingStockEditorPage,
  }) => {
    await test.step('Owner gives full access to Writer, then sets it back to write', async () => {
      await openRollingStockGrants(homePage, rollingStockEditorPage, E2E_USERS.owner);
      await rollingStockEditorPage.changeSubjectGrant(E2E_USERS.writer.name, GRANT_LABELS.full);
      await rollingStockEditorPage.changeSubjectGrant(E2E_USERS.writer.name, GRANT_LABELS.write);
    });

    await test.step('Writer has write access again, without delete', async () => {
      await homePage.switchUser(E2E_USERS.writer);
      await rollingStockEditorPage.openRollingStockEditorAndSelectRollingStock(rollingStock.name);
      await rollingStockEditorPage.expectRollingStockPermissions(ROLLING_STOCK_PERMISSIONS.writer);
    });
  });

  /** *************** Test 11 **************** */
  test('An owner who gave full access to a WRITER can revoke its own access', async ({
    homePage,
    rollingStockEditorPage,
  }) => {
    await test.step('Owner gives full access to Writer, then revokes its own access', async () => {
      await openRollingStockGrants(homePage, rollingStockEditorPage, E2E_USERS.owner);
      await rollingStockEditorPage.changeSubjectGrant(E2E_USERS.writer.name, GRANT_LABELS.full);
      await rollingStockEditorPage.changeSubjectGrant(E2E_USERS.owner.name, GRANT_LABELS.none);
    });

    await test.step('Writer is still an owner of the rolling stock', async () => {
      await homePage.switchUser(E2E_USERS.writer);
      await rollingStockEditorPage.openRollingStockEditorAndSelectRollingStock(rollingStock.name);
      await rollingStockEditorPage.expectRollingStockPermissions(ROLLING_STOCK_PERMISSIONS.owner);
    });
  });

  /** *************** Test 12 **************** */
  test('The only owner cannot revoke its own access', async ({
    homePage,
    rollingStockEditorPage,
  }) => {
    await openRollingStockGrants(homePage, rollingStockEditorPage, E2E_USERS.owner);

    await test.step('Revoking its own access is refused', async () => {
      await rollingStockEditorPage.expectSubjectGrantChangeRefused(
        E2E_USERS.owner.name,
        GRANT_LABELS.none,
        REVOKE_LAST_OWNER_ERROR
      );
    });

    await test.step('After reload, Owner still has full access', async () => {
      await rollingStockEditorPage.openRollingStockEditorAndSelectRollingStock(rollingStock.name);
      await rollingStockEditorPage.expectRollingStockPermissions(ROLLING_STOCK_PERMISSIONS.owner);
    });
  });

  /** *************** Test 13 **************** */
  test('A WRITER can raise grants up to write, and no longer once demoted to READER', async ({
    homePage,
    rollingStockEditorPage,
  }) => {
    await openRollingStockGrants(homePage, rollingStockEditorPage, E2E_USERS.writer);

    await test.step('Writer cannot change the Owner grant nor its own, nor revoke or give full access', async () => {
      await rollingStockEditorPage.expectSubjectGrantOptions(E2E_USERS.owner.name, {
        options: [GRANT_LABELS.full],
        editable: false,
      });
      await rollingStockEditorPage.expectSubjectGrantOptions(E2E_USERS.writer.name, {
        options: [GRANT_LABELS.write],
        editable: false,
      });
      await rollingStockEditorPage.expectSubjectGrantOptions(E2E_USERS.reader.name, {
        options: [GRANT_LABELS.read, GRANT_LABELS.write],
        editable: true,
      });
      await rollingStockEditorPage.expectSubjectGrantOptions(E2E_USERS.limited.name, {
        options: SHAREABLE_GRANT_LABELS.writer,
        editable: true,
      });
      await rollingStockEditorPage.expectAddSubjectGrantOptions(SHAREABLE_GRANT_LABELS.writer);
    });

    await test.step('Writer raises Reader to write', async () => {
      await rollingStockEditorPage.changeSubjectGrant(E2E_USERS.reader.name, GRANT_LABELS.write);
    });

    await addGrants('rolling_stock', rollingStock.id, [
      { subject: E2E_USERS.writer, grant: 'READER' },
    ]);

    await test.step('Once demoted to READER, it can only raise grants up to read', async () => {
      await rollingStockEditorPage.openRollingStockEditorAndSelectRollingStock(rollingStock.name);
      await rollingStockEditorPage.expectUserGrantAndDetailsButton(GRANT_LABELS.read);
      await rollingStockEditorPage.openGrantsDetails();
      await rollingStockEditorPage.expectSubjectGrantOptions(E2E_USERS.reader.name, {
        options: [GRANT_LABELS.write],
        editable: false,
      });
      await rollingStockEditorPage.expectSubjectGrantOptions(E2E_USERS.writer.name, {
        options: [GRANT_LABELS.read],
        editable: false,
      });
      await rollingStockEditorPage.expectSubjectGrantOptions(E2E_USERS.limited.name, {
        options: SHAREABLE_GRANT_LABELS.reader,
        editable: true,
      });
      await rollingStockEditorPage.expectAddSubjectGrantOptions(SHAREABLE_GRANT_LABELS.reader);
    });
  });

  /** *************** Test 14 **************** */
  test('Access given to a group is listed as the group, not as its members', async ({
    homePage,
    rollingStockEditorPage,
  }) => {
    await openRollingStockGrants(homePage, rollingStockEditorPage, E2E_USERS.owner);
    await rollingStockEditorPage.addGrantToSubject(E2E_GROUP, GRANT_LABELS.read);
    await rollingStockEditorPage.expectGrantSubjects({
      listed: [E2E_GROUP],
      notListed: [E2E_USERS.groupMember.name],
    });
  });
});
