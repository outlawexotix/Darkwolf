// Verify the packaged launcher with an unused profile and a loopback page.
// Usage: node scripts/smoke-launcher.cjs <browser-folder> <new-profile-folder>
const assert = require('node:assert/strict');
const fs = require('node:fs');
const http = require('node:http');
const path = require('node:path');
const {spawn, spawnSync} = require('node:child_process');

const [folder, profileArg, ...extra] = process.argv.slice(2);
if (process.platform !== 'win32' || !folder || !profileArg || extra.length) {
  throw Error('Pass a browser folder and an unused profile folder on Windows.');
}
const app = path.resolve(folder);
const profile = path.resolve(profileArg);
const launcher = path.join(app, 'Darkwolf.exe');
if (!fs.existsSync(launcher) || !fs.existsSync(path.join(app, 'chrome.exe')) || fs.existsSync(profile)) {
  throw Error('The launcher and browser must exist and the profile must be unused.');
}
fs.mkdirSync(profile, {recursive: true});
const logPath = path.join(profile, 'launcher-test.log');
const log = fs.openSync(logPath, 'w');
const server = http.createServer((req, res) => {
  res.writeHead(200, {'Content-Type': 'text/html; charset=utf-8'});
  res.end('<!doctype html><title>Darkwolf launcher smoke</title><h1>Launcher smoke</h1>');
});
const delay = ms => new Promise(resolve => setTimeout(resolve, ms));

// Connect only to the test page. Playwright's browser-wide auto-attachment
// also waits for unrelated Chromium targets during first-run startup.
async function connectSocket(url) {
  const socket = new WebSocket(url);
  await new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(Error('DevTools socket timed out.')), 90000);
    socket.addEventListener('open', () => { clearTimeout(timer); resolve(); }, {once: true});
    socket.addEventListener('error', () => { clearTimeout(timer); reject(Error('DevTools socket failed.')); }, {once: true});
  });
  return socket;
}

async function sendCommand(socket, method, params = {}) {
  const id = 1;
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => finish(Error(`DevTools command timed out: ${method}`)), 90000);
    function finish(error, value) {
      clearTimeout(timer);
      socket.removeEventListener('message', onMessage);
      error ? reject(error) : resolve(value);
    }
    function onMessage(event) {
      const message = JSON.parse(event.data);
      if (message.id !== id) return;
      finish(message.error ? Error(message.error.message) : null, message.result);
    }
    socket.addEventListener('message', onMessage);
    socket.send(JSON.stringify({id, method, params}));
  });
}

(async () => {
  let socket, child, launchError;
  try {
    await new Promise((resolve, reject) => {
      server.once('error', reject);
      server.listen(0, '127.0.0.1', resolve);
    });
    const url = `http://127.0.0.1:${server.address().port}/`;
    child = spawn(launcher, ['--remote-debugging-port=0', '--enable-logging=stderr',
      '--disable-background-networking', '--disable-extensions', `--user-data-dir=${profile}`, url],
    {stdio: ['ignore', log, log]});
    child.on('error', error => { launchError = error; });
    child.on('exit', code => { if (code) launchError = Error(`Launcher exited with ${code}.`); });
    let port;
    const deadline = Date.now() + 180000;
    while (Date.now() < deadline && !port) {
      if (launchError) throw launchError;
      try { port = fs.readFileSync(path.join(profile, 'DevToolsActivePort'), 'utf8').split(/\r?\n/)[0]; }
      catch {}
      if (!port) await delay(250);
    }
    if (!port) throw Error('Browser startup timed out.');
    let target;
    const pageDeadline = Date.now() + 120000;
    while (!target && Date.now() < pageDeadline) {
      try {
        const response = await fetch(`http://127.0.0.1:${port}/json/list`, {signal: AbortSignal.timeout(10000)});
        target = (await response.json()).find(p => p.type === 'page' && p.url === url);
      } catch {}
      if (!target) await delay(250);
    }
    assert(target, 'The launcher did not open the requested page.');
    socket = await connectSocket(target.webSocketDebuggerUrl);
    let title;
    const titleDeadline = Date.now() + 120000;
    do {
      const result = await sendCommand(socket, 'Runtime.evaluate', {
        expression: 'document.title', returnByValue: true,
      });
      title = result.result.value;
      if (title !== 'Darkwolf launcher smoke') await delay(250);
    } while (title !== 'Darkwolf launcher smoke' && Date.now() < titleDeadline);
    assert.equal(title, 'Darkwolf launcher smoke');
    console.log('Launcher started the browser and opened the loopback page.');
  } finally {
    if (socket) {
      if (socket.readyState === WebSocket.OPEN) {
        socket.send(JSON.stringify({id: 2, method: 'Browser.close'}));
        await delay(500);
      }
      socket.close();
    }
    if (child && child.exitCode === null) {
      child.kill();
    }
    // The launcher exits after spawning. Clean up only a browser using this
    // exact test profile and executable if startup failed before CDP attached.
    {
      const cleanup = `Get-CimInstance Win32_Process -Filter "Name='chrome.exe'" | Where-Object { $_.ExecutablePath -eq $env:DW_TEST_EXE -and $_.CommandLine -and $_.CommandLine.Contains($env:DW_TEST_PROFILE) } | ForEach-Object { & taskkill.exe /PID $_.ProcessId /T /F 2>$null | Out-Null }`;
      spawnSync('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', cleanup], {
        env: {...process.env, DW_TEST_EXE: path.join(app, 'chrome.exe'), DW_TEST_PROFILE: profile},
        stdio: 'ignore', timeout: 30000,
      });
    }
    fs.closeSync(log);
    server.closeAllConnections();
    server.close();
  }
})().catch(error => { console.error(error.message, `Log: ${logPath}`); process.exitCode = 1; });
