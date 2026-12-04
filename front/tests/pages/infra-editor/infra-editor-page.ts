import { expect, type Locator, type Page } from '@playwright/test';

import { INFRA_EDITOR_URL } from '../../assets/constants/homepage-const';
import CommonPage from '../common-page';

export type EditedObject = { objType: string; id: string };

class InfraEditorPage extends CommonPage {
  private readonly editorPanel: Locator;
  private readonly readonlyBanner: Locator;
  private readonly editSelectionButton: Locator;
  private readonly saveEntityButton: Locator;
  private readonly formInput: (label: string) => Locator;

  constructor(page: Page) {
    super(page);
    this.editorPanel = page.getByTestId('infra-editor-panel');
    this.readonlyBanner = page.getByTestId('infra-editor-readonly-banner');
    this.editSelectionButton = page.getByTestId('editor-action-mode-edition');
    this.saveEntityButton = page.getByTestId('editor-action-save-entity');
    this.formInput = (label) => page.getByLabel(label);
  }

  async goToEditor(infraId: number, selection?: EditedObject) {
    const url = `${INFRA_EDITOR_URL}/${infraId}`;
    await this.page.goto(selection ? `${url}?selection=${selection.objType}~${selection.id}` : url);
  }

  async openObjectEditionForm(infraId: number, object: EditedObject, readonly: boolean) {
    await this.goToEditor(infraId, object);
    await expect(this.editorPanel).toBeVisible();
    await expect(this.readonlyBanner).toBeVisible({ visible: readonly });
    await this.editSelectionButton.click();
  }

  async expectFormInputValue(label: string, value: string) {
    await expect(this.formInput(label)).toHaveValue(value);
  }

  async saveFormInputAndReload(
    infraId: number,
    object: EditedObject,
    { label, value, toastTitle }: { label: string; value: string; toastTitle: string },
    readonly: boolean
  ) {
    await this.formInput(label).fill(value);
    await this.saveEntityButton.click();
    await expect(this.toastTitle).toHaveText(toastTitle);
    await this.openObjectEditionForm(infraId, object, readonly);
  }
}

export default InfraEditorPage;
