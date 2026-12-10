import { expect, type Locator, type Page } from '@playwright/test';

import { PROJECT_URLS } from '../../assets/operation-studies/project-const';
import { expectListedItems, type ExpectedListing } from '../../utils';
import { cleanText } from '../../utils/data-normalizer';
import type { ProjectDetails } from '../../utils/types';
import HomePage from '../home-page';

class ProjectPage extends HomePage {
  private readonly projectNameLabel: Locator;
  private readonly updateProjectButton: Locator;
  private readonly projectDescriptionLabel: Locator;
  private readonly projectObjectivesLabel: Locator;
  private readonly projectFinancialInfoLabel: Locator;
  private readonly projectFinancialAmountLabel: Locator;
  private readonly projectTagsLabel: Locator;
  private readonly addProjectButton: Locator;
  private readonly projectNameInput: Locator;
  private readonly projectDescriptionInput: Locator;
  private readonly projectObjectiveInput: Locator;
  private readonly projectFunderInput: Locator;
  private readonly projectBudgetInput: Locator;
  private readonly updateConfirmButton: Locator;
  private readonly projectDeleteButton: Locator;
  private readonly createProjectButton: Locator;
  private readonly projectConfirmDeleteButton: Locator;
  private readonly projectsFilterInput: Locator;
  private readonly studiesFilterInput: Locator;
  private readonly studyByName: (studyName: string) => Locator;

  constructor(page: Page) {
    super(page);
    this.projectNameLabel = page.getByTestId('project-name');
    this.updateProjectButton = page.getByTestId('project-update-button');
    this.projectDescriptionLabel = page.getByTestId('project-description');
    this.projectObjectivesLabel = page.getByTestId('project-objectives');
    this.projectFinancialAmountLabel = page.getByTestId('project-financial-amount');
    this.projectFinancialInfoLabel = page.getByTestId('project-financials-infos');
    this.projectTagsLabel = page.getByTestId('project-tags');
    this.createProjectButton = page.getByTestId('create-project');
    this.addProjectButton = page.getByTestId('add-project');
    this.projectNameInput = page.getByTestId('projectInputName-input');
    this.projectDescriptionInput = page.getByTestId('projectDescription-input');
    this.projectObjectiveInput = page.getByTestId('projectObjectives-input');
    this.projectFunderInput = page.getByTestId('projectInputFunders-input');
    this.projectBudgetInput = page.getByTestId('projectInputBudget-input');
    this.updateConfirmButton = page.getByTestId('update-project');
    this.projectDeleteButton = page.getByTestId('delete-project');
    this.projectConfirmDeleteButton = page.getByTestId('confirm-delete-button');
    this.projectsFilterInput = page.getByTestId('projects-filter-input');
    this.studiesFilterInput = page.getByTestId('studies-filter-input');
    this.studyByName = (studyName) => page.getByTestId(studyName);
  }

  private getProjectByName(name: string): Locator {
    return this.page.getByTestId(name);
  }

  private async fillProjectDetails(details: ProjectDetails) {
    const { name, description, objectives, funders, budget, tags } = details;

    await this.projectNameInput.fill(name);
    await this.projectDescriptionInput.fill(description);
    await this.projectObjectiveInput.fill(objectives);
    await this.projectFunderInput.fill(funders);
    await this.projectBudgetInput.fill(budget);

    for (const tag of tags) {
      await this.setTag(tag);
    }
  }

  private async validateObjectives(expectedObjectives: string) {
    await expect
      .poll(async () => cleanText(await this.projectObjectivesLabel.textContent()))
      .toContain(cleanText(expectedObjectives));
  }

  async openProjectListAndCheckItIsDisplayed() {
    await this.page.goto(PROJECT_URLS.list);
    await expect(this.page).toHaveURL(PROJECT_URLS.list);
    await expect(this.addProjectButton).toBeVisible();
  }

  async openProjectListAndCheckProjects(listing: ExpectedListing) {
    await this.page.goto(PROJECT_URLS.list);
    await expectListedItems((name) => this.getProjectByName(name), listing);
  }

  async searchProjectsAndCheckResults(query: string, listing: ExpectedListing) {
    await this.searchAndCheckResults(
      this.projectsFilterInput,
      query,
      (name) => this.getProjectByName(name),
      listing
    );
  }

  async searchStudiesAndCheckResults(query: string, listing: ExpectedListing) {
    await this.searchAndCheckResults(this.studiesFilterInput, query, this.studyByName, listing);
  }

  async createProject(details: ProjectDetails) {
    await this.waitForSpinnerToDisappear();
    await expect(this.addProjectButton).toBeVisible();
    await this.addProjectButton.click();
    await this.fillProjectDetails(details);
    await this.createProjectButton.click();
    await this.page.waitForURL(PROJECT_URLS.detail);
  }

  async updateProject(details: ProjectDetails) {
    await this.waitForSpinnerToDisappear();
    await expect(this.updateProjectButton).toBeVisible();
    await this.updateProjectButton.click();
    await this.fillProjectDetails(details);
    await this.updateConfirmButton.click();
    await this.page.waitForURL(PROJECT_URLS.detail);
  }

  async validateProjectData(details: ProjectDetails) {
    const { name, description, objectives, funders, budget, tags } = details;

    await expect(this.projectNameLabel).toContainText(name);
    await expect(this.projectDescriptionLabel).toContainText(description);
    await expect(this.projectFinancialInfoLabel).toContainText(funders);
    await expect(this.projectTagsLabel).toContainText(tags.join(''));
    await this.validateObjectives(objectives);
    await this.validateNumericBudget(this.projectFinancialAmountLabel, budget);
  }

  async openProjectByName(projectName: string) {
    const project = this.getProjectByName(projectName);
    await expect(project).toBeVisible();
    await project.scrollIntoViewIfNeeded();
    await project.click();
  }

  async deleteProject(name: string) {
    await this.waitForSpinnerToDisappear();
    await expect(this.updateProjectButton).toBeVisible();
    await this.updateProjectButton.click();
    await expect(this.projectDeleteButton).toBeVisible();
    await this.projectDeleteButton.click();
    await expect(this.projectConfirmDeleteButton).toBeVisible();
    await this.projectConfirmDeleteButton.click();
    await expect(this.projectConfirmDeleteButton).not.toBeVisible();
    await expect(this.getProjectByName(name)).not.toBeVisible();
  }
}

export default ProjectPage;
