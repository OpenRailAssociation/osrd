import type { Infra } from 'common/api/osrdEditoastApi';

import { DEFAULT_DETAILS, ORIGIN_DETAILS, STDCM_URL } from '../assets/constants/stdcm/stdcm-const';
import test from '../page-object-fixture';
import { waitForInfraStateToBeCached } from '../utils';
import { getInfra } from '../utils/api-utils';

test.describe('STDCM reverse itinerary', { tag: ['@stdcm', '@stdcm-reverse-itinerary'] }, () => {
  test.describe.configure({ mode: 'serial' });

  let infra: Infra;

  test.beforeAll('Fetch infrastructure', async () => {
    infra = await getInfra();
  });

  test.beforeEach('Navigate to the STDCM page', async ({ page }) => {
    await page.goto(STDCM_URL);
    await waitForInfraStateToBeCached(infra.id);
  });

  test('Reverse itinerary with only the origin', async ({ originSection, stdcmPage }) => {
    await originSection.verifyDefaultOriginFields({
      arrivalType: ORIGIN_DETAILS.arrivalType.default,
      arrivalDate: DEFAULT_DETAILS.arrivalDate,
      arrivalTime: DEFAULT_DETAILS.arrivalTime,
      tolerance: DEFAULT_DETAILS.tolerance,
    });

    await stdcmPage.expectReverseItineraryButtonVisible();
    await stdcmPage.clickReverseItineraryButton();

    // Nothing changes when clicking the reverse itinerary button without OP filled
    await originSection.verifyDefaultOriginFields({
      arrivalType: ORIGIN_DETAILS.arrivalType.default,
      arrivalDate: DEFAULT_DETAILS.arrivalDate,
      arrivalTime: DEFAULT_DETAILS.arrivalTime,
      tolerance: DEFAULT_DETAILS.tolerance,
    });
  });
});
