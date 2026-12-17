// Test the workspace with an isolated bridge and no browser profile access.
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import {build} from 'esbuild';
import {chromium} from 'playwright-core';

const overlay = new URL('../browser/', import.meta.url);
const bundle = await build({
  entryPoints:[fileURLToPath(new URL('status.ts', overlay))],
  write:false, bundle:true, format:'esm',
  plugins:[{name:'mock-bridge', setup(builder) {
    builder.onResolve({filter:/^\.\/overview\.mojom-webui\.js$/},
      () => ({path:'bridge', namespace:'mock'}));
    builder.onLoad({filter:/.*/, namespace:'mock'}, () => ({
      contents:'export const TabOverview = {getRemote: () => window.mockBridge};',
    }));
  }}],
});
const assets = new Map([
  ['/index.html', ['text/html', await readFile(new URL('index.html', overlay))]],
  ['/status.css', ['text/css', await readFile(new URL('status.css', overlay))]],
  ['/status.js', ['text/javascript', bundle.outputFiles[0].text]],
]);
const browser = await chromium.launch({
  executablePath:process.env.DARKWOLF_TEST_BROWSER, headless:true, timeout:240000,
  args:['--disable-gpu'],
});
try {
  const page = await browser.newPage({viewport:{width:1440,height:920}});
  page.setDefaultTimeout(150000);
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  await page.route('**/*', route => {
    const url = new URL(route.request().url());
    const asset = url.origin === 'https://overview.test' && assets.get(url.pathname);
    if (!asset) { errors.push(url.href); return route.abort(); }
    return route.fulfill({contentType:asset[0], body:asset[1]});
  });
  await page.addInitScript(() => {
    const tabs = ['Alpine Pass','Cedar Lake','Route atlas','Field journal','Tidal Sound',
      'Northern lights','Cloud forest'].map((title,i) => ({
      title, id:'opaque-'+i, pinned:i<2, group:i%2 ? 'Travel' : 'Research',
      origin:'https://example'+i+'.test',
    }));
    window.actions = [];
    window.rejectActivation = false;
    window.mockBridge = {
      async getTabs() { return {tabs}; },
      async getExtensions() { return {extensions:[]}; },
      async openExtension() { return {success:false}; },
      async getPreview() { return {jpeg:[]}; },
      async activateTab(id) {
        window.actions.push(['activate',id]); return {success:!window.rejectActivation};
      },
      async openPage(url) { window.actions.push(['page',url]); return {success:true}; },
      async openTool(tool) { window.actions.push(['tool',tool]); return {success:true}; },
    };
  });
  await page.goto('https://overview.test/index.html', {waitUntil:'domcontentloaded'});
  await page.locator('#deck.flat').waitFor();
  assert.equal(await page.locator('#hub-card').isVisible(), false);
  assert.equal(await page.locator('#metric-tabs').textContent(), '7');
  assert.equal(await page.locator('#metric-pinned').textContent(), '2');
  assert.equal(await page.getByRole('option').count(), 7);
  await page.locator('#deck').focus();
  await page.keyboard.press('ArrowRight');
  assert.equal(await page.locator('#title').textContent(), 'Alpine Pass');
  await page.keyboard.press('ArrowRight');
  assert.equal(await page.locator('#title').textContent(), 'Cedar Lake');
  await page.locator('#open').click();
  assert.deepEqual(await page.evaluate(() => window.actions), [['activate','opaque-1']]);
  await page.evaluate(() => { window.rejectActivation = true; });
  await page.locator('#open').click();
  await page.getByText('Tab unavailable.', {exact:false}).waitFor();
  await page.getByRole('searchbox').fill('route');
  assert.equal(await page.getByRole('option').count(), 1);
  await page.getByRole('searchbox').fill('no matches');
  assert.equal(await page.getByRole('option').count(), 0);
  assert.equal(await page.locator('#open').isDisabled(), true);
  await page.getByRole('button', {name:'Pinned', exact:true}).click();
  assert.equal(await page.getByRole('option').count(), 2);
  await page.locator('#hub').click();
  await page.locator('#address').fill('example.org/path');
  await page.locator('#address-form button').click();
  await page.getByText('Opened in a new tab.').waitFor();
  await page.locator('#address').fill('javascript://alert(1)');
  await page.locator('#address-form button').click();
  await page.getByText('Enter a valid HTTP or HTTPS address.').waitFor();
  await page.locator('nav [data-tool=history]').click();
  await page.locator('#prompt').fill('A local draft');
  await page.locator('#save-draft').click();
  await page.getByText('Draft saved for this workspace session.').waitFor();
  assert.deepEqual(await page.evaluate(() => window.actions.slice(-2)), [
    ['page','https://example.org/path'], ['tool','history'],
  ]);
  await page.getByRole('button', {name:'Extensions & plugins'}).click();
  await page.getByText('No extensions to show.').waitFor();
  await page.getByRole('button', {name:'Manage extensions'}).click();
  assert.deepEqual(await page.evaluate(() => window.actions.at(-1)), ['tool','extensions']);
  await page.getByRole('button', {name:'Close extensions'}).click();
  await page.reload({waitUntil:'domcontentloaded'});
  assert.equal(await page.locator('#prompt').inputValue(), 'A local draft');
  await page.locator('#deck.flat').waitFor();
  assert.equal(await page.getByRole('option').count(), 7);
  await page.emulateMedia({reducedMotion:'reduce'});
  await page.locator('#deck.flat').waitFor();
  await page.setViewportSize({width:375,height:667});
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  assert.deepEqual(errors, []);
  console.log('Workspace navigation, filters, drafts and accessibility checks passed');
} finally {
  await browser.close();
}
