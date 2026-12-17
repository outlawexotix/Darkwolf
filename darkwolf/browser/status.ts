import {TabOverview} from './overview.mojom-webui.js';
import {SpatialScene} from './scene.js';
import {FloatingPanels} from './floating_panels.js';
import {TabToss} from './tab_toss.js';
import {AgentPanel} from './agent_panel.js';

interface Tab {
  id: string;
  title: string;
  origin: string;
  pinned: boolean;
  group: string;
}

interface ExtensionItem {
  id: string;
  name: string;
  version: string;
  state: string;
}

const bridge = TabOverview.getRemote();
const el = (id: string) => document.getElementById(id)!;
const button = (id: string) => el(id) as HTMLButtonElement;
const deck = el('deck');
const stage = el('stage');
const search = el('filter') as HTMLInputElement;
const canvas = el('scene') as HTMLCanvasElement;
const floatingPanels = new FloatingPanels(el('layout'));
const tabToss = new TabToss(stage);
const media = matchMedia('(width < 768px), (prefers-reduced-motion: reduce), (forced-colors: active)');
const probe = document.createElement('canvas').getContext('webgl2', {failIfMajorPerformanceCaveat:true});
const accelerated = !!probe;
probe?.getExtension('WEBGL_lose_context')?.loseContext();

let tabs: Tab[] = [];
const agentPanel = new AgentPanel(bridge, () => tabs);
let results: Tab[] = [];
let filter = '';
let index = 0;
let hub = true;
let flat = localStorage.getItem('view') === 'list' || !accelerated;
let generation = 0;
let activating = false;
let spatial = false;
let panning = false;
let scene: SpatialScene|null = null;
let sceneUnavailable = false;
const previews = new Map<string, string|null>();
const pendingPreviews = new Set<string>();

function clearPreviews() {
  for (const url of previews.values()) if (url) URL.revokeObjectURL(url);
  previews.clear();
  pendingPreviews.clear();
}

function showPreview(preview: HTMLElement, url: string) {
  const image = document.createElement('img');
  image.alt = '';
  image.src = url;
  image.onerror = () => image.remove();
  preview.append(image);
}

function loadPreview(id: string, preview: HTMLElement) {
  preview.dataset['tabId'] = id;
  const cached = previews.get(id);
  if (cached) { showPreview(preview, cached); return; }
  if (previews.has(id) || pendingPreviews.has(id)) return;
  pendingPreviews.add(id);
  const request = generation;
  void bridge.getPreview(id).then(({jpeg}) => {
    if (request !== generation) return;
    const url = jpeg.length ? URL.createObjectURL(
        new Blob([Uint8Array.from(jpeg)], {type:'image/jpeg'})) : null;
    previews.set(id, url);
    if (url) {
      for (const item of document.querySelectorAll<HTMLElement>('.mini-preview[data-tab-id]')) {
        if (item.dataset['tabId'] === id) showPreview(item, url);
      }
    }
  }).catch(() => {
    if (request === generation) previews.set(id, null);
  }).finally(() => {
    if (request === generation) pendingPreviews.delete(id);
  });
}

function node(tag: string, text = '') {
  const item = document.createElement(tag);
  item.textContent = text;
  return item;
}

function disableSpatial() {
  spatial = false;
  el('stage').classList.remove('spatial');
  canvas.hidden = true;
  el('camera').hidden = true;
  for (const property of ['--orbit-x', '--orbit-y', '--orbit-scale', '--pan-x', '--pan-y']) {
    el('stage').style.removeProperty(property);
  }
}

function enableSpatial() {
  if (!accelerated || media.matches || sceneUnavailable) return;
  canvas.hidden = false;
  try {
    if (!scene) {
      scene = new SpatialScene(canvas, () => {
        sceneUnavailable = true;
        scene?.destroy();
        scene = null;
        disableSpatial();
        render();
      });
    }
    spatial = true;
    el('stage').classList.add('spatial');
    el('camera').hidden = false;
  } catch {
    sceneUnavailable = true;
    disableSpatial();
  }
}

function groups() {
  const choices = new Map([['', 'All tabs'], ['*', 'Pinned']]);
  for (const tab of tabs) if (tab.group) choices.set('g'+tab.group, tab.group);
  if (!choices.has(filter)) filter = '';
  el('groups').replaceChildren();
  for (const [key, label] of choices) {
    const b = node('button', label);
    b.dir = 'auto';
    b.setAttribute('aria-pressed', String(key === filter));
    b.onclick = () => {
      filter = key;
      search.value = '';
      hub = false;
      groups();
      update();
      deck.focus({preventScroll:true});
    };
    el('groups').append(b);
  }
}

function update() {
  const query = search.value.trim().toLowerCase();
  results = tabs.filter(t => (!filter || (filter === '*' ? t.pinned : 'g'+t.group === filter)) &&
      (t.title+' '+t.origin).toLowerCase().includes(query));
  index = 0;
  render();
}

