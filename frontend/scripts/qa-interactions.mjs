import { chromium } from 'playwright';
import fs from 'node:fs';

const base = 'http://127.0.0.1:5173';
const outDir = new URL('../screenshots/', import.meta.url);
fs.mkdirSync(outDir, { recursive: true });

const browser = await chromium.launch();
const errors = [];
const notes = [];

function watch(page, label) {
  page.on('console', (message) => {
    if (message.type() === 'error') errors.push(`[${label}] ${message.text()}`);
  });
  page.on('pageerror', (error) => errors.push(`[${label}] pageerror: ${error.message}`));
  page.on('response', (response) => {
    if (response.status() >= 400) errors.push(`[${label}] HTTP ${response.status()} ${response.url()}`);
  });
}

async function shot(page, name) {
  await page.waitForTimeout(450);
  await page.screenshot({ path: new URL(`${name}.png`, outDir).pathname });
}

const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
const page = await context.newPage();
watch(page, 'main');

await page.goto(`${base}/login`);
await page.getByLabel('Username').fill('admin');
await page.getByLabel(/^Password/).fill('spiffo-admin');
await page.getByRole('button', { name: /open panel/i }).click();
await page.waitForURL('**/servers/*/dashboard', { timeout: 15000 });
await page.getByText('All systems').first().waitFor();

// Command palette
await page.keyboard.press('Control+k');
await page.getByPlaceholder('Search pages, actions, servers…').waitFor();
await page.getByPlaceholder('Search pages, actions, servers…').fill('console');
await shot(page, 'palette-1440x900');
await page.keyboard.press('Enter');
await page.waitForURL('**/console');
notes.push('command palette navigated to console');

// Console command
const commandInput = page.getByLabel('Console command');
await commandInput.fill('players');
await commandInput.press('Enter');
await page.waitForTimeout(800);
const statusText = await page.locator('[role="status"]').last().innerText().catch(() => '');
notes.push(`console command status: ${statusText.slice(0, 80)}`);
await shot(page, 'console-after-command-1440x900');

// Navigate via sidebar to Players
await page.getByRole('link', { name: 'Players' }).click();
await page.waitForURL('**/players');
await page.getByText('Mara Voss').first().waitFor();
await page.getByRole('button', { name: /Mara Voss/ }).first().click();
await page.getByRole('dialog', { name: /Mara Voss/i }).waitFor();
await shot(page, 'player-drawer-1440x900');
notes.push('player drawer opened');
await page.getByRole('button', { name: 'Close panel' }).click();

// Ban modal
const firstActions = page.getByRole('button', { name: 'Player actions' }).first();
await firstActions.click();
await page.getByRole('button', { name: 'Ban with reason' }).click();
await page.getByRole('dialog', { name: 'Ban survivor' }).waitFor();
await shot(page, 'ban-modal-1440x900');
notes.push('ban modal opened');
await page.getByRole('button', { name: 'Cancel' }).last().click();

// Broadcast
await page.getByRole('button', { name: /broadcast/i }).first().click();
await page.getByRole('dialog', { name: /Broadcast to the server/ }).waitFor();
await page.getByLabel('Message').fill('Server restarts in 10 minutes. Find a bed and log out safe.');
await shot(page, 'broadcast-modal-1440x900');
await page.getByRole('button', { name: /Send broadcast/ }).click();
await page.waitForTimeout(800);
notes.push('broadcast submitted');

// Config unsaved + advanced
await page.getByRole('link', { name: 'Configuration' }).click();
await page.waitForURL('**/config');
await page.getByText('Public server name').first().waitFor();
const publicName = page.getByLabel('Public server name').first();
await publicName.fill('Riverside Requiem [EU · QA]');
await page.getByText(/unsaved change/).first().waitFor();
await shot(page, 'config-unsaved-1440x900');
await page.getByRole('switch', { name: /Advanced/ }).click();
await page.waitForTimeout(500);
await shot(page, 'config-advanced-1440x900');
notes.push('config dirty state and advanced toggle rendered');
await page.getByRole('button', { name: 'Discard' }).last().click();
await page.getByRole('button', { name: 'Discard changes' }).click();
await page.waitForTimeout(500);

// Raw editor
await page.getByRole('tab', { name: /Raw editor/ }).click();
await page.getByText('verbatim write', { exact: false }).waitFor();
await page.waitForTimeout(800);
await shot(page, 'config-raw-1440x900');
notes.push('raw editor loaded');

// Backups create + progress + SSE completion
await page.getByRole('link', { name: 'Backups' }).click();
await page.waitForURL('**/backups');
await page.getByText('Scheduled · nightly').first().waitFor();
await page.getByRole('button', { name: /New backup/ }).click();
await page.getByRole('dialog', { name: 'Create backup' }).waitFor();
await page.getByLabel('Label').fill('QA checkpoint');
await shot(page, 'backup-create-1440x900');
await page.getByRole('button', { name: /Start backup/ }).click();
await page.getByText('QA checkpoint').first().waitFor({ timeout: 10000 });
await page.waitForTimeout(500);
await shot(page, 'backup-running-1440x900');
const toastCountBefore = await page.locator('[role="status"]').count();
await page.waitForTimeout(5200);
await shot(page, 'backup-completed-1440x900');
notes.push(`backup created; status nodes ${toastCountBefore}`);

// Mods add + toggle
await page.getByRole('link', { name: 'Mods' }).click();
await page.waitForURL('**/mods');
await page.getByText('Craft Helper').first().waitFor();
await page.getByRole('button', { name: /Add mods/ }).first().click();
await page.getByRole('dialog', { name: 'Add workshop mods' }).waitFor();
await page.getByRole('tab', { name: /Search Steam/ }).click();
await page.waitForTimeout(700);
await shot(page, 'mods-add-modal-1440x900');
await page.getByRole('button', { name: 'Cancel' }).last().click();
const enableSwitch = page.getByRole('switch').first();
await enableSwitch.click();
await page.waitForTimeout(700);
await page.getByText('Restart required to apply changes').waitFor();
await shot(page, 'mods-restart-banner-1440x900');
notes.push('mods toggle triggered restart banner');

// 404
await page.goto(`${base}/this-road-is-blocked`);
await page.getByText('This road is blocked.').waitFor();
await shot(page, '404-1440x900');

// Mobile nav
await page.setViewportSize({ width: 390, height: 844 });
await page.goto(`${base}/system`);
await page.waitForTimeout(800);
await page.getByRole('button', { name: 'Open navigation' }).click();
await page.waitForTimeout(350);
await shot(page, 'mobile-nav-390x844');
notes.push('mobile nav opened');

// Setup page in a fresh context
const setupContext = await browser.newContext({ viewport: { width: 1440, height: 900 } });
await setupContext.addInitScript(() => localStorage.setItem('spiffo:mock:force-setup', '1'));
const setupPage = await setupContext.newPage();
watch(setupPage, 'setup');
await setupPage.goto(`${base}/setup`);
await setupPage.locator('h1').filter({ hasText: 'Build the' }).waitFor();
await setupPage.waitForTimeout(700);
await setupPage.screenshot({ path: new URL('setup-1440x900.png', outDir).pathname });
notes.push('setup page rendered');

fs.writeFileSync(new URL('qa-interactions.txt', outDir), JSON.stringify({ errors, notes }, null, 2));
console.log(JSON.stringify({ errors, notes }, null, 2));
await setupContext.close();
await context.close();
await browser.close();