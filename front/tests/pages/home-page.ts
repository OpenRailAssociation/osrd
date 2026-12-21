import { type BrowserContext, type Locator, type Page } from '@playwright/test';
import { expect } from '@playwright/test';

import { HOME_URLS } from '../assets/constants/homepage-const';
import type { E2EUser } from '../assets/constants/permission-const';
import { filterItemsByName } from '../utils';
import CommonPage from './common-page';

class HomePage extends CommonPage {
  readonly linksTitle: Locator;
  private readonly backHomeLogo: Locator;
  private readonly dropDown: Locator;
  private readonly userSettingsButton: Locator;
  private readonly impersonationInput: Locator;
  private readonly impersonationItems: Locator;
  private readonly impersonationUserItem: (userName: string) => Locator;
  private readonly stopImpersonationButton: Locator;
  private readonly notAuthorizedWarning: Locator;
  private readonly mapInfrasButton: Locator;
  private readonly infraList: Locator;
  readonly operationalStudiesTile: Locator;
  readonly infraEditorTile: Locator;
  readonly rollingStockEditorTile: Locator;
  readonly referenceMapTile: Locator;
  readonly stdcmTile: Locator;
  readonly performTile: Locator;

  constructor(page: Page) {
    super(page);
    this.operationalStudiesTile = page.getByTestId('home-app-operational-studies');
    this.infraEditorTile = page.getByTestId('home-app-infra-editor');
    this.rollingStockEditorTile = page.getByTestId('home-app-rolling-stock-editor');
    this.referenceMapTile = page.getByTestId('home-app-reference-map');
    this.stdcmTile = page.getByTestId('home-app-stdcm');
    this.performTile = page.getByTestId('home-app-perform');
    this.linksTitle = page.getByTestId('page-title');
    this.backHomeLogo = page.getByTestId('osrd-logo');
    this.dropDown = page.getByTestId('dropdown-sncf');
    this.userSettingsButton = page.getByTestId('user-settings-btn');
    this.impersonationInput = page.getByTestId('impersonation-input');
    this.impersonationItems = page.getByTestId('impersonation-item');
    this.impersonationUserItem = (userName) => filterItemsByName(this.impersonationItems, userName);
    this.stopImpersonationButton = page.getByTestId('stop-impersonation-btn');
    this.notAuthorizedWarning = page.getByTestId('not-authorized-warning');
    this.mapInfrasButton = page.getByTestId('map-infras-button');
    this.infraList = page.getByTestId('infra-list');
  }

  get appTiles(): Locator[] {
    return [
      this.operationalStudiesTile,
      this.infraEditorTile,
      this.rollingStockEditorTile,
      this.referenceMapTile,
      this.stdcmTile,
      this.performTile,
    ];
  }

  async impersonateUser({ name }: E2EUser): Promise<void> {
    await this.goToHomePage();
    await this.dropDown.click();
    await this.userSettingsButton.click();
    await this.impersonationInput.fill(name);
    await this.impersonationUserItem(name).click();
    await expect(this.stopImpersonationButton).toBeVisible();
  }

  async stopImpersonation(): Promise<void> {
    await this.stopImpersonationButton.click();
    await expect(this.stopImpersonationButton).toBeHidden();
  }

  async expectTileDisabled(tile: Locator): Promise<void> {
    await expect(tile).toHaveAttribute('aria-disabled', 'true');
    await expect(tile.locator(this.notAuthorizedWarning)).toBeAttached();
  }

  async expectTileEnabled(tile: Locator): Promise<void> {
    await expect(tile).not.toHaveAttribute('aria-disabled');
    await expect(tile.locator(this.notAuthorizedWarning)).toHaveCount(0);
  }

  async openAppAndCheckInfraIsListed(url: string, infraName: string): Promise<void> {
    await this.page.goto(url);
    await this.mapInfrasButton.click();
    await expect(this.infraList.getByText(infraName, { exact: true })).toBeVisible();
  }

  async goToHomePage(): Promise<void> {
    await this.page.goto(HOME_URLS.home);
  }

  async backToHomePage(): Promise<void> {
    await this.backHomeLogo.click();
    await this.page.waitForLoadState();
  }

  async goToOperationalStudiesPage(): Promise<void> {
    await this.operationalStudiesTile.click();
    await expect(this.page).toHaveURL(HOME_URLS.operationalStudies);
  }

  async goToCartoPage(): Promise<void> {
    await this.referenceMapTile.click();
    await expect(this.page).toHaveURL(HOME_URLS.map);
  }

  async goToEditorPage(): Promise<void> {
    await this.infraEditorTile.click();
    await expect(this.page).toHaveURL(HOME_URLS.editor);
  }

  async goToSTDCMPage(context: BrowserContext): Promise<Page> {
    const [stdcmPage] = await Promise.all([context.waitForEvent('page'), this.stdcmTile.click()]);
    await stdcmPage.waitForLoadState();
    await expect(stdcmPage).toHaveURL(HOME_URLS.stdcm);
    return stdcmPage;
  }

  async goToPERformPage(context: BrowserContext): Promise<Page> {
    const [performPage] = await Promise.all([
      context.waitForEvent('page'),
      this.performTile.click(),
    ]);
    await performPage.waitForLoadState();
    await expect(performPage).toHaveURL(HOME_URLS.perform);
    return performPage;
  }
}

export default HomePage;
