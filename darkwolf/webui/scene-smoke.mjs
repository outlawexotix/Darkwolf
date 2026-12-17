// Exercise real WebGL rendering with an isolated mock tab bridge.
import assert from 'node:assert/strict';
import {readFile, mkdir} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import {build} from 'esbuild';
import {chromium} from 'playwright-core';

const overlay = new URL('../browser/', import.meta.url);
const dist = new URL('./dist/', import.meta.url);
await mkdir(dist, {recursive:true});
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
  args:['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'],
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
    // Permit the software renderer for this test only. All GL calls remain real.
    const original = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function(type, ...args) {
      if (type === 'webgl2') args[0] = {...args[0], failIfMajorPerformanceCaveat:false};
      return original.call(this, type, ...args);
    };
    const tabs = ['GitHub / Darkwolf','Figma prototype','YouTube stream','Web terminal','Field journal'].map((title,i) => ({
      title, id:'opaque-'+i, origin:'https://example'+i+'.test', pinned:false, group:'',
    }));
    window.activations = [];
    window.mockBridge = {
      async getTabs() { return {tabs}; },
      async getExtensions() { return {extensions:[{id:'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', name:'Test extension', version:'1.0', state:'Enabled'}]}; },
      async openExtension(id) { window.openedExtension = id; return {success:true}; },
      async getPreview(id) {
        const index = Number(id.split('-')[1]);
        if (!Number.isInteger(index)) return {jpeg:[]};
        const canvas = document.createElement('canvas');
        canvas.width = 320; canvas.height = 160;
        const ctx = canvas.getContext('2d');
        ctx.fillStyle = '#161b22'; ctx.fillRect(0,0,320,160);
        ctx.fillStyle = '#30363d'; ctx.fillRect(0,0,320,17);
        for (let i=0; i<3; ++i) {
          ctx.fillStyle = ['#ff777d','#e7b65c','#6dbe8c'][i];
          ctx.beginPath(); ctx.arc(10+i*9,8,2.5,0,Math.PI*2); ctx.fill();
        }
        ctx.fillStyle = '#a8b4c0'; ctx.font = '8px monospace';
        ctx.fillText(['Repository','Spatial prototype','Video player','Terminal'][index%4],42,11);
        if (index%4 === 2 || index%4 === 1) {
          const gradient = ctx.createLinearGradient(0,30,270,145);
          gradient.addColorStop(0,'#28283f'); gradient.addColorStop(.5,'#a14d68'); gradient.addColorStop(1,'#242d48');
          ctx.fillStyle = gradient; ctx.fillRect(10,27,213,120);
          ctx.strokeStyle = '#f28d9a'; ctx.lineWidth = 1;
          for (let j=0; j<9; ++j) {
            ctx.beginPath(); ctx.moveTo(10,42+j*11);
            ctx.lineTo(223,30+j*13); ctx.stroke();
          }
          ctx.fillStyle = '#697784';
          for (let j=0; j<5; ++j) ctx.fillRect(234,30+j*24,70,5);
        } else {
          ctx.fillStyle = '#303944'; ctx.fillRect(9,26,57,124);
          for (let j=0; j<8; ++j) {
            ctx.fillStyle = ['#8fb4d8','#87b9a1','#d5a484'][j%3];
            ctx.fillRect(77+(j%3)*8,32+j*14,90+(j*17)%120,3);
            ctx.fillStyle = '#616e7a'; ctx.fillRect(78+(j%3)*8,38+j*14,65+(j*13)%90,2);
          }
        }
        return {jpeg:Array.from(atob(canvas.toDataURL('image/jpeg').split(',')[1]), c => c.charCodeAt(0))};
      },
      async activateTab(id) { window.activations.push(id); return {success:true}; },
      async openPage() { return {success:true}; },
      async openTool() { return {success:true}; },
    };
  });
  await page.goto('https://overview.test/index.html', {waitUntil:'domcontentloaded'});
  const canvas = page.locator('#scene');
  await canvas.waitFor({state:'visible'});
  assert.equal(await page.locator('#spatial').getAttribute('aria-pressed'), 'true');
  assert.equal(await canvas.evaluate(c => c.getContext('webgl2').getError()), 0);
  const drawn = await canvas.evaluate(c => {
    c.parentElement.dispatchEvent(new WheelEvent('wheel', {bubbles:true, cancelable:true, deltaY:0}));
    const gl = c.getContext('webgl2');
    const pixels = new Uint8Array(c.width*c.height*4);
    gl.readPixels(0,0,c.width,c.height,gl.RGBA,gl.UNSIGNED_BYTE,pixels);
    return pixels.some((value, index) => index%4 === 3 && value > 0);
  });
  assert.equal(drawn, true, 'The WebGL grid draws visible pixels');
  await page.locator('.mini-preview img').first().waitFor({state:'visible'});
  await page.screenshot({path:fileURLToPath(new URL('spatial.png', dist))});
  const hubCard = page.locator('#hub-card');
  const cardRect = await hubCard.boundingBox();
  assert.ok(cardRect);
  await page.mouse.move(cardRect.x + cardRect.width/2, cardRect.y + cardRect.height/2);
  await page.mouse.down();
  await page.mouse.move(cardRect.x + cardRect.width/2 - 80, cardRect.y + cardRect.height/2);
  const cardOffset = await hubCard.evaluate(el => parseFloat(el.style.getPropertyValue('--card-x')));
  assert.ok(cardOffset < -40, 'Tab cards follow the pointer');
  await page.mouse.up();
  await page.waitForFunction(() => {
    const x = parseFloat(document.getElementById('hub-card').style.getPropertyValue('--card-x'));
    return !Number.isFinite(x) || Math.abs(x) < 1;
  });
  await page.getByRole('option', {name:/GitHub \/ Darkwolf/}).click();
  assert.equal(await page.locator('#title').textContent(), 'GitHub / Darkwolf');
  await page.locator('#hub').focus();
  await page.keyboard.press('Enter');
  await page.getByRole('button', {name:'Pause orbit'}).click();
  await page.getByRole('button', {name:'Extensions & plugins'}).click();
  await page.getByRole('dialog', {name:'Extensions & plugins'}).waitFor();
  await page.getByRole('button', {name:/Test extension/}).click();
  assert.equal(await page.evaluate(() => window.openedExtension), 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa');
  await page.getByRole('button', {name:'Close extensions'}).click();
  const handle = page.getByRole('button', {name:'Move Browser workspace'});
  const workspace = page.locator('#layout > main');
  await page.getByRole('button', {name:'Reset panels'}).click();
  const initial = await workspace.boundingBox();
  const grip = await handle.boundingBox();
  assert.ok(initial && grip);
  await handle.evaluate(el => {
    window.tossEvents = [];
    for (const type of ['pointerdown', 'pointermove', 'pointerup', 'lostpointercapture']) {
      el.addEventListener(type, e => window.tossEvents.push([type, e.timeStamp, e.clientX]));
    }
    el.addEventListener('pointerup', () => {
      const panel = document.querySelector('#layout > main');
      const start = panel.getBoundingClientRect().x;
      window.tossSample = {start, furthest: start, done: false};
      const until = performance.now() + 450;
      const sample = () => {
        window.tossSample.furthest = Math.min(window.tossSample.furthest, panel.getBoundingClientRect().x);
        if (performance.now() < until) requestAnimationFrame(sample);
        else window.tossSample.done = true;
      };
      requestAnimationFrame(sample);
    }, {once:true});
  });
  await page.mouse.move(grip.x + grip.width/2, grip.y + grip.height/2);
  await page.mouse.down();
  await page.mouse.move(grip.x + grip.width/2 - 100, grip.y + grip.height/2, {steps:8});
  await page.mouse.up();
  await page.waitForFunction(() => window.tossSample?.done);
  const toss = await page.evaluate(() => window.tossSample);
  assert.ok(toss.furthest < toss.start - 3, 'Release carries momentum: ' + JSON.stringify({toss, events:await page.evaluate(() => window.tossEvents)}));
  await handle.focus();
  await page.keyboard.press('Home');
  const reset = await workspace.boundingBox();
  assert.ok(reset && Math.abs(reset.x - initial.x) < 2, 'Home restores the panel orbit');
  await page.keyboard.press('ArrowRight');
  const nudged = await workspace.boundingBox();
  assert.ok(nudged && nudged.x > reset.x + 15, 'Keyboard moves the panel');
  await page.keyboard.press('Home');
  await page.getByRole('button', {name:'Float panels'}).click();
  assert.equal(await handle.isVisible(), false);
  await page.getByRole('button', {name:'Float panels'}).click();
  assert.equal(await handle.isVisible(), true);
  const navigation = page.locator('#layout > nav');
  const navigationHandle = page.getByRole('button', {name:'Move Navigation'});
  await navigationHandle.focus();
  await page.keyboard.press('Home');
  const orbitStart = await navigation.evaluate(el => el.style.transform);
  await page.keyboard.press('Shift+ArrowUp');
  await page.waitForFunction(initial => document.querySelector('#layout > nav').style.transform !== initial, orbitStart);
  await page.waitForTimeout(1500);
  assert.notEqual(await navigation.evaluate(el => el.style.transform), orbitStart, 'A side panel travels along its orbit');
  await page.keyboard.press('Home');
  assert.equal(await navigation.evaluate(el => el.style.transform), orbitStart, 'Home restores the original orbit position');
  const navGrip = await navigationHandle.boundingBox();
  const navStart = await navigation.boundingBox();
  assert.ok(navGrip && navStart);
  await page.mouse.move(navGrip.x + navGrip.width/2, navGrip.y + navGrip.height/2);
  await page.mouse.down();
  await page.mouse.move(navGrip.x + navGrip.width/2, navGrip.y + navGrip.height/2 - 90, {steps:8});
  await page.mouse.up();
  await page.waitForTimeout(5500);
  const navEnd = await navigation.boundingBox();
  assert.ok(navEnd && Math.abs(navEnd.y - navStart.y) > 10, 'A grabbed side panel stays at its new orbit position after a toss');
  await navigationHandle.focus();
  await page.keyboard.press('Home');
  await page.getByRole('button', {name:'Resume orbit'}).click();
  const rect = await canvas.boundingBox();
  const before = await canvas.screenshot();
  await page.mouse.move(rect.x+rect.width*.04, rect.y+rect.height*.02);
  await page.mouse.down();
  await page.mouse.move(rect.x+rect.width*.12, rect.y+rect.height*.1, {steps:8});
  await page.mouse.up();
  const after = await canvas.screenshot();
  assert.notDeepEqual(before, after, 'Orbit changes the rendered scene');
  await page.getByRole('button', {name:'Pan',exact:true}).click();
  assert.equal(await page.getByRole('button', {name:'Pan',exact:true}).getAttribute('aria-pressed'), 'true');
  await page.mouse.move(rect.x+rect.width*.04, rect.y+rect.height*.02);
  await page.mouse.down();
  await page.mouse.move(rect.x+rect.width*.10, rect.y+rect.height*.1, {steps:8});
  await page.mouse.up();
  assert.notEqual(await page.locator('#stage').evaluate(e => e.style.getPropertyValue('--pan-x')), '0px');
  await page.getByRole('button', {name:'Orbit',exact:true}).click();
  await page.getByRole('button', {name:'Zoom in'}).click();
  await page.getByRole('button', {name:'Reset view'}).click();
  assert.equal(await page.locator('#stage').evaluate(e => e.style.getPropertyValue('--pan-x')), '0px');
  await page.locator('#deck').focus();
  await page.keyboard.press('ArrowRight');
  assert.equal(await page.locator('#title').textContent(), 'GitHub / Darkwolf');
  await page.keyboard.press('Shift+ArrowRight');
  await page.keyboard.press('Equal');
  await page.getByRole('button', {name:'Open tab'}).hover({force:true});
  await page.getByRole('button', {name:'Open tab'}).click();
  assert.deepEqual(await page.evaluate(() => window.activations), ['opaque-0']);
  await page.getByRole('button', {name:'3D view'}).click();
  assert.equal(await canvas.isVisible(), false);
  await page.getByRole('button', {name:'3D view'}).click();
  await canvas.waitFor({state:'visible'});
  await page.emulateMedia({reducedMotion:'reduce'});
  await page.locator('#floating-controls').waitFor({state:'hidden'});
  assert.equal(await workspace.evaluate(e => e.parentElement.classList.contains('floating')), false);
  await page.emulateMedia({reducedMotion:'no-preference'});
  await page.locator('#floating-controls').waitFor({state:'visible'});
  await canvas.evaluate(c => c.getContext('webgl2').getExtension('WEBGL_lose_context').loseContext());
  await canvas.waitFor({state:'hidden'});
  assert.deepEqual(errors, []);
  console.log('WebGL scene, panel toss, orbit, zoom, keyboard, activation and fallback checks passed');
} finally {
  await browser.close();
}
