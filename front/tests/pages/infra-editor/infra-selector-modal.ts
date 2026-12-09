import { expect, type Locator, type Page } from '@playwright/test';

import type { InfraPermissions } from '../../assets/constants/permission-const';
import { type ExpectedListing, expectListedItems } from '../../utils';
import { assertSuggestedFilename, triggerFileDownload } from '../../utils/file-utils';
import { getInfraCloneName } from '../../utils/infra-utils';
import CommonPage from '../common-page';

type SelectorMode = 'select' | 'manage';

class InfraSelectorModal extends CommonPage {
  private readonly mapInfrasButton: Locator;
  private readonly navbarInfraName: Locator;
  private readonly switchModeButton: Locator;
  private readonly filterInput: Record<SelectorMode, Locator>;
  private readonly selectModeItem: (infraName: string) => Locator;
  private readonly infraSelectButton: (infraName: string) => Locator;
  private readonly loadedManageModeItem: (infraName: string) => Locator;
  private readonly manageModeItem: (infraName: string) => Locator;
  private readonly lockedBadge: (infraName: string) => Locator;
  private readonly exportButton: (infraName: string) => Locator;
  private readonly cloneButton: (infraName: string) => Locator;
  private readonly renameButton: (infraName: string) => Locator;
  private readonly renameInput: (infraId: number) => Locator;
  private readonly renameConfirmButton: (infraName: string) => Locator;
  private readonly lockButton: (infraName: string) => Locator;
  private readonly deleteButton: (infraName: string) => Locator;
  private readonly deleteConfirmButton: (infraName: string) => Locator;

  constructor(page: Page) {
    super(page);
    this.mapInfrasButton = page.getByTestId('map-infras-button');
    this.navbarInfraName = page.getByTestId('navbar-infra-name');
    this.switchModeButton = page.getByTestId('infra-selector-switch-mode-button');
    this.filterInput = {
      select: page.getByTestId('infralist-filter-choice-input'),
      manage: page.getByTestId('infralist-filter-manage-input'),
    };
    this.selectModeItem = (infraName) => page.getByTestId(`infra-selector-item-${infraName}`);
    this.infraSelectButton = (infraName) =>
      this.selectModeItem(infraName).getByTestId('infra-selector-item-select');
    this.loadedManageModeItem = (infraName) =>
      page.getByTestId('infra-edition-list').getByTestId(`infra-edition-item-${infraName}`);
    this.manageModeItem = (infraName) => page.getByTestId(`infra-edition-item-${infraName}`);
    const manageModeItemChild = (testId: string) => (infraName: string) =>
      this.manageModeItem(infraName).getByTestId(testId);
    this.lockedBadge = manageModeItemChild('infra-locked-badge');
    this.exportButton = manageModeItemChild('infra-export-button');
    this.cloneButton = manageModeItemChild('infra-copy-button');
    this.renameButton = manageModeItemChild('infra-rename-button');
    this.renameInput = (infraId) => page.getByTestId(`name-infra-${infraId}-input`);
    this.renameConfirmButton = manageModeItemChild('infra-rename-confirm-button');
    this.lockButton = manageModeItemChild('infra-lock-button');
    this.deleteButton = manageModeItemChild('infra-delete-button');
    this.deleteConfirmButton = manageModeItemChild('infra-delete-confirm-button');
  }

  async openInfraSelector(appUrl: string) {
    await this.page.goto(appUrl);
    await this.mapInfrasButton.click();
  }

  async toggleMode(expectedMode: SelectorMode) {
    await this.switchModeButton.click();
    await expect(this.filterInput[expectedMode]).toBeVisible();
  }

  async searchInfraAndCheckResults(query: string, expected: ExpectedListing) {
    await this.filterInput.select.fill(query);
    await expectListedItems(this.selectModeItem, expected);
  }

  async searchInfra(infraName: string) {
    await this.searchInfraAndCheckResults(infraName, { listed: [infraName], notListed: [] });
  }

  async selectInfra(infraName: string) {
    await this.searchInfra(infraName);
    await this.infraSelectButton(infraName).click();
    await expect(this.navbarInfraName).toContainText(infraName);
  }

  async searchInfraInManageMode(infraName: string) {
    await this.filterInput.manage.fill(infraName);
    await expect(this.loadedManageModeItem(infraName)).toBeVisible();
  }

  async openSelectorAndCheckPermissions(
    appUrl: string,
    infraName: string,
    { grantLabel, canExport, canClone, canRename, canLock, canDelete }: InfraPermissions
  ) {
    await this.openInfraSelector(appUrl);
    await this.searchInfra(infraName);
    await this.expectUserGrantAndDetailsButton(grantLabel, this.selectModeItem(infraName));
    await this.toggleMode('manage');
    await this.searchInfraInManageMode(infraName);
    const buttons: [Locator, boolean][] = [
      [this.exportButton(infraName), canExport],
      [this.cloneButton(infraName), canClone],
      [this.renameButton(infraName), canRename],
      [this.lockButton(infraName), canLock],
      [this.deleteButton(infraName), canDelete],
    ];
    for (const [button, isEnabled] of buttons) {
      await expect(button).toBeEnabled({ enabled: isEnabled });
    }
  }

  async openInfraGrantsDetails(appUrl: string, infraName: string, grantLabel: string) {
    await this.openInfraSelector(appUrl);
    await this.searchInfra(infraName);
    await this.expectUserGrantAndDetailsButton(grantLabel, this.selectModeItem(infraName));
    await this.openGrantsDetails(this.selectModeItem(infraName));
  }

  async exportInfraAndCheckDownload(infraName: string, infraId: number) {
    const download = await triggerFileDownload(this.page, this.exportButton(infraName));
    assertSuggestedFilename(download, `${infraName}.id${infraId}.railjson.json`);
    expect(await download.failure()).toBeNull();
  }

  async cloneInfraAndCheckGrant(infraName: string, grantLabel: string) {
    const cloneName = getInfraCloneName(infraName);
    await this.cloneButton(infraName).click();
    await this.searchInfraInManageMode(cloneName);
    await this.toggleMode('select');
    await this.searchInfra(cloneName);
    await this.expectUserGrantAndDetailsButton(grantLabel, this.selectModeItem(cloneName));
  }

  async renameInfra(infraName: string, infraId: number, newName: string) {
    await this.renameButton(infraName).click();
    await this.renameInput(infraId).fill(newName);
    await this.renameConfirmButton(infraName).click();
    await expect(this.manageModeItem(newName)).toBeVisible();
    await expect(this.manageModeItem(infraName)).toHaveCount(0);
  }

  async lockInfra(infraName: string) {
    await expect(this.lockedBadge(infraName)).toBeHidden();
    await this.lockButton(infraName).click();
    await expect(this.lockedBadge(infraName)).toBeVisible();
  }

  async unlockInfra(infraName: string) {
    await expect(this.lockedBadge(infraName)).toBeVisible();
    await this.lockButton(infraName).click();
    await expect(this.lockedBadge(infraName)).toBeHidden();
  }

  async deleteInfra(infraName: string) {
    await this.deleteButton(infraName).click();
    await this.deleteConfirmButton(infraName).click();
    await expect(this.manageModeItem(infraName)).toHaveCount(0);
  }
}

export default InfraSelectorModal;
