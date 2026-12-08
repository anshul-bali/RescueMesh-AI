import assert from 'node:assert/strict';
import { chromium } from 'playwright-core';

const BASE_URL = process.env.E2E_BASE_URL || 'http://127.0.0.1:5173';
const CHROME_PATH =
  process.env.CHROME_PATH || 'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe';

async function run() {
  const browser = await chromium.launch({
    executablePath: CHROME_PATH,
    headless: true,
    args: ['--no-sandbox', '--disable-dev-shm-usage', '--enable-webgl', '--use-gl=angle'],
  });

  const consoleErrors = [];
  const pageErrors = [];
  const apiErrors = [];

  try {
    const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
    const page = await context.newPage();
    page.on('console', (msg) => {
      if (msg.type() === 'error') {
        consoleErrors.push(msg.text());
      }
    });
    page.on('pageerror', (err) => {
      pageErrors.push(String(err));
    });
    page.on('response', (res) => {
      if (res.status() >= 400) {
        apiErrors.push({ status: res.status(), url: res.url() });
        console.log(`[HTTP-${res.status()}] ${res.url()}`);
      }
    });

    console.log('[DEMO-E2E] 1. Loading /demo Explore Demo portal...');
    await page.goto(`${BASE_URL}/demo`, { waitUntil: 'networkidle' });
    await page.getByRole('heading', { name: /Explore RescueMesh AI Public Demo/i }).waitFor();
    await page.getByText(/DEMO ENVIRONMENT/i).first().waitFor();
    await page.getByText('resident@demo.rescuemesh.ai', { exact: true }).waitFor();
    await page.getByText('coordinator@demo.rescuemesh.ai', { exact: true }).waitFor();
    await page.getByText('admin@demo.rescuemesh.ai', { exact: true }).waitFor();

    console.log('[DEMO-E2E] 2. Starting one-click Resident Demo session...');
    await page.getByRole('button', { name: /Start Demo Session \(Resident\)/i }).click();
    await page.getByText(/Issued restricted demo_resident session/i).waitFor({ timeout: 10000 });
    await page.getByText(/Synthetic Visitor Sandbox \(demo-v-/i).waitFor({ timeout: 10000 });

    const lsKeys = await page.evaluate(() => Object.keys(window.localStorage));
    assert.ok(
      !lsKeys.some((k) => k.toLowerCase().includes('token') || k.toLowerCase().includes('session')),
      `Unexpected token keys in localStorage: ${lsKeys.join(', ')}`,
    );

    console.log('[DEMO-E2E] 3. Executing Scenario Steps 1..4 as Resident Demo...');
    for (const step of [1, 2, 3, 4]) {
      await page.getByRole('button', { name: `Run Step ${step}`, exact: true }).click();
      await page
        .getByText(new RegExp(`Executed scenario step cleanly \\(${step} / 8 completed`))
        .waitFor({ timeout: 15000 });
    }

    console.log('[DEMO-E2E] 4. Verifying RBAC blocks Resident from Step 5 (Coordination)...');
    await page.getByRole('button', { name: 'Run Step 5', exact: true }).click();
    await page.getByText(/RBAC Enforced \(403\)/i).waitFor({ timeout: 10000 });

    console.log('[DEMO-E2E] 5. Switching to Coordinator & executing Steps 5..8...');
    await page.getByRole('button', { name: /Switch to Coordinator & Run/i }).first().click();
    await page.getByText(/Switched to demo_coordinator and completed Step 5/i).waitFor({ timeout: 15000 });
    for (const step of [6, 7, 8]) {
      await page.getByRole('button', { name: `Run Step ${step}`, exact: true }).click();
      await page
        .getByText(new RegExp(`Executed scenario step cleanly \\(${step} / 8 completed`))
        .waitFor({ timeout: 15000 });
    }
    await page.getByText(/8 \/ 8 Completed/i).waitFor({ timeout: 10000 });

    console.log('[DEMO-E2E] 6. Navigating Coordinator -> AI Operations -> Admin -> Reset...');
    await page.getByRole('link', { name: 'Coordinator Command Centre' }).click();
    await page.waitForURL('**/coordinator', { timeout: 10000 });
    await page.getByText(/DEMO ENVIRONMENT/i).first().waitFor();

    await page.goto(`${BASE_URL}/ai-operations`, { waitUntil: 'networkidle' });
    await page.getByText(/DEMO ENVIRONMENT/i).first().waitFor();

    await page.getByRole('button', { name: 'Admin', exact: true }).click();
    await page.waitForURL('**/admin', { timeout: 10000 });
    await page.getByText(/DEMO ENVIRONMENT/i).first().waitFor();

    await page.getByRole('link', { name: 'Scenario Console' }).click();
    await page.waitForURL('**/demo', { timeout: 10000 });
    await page.getByRole('button', { name: /Reset Scenario/i }).click();
    await page.getByText(/Visitor sandbox reset/i).waitFor({ timeout: 10000 });
    await page.getByText(/0 \/ 8 Completed/i).waitFor({ timeout: 10000 });

    await page.getByRole('button', { name: 'End Demo Session', exact: true }).click();
    await page.getByRole('button', { name: /Start Demo Session \(Resident\)/i }).waitFor({
      timeout: 10000,
    });

    const unexpectedApiErrors = apiErrors.filter(({ status, url }) => {
      if (status === 401 && url.endsWith('/api/v1/auth/me')) return false;
      if (status === 403 && url.endsWith('/api/v1/demo/scenario/step')) return false;
      if (status === 404 && url.endsWith('/favicon.ico')) return false;
      return true;
    });
    assert.deepEqual(pageErrors, [], `Uncaught page errors: ${pageErrors.join(' | ')}`);
    assert.deepEqual(
      unexpectedApiErrors,
      [],
      `Unexpected HTTP >=400 responses: ${JSON.stringify(unexpectedApiErrors)}`,
    );

    console.log('[DEMO-E2E] ALL DEMO END-TO-END ASSERTIONS PASSED CLEANLY!');
  } finally {
    await browser.close();
  }
}

run().catch((err) => {
  console.error('[DEMO-E2E] FAILED:', err);
  process.exit(1);
});
