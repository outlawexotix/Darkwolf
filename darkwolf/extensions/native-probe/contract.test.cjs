const assert = require('node:assert/strict');
const crypto = require('node:crypto');
const fs = require('node:fs');
const path = require('node:path');
const test = require('node:test');

const manifest = JSON.parse(fs.readFileSync(path.join(__dirname, 'manifest.json'), 'utf8'));
const hostSource = fs.readFileSync(path.join(__dirname, '../../native-host/src/lib.rs'), 'utf8');
const registration = fs.readFileSync(path.join(__dirname, '../../native-host/register-windows.ps1'), 'utf8');
const id = [...crypto.createHash('sha256').update(Buffer.from(manifest.key, 'base64'))
    .digest().subarray(0, 16)]
    .flatMap(byte => [byte >> 4, byte & 15])
    .map(nibble => String.fromCharCode(97 + nibble)).join('');

test('manifest key matches the host origin', () => {
  assert.equal(id, 'hdgmomieeijnpappmdilcefjojmhkmnp');
  assert.ok(hostSource.includes(`chrome-extension://${id}/`));
  assert.ok(registration.includes(`chrome-extension://${id}/`));
});

test('extension has only native messaging permission', () => {
  assert.equal(manifest.manifest_version, 3);
  assert.deepEqual(manifest.permissions, ['nativeMessaging']);
  for (const key of ['host_permissions', 'content_scripts', 'externally_connectable']) {
    assert.equal(manifest[key], undefined);
  }
  assert.ok(fs.existsSync(path.join(__dirname, manifest.action.default_popup)));
});