function render() {
  if (media.matches && spatial) disableSpatial();
  floatingPanels.setSpatial(spatial && !flat);
  tabToss.setSpatial(spatial && !flat);
  const simple = media.matches || flat || !spatial;
  button('mode').hidden = media.matches || !accelerated || sceneUnavailable;
  button('mode').textContent = flat ? 'Spatial tabs' : 'List view';
  button('spatial').hidden = media.matches || !accelerated || sceneUnavailable;
  button('spatial').setAttribute('aria-pressed', String(spatial));
  const count = results.length;
  const active = results[index];
  const limit = simple ? count : Math.min(count, hub ? 4 : 5);
  el('stage').classList.toggle('hub-active', hub);
  button('hub-card').hidden = !hub || simple;
  button('hub').setAttribute('aria-pressed', String(hub));
  el('home-panel').hidden = !hub;
  el('tab-panel').hidden = hub;
  el('window-title').textContent = hub ? 'Darkwolf 3D Hub' : active?.title || 'Web tab';
  const old = new Map(Array.from(deck.children, c => [c.id, c as HTMLElement]));
  deck.classList.toggle('flat', simple);
  deck.removeAttribute('aria-activedescendant');
  for (let i = 0; i < limit; ++i) {
    const offset = hub && !simple ? (i < 2 ? i-2 : i-1) : i-Math.floor(limit/2);
    const pos = simple || hub ? i : (index+offset+count)%count;
    const tab = results[pos]!;
    const id = 'tab-'+pos;
    const item = old.get(id) ?? node('div');
    old.delete(id);
    item.id = id;
    item.setAttribute('role', 'option');
    item.setAttribute('aria-selected', String(!hub && pos === index));
    item.setAttribute('aria-posinset', String(pos+1));
    item.setAttribute('aria-setsize', String(count));
    item.setAttribute('aria-label', tab.title+' '+tab.origin);
    item.style.setProperty('--offset', String(offset));
    item.style.setProperty('--depth', String(Math.abs(offset)));
    item.onclick = () => {
      if (dragged && !spatial) return;
      if (!hub && index === pos) void activate();
      else { hub = false; index = pos; render(); deck.focus({preventScroll:true}); }
    };
    const face = node('div');
    face.className = 'face';
    face.setAttribute('aria-hidden', 'true');
    const title = node('strong', tab.title || tab.origin);
    title.dir = 'auto';
    const origin = node('bdi', tab.origin);
    origin.dir = 'ltr';
    const preview = node('div');
    preview.className = 'mini-preview';
    const icon = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    const use = document.createElementNS('http://www.w3.org/2000/svg', 'use');
    use.setAttribute('href', '#cube');
    icon.append(use);
    preview.append(icon);
    loadPreview(tab.id, preview);
    face.append(title, preview, origin);
    item.replaceChildren(face);
    if (!hub && pos === index) deck.setAttribute('aria-activedescendant', id);
    deck.append(item);
  }
  old.forEach(item => item.remove());
  if (simple && !hub) deck.querySelector('[aria-selected=true]')?.scrollIntoView({block:'nearest'});
  el('info').textContent = active ? '' : tabs.length ? 'No matching tabs' : 'No web tabs open';
  el('title').textContent = active?.title || '';
  el('origin').textContent = active?.origin || '';
  el('position').textContent = hub ? count+' web tabs' : active ? (index+1)+' / '+count : '';
  el('metric-tabs').textContent = String(tabs.length);
  el('metric-https').textContent = String(tabs.filter(t => t.origin.startsWith('https://')).length);
  el('metric-pinned').textContent = String(tabs.filter(t => t.pinned).length);
  button('open').disabled = !active || activating;
  button('prev').disabled = button('next').disabled = count < 2;
}

async function refresh() {
  if (agentPanel.isOpen()) return;
  const request = ++generation;
  clearPreviews();
  tabs = [];
  deck.replaceChildren();
  update();
  groups();
  el('info').textContent = 'Loading tabs…';
  try {
    const {tabs: next} = await bridge.getTabs();
    if (request !== generation) return;
    tabs = next;
    groups();
    update();
  } catch {
    if (request === generation) el('info').textContent = 'Tabs unavailable. Try Refresh tabs.';
  }
}

async function activate() {
  const tab = results[index];
  if (!tab || activating) return;
  activating = true;
  button('open').disabled = true;
  const request = generation;
  try {
    if ((await bridge.activateTab(tab.id)).success) return;
  } catch {
    // The document may have closed or changed.
  } finally {
    activating = false;
    button('open').disabled = !results[index];
  }
  if (request === generation) {
    await refresh();
    el('info').textContent = 'Tab unavailable. Choose another tab.';
  }
}

