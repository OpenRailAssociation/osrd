import { expect, type Locator, type Page } from '@playwright/test';

import { HOME_URLS } from '../assets/constants/homepage-const';
import { getUserGrantText } from '../assets/constants/permission-const';
import { logger } from '../logging-fixture';
import {
  expectListedItems,
  type ExpectedListing,
  filterItemsByName,
  waitForApiResponse,
} from '../utils';

class CommonPage {
  readonly page: Page;
  readonly toastContainer: Locator;
  private readonly toastTitle: Locator;
  private readonly tagField: Locator;
  private readonly closeToastButton: Locator;
  private readonly navigationToHomeButton: Locator;
  private readonly navigationBackButton: Locator;
  private readonly loader: Locator;
  private readonly spinner: Locator;
  private readonly error403: Locator;
  private readonly userGrant: (scope: Page | Locator) => Locator;
  private readonly grantDetailsButton: (scope: Page | Locator) => Locator;
  private readonly addGrantSubjectButton: (scope: Page | Locator) => Locator;
  private readonly grantSubjectSearchInput: (scope: Page | Locator) => Locator;
  private readonly grantSubjectSearchItem: (scope: Page | Locator, subjectName: string) => Locator;
  private readonly addGrantSubjectGrantSelect: (scope: Page | Locator) => Locator;
  private readonly addGrantSubjectSubmitButton: (scope: Page | Locator) => Locator;
  private readonly grantSubject: (scope: Page | Locator, subjectName: string) => Locator;
  private readonly grantSubjectGrantSelect: (scope: Page | Locator, subjectName: string) => Locator;
  private readonly grantSubjectError: (scope: Page | Locator, subjectName: string) => Locator;
  protected readonly uploadFileDropzone: Locator;
  protected readonly uploadFileSubmitButton: Locator;

  constructor(page: Page) {
    this.page = page;
    this.toastContainer = page.getByTestId('toast-SNCF');
    this.toastTitle = this.toastContainer.getByTestId('toast-SNCF-title');
    this.tagField = page.getByTestId('chips-input');
    this.closeToastButton = page.getByTestId('close-toast-button');
    this.navigationToHomeButton = page.getByTestId('navigation-to-home-button');
    this.navigationBackButton = page.getByTestId('navigation-back-button');
    this.loader = page.getByTestId('loader');
    this.spinner = page.getByTestId('spinner');
    this.error403 = page.getByTestId('error-403');
    this.userGrant = (scope) => scope.getByTestId('grant-manager-user-grant');
    this.grantDetailsButton = (scope) => scope.getByTestId('grant-manager-details-button');
    this.addGrantSubjectButton = (scope) => scope.getByTestId('grant-manager-add-subject-button');
    this.grantSubjectSearchInput = (scope) => scope.getByTestId('add-subject-combobox-input');
    this.grantSubjectSearchItem = (scope, subjectName) =>
      filterItemsByName(scope.getByTestId('grant-manager-subject-search-item'), subjectName);
    this.addGrantSubjectGrantSelect = (scope) =>
      scope.getByTestId('grant-manager-add-subject-grant-select');
    this.addGrantSubjectSubmitButton = (scope) =>
      scope.getByTestId('grant-manager-add-subject-submit');
    this.grantSubject = (scope, subjectName) =>
      scope.getByTestId('grant-manager-subject').filter({
        has: filterItemsByName(scope.getByTestId('grant-manager-subject-name'), subjectName),
      });
    this.grantSubjectGrantSelect = (scope, subjectName) =>
      this.grantSubject(scope, subjectName).getByTestId('grant-manager-subject-grant-select');
    this.grantSubjectError = (scope, subjectName) =>
      this.grantSubject(scope, subjectName).getByTestId('grant-manager-subject-error');
    this.uploadFileDropzone = page.getByTestId('upload-file-modal-dropzone');
    this.uploadFileSubmitButton = page.getByTestId('upload-file-modal-download-button');
  }

  // Set the tag of project, study or scenario
  async setTag(tag: string): Promise<void> {
    await expect(this.tagField).toBeVisible();
    await this.tagField.fill(tag);
    await this.tagField.press('Enter');
  }

  async expectToastTitle(expectedText: string | RegExp): Promise<void> {
    await expect(this.toastTitle.filter({ hasText: expectedText }).first()).toBeVisible();
  }

  async checkToastHasBeenLaunched(translation: string) {
    await this.expectToastTitle(translation);
    await this.closeToastNotification();
  }

  // Close all visible toast notifications safely
  async closeToastNotification(): Promise<void> {
    const closeToastElements = await this.closeToastButton.all();
    await Promise.all(
      closeToastElements.map(async (closeToastElement) => {
        try {
          if (await closeToastElement.isVisible()) {
            await closeToastElement.click();
          }
        } catch {
          logger.warn('Toast disappeared before it could be clicked');
        }
      })
    );
  }

