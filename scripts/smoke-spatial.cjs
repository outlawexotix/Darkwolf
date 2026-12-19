// Inspect the native Darkwolf shell in an isolated, headful browser.
// Usage: node scripts/smoke-spatial.cjs <installation-folder> <new-profile-folder> [--test-orbit]
// Requires npm ci --prefix darkwolf/webui. The profile is retained for inspection.
// This exercises browser navigation and the native accessibility tree. Physical
// pointer gestures, compositor output, and hit testing require a desktop test.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const http = require('node:http');
const path = require('node:path');
const crypto = require('node:crypto');
const {spawn, execFileSync} = require('node:child_process');
const {chromium} = require('../darkwolf/webui/node_modules/playwright-core');

const [appArg, profileArg, orbitArg, ...extraArgs] = process.argv.slice(2);
if (process.platform !== 'win32' || !appArg || !profileArg ||
    (orbitArg && orbitArg !== '--test-orbit') || extraArgs.length) {
  throw Error('Run on Windows with an installation folder, a new profile folder, and optional --test-orbit.');
}
const app = path.resolve(appArg);
const profile = path.resolve(profileArg);
const executable = path.join(app, 'chrome.exe');
if (!fs.existsSync(executable) || fs.existsSync(profile)) {
  throw Error('chrome.exe must exist and the profile folder must be unused.');
}
fs.mkdirSync(profile, {recursive: true});

const run = crypto.randomUUID().slice(0, 8);
const titles = {
  one: `Darkwolf Spatial Alpha ${run}`,
  two: `Darkwolf Spatial Beta ${run}`,
  updated: `Darkwolf Spatial Beta Updated ${run}`,
};
const server = http.createServer((req, res) => {
  const title = titles[req.url.slice(1)];
  if (!title) { res.writeHead(404).end(); return; }
  res.writeHead(200, {'Content-Type': 'text/html; charset=utf-8'});
  res.end(`<!doctype html><title>${title}</title><h1>${title}</h1>`);
});
const delay = ms => new Promise(resolve => setTimeout(resolve, ms));
async function until(test, description, timeout = 90000) {
  const end = Date.now() + timeout;
  while (Date.now() < end) {
    const value = await test();
    if (value) return value;
    await delay(250);
  }
  throw Error(`Timed out waiting for ${description}`);
}

async function targetFor(context, page) {
  const session = await context.newCDPSession(page);
  try { return (await session.send('Target.getTargetInfo')).targetInfo.targetId; }
  finally { await session.detach(); }
}

// Chromium's accessibility page can dump the native Views tree of another
// browser window. Refresh the inspector after each source-tab activation so
// its window title and session ID are current.
async function nativeTree(inspector, title) {
  let lastRows = '';
  const rowId = await until(async () => {
    await inspector.goto('chrome://accessibility/', {waitUntil: 'domcontentloaded'});
    const rows = await inspector.evaluate(() =>
      [...document.querySelectorAll('#browsers .row')].map(row => ({
        id: row.id, text: row.textContent || '',
      })));
    lastRows = rows.map(row => row.text.slice(0, 160)).join(' | ');
    return rows.find(row => row.text.includes(title))?.id;
  }, `native browser row for ${title}`, 60000).catch(error => {
    throw Error(`${error.message}. Browser rows: ${lastRows}`);
  });
  await inspector.evaluate(id => {
    const button = document.getElementById(`${id}-showOrRefreshTree`);
    if (!button) throw Error('Native accessibility tree button missing');
    button.click();
  }, rowId);
  return until(async () => {
    const tree = await inspector.evaluate(id =>
      document.getElementById(`${id}-tree`)?.textContent || '', rowId);
    return tree.trim() ? tree : null;
  }, `native accessibility tree for ${title}`, 60000);
}

function checkShell(tree, expectedTitles) {
  for (const name of ['DARKWOLF', 'Address and search', 'Orbit left', 'Orbit right',
                       'Menu', 'Darkwolf Agent', 'Agent provider', 'Agent task',
                       'Prepare review', ...expectedTitles]) {
    assert(tree.includes(name), `Missing native accessible name ${JSON.stringify(name)}. ` +
      `Tree excerpt: ${tree.slice(0, 3000)}`);
  }
}

