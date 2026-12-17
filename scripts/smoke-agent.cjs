// Exercise the installed browser against a local streaming provider.
// Usage: node scripts/smoke-agent.cjs <installation-folder> <new-profile-folder>
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const http = require('node:http');
const https = require('node:https');
const os = require('node:os');
const crypto = require('node:crypto');
const readline = require('node:readline');
const {spawn, spawnSync} = require('node:child_process');
// Install the pinned test dependency with npm ci --prefix darkwolf/webui.
const {chromium} = require('../darkwolf/webui/node_modules/playwright-core');
const [app, profile, ...options] = process.argv.slice(2);
const testCredentials = options.includes('--test-credentials');
const testGoogle = options.includes('--test-google');
if (!app || !profile || fs.existsSync(profile)) {
  throw Error('Pass an installation folder and a new, unused profile folder.');
}
const delay = ms => new Promise(resolve => setTimeout(resolve, ms));
const requests = [];
const googleRequests = [];
let googleServer, googleTemp;
if (testGoogle) {
  googleTemp = fs.mkdtempSync(path.join(os.tmpdir(), 'darkwolf-google-test-'));
  const key = path.join(googleTemp, 'key.pem');
  const cert = path.join(googleTemp, 'cert.pem');
  const generated = spawnSync(process.env.DARKWOLF_OPENSSL || 'openssl', [
    'req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-keyout', key, '-out', cert,
    '-days', '1', '-subj', '/CN=generativelanguage.googleapis.com',
  ], {windowsHide: true, env: {...process.env, MSYS2_ARG_CONV_EXCL: '*'}});
  if (generated.status !== 0) {
    fs.rmSync(googleTemp, {recursive: true, force: true});
    throw Error('OpenSSL is required for the isolated Google test.');
  }
  googleServer = https.createServer({key: fs.readFileSync(key), cert: fs.readFileSync(cert)}, (req, res) => {
    let body = '';
    req.on('data', chunk => body += chunk);
    req.on('end', () => {
      googleRequests.push({url: req.url, key: req.headers['x-goog-api-key'], body});
      res.writeHead(200, {'Content-Type': 'text/event-stream'});
      res.end('data: {"candidates":[{"content":{"role":"model","parts":[{"text":"Gemini verified"}]},"finishReason":"STOP"}]}\n\n');
    });
  });
}
let cancelled = false;
const server = http.createServer((req, res) => {
  if (req.method === 'POST' && req.url.endsWith('/v1/chat/completions')) {
    let body = '';
    req.on('data', chunk => body += chunk);
    req.on('end', () => {
      requests.push({body, authorization: req.headers.authorization});
      res.writeHead(200, {'Content-Type': 'text/event-stream'});
      if (requests.length === 2) {
        res.on('close', () => { cancelled = !res.writableEnded; });
        res.write(': waiting\n\n');
        return; // The second request is stopped by the test.
      }
      res.end(
          'data: {"choices":[{"index":0,"delta":{"content":"Comparison verified"},"finish_reason":null}]}\n\n' +
          'data: {"choices":[{"index":0,"delta":{},"finish_reason":"stop"}]}\n\n' +
          'data: [DONE]\n\n');
    });
    return;
  }
  const name = req.url.startsWith('/one') ? 'One' : 'Two';
  res.writeHead(200, {'Content-Type': 'text/html'});
  res.end('<!doctype html><title>Darkwolf Source ' + name +
          '</title><h1>Source ' + name + ' text</h1>');
});
let browser, context, launcher, helper, credentialTarget;
function cdp(method, params = {}, session) {
  return session.send(method, params);
}
async function evaluate(session, expression, userGesture = false) {
  const reply = await cdp('Runtime.evaluate',
      {expression, returnByValue: true, userGesture}, session);
  if (reply.exceptionDetails) throw Error(reply.exceptionDetails.text);
  return reply.result.value;
}
async function until(test, description, seconds = 90) {
  for (let i = 0; i < seconds; i++) {
    const value = await test();
    if (value) return value;
    await delay(1000);
  }
  throw Error('Timed out: ' + description);
}
async function attach(url) {
  const page = await context.newPage();
  await page.goto(url, {waitUntil: 'domcontentloaded', timeout: 90000});
  const sessionId = await context.newCDPSession(page);
  return {page, sessionId};
}
async function proposeWithMcp(descriptor, app) {
  const installed = path.join(app, 'plugins', 'mcp', 'darkwolf-mcp.exe');
  const executable = fs.existsSync(installed) ? installed :
      path.resolve('darkwolf/mcp-bridge/target/release/darkwolf-mcp.exe');
  helper = spawn(executable, [], {
    windowsHide: true, stdio: ['pipe', 'pipe', 'pipe'],
    env: {...process.env, DARKWOLF_MCP_PAIRING: descriptor},
  });
  const replies = new Map();
  const lines = readline.createInterface({input: helper.stdout});
  lines.on('line', line => {
    try {
      const reply = JSON.parse(line);
      const callback = replies.get(reply.id);
      if (callback) { replies.delete(reply.id); callback(reply); }
    } catch {}
  });
  function call(id, method, params) {
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => { replies.delete(id); reject(Error('MCP timeout: ' + method)); }, 70000);
      replies.set(id, reply => { clearTimeout(timer); resolve(reply); });
      helper.stdin.write(JSON.stringify({jsonrpc: '2.0', id, method, params}) + '\n');
    });
  }
  try {
    const init = await call(1, 'initialize', {
      protocolVersion: '2025-06-18', capabilities: {}, clientInfo: {name: 'Darkwolf smoke', version: '1'},
    });
    assert(init.result);
    const list = await call(2, 'tools/list', {});
    assert.equal(list.result.tools[0].name, 'propose_comparison');
    const proposal = await call(3, 'tools/call', {
      name: 'propose_comparison', arguments: {prompt: 'Compare from MCP.'},
    });
    assert.equal(proposal.result.isError, false);
  } finally {
    helper.stdin.end();
    lines.close();
    helper = undefined;
  }
}
(async () => {
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  if (googleServer) await new Promise(resolve => googleServer.listen(0, '127.0.0.1', resolve));
  const base = 'http://127.0.0.1:' + server.address().port;
  const endpoint = base + '/smoke-' + crypto.randomUUID() + '/v1/chat/completions';
  try {
    launcher = spawn(path.join(app, 'Darkwolf.exe'), [
      '--headless=new', '--remote-debugging-port=0', '--user-data-dir=' + profile,
      '--disable-background-networking',
      ...(googleServer ? ['--no-proxy-server', '--ignore-certificate-errors',
        '--host-resolver-rules=MAP generativelanguage.googleapis.com 127.0.0.1:' + googleServer.address().port] : []),
      'about:blank',
    ], {windowsHide: true, stdio: 'ignore'});
    launcher.on('error', error => console.error(error.message));
    const port = await until(() => {
      try { return fs.readFileSync(path.join(profile, 'DevToolsActivePort'), 'utf8').split(/\r?\n/); }
      catch { return null; }
    }, 'browser startup', 240);
    browser = await chromium.connectOverCDP('http://127.0.0.1:' + port[0], {timeout: 90000});
    context = browser.contexts()[0];
    const newTab = await context.newPage();
    await newTab.goto('chrome://newtab/', {waitUntil: 'domcontentloaded', timeout: 90000});
    assert.ok(!newTab.url().startsWith('chrome://darkwolf/'),
        'The native shell must not redirect new tabs to the legacy WebUI.');
    await newTab.close();
    console.log('New tabs do not redirect to the legacy Darkwolf WebUI');
    const sourceTabs = [];
    for (const page of ['one', 'two']) {
      const tab = await attach(base + '/' + page);
      sourceTabs.push(tab);
      const title = 'Darkwolf Source ' + (page === 'one' ? 'One' : 'Two');
      await until(() => evaluate(tab.sessionId,
          'document.title === ' + JSON.stringify(title) + ' && document.readyState === "complete"'), page);
    }
    const workspace = await attach('chrome://darkwolf/');
    await workspace.page.bringToFront();
    const s = workspace.sessionId;
    await until(async () => {
      const ready = await evaluate(s, '!!document.querySelector("#open-agent") && ' +
          'document.querySelector("#deck")?.textContent.includes("Darkwolf Source Two")');
      if (!ready) await evaluate(s, 'document.querySelector("#refresh")?.click()', true);
      return ready;
    }, 'workspace tab list');
    await evaluate(s, 'document.querySelector("#open-agent").click()', true);
    await until(() => evaluate(s, 'document.querySelector("#agent-dialog").open && ' +
        'document.querySelectorAll("#agent-tabs input").length >= 2'), 'agent dialog');
    await evaluate(s, `
      (() => {
        const checks = [...document.querySelectorAll('#agent-tabs input')];
        for (const name of ['Source One', 'Source Two']) {
          const check = checks.find(c => c.parentElement.textContent.includes(name));
          if (!check) throw Error('Missing source');
          check.click();
        }
      })()
    `, true);
    await evaluate(s, 'document.querySelector("#pair-agent").click()', true);
    await until(() => evaluate(s, '!document.querySelector("#agent-pairing").hidden'), 'pairing');
    const descriptor = await evaluate(s, 'document.querySelector("#agent-pairing-details").value');
    await evaluate(s, 'document.querySelector("#antigravity-config-button").click()', true);
    const config = JSON.parse(await evaluate(s, 'document.querySelector("#antigravity-config").value'));
    assert.equal(config.mcpServers.darkwolf.env.DARKWOLF_MCP_PAIRING, descriptor);
    assert.equal(path.resolve(config.mcpServers.darkwolf.command),
        path.resolve(app, 'plugins', 'mcp', 'darkwolf-mcp.exe'));
    assert(fs.existsSync(config.mcpServers.darkwolf.command));
    await proposeWithMcp(descriptor, app);
    await until(() => evaluate(s, '!document.querySelector("#agent-proposal").hidden'), 'MCP proposal');
    await evaluate(s, 'document.querySelector("#accept-proposal").click()', true);
    await until(() => evaluate(s, 'document.querySelector("#agent-prompt").value === "Compare from MCP."'), 'copy proposal');
    await evaluate(s, 'document.querySelector("#stop-pairing").click()', true);
    await until(() => evaluate(s, '!document.querySelector("#pair-agent").disabled'), 'end pairing');
    assert.equal(requests.length, 0);
    console.log('Local MCP pairing and proposal passed');
    if (testGoogle) {
      await evaluate(s, `
        (() => {
        const provider = document.querySelector('#agent-provider');
        provider.value = 'gemini'; provider.dispatchEvent(new Event('change'));
        const model = document.querySelector('#agent-model');
        model.value = 'gemini-test'; model.dispatchEvent(new Event('input'));
        document.querySelector('#agent-key').value = 'synthetic-google-key';
        document.querySelector('#agent-prompt').value = 'Compare the sources.';
        document.querySelector('#agent-form').requestSubmit();
        })();
      `, true);
      await until(() => evaluate(s, '!document.querySelector("#agent-review").hidden'), 'Gemini review');
      const body = await evaluate(s, 'document.querySelector("#agent-outbound").textContent');
      assert(JSON.parse(body).contents[0].parts[0].text.includes('Source One text'));
      assert.equal(googleRequests.length, 0);
      await evaluate(s, 'document.querySelector("#approve-agent").click()', true);
      await until(() => evaluate(s, 'document.querySelector("#agent-output").textContent.includes("Gemini verified")'), 'Gemini response');
      assert.equal(googleRequests.length, 1);
      assert.equal(googleRequests[0].url, '/v1beta/models/gemini-test:streamGenerateContent?alt=sse');
      assert.equal(googleRequests[0].key, 'synthetic-google-key');
      assert.equal(googleRequests[0].body, body);
      await until(() => evaluate(s, '!document.querySelector("#agent-fields").disabled'), 'Gemini completion');
      console.log('Gemini review, key header and local streaming response passed');
    }
    await evaluate(s, `
      const provider = document.querySelector('#agent-provider');
      provider.value = 'openai-compatible'; provider.dispatchEvent(new Event('change'));
      document.querySelector('#agent-endpoint').value = ${JSON.stringify(endpoint)};
      document.querySelector('#agent-model').value = 'test-model';
      document.querySelector('#agent-key').value = 'test-key';
      document.querySelector('#agent-prompt').value = 'Compare the two sources.';
    `, true);
    if (testCredentials) {
      credentialTarget = 'Darkwolf/Agent/v1/' + crypto.createHash('sha256')
          .update('openai-compatible\0' + endpoint).digest('hex').toUpperCase();
      await evaluate(s, 'document.querySelector("#agent-save-key").click()', true);
      await until(() => evaluate(s, 'document.querySelector("#agent-use-saved").checked'), 'save test key');
    }
    await evaluate(s, 'document.querySelector("#agent-form").requestSubmit()', true);
    await until(() => evaluate(s, '!document.querySelector("#agent-review").hidden'), 'request review');
    const reviewed = await evaluate(s, 'document.querySelector("#agent-outbound").textContent');
    assert(reviewed.includes('Source One text') && reviewed.includes('Source Two text'));
    assert.equal(requests.length, 0, 'Nothing should be sent before approval');
    await evaluate(s, 'document.querySelector("#approve-agent").click()', true);
    await until(() => evaluate(s, 'document.querySelector("#agent-output").textContent.includes("Comparison verified")'),
        'provider response');
    assert.equal(requests.length, 1);
    assert.equal(requests[0].body, reviewed);
    assert.equal(requests[0].authorization, 'Bearer test-key');
    console.log('Agent review, exact request and local provider response passed');
    if (testCredentials) {
      await until(() => evaluate(s, '!document.querySelector("#agent-fields").disabled'), 'completed form');
      await evaluate(s, 'document.querySelector("#agent-delete-key").click()', true);
      await until(() => evaluate(s, '!document.querySelector("#agent-use-saved").checked'), 'remove test key');
      console.log('Windows credential save, use and removal passed');
    }
    await evaluate(s, `
      document.querySelector('#agent-key').value = 'test-key';
      document.querySelector('#agent-form').requestSubmit();
    `, true);
    await until(() => evaluate(s, '!document.querySelector("#agent-review").hidden'), 'second review');
    await evaluate(s, 'document.querySelector("#approve-agent").click()', true);
    await until(() => requests.length === 2, 'second provider request');
    await evaluate(s, 'document.querySelector("#stop-agent").click()', true);
    await until(() => cancelled, 'provider cancellation');
    console.log('Agent cancellation passed');
    await evaluate(s, `
      document.querySelector('#agent-key').value = 'test-key';
      document.querySelector('#agent-form').requestSubmit();
    `, true);
    await until(() => evaluate(s, '!document.querySelector("#agent-review").hidden'), 'third review');
    await evaluate(s, 'document.querySelector("#approve-agent").click()', true);
    await until(() => evaluate(s, '!document.querySelector("#agent-result").hidden'), 'third result');
    await cdp('Page.navigate', {url: base + '/one?updated'}, sourceTabs[0].sessionId);
    await until(() => evaluate(s, 'document.querySelector("#agent-result").hidden && ' +
        'document.querySelector("#agent-status").textContent.toLowerCase().includes("changed")'),
        'stale result invalidation');
    console.log('Agent stale-document invalidation passed');
  } finally {
    if (helper) helper.kill();
    if (browser) {
      try { const session = await browser.newBrowserCDPSession(); await session.send('Browser.close'); } catch {}
      try { await browser.close(); } catch {}
    }
    if (process.platform === 'win32') {
      // The launcher exits after starting Chrome. Clean up only this test's
      // browser if startup or the debugging connection failed.
      spawnSync('powershell.exe', ['-NoLogo', '-NoProfile', '-NonInteractive', '-Command', `
        Get-CimInstance Win32_Process -Filter "Name='chrome.exe'" |
          Where-Object {
            $_.ExecutablePath -eq $env:DARKWOLF_TEST_BROWSER -and
            $_.CommandLine -and $_.CommandLine.Contains($env:DARKWOLF_TEST_PROFILE)
          } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
      `], {
        windowsHide: true, stdio: 'ignore', timeout: 30000,
        env: {...process.env, DARKWOLF_TEST_BROWSER: path.resolve(app, 'chrome.exe'),
              DARKWOLF_TEST_PROFILE: path.resolve(profile)},
      });
    }
    server.closeAllConnections();
    server.close();
    if (googleServer) {
      googleServer.closeAllConnections();
      googleServer.close();
      fs.rmSync(googleTemp, {recursive: true, force: true});
    }
    if (credentialTarget) {
      spawnSync('cmdkey.exe', ['/delete:' + credentialTarget], {windowsHide: true, stdio: 'ignore'});
    }
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
