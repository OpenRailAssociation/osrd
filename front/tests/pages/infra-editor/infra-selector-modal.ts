import { expect, type Locator, type Page } from '@playwright/test';

import type { InfraPermissions } from '../../assets/constants/permission-const';
import { type ExpectedListing, expectListedItems } from '../../utils';
import CommonPage from '../common-page';

type SelectorMode = 'standard' | 'edition';

class InfraSelectorModal extends CommonPage {
  private readonly mapInfrasButton: Locator;
  private readonly navbarInfraName: Locator;
  private readonly switchModeButton: Locator;
  private readonly filterInput: Record<SelectorMode, Locator>;
  private readonly standardItem: (infraName: string) => Locator;
  private readonly standardItemSelectButton: (infraName: string) => Locator;
  private readonly editionList: Locator;
  private readonly editionItems: Locator;
  private readonly editionItem: (infraName: string) => Locator;
  private readonly lockedBadge: (infraName: string) => Locator;
  private readonly exportButton: (infraName: string) => Locator;
  private readonly copyButton: (infraName: string) => Locator;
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
      standard: page.getByTestId('infralist-filter-choice-input'),
      edition: page.getByTestId('infralist-filter-manage-input'),
    };
    this.standardItem = (infraName) => page.getByTestId(`infra-selector-item-${infraName}`);
    this.standardItemSelectButton = (infraName) =>
      this.standardItem(infraName).getByTestId('infra-selector-item-select');
    this.editionList = page.getByTestId('infra-edition-list');
    this.editionItems = this.editionList.getByTestId('infra-edition-item-name');
    this.editionItem = (infraName) => page.getByTestId(`infra-edition-item-${infraName}`);
    const editionItemChild = (testId: string) => (infraName: string) =>
      this.editionItem(infraName).getByTestId(testId);
    this.lockedBadge = editionItemChild('infra-locked-badge');
    this.exportButton = editionItemChild('infra-export-button');
    this.copyButton = editionItemChild('infra-copy-button');
    this.renameButton = editionItemChild('infra-rename-button');
    this.renameInput = (infraId) => page.getByTestId(`name-infra-${infraId}-input`);
    this.renameConfirmButton = editionItemChild('infra-rename-confirm-button');
    this.lockButton = editionItemChild('infra-lock-button');
    this.deleteButton = editionItemChild('infra-delete-button');
    this.deleteConfirmButton = editionItemChild('infra-delete-confirm-button');
  }

  async openInfraSelector(appUrl: string) {
    await this.page.goto(appUrl);
    await this.mapInfrasButton.click();
  }

  async switchToMode(mode: SelectorMode) {
    await this.switchModeButton.click();
    await expect(this.filterInput[mode]).toBeVisible();
  }

  async searchInfraAndCheckResults(query: string, expected: ExpectedListing) {
    await this.filterInput.standard.fill(query);
    await expectListedItems(this.standardItem, expected);
  }

  async searchInfra(infraName: string) {
    await this.searchInfraAndCheckResults(infraName, { listed: [infraName], notListed: [] });
  }

  async selectInfra(infraName: string) {
    await this.searchInfra(infraName);
    await this.standardItemSelectButton(infraName).click();
    await expect(this.navbarInfraName).toContainText(infraName);
  }

  async searchInfraInEditionMode(infraName: string) {
    await this.filterInput.edition.fill(infraName);
    await expect(this.editionItem(infraName)).toBeVisible();
    await expect(this.editionItems).toHaveCount(1);
  }

  async openSelectorAndCheckPermissions(
    appUrl: string,
    infraName: string,
    { grantLabel, canExport, canClone, canRename, canLock, canDelete }: InfraPermissions
  ) {
    await this.openInfraSelector(appUrl);
    await this.searchInfra(infraName);
    await this.expectUserGrantAndDetails(grantLabel, this.standardItem(infraName));
    await this.switchToMode('edition');
    await this.searchInfraInEditionMode(infraName);
    const actions: [Locator, boolean][] = [
      [this.exportButton(infraName), canExport],
      [this.copyButton(infraName), canClone],
      [this.renameButton(infraName), canRename],
      [this.lockButton(infraName), canLock],
      [this.deleteButton(infraName), canDelete],
    ];
    for (const [button, enabled] of actions.toSorted(([, a], [, b]) => Number(b) - Number(a))) {
      await expect(button).toBeEnabled({ enabled });
    }
  }

  async exportInfraAndCheckDownload(infraName: string, infraId: number) {
    const downloadPromise = this.page.waitForEvent('download');
    await this.exportButton(infraName).click();
    const download = await downloadPromise;
    expect(download.suggestedFilename()).toBe(`${infraName}.id${infraId}.railjson.json`);
    expect(await download.failure()).toBeNull();
  }

  async cloneInfraAndCheckGrant(infraName: string, grantLabel: string): Promise<string> {
    const cloneName = `${infraName}_copy`;
    await this.copyButton(infraName).click();
    await this.searchInfraInEditionMode(cloneName);
    await this.switchToMode('standard');
    await this.searchInfra(cloneName);
    await this.expectUserGrantAndDetails(grantLabel, this.standardItem(cloneName));
    return cloneName;
  }

  async renameInfra(infraName: string, infraId: number, newName: string) {
    await this.renameButton(infraName).click();
    await this.renameInput(infraId).fill(newName);
    await this.renameConfirmButton(infraName).click();
    await expect(this.editionItem(newName)).toBeVisible();
    await expect(this.editionItem(infraName)).toHaveCount(0);
  }

  async setInfraLocked(infraName: string, locked: boolean) {
    await expect(this.lockedBadge(infraName)).toBeVisible({ visible: !locked });
    await this.lockButton(infraName).click();
    await expect(this.lockedBadge(infraName)).toBeVisible({ visible: locked });
  }

  async deleteInfra(infraName: string) {
    await this.deleteButton(infraName).click();
    await this.deleteConfirmButton(infraName).click();
    await expect(this.editionItem(infraName)).toHaveCount(0);
  }
}

export default InfraSelectorModal;
