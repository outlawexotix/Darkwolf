// Exercise the native Agent panel with a loopback provider and an unused profile.
// Usage: node scripts/smoke-native-history.cjs <browser-folder> <new-profile-folder>
// In the panel, choose OpenAI-compatible, use the printed endpoint, model
// "test-model" and key "test-key". Leave redaction enabled. Send the first task
// shown below, then use New request and send the follow-up with history enabled.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const http = require('node:http');
const path = require('node:path');
const {spawn, spawnSync} = require('node:child_process');

const [app, profile, ...extra] = process.argv.slice(2);
if (process.platform !== 'win32' || !app || !profile || extra.length || fs.existsSync(profile)) {
  throw Error('Pass a browser folder and an unused profile folder on Windows.');
}
const executable = path.resolve(app, 'chrome.exe');
if (!fs.existsSync(executable)) throw Error('Browser executable not found.');
fs.mkdirSync(profile, {recursive: true});
const logPath = path.join(path.resolve(profile), 'startup-test.log');
const log = fs.openSync(logPath, 'w');
let child, count = 0, failed = false;
const server = http.createServer((req, res) => {
  if (req.method !== 'POST' || req.url !== '/v1/chat/completions') {
    res.writeHead(200, {'Content-Type': 'text/html'});
    res.end('<!doctype html><title>Darkwolf native history test</title><h1>Local test page</h1>');
    return;
  }
  let body = '';
  req.on('data', chunk => {
    body += chunk;
    if (body.length > 1024 * 1024) req.destroy();
  });
  req.on('end', () => {
    try {
      const data = JSON.parse(body);
      assert.equal(req.headers.authorization, 'Bearer test-key');
      assert(!body.includes('alice@example.com'), 'Unredacted email reached the provider');
      assert(body.includes('[REDACTED_EMAIL]'), 'Expected a redacted email');
      const turns = data.messages.filter(turn => turn.role !== 'system');
      if (count === 0) {
        assert.equal(turns.length, 1);
        assert(turns[0].content.includes('Contact'));
      } else if (count === 1) {
        assert.equal(turns.length, 3);
        assert.equal(turns[0].role, 'user');
        assert(turns[0].content.includes('Contact'));
        assert.equal(turns[1].role, 'assistant');
        assert(turns[1].content.includes('[REDACTED_EMAIL]'));
        assert(turns[2].content.includes('Follow-up'));
      } else {
        throw Error('Unexpected extra request');
      }
      ++count;
      console.log(`Request ${count} passed provider-side checks.`);
      const output = count === 1 ? 'Received alice@example.com.' : 'Follow-up verified.';
      res.writeHead(200, {'Content-Type': 'text/event-stream'});
      res.end('data: ' + JSON.stringify({choices: [{index: 0, delta: {content: output}, finish_reason: null}]}) +
        '\n\ndata: {"choices":[{"index":0,"delta":{},"finish_reason":"stop"}]}\n\ndata: [DONE]\n\n');
      if (count === 2) setTimeout(() => finish(0), 1500);
    } catch (error) {
      console.error(error.message);
      failed = true;
      res.writeHead(400).end();
      setTimeout(() => finish(1), 100);
    }
  });
});

let finished = false;
function finish(code) {
  if (finished) return;
  finished = true;
  clearTimeout(timer);
  if (child && child.exitCode === null) {
    spawnSync('taskkill.exe', ['/PID', String(child.pid), '/T', '/F'], {stdio: 'ignore'});
  }
  fs.closeSync(log);
  server.closeAllConnections();
  server.close();
  process.exitCode = failed ? 1 : code;
}
const timer = setTimeout(() => {
  console.error('Timed out waiting for two requests. Startup log:', logPath);
  finish(1);
}, 600000);
process.on('SIGINT', () => finish(1));
server.listen(0, '127.0.0.1', () => {
  const base = `http://127.0.0.1:${server.address().port}`;
  console.log('Endpoint:', base + '/v1/chat/completions');
  console.log('Model: test-model | Key: test-key');
  console.log('First task: Contact alice@example.com.');
  console.log('Follow-up: Follow-up question');
  child = spawn(executable, ['--no-first-run', '--no-default-browser-check',
    '--disable-background-networking', '--disable-extensions', '--enable-logging=stderr',
    '--user-data-dir=' + path.resolve(profile), base + '/test'], {stdio: ['ignore', log, log]});
  child.on('error', error => { console.error(error.message); finish(1); });
  child.on('exit', code => {
    if (!finished) { console.error('Browser exited early:', code, 'Log:', logPath); finish(1); }
  });
});
