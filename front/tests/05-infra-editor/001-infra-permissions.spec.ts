import { ROCKET_SEARCH_INPUT } from '../02-operational-studies/itineraryModal/itinerary-modal.consts';
import { INFRA_EDITOR_URL, MAP_URL } from '../assets/constants/homepage-const';
import {
  E2E_GROUP,
  E2E_USERS,
  EDITED_SIGNAL,
  GRANT_LABELS,
  INFRA_PERMISSIONS,
  PERMISSION_DENIED_TOAST_TITLE,
  RESTRICTED_READER_TRAIN_NAME,
  SAVE_SUCCESS_TOAST_TITLE,
} from '../assets/constants/permission-const';
import { electricRollingStockName, infrastructureName } from '../assets/constants/project-const';
import test from '../page-object-fixture';
import type InfraEditorPage from '../pages/infra-editor/infra-editor-page';
import type InfraSelectorModal from '../pages/infra-editor/infra-selector-modal';
import { generateUniqueName } from '../utils';
import { deleteApiRequest } from '../utils/api-utils';
import { cloneTestInfra, deleteInfra, findInfraByName } from '../utils/infra-utils';
import { addGrants } from '../utils/permission-utils';
import { createScenarioOwnedBy } from '../utils/setup-utils';

test.describe('Infrastructure permissions', { tag: ['@infra-editor', '@permissions'] }, () => {
  let infraId: number;
  let infraName: string;
  let createdProjectIds: number[];
  // Infras cloned from the UI, whose ids are only known by their names
  let clonedInfraNames: string[];

  /**
   * What a WRITER grant allows: edit an object in the editor, then rename, lock and unlock the infra.
   * Deleting the infra must stay unavailable.
   */
  async function checkWriterAccess(
    infraEditorPage: InfraEditorPage,
    infraSelectorModal: InfraSelectorModal
  ) {
    await test.step('Edit a signal label in the editor, save it and find the new label after reload', async () => {
      await infraEditorPage.openObjectEditionForm(infraId, EDITED_SIGNAL, false);
      await infraEditorPage.saveFormInputAndReload(
        infraId,
        EDITED_SIGNAL,
        {
          label: EDITED_SIGNAL.labelInputLabel,
          value: EDITED_SIGNAL.editedLabel,
          toastTitle: SAVE_SUCCESS_TOAST_TITLE,
        },
        false
      );
      await infraEditorPage.expectFormInputValue(
        EDITED_SIGNAL.labelInputLabel,
        EDITED_SIGNAL.editedLabel
      );
    });

    await test.step('Rename, lock then unlock the infra, delete is not available', async () => {
      await infraSelectorModal.openSelectorAndCheckPermissions(
        INFRA_EDITOR_URL,
        infraName,
        INFRA_PERMISSIONS.writer
      );
      const newName = `${infraName}-renamed`;
      await infraSelectorModal.renameInfra(infraName, infraId, newName);
      infraName = newName;
      await infraSelectorModal.setInfraLocked(infraName, true);
      await infraSelectorModal.setInfraLocked(infraName, false);
    });
  }

  test.beforeEach(async () => {
    createdProjectIds = [];
    clonedInfraNames = [];
    infraName = generateUniqueName('infra-e2e');

    await test.step('Clone the e2e infra and give OWNER, WRITER, READER and RESTRICTED_READER grants on it', async () => {
      infraId = await cloneTestInfra(infraName);
      await addGrants('infra', infraId, [
        { subject: E2E_USERS.owner, grant: 'OWNER' },
        { subject: E2E_USERS.writer, grant: 'WRITER' },
        { subject: E2E_USERS.reader, grant: 'READER' },
        { subject: E2E_USERS.limited, grant: 'RESTRICTED_READER' },
      ]);
    });
  });

  test.afterEach(async ({ page }) => {
    // Close the page first, so that it does not keep requesting the resources being deleted
    await page.close();
    // Scenarios reference the infra, so the projects are deleted first
    await Promise.all(createdProjectIds.map((id) => deleteApiRequest(`/api/projects/${id}`)));
    const clonedInfras = await Promise.all(clonedInfraNames.map(findInfraByName));
    const clonedInfraIds = clonedInfras.flatMap((infra) => (infra ? [infra.id] : []));
    await Promise.all([infraId, ...clonedInfraIds].map(deleteInfra));
  });

  /** *************** Test 1 **************** */
  test('A user without any grant on an infra does not find it and cannot open it in the editor', async ({
    homePage,
    infraSelectorModal,
    infraEditorPage,
  }) => {
    await homePage.impersonateUser(E2E_USERS.stranger);

    await test.step('Infra selector lists the e2e infra but not the infra without grant', async () => {
      await infraSelectorModal.openInfraSelector(INFRA_EDITOR_URL);
      await infraSelectorModal.searchInfraAndCheckResults('', {
        listed: [infrastructureName],
        notListed: [infraName],
      });
    });

    await test.step('Opening the infra in the editor by its URL leads to the access denied page', async () => {
      await infraEditorPage.goToEditor(infraId);
      await homePage.expectAccessDeniedPage();
    });
  });

  /** *************** Test 2 **************** */
  test('A RESTRICTED_READER grant only shows the infra grants and is enough to simulate a train on it', async ({
    homePage,
    infraSelectorModal,
    scenarioTimetableSection,
    itineraryModalPage,
    opSimulationResultPage,
  }) => {
    const { project, scenarioUrl } = await createScenarioOwnedBy(
      E2E_USERS.limited,
      generateUniqueName('project-infra-permissions'),
      infraId
    );
    createdProjectIds.push(project.id);

    await homePage.impersonateUser(E2E_USERS.limited);

    await test.step('Limited can see the grant details, but cannot export, clone, rename, lock or delete', async () => {
      await infraSelectorModal.openSelectorAndCheckPermissions(
        INFRA_EDITOR_URL,
        infraName,
        INFRA_PERMISSIONS.restrictedReader
      );
    });

    await test.step('Limited sets a path and adds a train in a scenario using the infra', async () => {
      await scenarioTimetableSection.goToScenarioAndOpenItineraryModal(scenarioUrl, infraId);
      await itineraryModalPage.createTrainWithRocketSearch({
        rollingStockName: electricRollingStockName,
        trainName: RESTRICTED_READER_TRAIN_NAME,
        rocketSearchInput: ROCKET_SEARCH_INPUT,
      });
    });

    await test.step('Check the new train is valid and its simulation results are displayed', async () => {
      await scenarioTimetableSection.verifyUniqueTrainIsValid();
      await scenarioTimetableSection.selectUniqueTrainModel();
      await opSimulationResultPage.verifySimulationResultsVisibility();
    });
  });

  /** *************** Test 3 **************** */
  test('A READER grant shows the infra content but does not allow modifying it', async ({
    homePage,
    infraSelectorModal,
    infraEditorPage,
  }) => {
    await homePage.impersonateUser(E2E_USERS.reader);

    await test.step('Reader can export and clone the infra, but cannot rename, lock or delete it', async () => {
      await infraSelectorModal.openSelectorAndCheckPermissions(
        INFRA_EDITOR_URL,
        infraName,
        INFRA_PERMISSIONS.reader
      );
    });

    await test.step('Reader selects the infra in the map viewer', async () => {
      await infraSelectorModal.openInfraSelector(MAP_URL);
      await infraSelectorModal.selectInfra(infraName);
    });

    await test.step('Reader opens a signal in the read only editor, saving a change is refused', async () => {
      await infraEditorPage.openObjectEditionForm(infraId, EDITED_SIGNAL, true);
      await infraEditorPage.expectFormInputValue(
        EDITED_SIGNAL.labelInputLabel,
        EDITED_SIGNAL.initialLabel
      );
      await infraEditorPage.saveFormInputAndReload(
        infraId,
        EDITED_SIGNAL,
        {
          label: EDITED_SIGNAL.labelInputLabel,
          value: EDITED_SIGNAL.editedLabel,
          toastTitle: PERMISSION_DENIED_TOAST_TITLE,
        },
        true
      );
      await infraEditorPage.expectFormInputValue(
        EDITED_SIGNAL.labelInputLabel,
        EDITED_SIGNAL.initialLabel
      );
    });
  });

  /** *************** Test 4 **************** */
  test('A READER grant allows exporting the infra and cloning it into an infra the reader owns', async ({
    homePage,
    infraSelectorModal,
  }) => {
    await homePage.impersonateUser(E2E_USERS.reader);
    await infraSelectorModal.openSelectorAndCheckPermissions(
      INFRA_EDITOR_URL,
      infraName,
      INFRA_PERMISSIONS.reader
    );

    await test.step('Reader exports the infra as a railjson file', async () => {
      await infraSelectorModal.exportInfraAndCheckDownload(infraName, infraId);
    });

    await test.step('Reader clones the infra and has full access on the clone', async () => {
      clonedInfraNames.push(`${infraName}_copy`);
      await infraSelectorModal.cloneInfraAndCheckGrant(infraName, GRANT_LABELS.full);
    });
  });

  /** *************** Test 5 **************** */
  test('A WRITER grant allows editing, renaming and locking the infra but not deleting it', async ({
    homePage,
    infraSelectorModal,
    infraEditorPage,
  }) => {
    await homePage.impersonateUser(E2E_USERS.writer);
    await checkWriterAccess(infraEditorPage, infraSelectorModal);
  });

  /** *************** Test 6 **************** */
  test('An OWNER grant allows deleting the infra, which then disappears for other users', async ({
    homePage,
    infraSelectorModal,
  }) => {
    await test.step('Owner has every permission and deletes the infra', async () => {
      await homePage.impersonateUser(E2E_USERS.owner);
      await infraSelectorModal.openSelectorAndCheckPermissions(
        INFRA_EDITOR_URL,
        infraName,
        INFRA_PERMISSIONS.owner
      );
      await infraSelectorModal.deleteInfra(infraName);
      // The open selector modal covers the stop impersonation button
      await homePage.goToHomePage();
      await homePage.stopImpersonation();
    });

    await test.step('Reader no longer finds the deleted infra', async () => {
      await homePage.impersonateUser(E2E_USERS.reader);
      await infraSelectorModal.openInfraSelector(INFRA_EDITOR_URL);
      await infraSelectorModal.searchInfraAndCheckResults('', {
        listed: [infrastructureName],
        notListed: [infraName],
      });
    });
  });

  /** *************** Test 7 **************** */
  test('A WRITER grant given to its group gives write access to a group member', async ({
    homePage,
    infraSelectorModal,
    infraEditorPage,
  }) => {
    await addGrants('infra', infraId, [{ subject: E2E_GROUP, grant: 'WRITER' }]);
    await homePage.impersonateUser(E2E_USERS.groupMember);
    await checkWriterAccess(infraEditorPage, infraSelectorModal);
  });

  /** *************** Test 8 **************** */
  test('A group member gets the highest of its direct grant and its group grant', async ({
    homePage,
    infraSelectorModal,
    infraEditorPage,
  }) => {
    await homePage.impersonateUser(E2E_USERS.groupMember);

    await test.step('With a direct READER grant only, the group member has read access', async () => {
      await addGrants('infra', infraId, [{ subject: E2E_USERS.groupMember, grant: 'READER' }]);
      await infraSelectorModal.openSelectorAndCheckPermissions(
        INFRA_EDITOR_URL,
        infraName,
        INFRA_PERMISSIONS.reader
      );
    });

    await test.step('Adding a WRITER grant to its group raises the group member to write access', async () => {
      await addGrants('infra', infraId, [{ subject: E2E_GROUP, grant: 'WRITER' }]);
      await checkWriterAccess(infraEditorPage, infraSelectorModal);
    });
  });
});
