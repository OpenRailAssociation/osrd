import type { RollingStock, TrainSchedule } from 'common/api/osrdEditoastApi';

import {
  E2E_GROUP,
  E2E_USERS,
  GRANT_LABELS,
  PROJECT_MEMBER_TRAIN_NAME,
  REVOKE_LAST_OWNER_ERROR,
  UNAUTHORIZED_ROLLING_STOCK_REASON,
} from '../../assets/constants/permission-const';
import { electricRollingStockName } from '../../assets/constants/project-const';
import { SCENARIO_DATA, SCENARIO_URLS } from '../../assets/operation-studies/scenario-const';
import {
  STUDY_DATA,
  STUDY_TRANSLATIONS,
  STUDY_URLS,
} from '../../assets/operation-studies/study-const';
import test from '../../page-object-fixture';
import type ProjectPage from '../../pages/operational-studies/project-page';
import type ScenarioPage from '../../pages/operational-studies/scenario-page';
import type StudyPage from '../../pages/operational-studies/study-page';
import { generateUniqueName } from '../../utils';
import { postApiRequest } from '../../utils/api-utils';
import { DATE_OFFSET, formatDateToDayMonthYear, getISODate } from '../../utils/date-utils';
import { readJsonFile } from '../../utils/file-utils';
import {
  cloneTestInfra,
  deleteInfra,
  getInfra,
  waitForInfraStateToBeCached,
} from '../../utils/infra-utils';
import { addGrants, revokeAdminGrant } from '../../utils/permission-utils';
import { forceDeleteRollingStock } from '../../utils/rolling-stock-utils';
import createScenario from '../../utils/scenario';
import sendTrains from '../../utils/send-trains';
import { createProject, createStudy } from '../../utils/setup-utils';
import { deleteProjectById } from '../../utils/teardown-utils';
import type { StudyDetails } from '../../utils/types';
import { ROCKET_SEARCH_INPUT } from '../itineraryModal/itinerary-modal.consts';

const trains: TrainSchedule[] = readJsonFile('./tests/assets/trains/trains.json');
const ALLOWED_ROLLING_STOCK_TRAIN = trains[8];
const FORBIDDEN_ROLLING_STOCK_TRAIN = trains[13];
const rollingStockJson = readJsonFile<object>(
  './tests/assets/rolling-stock/fast_rolling_stock.json'
);

const buildStudyDetails = (name: string): StudyDetails => {
  const todayISO = getISODate(DATE_OFFSET.TODAY);
  return {
    ...STUDY_DATA,
    name,
    type: STUDY_TRANSLATIONS.type.flowRate,
    status: STUDY_TRANSLATIONS.status.started,
    startDate: todayISO,
    expectedEndDate: todayISO,
    endDate: todayISO,
  };
};

