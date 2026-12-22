import { chromium } from 'playwright';
import fs from 'node:fs';

const base = 'http://127.0.0.1:5173';
const outDir = new URL('../screenshots/', import.meta.url);
fs.mkdirSync(outDir, { recursive: true });

const browser = await chromium.launch();
const errors = [];
const warnings = [];
const overflow = [];

function watch(page, label) {
  page.on('console', (message) => {
    const text = message.text();
    if (message.type() === 'error') errors.push(`[${label}] console: ${text}`);
    if (message.type() === 'warning') warnings.push(`[${label}] ${text}`);
  });
  page.on('pageerror', (error) => errors.push(`[${label}] pageerror: ${error.message}`));
  page.on('response', (response) => {
    if (response.status() >= 400) errors.push(`[${label}] HTTP ${response.status()} ${response.url()}`);
  });
}

async function snap(page, name) {
  await page.waitForTimeout(600);
  await page.screenshot({ path: new URL(`${name}.png`, outDir).pathname, fullPage: false });
}

// Login at desktop and mobile (public, separate contexts)
for (const [name, viewport] of [
  ['login-1440x900', { width: 1440, height: 900 }],
  ['login-390x844', { width: 390, height: 844 }],
]) {
  const context = await browser.newContext({ viewport });
  const page = await context.newPage();
  watch(page, name);
  await page.goto(`${base}/login`);
  await page.getByText('Back in the control room.').waitFor();
  await page.waitForTimeout(700);
  await snap(page, name);
  await context.close();
}

const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
const page = await context.newPage();
watch(page, 'desktop');
await page.goto(`${base}/login`);
await page.getByLabel('Username').fill('admin');
await page.getByLabel(/^Password/).fill('spiffo-admin');
await page.getByRole('button', { name: /open panel/i }).click();
await page.waitForURL('**/servers/*/dashboard', { timeout: 15000 });
await page.waitForSelector('text=All systems', { timeout: 15000 });
const serverUrl = new URL(page.url());
const parts = serverUrl.pathname.split('/');
const serverId = parts[2];
const routes = [
  ['dashboard', 'dashboard', 'All systems'],
  ['console', 'console', 'Live tail'],
  ['players', 'players', 'Mara Voss'],
  ['config', 'config', 'Public server name'],
  ['backups', 'backups', 'Scheduled · nightly'],
  ['mods', 'mods', 'Craft Helper'],
  ['settings', 'settings', 'Network & RCON'],
  ['system', 'system', 'Docker runtime'],
];

for (const [name, path, marker] of routes) {
  await page.goto(path === 'system' ? `${base}/system` : `${base}/servers/${serverId}/${path}`);
  await page.getByText(marker, { exact: false }).first().waitFor({ timeout: 15000 }).catch(() => {});
  await page.waitForTimeout(path === 'console' ? 2000 : 900);
  await snap(page, `${name}-1440x900`);
  const dims = await page.evaluate(() => ({
    scrollWidth: document.documentElement.scrollWidth,
    innerWidth: window.innerWidth,
  }));
  if (dims.scrollWidth > dims.innerWidth + 1) {
    overflow.push(`[desktop ${name}] scrollWidth ${dims.scrollWidth} > ${dims.innerWidth}`);
  }
}

// Mobile pass, same authenticated context
await page.setViewportSize({ width: 390, height: 844 });
const mobileRoutes = [
  ['dashboard', 'dashboard', 'All systems'],
  ['console', 'console', 'Live tail'],
  ['players', 'players', 'Mara Voss'],
  ['config', 'config', 'Public server name'],
  ['backups', 'backups', 'Scheduled · nightly'],
  ['mods', 'mods', 'Craft Helper'],
  ['system', 'system', 'Docker runtime'],
];
for (const [name, path, marker] of mobileRoutes) {
  await page.goto(path === 'system' ? `${base}/system` : `${base}/servers/${serverId}/${path}`);
  await page.getByText(marker, { exact: false }).first().waitFor({ timeout: 15000 }).catch(() => {});
  await page.waitForTimeout(path === 'console' ? 1800 : 800);
  await snap(page, `${name}-390x844`);
  const dims = await page.evaluate(() => ({
    scrollWidth: document.documentElement.scrollWidth,
    innerWidth: window.innerWidth,
  }));
  if (dims.scrollWidth > dims.innerWidth + 1) {
    overflow.push(`[mobile ${name}] scrollWidth ${dims.scrollWidth} > ${dims.innerWidth}`);
  }
}

// System is a top-level route
await page.goto(`${base}/system`);
await page.getByText('Docker runtime', { exact: false }).first().waitFor({ timeout: 15000 }).catch(() => {});
await page.waitForTimeout(700);
await snap(page, 'system-390x844');

fs.writeFileSync(new URL('qa-log.txt', outDir), [
  'ERRORS',
  ...errors,
  '',
  'WARNINGS',
  ...warnings.slice(0, 80),
  '',
  'OVERFLOW',
  ...overflow,
].join('\n'));

console.log(JSON.stringify({ serverId, errors, warnings: warnings.slice(0, 20), overflow }, null, 2));
await context.close();
await browser.close();