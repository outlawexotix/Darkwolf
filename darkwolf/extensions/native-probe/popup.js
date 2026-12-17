const host = 'com.darkwolf.native_probe';
const button = document.querySelector('#check');
const result = document.querySelector('#result');

async function request(op, nonce) {
  const reply = await chrome.runtime.sendNativeMessage(host, {version: 1, op, nonce});
  const expected = op === 'ping' ? 'pong' : 'status';
  if (!reply || reply.version !== 1 || reply.op !== expected || reply.nonce !== nonce) {
    throw new Error('Unexpected host response.');
  }
  return reply;
}

button.addEventListener('click', async () => {
  button.disabled = true;
  result.textContent = 'Checking…';
  try {
    const nonce = crypto.randomUUID();
    await request('ping', nonce);
    const status = await request('status', nonce);
    if (status.host !== 'darkwolf-native-probe' ||
        !Array.isArray(status.capabilities) ||
        status.capabilities.join(',') !== 'ping,status') {
      throw new Error('Unexpected host capabilities.');
    }
    result.textContent = 'Connected. Ping and status verified.';
  } catch (error) {
    result.textContent = 'Check failed. Verify the host registration and extension ID.';
    console.error('Darkwolf native probe:', error);
  } finally {
    button.disabled = false;
  }
});