test.describe(
  'Project, study and scenario permissions',
  { tag: ['@op', '@project', '@permissions'] },
  () => {
    let infraId: number;
    let projectId: number;
    let projectName: string;
    let studyId: number;
    let studyName: string;
    let scenarioName: string;
    let trainScheduleSetId: number;
    let projectUrl: string;
    let studyUrl: string;
    let scenarioUrl: string;
    let clonedInfraIds: number[];
    let createdProjectIds: number[];
    let createdRollingStockIds: number[];

    async function openScenarioFromProjectList(
      projectPage: ProjectPage,
      studyPage: StudyPage,
      scenarioPage: ScenarioPage
    ) {
      await projectPage.openProjectListAndCheckProjects({ listed: [projectName] });
      await projectPage.openProjectByName(projectName);
      await studyPage.openStudyByName(studyName);
      await scenarioPage.openScenarioByName(scenarioName);
      await scenarioPage.validateScenarioData({
        name: scenarioName,
        description: SCENARIO_DATA.description,
      });
    }

    const giveFullAccessToProjectMember = (ids: number | number[]) =>
      addGrants('project', ids, [{ subject: E2E_USERS.projectMember, grant: 'OWNER' }]);

    async function createKeptProjectAndGiveAccessToProjectMember(): Promise<string> {
      const keptProjectName = generateUniqueName('project-permissions-kept');
      const keptProjectId = (await createProject(keptProjectName)).id;
      createdProjectIds.push(keptProjectId);
      await giveFullAccessToProjectMember([projectId, keptProjectId]);
      return keptProjectName;
    }

    test.beforeAll(async () => {
      infraId = (await getInfra()).id;
    });

    test.beforeEach(async () => {
      clonedInfraIds = [];
      createdProjectIds = [];
      createdRollingStockIds = [];
      projectName = generateUniqueName('project-permissions');
      studyName = generateUniqueName('study-permissions');
      scenarioName = generateUniqueName('scenario-permissions');

      await test.step('Create a project, a study and a scenario, and give full access to Project Owner', async () => {
        projectId = (await createProject(projectName)).id;
        createdProjectIds.push(projectId);
        studyId = (await createStudy(projectId, studyName)).id;
        const { scenario, trainScheduleSet } = await createScenario(
          scenarioName,
          projectId,
          studyId,
          infraId
        );
        trainScheduleSetId = trainScheduleSet.id;
        await addGrants('project', projectId, [
          { subject: E2E_USERS.projectOwner, grant: 'OWNER' },
        ]);
        projectUrl = STUDY_URLS.project(projectId);
        studyUrl = STUDY_URLS.study(projectId, studyId);
        scenarioUrl = SCENARIO_URLS.scenario(projectId, studyId, scenario.id);
      });
    });

    test.afterEach(async ({ page }) => {
      await page.close();
      await Promise.all(createdProjectIds.map(deleteProjectById));
      await Promise.all([
        ...clonedInfraIds.map((id) => deleteInfra(id)),
        ...createdRollingStockIds.map(forceDeleteRollingStock),
      ]);
    });

    /** *************** Test 1 **************** */
    test('A project member given full access by the owner can work in the project, study and scenario', async ({
      page,
      homePage,
      projectPage,
      studyPage,
      scenarioPage,
      scenarioTimetableSection,
      itineraryModalPage,
    }) => {
      const editedStudyName = `${studyName} (updated)`;
      const createdStudyName = generateUniqueName('study-permissions-created');

      await test.step('Project Owner gives full access to Project Member', async () => {
        await homePage.impersonateUser(E2E_USERS.projectOwner);
        await page.goto(projectUrl);
        await projectPage.expectUserGrantAndDetailsButton(GRANT_LABELS.full);
        await projectPage.openGrantsDetails();
        await projectPage.addGrantToSubject(E2E_USERS.projectMember.name, GRANT_LABELS.full);
      });

      await test.step('Project Member opens the project, the study and the scenario', async () => {
        await homePage.switchUser(E2E_USERS.projectMember);
        await openScenarioFromProjectList(projectPage, studyPage, scenarioPage);
      });

      await test.step('Project Member adds a train to the scenario', async () => {
        await waitForInfraStateToBeCached(infraId);
        await scenarioTimetableSection.openItineraryModal();
        await itineraryModalPage.createTrainWithRocketSearch({
          rollingStockName: electricRollingStockName,
          trainName: PROJECT_MEMBER_TRAIN_NAME,
          rocketSearchInput: ROCKET_SEARCH_INPUT,
        });
        await scenarioTimetableSection.verifyTrainIsValidByName(PROJECT_MEMBER_TRAIN_NAME);
      });

      await test.step('Project Member edits the study', async () => {
        const editedStudyDetails = buildStudyDetails(editedStudyName);
        const expectedDate = formatDateToDayMonthYear(editedStudyDetails.startDate);
        await page.goto(studyUrl);
        await studyPage.updateStudy(editedStudyDetails);
        await studyPage.validateStudyData({
          ...editedStudyDetails,
          startDate: expectedDate,
          expectedEndDate: expectedDate,
          endDate: expectedDate,
        });
      });

      await test.step('Project Member creates a study in the project', async () => {
        await page.goto(projectUrl);
        await studyPage.createStudy(buildStudyDetails(createdStudyName));
      });

      await test.step('Project Owner sees the edited and the created studies', async () => {
        await homePage.switchUser(E2E_USERS.projectOwner);
        await page.goto(projectUrl);
        await studyPage.verifyStudyVisibility(editedStudyName);
        await studyPage.verifyStudyVisibility(createdStudyName);
      });
    });

    /** *************** Test 2 **************** */
    test('A project outsider is denied access to the project, study and scenario URLs', async ({
      page,
      homePage,
    }) => {
      await homePage.impersonateUser(E2E_USERS.projectOutsider);

      for (const [level, url] of [
        ['project', projectUrl],
        ['study', studyUrl],
        ['scenario', scenarioUrl],
      ]) {
        await test.step(`Opening the ${level} URL leads to the access denied page`, async () => {
          await page.goto(url);
          await homePage.expectAccessDeniedPage();
        });
      }
    });

    /** *************** Test 3 **************** */
    test('A project outsider neither sees nor finds the project by name', async ({
      homePage,
      projectPage,
    }) => {
      const outsiderMatchingProjectName = `${projectName}-outsider`;
      const outsiderNonMatchingProjectName = generateUniqueName('outsider-non-matching-project');

      await test.step('Create a matching and a non-matching project only Project Outsider has access to', async () => {
        const outsiderProjectIds = await Promise.all(
          [outsiderMatchingProjectName, outsiderNonMatchingProjectName].map(
            async (name) => (await createProject(name)).id
          )
        );
        createdProjectIds.push(...outsiderProjectIds);
        await addGrants('project', outsiderProjectIds, [
          { subject: E2E_USERS.projectOutsider, grant: 'OWNER' },
        ]);
      });

      await homePage.impersonateUser(E2E_USERS.projectOutsider);

      await test.step('Project Outsider does not see the project in the project list', async () => {
        await projectPage.openProjectListAndCheckProjects({
          listed: [outsiderMatchingProjectName, outsiderNonMatchingProjectName],
          notListed: [projectName],
        });
      });

      await test.step('Project Outsider does not find the project by searching the project list', async () => {
        await projectPage.searchProjectsAndCheckResults(projectName, {
          listed: [outsiderMatchingProjectName],
          notListed: [outsiderNonMatchingProjectName, projectName],
        });
      });
    });

    /** *************** Test 4 **************** */
    test('A project member finds the project, the study and the scenario by name', async ({
      page,
      homePage,
      projectPage,
      studyPage,
    }) => {
      const nonMatchingProjectName = generateUniqueName('non-matching-project');
      const nonMatchingStudyName = generateUniqueName('non-matching-study');
      const nonMatchingScenarioName = generateUniqueName('non-matching-scenario');
      const noAccessMatchingProjectName = `${projectName}-no-access`;

      await test.step('Create a non-matching project, study and scenario, and give access to Project Member', async () => {
        const nonMatchingProjectId = (await createProject(nonMatchingProjectName)).id;
        createdProjectIds.push(nonMatchingProjectId);
        await createStudy(projectId, nonMatchingStudyName);
        await createScenario(nonMatchingScenarioName, projectId, studyId, infraId);
        await giveFullAccessToProjectMember([projectId, nonMatchingProjectId]);
      });

      await test.step('Create a matching project Project Member has no access to', async () => {
        createdProjectIds.push((await createProject(noAccessMatchingProjectName)).id);
      });

      await homePage.impersonateUser(E2E_USERS.projectMember);

      await test.step('Project Member finds the project in the project list', async () => {
        await projectPage.openProjectListAndCheckProjects({
          listed: [projectName, nonMatchingProjectName],
          notListed: [noAccessMatchingProjectName],
        });
        await projectPage.searchProjectsAndCheckResults(projectName, {
          listed: [projectName],
          notListed: [nonMatchingProjectName, noAccessMatchingProjectName],
        });
      });

      await test.step('Project Member finds the study in the project', async () => {
        await page.goto(projectUrl);
        await projectPage.searchStudiesAndCheckResults(studyName, {
          listed: [studyName],
          notListed: [nonMatchingStudyName],
        });
      });

      await test.step('Project Member finds the scenario in the study', async () => {
        await page.goto(studyUrl);
        await studyPage.searchScenariosAndCheckResults(scenarioName, {
          listed: [scenarioName],
          notListed: [nonMatchingScenarioName],
        });
      });
    });

    /** *************** Test 5 **************** */
    test('A project member can delete the project', async ({ page, homePage, projectPage }) => {
      const keptProjectName = await createKeptProjectAndGiveAccessToProjectMember();
      await homePage.impersonateUser(E2E_USERS.projectMember);

      await test.step('Project Member deletes the project', async () => {
        await page.goto(projectUrl);
        await projectPage.deleteProject(projectName);
      });

      await test.step('The project is no longer listed, the other one still is', async () => {
        await projectPage.openProjectListAndCheckProjects({
          listed: [keptProjectName],
          notListed: [projectName],
        });
      });
    });

    /** *************** Test 6 **************** */
    test('A Stdcm only user given access to the project is denied the project page', async ({
      page,
      homePage,
    }) => {
      await addGrants('project', projectId, [{ subject: E2E_USERS.stdcmOnly, grant: 'OWNER' }]);
      await homePage.impersonateUser(E2E_USERS.stdcmOnly);
      await page.goto(projectUrl);
      await homePage.expectAccessDeniedPage();
    });

    /** *************** Test 7 **************** */
    test('A group member sees the project, study and scenario when its group is given access', async ({
      homePage,
      projectPage,
      studyPage,
      scenarioPage,
    }) => {
      await addGrants('project', projectId, [{ subject: E2E_GROUP, grant: 'OWNER' }]);
      await homePage.impersonateUser(E2E_USERS.groupMember);
      await openScenarioFromProjectList(projectPage, studyPage, scenarioPage);
    });

    /** *************** Test 8 **************** */
    test('A project member without access to the scenario infra is denied the scenario', async ({
      page,
      homePage,
      studyPage,
      scenarioPage,
    }) => {
      const deniedScenarioName = generateUniqueName('scenario-denied-infra');
      let deniedScenarioUrl = '';

      await test.step('Create a scenario on an infra Project Member has no grant on', async () => {
        const clonedInfraId = await cloneTestInfra(generateUniqueName('infra-e2e'));
        clonedInfraIds.push(clonedInfraId);
        const { scenario } = await createScenario(
          deniedScenarioName,
          projectId,
          studyId,
          clonedInfraId
        );
        deniedScenarioUrl = SCENARIO_URLS.scenario(projectId, studyId, scenario.id);
        await giveFullAccessToProjectMember(projectId);
      });

      await homePage.impersonateUser(E2E_USERS.projectMember);

      await test.step('Opening the scenario URL leads to the access denied page', async () => {
        await page.goto(deniedScenarioUrl);
        await homePage.expectAccessDeniedPage();
      });

      await test.step('Opening the scenario from the study leads to the access denied page', async () => {
        await page.goto(studyUrl);
        await scenarioPage.openScenarioByName(deniedScenarioName);
        await studyPage.expectAccessDeniedPage();
      });
    });

    /** *************** Test 9 **************** */
    test('A train using a rolling stock the project member has no grant on is not computed', async ({
      page,
      homePage,
      scenarioTimetableSection,
    }) => {
      await test.step('Add a train with an allowed rolling stock and one with a new rolling stock', async () => {
        const forbiddenRollingStock: RollingStock = await postApiRequest('/api/rolling_stock', {
          ...rollingStockJson,
          name: generateUniqueName('RS-e2e'),
        });
        createdRollingStockIds.push(forbiddenRollingStock.id);
        await sendTrains(trainScheduleSetId, [
          ALLOWED_ROLLING_STOCK_TRAIN,
          { ...FORBIDDEN_ROLLING_STOCK_TRAIN, rolling_stock_name: forbiddenRollingStock.name },
        ]);
        await giveFullAccessToProjectMember(projectId);
      });

      await homePage.impersonateUser(E2E_USERS.projectMember);

      await test.step('Project Member opens the scenario', async () => {
        await page.goto(scenarioUrl);
        await waitForInfraStateToBeCached(infraId);
      });

      await test.step('The train with the forbidden rolling stock is not computed, the other one is', async () => {
        await scenarioTimetableSection.verifyTrainIsInvalidByName(
          FORBIDDEN_ROLLING_STOCK_TRAIN.train_name,
          UNAUTHORIZED_ROLLING_STOCK_REASON
        );
        await scenarioTimetableSection.verifyTrainIsValidByName(
          ALLOWED_ROLLING_STOCK_TRAIN.train_name
        );
      });
    });

    /** *************** Test 10 **************** */
    test('A project owner revokes another owner, but not itself once it is the last owner', async ({
      page,
      homePage,
      projectPage,
    }) => {
      let keptProjectName = '';

      await test.step('Make Project Owner and Project Member the only owners of the project', async () => {
        keptProjectName = await createKeptProjectAndGiveAccessToProjectMember();
        await revokeAdminGrant('project', projectId);
      });

      await test.step('Project Owner revokes Project Member', async () => {
        await homePage.impersonateUser(E2E_USERS.projectOwner);
        await page.goto(projectUrl);
        await projectPage.openGrantsDetails();
        await projectPage.changeSubjectGrant(E2E_USERS.projectMember.name, GRANT_LABELS.none);
      });

      await test.step('Project Owner, now the last owner, cannot revoke its own access', async () => {
        await projectPage.expectSubjectGrantChangeRefused(
          E2E_USERS.projectOwner.name,
          GRANT_LABELS.none,
          REVOKE_LAST_OWNER_ERROR
        );
        await page.goto(projectUrl);
        await projectPage.expectUserGrantAndDetailsButton(GRANT_LABELS.full);
      });

      await test.step('Project Member no longer sees the project', async () => {
        await homePage.switchUser(E2E_USERS.projectMember);
        await projectPage.openProjectListAndCheckProjects({
          listed: [keptProjectName],
          notListed: [projectName],
        });
      });
    });

    /** *************** Test 11 **************** */
    test('An admin revokes a project member, who then no longer sees the project', async ({
      page,
      homePage,
      projectPage,
    }) => {
      const keptProjectName = await createKeptProjectAndGiveAccessToProjectMember();

      await test.step('Admin revokes Project Member', async () => {
        await page.goto(projectUrl);
        await projectPage.openGrantsDetails();
        await projectPage.changeSubjectGrant(E2E_USERS.projectMember.name, GRANT_LABELS.none);
      });

      await test.step('Project Member no longer sees the project', async () => {
        await homePage.impersonateUser(E2E_USERS.projectMember);
        await projectPage.openProjectListAndCheckProjects({
          listed: [keptProjectName],
          notListed: [projectName],
        });
      });
    });
  }
);
