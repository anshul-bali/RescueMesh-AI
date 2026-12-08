import assert from 'node:assert/strict';
import { chromium } from 'playwright-core';

const BASE_URL = process.env.E2E_BASE_URL || 'http://127.0.0.1:5173';
const CHROME_PATH =
  process.env.CHROME_PATH || 'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe';

const ADMIN_EMAIL = process.env.E2E_ADMIN_EMAIL;
const ADMIN_PASSWORD = process.env.E2E_ADMIN_PASSWORD;
const RES_EMAIL = process.env.E2E_RES_EMAIL || `e2e.res.${Date.now()}@example.org`;
const RES_PASSWORD = process.env.E2E_RES_PASSWORD || 'RescueMesh#2026!';

if (!ADMIN_EMAIL || !ADMIN_PASSWORD) {
  throw new Error('E2E_ADMIN_EMAIL and E2E_ADMIN_PASSWORD must be provided');
}

async function run() {
  const browser = await chromium.launch({
    executablePath: CHROME_PATH,
    headless: true,
    args: ['--no-sandbox', '--disable-dev-shm-usage', '--enable-webgl', '--use-gl=angle'],
  });

  const consoleErrors = [];
  const pageErrors = [];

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

    // 1. Public Homepage + Status / OpenAPI verification
    console.log('[E2E] 1. Checking Public Status & OpenAPI contract...');
    await page.goto(`${BASE_URL}/status`, { waitUntil: 'networkidle' });
    await page.getByRole('heading', { name: /System Status & REST API Reference/i }).waitFor();
    await page.getByText(/Operational/i).first().waitFor({ timeout: 10000 });
    await page.getByText('/api/v1/residents/assistance').first().waitFor({ timeout: 10000 });

    // 2. Resident Journey: Register -> Verify -> Login -> Profile -> Checklist -> Assistance -> Reload -> 403 /admin -> Logout
    console.log(`[E2E] 2. Executing Resident Journey (${RES_EMAIL})...`);
    await page.goto(`${BASE_URL}/auth`, { waitUntil: 'networkidle' });
    await page.getByRole('button', { name: /^Register Resident$/i }).click();
    await page.getByLabel(/Full Name/i).fill('Maya Lin E2E');
    await page.getByLabel(/Work or Resident Email/i).fill(RES_EMAIL);
    await page.getByLabel(/^Password$/i).fill(RES_PASSWORD);
    await page.getByRole('button', { name: /Create Resident Account/i }).click();

    const tokenInput = page.getByLabel(/Verify Email Token/i);
    await tokenInput.waitFor({ timeout: 10000 });
    const tokenVal = await tokenInput.inputValue();
    assert.ok(tokenVal.length > 5, 'Expected dev verification token');
    await page.getByRole('button', { name: /^Verify Email$/i }).click();
    await page.getByText(/Email verified in Oracle Database/i).waitFor({ timeout: 10000 });

    await page.getByRole('button', { name: /^Sign In to Workspace$/i }).click();
    await page.waitForURL('**/resident', { timeout: 15000 });
    await page.getByText(/Oracle-Backed Authenticated Session/i).waitFor({ timeout: 10000 });

    // Confirm no sensitive tokens leaked into localStorage
    const lsKeys = await page.evaluate(() => Object.keys(window.localStorage));
    assert.ok(
      !lsKeys.some((k) => k.toLowerCase().includes('token') || k.toLowerCase().includes('session')),
      `Unexpected token keys in localStorage: ${lsKeys.join(', ')}`,
    );

    // Save household preparedness checklist
    await page.getByLabel(/Household:/i).fill('4');
    await page.getByRole('button', { name: /^Save Plan$/i }).click();

    // Save encrypted profile & location preferences
    await page.getByLabel('Phone Number').fill('+1-555-0199');
    await page.getByLabel('Household Address').fill('418 Riverview Terrace, Sector 7');
    await page.getByRole('button', { name: /Save Encrypted Profile/i }).click();
    await page.getByText(/Profile encrypted \(key/i).waitFor({ timeout: 10000 });

    // Submit Emergency Assistance Request & confirm in history
    await page.getByLabel(/Assistance Type/i).selectOption('Medical Supply Delivery');
    await page
      .getByLabel(/Household Notes/i)
      .fill('E2E priority medical cooling supply request for 2 seniors');
    await page.getByRole('button', { name: /Submit Assistance Request/i }).click();
    await page.getByText(/encrypted & persisted \(queued\)/i).waitFor({ timeout: 10000 });
    await page
      .getByRole('heading', { name: /Assistance Request History/i })
      .waitFor({ timeout: 10000 });

    // Reload to verify persistent HttpOnly cookie session
    await page.reload({ waitUntil: 'networkidle' });
    await page.waitForURL('**/resident', { timeout: 10000 });
    await page.getByText(RES_EMAIL).waitFor({ timeout: 10000 });

    // Verify Resident receives 403 on /admin
    await page.goto(`${BASE_URL}/admin`, { waitUntil: 'networkidle' });
    await page.getByRole('heading', { name: /Permission Required \(403\)/i }).waitFor({
      timeout: 10000,
    });

    // Sign out cleanly & verify protected route redirects to /auth
    await page.goto(`${BASE_URL}/resident`, { waitUntil: 'networkidle' });
    await page.getByRole('button', { name: /^Sign Out$/i }).first().click();
    await page.waitForURL('**/auth**', { timeout: 10000 });
    await page.goto(`${BASE_URL}/resident`, { waitUntil: 'networkidle' });
    await page.waitForURL('**/auth?next=%2Fresident', { timeout: 10000 });

    // 3. Administrator Journey: Login -> Audit/Auth Security Events/AI Health -> Promote E2E user to coordinator
    console.log(`[E2E] 3. Executing Administrator Journey (${ADMIN_EMAIL})...`);
    await page.goto(`${BASE_URL}/auth`, { waitUntil: 'networkidle' });
    await page.getByLabel(/Work or Resident Email/i).fill(ADMIN_EMAIL);
    await page.getByLabel(/^Password$/i).fill(ADMIN_PASSWORD);
    await page.getByRole('button', { name: /^Sign In to Workspace$/i }).click();
    await page.waitForURL('**/admin', { timeout: 15000 });

    await page.getByRole('heading', { name: /Audit Logs & Security Events/i }).waitFor({
      timeout: 10000,
    });
    await page.getByText(/Data Sources & AI Gateway Health/i).waitFor({ timeout: 10000 });
    await page.getByText(/AI Provider Circuits/i).waitFor({ timeout: 10000 });

    const memberSelect = page.getByLabel('Select member');
    await memberSelect.waitFor({ timeout: 10000 });
    await memberSelect
      .locator(`option:has-text("${RES_EMAIL}")`)
      .waitFor({ state: 'attached', timeout: 10000 });
    const targetValue = await memberSelect.evaluate((el, email) => {
      const opt = Array.from(el.options).find((o) => o.text.includes(email));
      return opt ? opt.value : '';
    }, RES_EMAIL);
    assert.ok(targetValue, `Could not find ${RES_EMAIL} in organisation member selector`);
    await memberSelect.selectOption(targetValue);
    await page.getByLabel('Target role').selectOption('coordinator');
    await page.getByRole('button', { name: /^Assign Role$/i }).click();
    await page.getByText(new RegExp(`Updated ${RES_EMAIL} to role 'coordinator'`, 'i')).waitFor({
      timeout: 10000,
    });

    await page.getByRole('button', { name: /^Sign Out$/i }).first().click();
    await page.waitForURL('**/auth**', { timeout: 10000 });

    // 4. Coordinator Journey (using promoted account): Coordinator portal -> MapLibre filters -> AI Operations run -> Human Approve -> Verification -> 403 /admin
    console.log(`[E2E] 4. Executing Coordinator Journey (${RES_EMAIL} promoted)...`);
    await page.getByLabel(/Work or Resident Email/i).fill(RES_EMAIL);
    await page.getByLabel(/^Password$/i).fill(RES_PASSWORD);
    await page.getByRole('button', { name: /^Sign In to Workspace$/i }).click();
    await page.waitForURL('**/coordinator', { timeout: 15000 });

    // Create live incident in Oracle
    const incCode = `INC-E2E-${String(Date.now()).slice(-4)}`;
    await page.getByLabel('Incident code').fill(incCode);
    await page.getByLabel('Incident title').fill('Riverbank Pump Station Surge');
    await page.getByRole('button', { name: /^Create Incident$/i }).click();
    await page.getByText(/Riverbank Pump Station Surge/i).first().waitFor({ timeout: 10000 });

    // Navigate to MapLibre Geospatial Map & exercise filters + layers
    await page.getByRole('link', { name: /Disaster Map/i }).click();
    await page.waitForURL('**/map', { timeout: 10000 });
    await page.getByLabel('Filter by severity').selectOption('High & Critical');
    await page.getByLabel('Filter by region').selectOption('All Sectors');
    await page.locator('.maplibregl-map, canvas, img').first().waitFor({ timeout: 10000 });

    // Navigate to AI Operations & trigger 4-agent pipeline run
    await page.getByRole('link', { name: /AI Operations/i }).click();
    await page.waitForURL('**/ai-operations', { timeout: 10000 });
    await page.getByRole('button', { name: /Run Agent Pipeline/i }).click();
    await page.getByText(/completed stage 'awaiting_human_approval'/i).waitFor({ timeout: 60000 });
    await page.getByText(/EVIDENCE/i).first().waitFor({ timeout: 10000 });

    // Return to Coordinator Command Centre -> Approve proposal & run Verification Agent
    await page.getByRole('link', { name: /Command Centre/i }).first().click();
    await page.waitForURL('**/coordinator', { timeout: 10000 });

    const pendingCard = page
      .locator('aside article:has(footer button:not([disabled]))')
      .first();
    await pendingCard.waitFor({ timeout: 10000 });
    const metaText = (await pendingCard.locator('h3 + p').textContent()) || '';
    const taskId = metaText.split('•')[0].trim();
    assert.ok(taskId.length > 0, `Expected task ID in proposal metadata, got '${metaText}'`);

    await pendingCard
      .locator('footer button:not([disabled])')
      .filter({ hasNotText: /Reject/i })
      .first()
      .click();
    await page.getByText(/marked 'approved' in Oracle TASK_APPROVALS/i).waitFor({
      timeout: 10000,
    });

    await page.getByLabel('Task ID to verify').fill(taskId);
    await page
      .getByLabel('Field completion notes')
      .fill('E2E field unit stabilized sector drainage');
    await page.getByRole('button', { name: /Run Verification Agent/i }).click();
    await page.getByText(/Verification recorded:/i).waitFor({ timeout: 10000 });

    // Confirm Coordinator STILL receives 403 on /admin
    await page.goto(`${BASE_URL}/admin`, { waitUntil: 'networkidle' });
    await page.getByRole('heading', { name: /Permission Required \(403\)/i }).waitFor({
      timeout: 10000,
    });

    console.log(
      `[E2E] ALL 3 JOURNEYS PASSED! (consoleErrors=${consoleErrors.length}, pageErrors=${pageErrors.length})`,
    );
    if (pageErrors.length > 0) {
      throw new Error(`Uncaught page errors detected: ${pageErrors.join(' | ')}`);
    }
  } finally {
    await browser.close();
  }
}

run().catch((err) => {
  console.error('[E2E] FAILED:', err);
  process.exit(1);
});