function showHub() {
  hub = true;
  filter = '';
  search.value = '';
  groups();
  update();
}

function move(delta: number) {
  if (!results.length) return;
  index = hub ? (delta < 0 ? results.length-1 : 0) :
      (index+delta+results.length)%results.length;
  hub = false;
  render();
}

function dismiss() {
  if (history.length > 1) history.back();
  else location.replace('chrome://newtab/');
}

async function openTool(tool: string) {
  try {
    if ((await bridge.openTool(tool)).success) return;
  } catch {}
  el('action-status').textContent = 'Unable to open that browser tool.';
}

const extensionsDialog = el('extensions-dialog') as HTMLDialogElement;
let extensionRequest = 0;

async function refreshExtensions() {
  const request = ++extensionRequest;
  const list = el('extension-list');
  const status = el('extension-status');
  list.replaceChildren();
  status.textContent = 'Loading extensions…';
  try {
    const {extensions} = await bridge.getExtensions();
    if (request !== extensionRequest || !extensionsDialog.open) return;
    const items: ExtensionItem[] = extensions;
    items.sort((a, b) => a.name.localeCompare(b.name));
    for (const extension of items) {
      const item = document.createElement('button');
      item.type = 'button';
      item.className = 'extension-item';
      const name = node('strong', extension.name);
      name.dir = 'auto';
      const detail = node('span', `${extension.version} · ${extension.state}`);
      const identity = node('bdi', extension.id);
      identity.dir = 'ltr';
      const label = document.createElement('span');
      label.className = 'extension-label';
      label.append(name, identity);
      item.append(label, detail);
      item.onclick = async () => {
        try {
          if ((await bridge.openExtension(extension.id)).success) return;
        } catch {}
        status.textContent = 'Unable to open extension details.';
      };
      list.append(item);
    }
    status.textContent = items.length >= 256
      ? 'Showing up to 256 extensions. Open Manage extensions for the full list.'
      : items.length ? `${items.length} extensions shown.` : 'No extensions to show.';
  } catch {
    if (request === extensionRequest) status.textContent = 'Unable to load extensions.';
  }
}

function showExtensions() {
  if (!extensionsDialog.open) extensionsDialog.showModal();
  void refreshExtensions();
}

button('extensions').onclick = button('feature-extensions').onclick = showExtensions;
button('close-extensions').onclick = () => extensionsDialog.close();
button('refresh-extensions').onclick = () => { void refreshExtensions(); };
extensionsDialog.addEventListener('close', () => {
  ++extensionRequest;
  el('extension-list').replaceChildren();
});

for (const b of document.querySelectorAll<HTMLButtonElement>('[data-tool]')) {
  b.onclick = () => { void openTool(b.dataset['tool'] || ''); };
}
el('address-form').onsubmit = async e => {
  e.preventDefault();
  const address = el('address') as HTMLInputElement;
  let raw = address.value.trim();
  try {
    if (!raw.includes('://')) raw = 'https://'+raw;
    const url = new URL(raw);
    if (!['http:', 'https:'].includes(url.protocol) || !url.hostname || url.username || url.password) {
      throw new Error('Invalid address');
    }
    const {success} = await bridge.openPage(url.href);
    if (!success) throw new Error('Navigation unavailable');
    el('action-status').textContent = 'Opened in a new tab.';
  } catch {
    el('action-status').textContent = 'Enter a valid HTTP or HTTPS address.';
  }
};
button('hub').onclick = button('hub-card').onclick = showHub;
function exploreTabs() {
  hub = false;
  index = 0;
  render();
  deck.focus({preventScroll:true});
}
button('explore').onclick = button('feature-tabs').onclick = exploreTabs;
button('prev').onclick = () => move(-1);
button('next').onclick = () => move(1);
button('open').onclick = activate;
button('refresh').onclick = refresh;
button('close').onclick = dismiss;
button('mode').onclick = () => {
  flat = !flat;
  if (flat) disableSpatial();
  else {
    enableSpatial();
    if (!spatial) flat = true;
  }
  localStorage.setItem('view', flat ? 'list' : 'spatial');
  render();
  deck.focus({preventScroll:true});
};
button('spatial').onclick = () => {
  if (spatial) {
    flat = true;
    disableSpatial();
    localStorage.setItem('view', 'list');
  } else {
    flat = false;
    enableSpatial();
    if (spatial) localStorage.setItem('view', 'spatial');
    else flat = true;
  }
  render();
  deck.focus({preventScroll:true});
};
button('zoom-in').onclick = () => scene?.zoom(-1);
button('zoom-out').onclick = () => scene?.zoom(1);
button('reset-camera').onclick = () => scene?.reset();
function cameraMode(pan: boolean) {
  panning = pan;
  button('orbit').setAttribute('aria-pressed', String(!pan));
  button('pan').setAttribute('aria-pressed', String(pan));
}
button('orbit').onclick = () => cameraMode(false);
button('pan').onclick = () => cameraMode(true);
document.onkeydown = e => {
  if (agentPanel.isOpen() || extensionsDialog.open) return;
  if (e.key === 'Escape') { e.preventDefault(); dismiss(); return; }
  if (e.target !== deck || e.altKey || e.ctrlKey || e.metaKey) return;
  if (spatial && e.shiftKey && e.key.startsWith('Arrow')) {
    const dx = e.key === 'ArrowLeft' ? -.1 : e.key === 'ArrowRight' ? .1 : 0;
    const dy = e.key === 'ArrowUp' ? .1 : e.key === 'ArrowDown' ? -.1 : 0;
    if (panning) scene?.pan(dx*100, -dy*100);
    else scene?.orbit(dx, dy);
    e.preventDefault();
    return;
  }
  switch (e.key) {
    case 'ArrowLeft': case 'ArrowUp': move(-1); break;
    case 'ArrowRight': case 'ArrowDown': move(1); break;
    case 'Home': hub = false; index = 0; render(); break;
    case 'End': hub = false; index = Math.max(0, results.length-1); render(); break;
    case 'Enter': case ' ': if (hub) move(1); else void activate(); break;
    case '+': case '=': if (!spatial) return; scene?.zoom(-1); break;
    case '-': if (!spatial) return; scene?.zoom(1); break;
    default: return;
  }
  e.preventDefault();
};