  async expectResourceNotFoundPage() {
    await expect(this.navigationToHomeButton).toBeVisible();
    await expect(this.navigationBackButton).toBeVisible();
  }

  async expectAccessDeniedPage() {
    await expect(this.page).toHaveURL(HOME_URLS.error403);
    await expect(this.error403).toBeVisible();
  }

  async expectUserGrantAndDetailsButton(grantLabel: string, scope: Page | Locator = this.page) {
    await expect(this.userGrant(scope)).toHaveText(getUserGrantText(grantLabel));
    await expect(this.grantDetailsButton(scope)).toBeVisible();
  }

  async openGrantsDetails(scope: Page | Locator = this.page) {
    await this.grantDetailsButton(scope).click();
    await expect(this.addGrantSubjectButton(scope)).toBeVisible();
  }

  async addGrantToSubject(
    subjectName: string,
    grantLabel: string,
    scope: Page | Locator = this.page
  ) {
    await this.addGrantSubjectButton(scope).click();
    await this.grantSubjectSearchInput(scope).fill(subjectName);
    await this.grantSubjectSearchItem(scope, subjectName).click();
    const [grantValue] = await this.addGrantSubjectGrantSelect(scope).selectOption({
      label: grantLabel,
    });
    await this.addGrantSubjectSubmitButton(scope).click();
    await expect(this.grantSubjectGrantSelect(scope, subjectName)).toHaveValue(grantValue);
  }

  async changeSubjectGrant(
    subjectName: string,
    grantLabel: string,
    scope: Page | Locator = this.page
  ) {
    const grantsResponse = waitForApiResponse(this.page, '/api/authz/grants', 'POST');
    const [grantValue] = await this.grantSubjectGrantSelect(scope, subjectName).selectOption({
      label: grantLabel,
    });
    await grantsResponse;
    if (grantValue) {
      await expect(this.grantSubjectGrantSelect(scope, subjectName)).toHaveValue(grantValue);
    } else {
      await expect(this.grantSubject(scope, subjectName)).toHaveCount(0);
    }
  }

  async expectSubjectGrantChangeRefused(
    subjectName: string,
    grantLabel: string,
    errorMessage: string,
    scope: Page | Locator = this.page
  ) {
    await this.grantSubjectGrantSelect(scope, subjectName).selectOption({ label: grantLabel });
    await expect(this.grantSubjectError(scope, subjectName)).toHaveText(errorMessage);
  }

  async expectSubjectGrantOptions(
    subjectName: string,
    { options, editable }: { options: string[]; editable: boolean },
    scope: Page | Locator = this.page
  ) {
    const grantSelect = this.grantSubjectGrantSelect(scope, subjectName);
    await expect(grantSelect).toBeEnabled({ enabled: editable });
    await expect(grantSelect).toHaveText(options.join(''));
  }

  async expectAddSubjectGrantOptions(options: string[], scope: Page | Locator = this.page) {
    await this.addGrantSubjectButton(scope).click();
    await expect(this.addGrantSubjectGrantSelect(scope)).toHaveText(options.join(''));
    await this.addGrantSubjectButton(scope).click();
    await expect(this.addGrantSubjectGrantSelect(scope)).toBeHidden();
  }

  async expectGrantSubjects(listing: ExpectedListing, scope: Page | Locator = this.page) {
    await expectListedItems((name) => this.grantSubject(scope, name), listing);
  }

  /**
   * `notListed` should contain an item displayed before the search, so that its disappearance
   * proves the filtered list is rendered before the other missing items are checked.
   */
  protected async searchAndCheckResults(
    filterInput: Locator,
    query: string,
    itemByName: (name: string) => Locator,
    listing: ExpectedListing
  ) {
    const searchResponse = waitForApiResponse(this.page, '/api/search', 'POST');
    await filterInput.fill(query);
    await searchResponse;
    await expectListedItems(itemByName, listing);
  }

  async waitForLoaderToDisappear({ timeout }: { timeout?: number } = {}): Promise<void> {
    const count = await this.loader.count();
    if (count > 0) {
      await expect(this.loader).not.toBeVisible({ timeout });
    }
  }

  async waitForSpinnerToDisappear(): Promise<void> {
    try {
      // The list spinner has a 500ms display delay; give it a moment to appear on slow loads.
      await this.spinner.first().waitFor({ state: 'visible', timeout: 1_000 });
    } catch {
      // Spinner never appeared - the view loaded fast, nothing to wait for.
      return;
    }
    await expect(this.spinner).toHaveCount(0);
  }

  async validateNumericBudget(locator: Locator, expectedBudget: string): Promise<void> {
    await expect
      .poll(async () => (await locator.textContent())?.replace(/[^0-9]/g, ''))
      .toEqual(expectedBudget);
  }
}

export default CommonPage;
