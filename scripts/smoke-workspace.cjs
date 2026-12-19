// Browser-only smoke test for an isolated Darkwolf runtime.
// Usage: node scripts/smoke-workspace.cjs <runtime-folder> <new-run-folder>
const assert = require('node:assert/strict');
const crypto = require('node:crypto');
const fs = require('node:fs');
const http = require('node:http');
const path = require('node:path');
const {spawn} = require('node:child_process');
const {chromium} = require('../darkwolf/webui/node_modules/playwright-core');

const [runtimeArg, runArg] = process.argv.slice(2);
if (process.platform !== 'win32' || !runtimeArg || !runArg) {
  throw Error('Provide a Windows runtime folder and a new run folder.');
}
const runtime = path.resolve(runtimeArg);
const run = path.resolve(runArg);
const executable = path.join(runtime, 'chrome.exe');
if (!fs.existsSync(executable) || fs.existsSync(run)) {
  throw Error('chrome.exe must exist and the run folder must be unused.');
}
fs.mkdirSync(run, {recursive: true});
const id = crypto.randomUUID().slice(0, 8);
const titles = {alpha: `Darkwolf Alpha ${id}`, beta: `Darkwolf Beta ${id}`};
const server = http.createServer((req, res) => {
  const title = titles[req.url.slice(1)];
  if (!title) return res.writeHead(404).end();
  res.writeHead(200, {'Content-Type': 'text/html; charset=utf-8'});
  res.end(`<!doctype html><title>${title}</title><h1>${title}</h1>`);
});
const delay = ms => new Promise(resolve => setTimeout(resolve, ms));
async function until(check, description, timeout = 120000) {
  const deadline = Date.now() + timeout;
  while (Date.now() < deadline) {
    const result = await check();
    if (result) return result;
    await delay(250);
  }
  throw Error(`Timed out waiting for ${description}`);
}
async function nativeTree(inspector, title) {
  let rows = [];
  const rowId = await until(async () => {
    await inspector.goto('chrome://accessibility/', {waitUntil: 'domcontentloaded'});
    rows = await inspector.evaluate(() =>
      [...document.querySelectorAll('#browsers .row')].map(row => ({
        id: row.id, text: row.textContent || '',
      })));
    return rows.find(row => row.text.includes(title))?.id;
  }, `browser accessibility row for ${title}`).catch(error => {
    throw Error(`${error.message}. Rows: ${rows.map(row => row.text.slice(0, 100)).join(' | ')}`);
  });
  await inspector.evaluate(id => {
    const button = document.getElementById(`${id}-showOrRefreshTree`);
    if (!button) throw Error('Native tree button missing');
    button.click();
  }, rowId);
  return until(async () => {
    const tree = await inspector.evaluate(id =>
      document.getElementById(`${id}-tree`)?.textContent || '', rowId);
    return tree.trim() || null;
  }, 'native accessibility tree');
}
async function testMode(base, disabled) {
  const profile = path.join(run, disabled ? 'disabled' : 'enabled');
  fs.mkdirSync(profile);
  const logPath = path.join(profile, 'startup.log');
  const log = fs.openSync(logPath, 'w');
  const args = [
    '--no-first-run', '--no-default-browser-check', '--disable-background-networking',
    '--disable-component-update', '--disable-sync', '--disable-extensions',
    '--enable-logging=stderr', '--remote-debugging-port=0',
    `--user-data-dir=${profile}`,
  ];
  if (disabled) args.push(
    '--disable-features=DarkwolfAgentActions,DarkwolfAgentActivity,DarkwolfUsageDashboard');
  args.push(`${base}/alpha`);
  let child, browser, spawnError;
  try {
    try {
      child = spawn(executable, args, {stdio: ['ignore', log, log], windowsHide: false});
      child.on('error', error => { spawnError = error; });
    } finally { fs.closeSync(log); }
    const port = await until(() => {
      if (spawnError) throw spawnError;
      if (child.exitCode !== null) throw Error(`Browser exited ${child.exitCode}. See ${logPath}`);
      try { return fs.readFileSync(path.join(profile, 'DevToolsActivePort'), 'utf8').split(/\r?\n/)[0]; }
      catch { return null; }
    }, `DevTools startup. Log: ${logPath}`, 180000);
    browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`, {timeout: 90000});
    console.log('Connected to isolated browser.');
    const context = browser.contexts()[0];
    const alpha = await until(() => context.pages().find(p => p.url() === `${base}/alpha`), 'alpha tab');
    await alpha.waitForLoadState('domcontentloaded');
    assert.equal(await alpha.title(), titles.alpha);
    console.log('Alpha tab loaded.');
    const beta = await context.newPage();
    await beta.goto(`${base}/beta`, {waitUntil: 'domcontentloaded'});
    assert.equal(await beta.title(), titles.beta);
    await beta.bringToFront();
    console.log('Beta tab loaded and activated.');
    const cdp = await browser.newBrowserCDPSession();
    const [inspector] = await Promise.all([
      context.waitForEvent('page', {timeout: 90000}),
      cdp.send('Target.createTarget', {url: 'chrome://accessibility/', newWindow: true}),
    ]);
    await inspector.waitForLoadState('domcontentloaded');
    console.log('Accessibility inspector opened.');
    const tree = await nativeTree(inspector, titles.beta);
    fs.writeFileSync(path.join(profile, 'native-tree.txt'), tree);
    for (const label of ['DARKWOLF', 'Address and search', 'Menu', 'Darkwolf Agent',
                         'Agent provider', 'Agent task', 'Prepare review',
                         titles.alpha, titles.beta]) {
      assert(tree.includes(label), `Missing native control: ${label}`);
    }
    for (const label of ['Allow action proposals for selected pages',
                         'Activity and permissions', 'Usage dashboard']) {
      assert.equal(tree.includes(label), !disabled, `Unexpected visibility for ${label}`);
    }
    await cdp.detach();
    console.log(`${disabled ? 'Disabled' : 'Enabled'} feature controls and native shell passed.`);
  } finally {
    if (browser) {
      try {
        const session = await browser.newBrowserCDPSession();
        await session.send('Browser.close');
      } catch {}
      try { await browser.close(); } catch {}
    }
    if (child && child.exitCode === null) child.kill();
  }
}
(async () => {
  await new Promise((resolve, reject) => {
    server.once('error', reject);
    server.listen(0, '127.0.0.1', resolve);
  });
  const base = `http://127.0.0.1:${server.address().port}`;
  try {
    await testMode(base, false);
    await testMode(base, true);
  } finally {
    server.closeAllConnections();
    server.close();
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