let start: PointerEvent|undefined;
let lastX = 0, lastY = 0, dragged = false;
stage.onpointerdown = e => { start = e; lastX = e.clientX; lastY = e.clientY; dragged = false; };
stage.onpointercancel = () => { start = undefined; };
stage.onpointerup = e => {
  if (start?.pointerId !== e.pointerId) return;
  const dx = e.clientX-start.clientX;
  if (!spatial && Math.abs(dx) > Math.max(42, Math.abs(e.clientY-start.clientY))) {
    dragged = true;
    move(dx < 0 ? 1 : -1);
  }
  start = undefined;
};
stage.onpointermove = e => {
  if (!spatial || !start || start.pointerId !== e.pointerId) return;
  if (!dragged && Math.hypot(e.clientX-start.clientX, e.clientY-start.clientY) < 5) return;
  if (!dragged) { dragged = true; stage.setPointerCapture(e.pointerId); }
  if (panning) scene?.pan(e.clientX-lastX, e.clientY-lastY);
  else scene?.orbit((e.clientX-lastX)*.005, (lastY-e.clientY)*.005);
  lastX = e.clientX;
  lastY = e.clientY;
};
stage.addEventListener('wheel', e => {
  if (!spatial) return;
  e.preventDefault();
  scene?.zoom(Math.max(-1, Math.min(1, e.deltaY*.006)));
}, {passive:false});
search.oninput = () => { hub = false; update(); };
media.onchange = () => {
  if (media.matches) disableSpatial();
  else if (!flat) enableSpatial();
  render();
};
window.addEventListener('focus', () => { agentPanel.onWindowFocus(); void refresh(); });
function clearExtensionDialog() {
  if (extensionsDialog.open) extensionsDialog.close();
}
window.addEventListener('blur', () => {
  if (agentPanel.onWindowBlur()) {
    clearExtensionDialog(); clearPreviews();
    return;
  }
  clearExtensionDialog(); generation++; clearPreviews(); tabs = []; update(); groups();
});
document.onvisibilitychange = () => {
  if (!document.hidden) { void refresh(); return; }
  if (agentPanel.onWindowBlur()) {
    clearExtensionDialog(); clearPreviews();
    return;
  }
  agentPanel.close();
  clearExtensionDialog();
  generation++;
  clearPreviews();
  tabs = [];
  update();
  groups();
};

// Draw the decorative surface as SVG lines in perspective.
function drawMesh() {
  const mesh = el('mesh');
  const point = (u: number, v: number) => {
    const z = 15*Math.exp(-(u*u+v*v)/72)*Math.cos(u*.38)*Math.cos(v*.34);
    return [200+(u-v)*6.8, 105+(u+v)*3.5-z*3.8];
  };
  for (let axis = 0; axis < 2; ++axis) {
    for (let i = -13; i <= 13; ++i) {
      let d = '';
      for (let j = -13; j <= 13; ++j) {
        const p = axis ? point(j, i) : point(i, j);
        d += (j === -13 ? 'M' : 'L')+p[0]!.toFixed(1)+' '+p[1]!.toFixed(1);
      }
      const path = document.createElementNS('http://www.w3.org/2000/svg', 'path');
      path.setAttribute('d', d);
      mesh.append(path);
    }
  }
}
drawMesh();
if (!flat) enableSpatial();
deck.focus({preventScroll:true});
void refresh();
