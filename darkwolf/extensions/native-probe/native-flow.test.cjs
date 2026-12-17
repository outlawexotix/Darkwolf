const assert = require('node:assert/strict');
const {spawnSync} = require('node:child_process');
const {createHash, randomUUID} = require('node:crypto');
const fs = require('node:fs');
const path = require('node:path');
const test = require('node:test');
const vm = require('node:vm');

const manifest = JSON.parse(fs.readFileSync(path.join(__dirname, 'manifest.json'), 'utf8'));
const id = [...createHash('sha256').update(Buffer.from(manifest.key, 'base64'))
    .digest().subarray(0, 16)]
    .flatMap(byte => [byte >> 4, byte & 15])
    .map(nibble => String.fromCharCode(97 + nibble)).join('');
const host = process.env.DARKWOLF_NATIVE_PROBE || path.join(__dirname,
    '../../native-host/target/release',
    `darkwolf-native-probe${process.platform === 'win32' ? '.exe' : ''}`);
const popup = fs.readFileSync(path.join(__dirname, 'popup.js'), 'utf8');

function loadPopup(sendNativeMessage) {
  let click;
  const button = {disabled: false, addEventListener(type, handler) {
    assert.equal(type, 'click');
    click = handler;
  }};
  const result = {textContent: ''};
  vm.runInNewContext(popup, {
    document: {querySelector(selector) {
      if (selector === '#check') return button;
      if (selector === '#result') return result;
      throw new Error('Unexpected selector');
    }},
    chrome: {runtime: {sendNativeMessage}},
    crypto: {randomUUID},
    console: {error() {}},
  });
  return {click, button, result};
}

test('popup exchanges ping and status with the Rust host', {
  skip: fs.existsSync(host) ? false : 'Build the release native host first',
}, async () => {
  const operations = [];
  const ui = loadPopup(async (name, message) => {
    assert.equal(name, 'com.darkwolf.native_probe');
    operations.push(message.op);
    const body = Buffer.from(JSON.stringify(message));
    const header = Buffer.alloc(4);
    header.writeUInt32LE(body.length);
    const child = spawnSync(host, [`chrome-extension://${id}/`], {
      input: Buffer.concat([header, body]), timeout: 30000, maxBuffer: 8192,
    });
    assert.ifError(child.error);
    assert.equal(child.status, 0, child.stderr.toString());
    assert.ok(child.stdout.length >= 4);
    const size = child.stdout.readUInt32LE(0);
    assert.equal(child.stdout.length, size + 4);
    return JSON.parse(child.stdout.subarray(4).toString('utf8'));
  });
  await ui.click();
  assert.deepEqual(operations, ['ping', 'status']);
  assert.equal(ui.result.textContent, 'Connected. Ping and status verified.');
  assert.equal(ui.button.disabled, false);
});

test('popup reports unavailable or invalid hosts and permits retry', async () => {
  for (const send of [
    async () => ({version: 1, op: 'wrong'}),
    async () => { throw new Error('Host unavailable'); },
  ]) {
    const ui = loadPopup(send);
    await ui.click();
    assert.match(ui.result.textContent, /Check failed/);
    assert.equal(ui.button.disabled, false);
  }
});
