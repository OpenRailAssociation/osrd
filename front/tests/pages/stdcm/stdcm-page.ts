import { expect, type Locator, type Page } from '@playwright/test';

class STDCMPage {
  readonly page: Page;
  private readonly consistCard: Locator;
  readonly originCard: Locator;
  readonly destinationCard: Locator;
  readonly anteriorLinkedTrainContainer: Locator;
  readonly anteriorAddLinkedPathButton: Locator;
  readonly posteriorLinkedTrainContainer: Locator;
  readonly posteriorAddLinkedPathButton: Locator;
  readonly addViaButton: Locator;
  readonly warningBox: Locator;
  private readonly debugButton: Locator;
  private readonly mapContainer: Locator;
  readonly launchSimulationButton: Locator;
  private readonly closeOriginTolerancePickerButton: Locator;
  private readonly closeDestinationTolerancePickerButton: Locator;
  private readonly suggestionList: Locator;
  readonly suggestionItems: Locator;
  private readonly simulationStatus: Locator;
  private readonly originMarker: Locator;
  private readonly destinationMarker: Locator;
  private readonly viaMarker: Locator;
  private readonly helpButton: Locator;
  private readonly pathfindingStatusMessage: Locator;
  private readonly reverseItinerary: Locator;

  constructor(page: Page) {
    this.page = page;
    this.debugButton = page.getByTestId('stdcm-debug-button');
    this.helpButton = page.getByTestId('stdcm-help-button');
    this.mapContainer = page.locator('#stdcm-map-config');
    this.consistCard = page.getByTestId('consist-card-body');
    this.originCard = page.getByTestId('stdcm-card-origin');
    this.destinationCard = page.getByTestId('stdcm-card-destination');
    this.addViaButton = page.getByTestId('add-via-card-body');
    this.anteriorLinkedTrainContainer = page.getByTestId('anterior-container');
    this.anteriorAddLinkedPathButton = this.anteriorLinkedTrainContainer.getByTestId(
      'add-linked-train-card-body'
    );
    this.posteriorLinkedTrainContainer = page.getByTestId('posterior-container');
    this.posteriorAddLinkedPathButton = this.posteriorLinkedTrainContainer.getByTestId(
      'add-linked-train-card-body'
    );
    this.launchSimulationButton = page.getByTestId('launch-simulation-button');
    this.closeOriginTolerancePickerButton = page
      .getByTestId('tolerance-origin-arrival')
      .getByTestId('modal-close-button');
    this.closeDestinationTolerancePickerButton = page
      .getByTestId('tolerance-destination-arrival')
      .getByTestId('modal-close-button');
    this.suggestionList = page.getByTestId('suggestions-list');
    this.suggestionItems = this.suggestionList.getByTestId('suggestions-item');
    this.simulationStatus = page.getByTestId('simulation-status');

    this.originMarker = this.mapContainer.getByTestId('stdcm-map-config-marker-origin');
    this.destinationMarker = this.mapContainer.getByTestId('stdcm-map-config-marker-destination');
    this.viaMarker = this.mapContainer.getByTestId('stdcm-map-config-marker-via');

    this.warningBox = page.getByTestId('warning-box');
    this.pathfindingStatusMessage = page.getByTestId('pathfinding-status-message');

    this.reverseItinerary = page.getByTestId('reverse-itinerary');
  }

  async verifySuggestions(expectedSuggestions: string[]) {
    await expect(this.suggestionList).toBeVisible();
    await expect(this.suggestionItems).toHaveText(expectedSuggestions);
  }

  async enableDebugMode(): Promise<void> {
    await expect(this.debugButton).toBeVisible();
    await this.debugButton.click();
    await expect(this.debugButton).toHaveClass(/selected/);
  }

  async expectStdcmPageLoaded(): Promise<void> {
    await expect(this.helpButton).toBeVisible();
    await expect(this.launchSimulationButton).toBeVisible();
    await expect(this.consistCard).toBeVisible();
    await expect(this.originCard).toBeVisible();
  }

  async verifyStdcmElementsVisibility(): Promise<void> {
    const elements = [
      this.debugButton,
      this.helpButton,
      this.consistCard,
      this.originCard,
      this.addViaButton,
      this.anteriorAddLinkedPathButton,
      this.destinationCard,
      this.posteriorAddLinkedPathButton,
      this.mapContainer,
      this.launchSimulationButton,
    ];
    await Promise.all(elements.map((el) => expect(el).toBeVisible()));
  }

  async fillToleranceField({
    toleranceInput,
    minusValue,
    plusValue,
    toleranceOp,
  }: {
    toleranceInput: Locator;
    minusValue: string;
    plusValue: string;
    toleranceOp: 'origin' | 'destination';
  }): Promise<void> {
    await toleranceInput.click();

    const minusButton = this.page.getByRole('button', { name: minusValue, exact: true });
    const plusButton = this.page.getByRole('button', { name: plusValue, exact: true });

    await minusButton.click();
    await plusButton.click();

    await expect(toleranceInput).toHaveValue(`${minusValue}/${plusValue}`);

    const closeButton =
      toleranceOp === 'origin'
        ? this.closeOriginTolerancePickerButton
        : this.closeDestinationTolerancePickerButton;

    await closeButton.click();
  }

  private async launchSimulation(): Promise<void> {
    await expect(this.launchSimulationButton).toBeVisible();
    await expect(this.launchSimulationButton).toBeEnabled();
    await this.launchSimulationButton.click();
  }

  async verifyValidSimulationLaunch(expectedCompletedStatus: string): Promise<void> {
    // Playwright's retrying assertion to wait for a stable
    // terminal state: either the banner has finished animating out, or it
    // is currently showing the success class. Both indicate pathfinding is
    // no longer in flight and the launch click will be accepted.
    await expect(async () => {
      if (!(await this.pathfindingStatusMessage.isVisible())) return;
      await expect(this.pathfindingStatusMessage).toHaveClass(/pathfinding-status-success/);
    }).toPass();
    // The launch button can briefly re-disable while consist-change recomputes
    // so a single click may be swallowed. Retry the click until
    // the simulation actually starts.
    await expect(async () => {
      await expect(this.launchSimulationButton).toBeEnabled();
      await this.launchSimulationButton.click();
      await expect(this.simulationStatus).toBeVisible();
    }).toPass();
    await expect(this.simulationStatus).toHaveText(expectedCompletedStatus);
  }

  async verifyInvalidSimulationLaunch(): Promise<void> {
    await this.launchSimulation();
    await expect(this.simulationStatus).not.toBeVisible();
  }

  async mapMarkerVisibility(): Promise<void> {
    const elements = [this.originMarker, this.destinationMarker, this.viaMarker];
    await Promise.all(elements.map((element) => expect(element).toBeVisible()));
  }

  async expectWarningBoxVisible() {
    await expect(this.warningBox).toBeVisible();
  }

  async expectWarningBoxHidden() {
    await expect(this.warningBox).toBeHidden();
  }

  async expectWarningBoxContains(expectedFields: string[], absentFields?: string[]) {
    await Promise.all(
      expectedFields.map((field) => expect(this.warningBox).toContainText(new RegExp(field, 'i')))
    );

    if (absentFields) {
      await Promise.all(
        absentFields.map((field) =>
          expect(this.warningBox).not.toContainText(new RegExp(field, 'i'))
        )
      );
    }
  }

  async expectReverseItineraryButtonVisible() {
    await expect(this.reverseItinerary).toBeVisible();
    await expect(this.reverseItinerary).toBeEnabled();
  }

  async clickReverseItineraryButton() {
    await this.reverseItinerary.click();
  }
}

export default STDCMPage;
