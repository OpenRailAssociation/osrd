import AxeBuilder from '@axe-core/playwright';
import { expect } from '@playwright/test';

import type { Infra } from 'common/api/osrdEditoastApi';

import { STDCM_URL } from '../assets/constants/stdcm/stdcm-const';
import test from './../page-object-fixture';
import { waitForInfraStateToBeCached } from './../utils';
import { getInfra } from './../utils/api-utils';

test.describe('STDCM accessibility', { tag: '@stdcm' }, () => {
  let infra: Infra;

  test.beforeAll('Fetch infrastructure', async () => {
    infra = await getInfra();
  });

  test.beforeEach('Navigate to the STDCM page', async ({ page }) => {
    await page.goto(STDCM_URL);
    await waitForInfraStateToBeCached(infra.id);
  });

  test('STDCM page has no automatically detectable accessibility violations', async ({
    page,
    stdcmPage,
  }, testInfo) => {
    await stdcmPage.verifyStdcmElementsVisibility();

    const { violations } = await new AxeBuilder({ page }).analyze();

    // Raw axe output is too verbose to read in the failure diff: attach it to the report for
    // details and assert on a one-line-per-violation summary instead.
    await testInfo.attach('accessibility-scan-results', {
      body: JSON.stringify(violations, null, 2),
      contentType: 'application/json',
    });

    const violationsSummary = violations.map((violation) => {
      const selectors = violation.nodes.map((node) => node.target.join(' ')).join(', ');
      return `[${violation.impact}] ${violation.id}: ${violation.help} -> ${selectors}`;
    });

    expect(violationsSummary).toEqual([]);
  });
});
