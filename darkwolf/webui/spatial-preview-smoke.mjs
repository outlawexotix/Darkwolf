// Check the running local preview, including its Content Security Policy.
import assert from 'node:assert/strict';
import {chromium} from 'playwright-core';

const browser = await chromium.launch({executablePath:process.env.DARKWOLF_TEST_BROWSER,
  headless:true, timeout:240000, args:['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader']});
try {
  const page = await browser.newPage({viewport:{width:1440, height:920}});
  page.setDefaultTimeout(150000);
  const errors = [];
  page.on('pageerror', error => errors.push(error.message));
  page.on('console', message => { if (message.type() === 'error') errors.push(message.text()); });
  await page.addInitScript(() => {
    const original = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function(type, ...args) {
      if (type === 'webgl2') args[0] = {...args[0], failIfMajorPerformanceCaveat:false};
      return original.call(this, type, ...args);
    };
  });
  const response = await page.goto(process.env.DARKWOLF_PREVIEW_URL || 'http://127.0.0.1:4173/',
    {waitUntil:'domcontentloaded'});
  assert.ok(response?.headers()['content-security-policy']);
  await page.locator('#layout.floating').waitFor();
  await page.waitForFunction(() => document.getElementById('metric-tabs')?.textContent === '5');
  assert.equal(await page.locator('#metric-tabs').textContent(), '5');
  await page.getByRole('button', {name:'Pause orbit'}).click();
  const handle = page.getByRole('button', {name:'Move Browser workspace'});
  await handle.focus();
  await page.keyboard.press('ArrowLeft');
  const moved = await page.locator('#layout > main').evaluate(el => el.style.transform);
  await page.keyboard.press('Home');
  const reset = await page.locator('#layout > main').evaluate(el => el.style.transform);
  assert.notEqual(moved, reset);
  assert.deepEqual(errors, []);
  console.log('Local preview, CSP, sample tabs and panel controls passed');
} finally {
  await browser.close();
}