(async () => {
  let child, browser;
  try {
    await new Promise((resolve, reject) => {
      server.once('error', reject);
      server.listen(0, '127.0.0.1', resolve);
    });
    const base = `http://127.0.0.1:${server.address().port}`;
    // Directly start the bundled browser to keep ownership of the test process.
    // Never attach to the user's existing browser or profile.
    const startupLog = path.join(profile, 'startup-test.log');
    const log = fs.openSync(startupLog, 'w');
    try {
      child = spawn(executable, [
        '--no-first-run', '--no-default-browser-check', '--disable-background-networking',
        // Keep this shell test independent of background extension workers.
        '--disable-extensions', '--enable-logging=stderr', '--remote-debugging-port=0',
        `--user-data-dir=${profile}`, `${base}/one`,
      ], {stdio: ['ignore', log, log], windowsHide: false});
    } finally {
      fs.closeSync(log);
    }
    let spawnError;
    child.on('error', error => { spawnError = error; });
    const port = await until(() => {
      if (spawnError) throw spawnError;
      if (child.exitCode !== null) throw Error(`Browser exited with ${child.exitCode}. Log: ${startupLog}`);
      try { return fs.readFileSync(path.join(profile, 'DevToolsActivePort'), 'utf8').split(/\r?\n/)[0]; }
      catch { return null; }
    }, `DevTools startup. Log: ${startupLog}`, 180000);
    browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`, {timeout: 90000});
    const context = browser.contexts()[0];
    const first = await until(() => context.pages().find(p => p.url() === `${base}/one`), 'first tab');
    await first.waitForLoadState('domcontentloaded');
    assert.equal(await first.title(), titles.one);
    const second = await context.newPage();
    await second.goto(`${base}/two`, {waitUntil: 'domcontentloaded'});
    assert.equal(await second.title(), titles.two);

    const cdp = await browser.newBrowserCDPSession();
    const oneTarget = await targetFor(context, first);
    const twoTarget = await targetFor(context, second);
    const oneWindow = await cdp.send('Browser.getWindowForTarget', {targetId: oneTarget});
    const twoWindow = await cdp.send('Browser.getWindowForTarget', {targetId: twoTarget});
    assert.equal(oneWindow.windowId, twoWindow.windowId, 'Source tabs must share a window');

    await second.bringToFront();
    execFileSync('powershell.exe', [
      '-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File',
      path.join(__dirname, 'check-native-agent-panel.ps1'),
      '-BrowserProcessId', String(child.pid), '-WindowTitle', titles.two,
    ], {stdio: 'inherit', timeout: 120000});
    const [inspector] = await Promise.all([
      context.waitForEvent('page', {timeout: 90000}),
      cdp.send('Target.createTarget', {url: 'chrome://accessibility/', newWindow: true}),
    ]);
    await inspector.waitForLoadState('domcontentloaded');
    const inspectorWindow = await cdp.send('Browser.getWindowForTarget', {
      targetId: await targetFor(context, inspector),
    });
    assert.notEqual(inspectorWindow.windowId, oneWindow.windowId, 'Inspector must be in a separate window');

    const initial = await nativeTree(inspector, titles.two);
    checkShell(initial, [titles.one, titles.two]);
    console.log('Native spatial controls and both panel titles are accessible.');

    // Exercise the native StepOrbit callback (CDP tab activation alone does
    // not cover it). The helper targets only this isolated browser process.
    if (orbitArg === '--test-orbit') {
      execFileSync('powershell.exe', [
        '-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File',
        path.join(__dirname, 'check-orbit-selection.ps1'),
        '-BrowserProcessId', String(child.pid), '-FirstTitle', titles.one,
        '-SecondTitle', titles.two,
      ], {stdio: 'inherit', timeout: 200000});
    }

    await first.bringToFront();
    const selected = await nativeTree(inspector, titles.one);
    checkShell(selected, [titles.one, titles.two]);
    console.log('Source tab activation preserved the native spatial shell.');

    await second.bringToFront();
    await second.goto(`${base}/updated`, {waitUntil: 'domcontentloaded'});
    assert.equal(await second.title(), titles.updated);
    const updated = await nativeTree(inspector, titles.updated);
    checkShell(updated, [titles.one, titles.updated]);
    console.log('Live navigation updated the native panel title.');
    await cdp.detach();
  } finally {
    if (browser) {
      try { const session = await browser.newBrowserCDPSession(); await session.send('Browser.close'); }
      catch {}
      try { await browser.close(); } catch {}
    }
    if (child && child.exitCode === null) child.kill();
    server.closeAllConnections();
    server.close();
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
