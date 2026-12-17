export interface Tab {
  id: number;
  documentId: string;
  kind: string;
  title: string;
  origin: string;
  group: string;
  fact: string;
  art: string;
  pinned?: boolean;
}

export interface Preferences {
  width: number;
  accelerated: boolean;
  forced?: boolean;
  reduced?: boolean;
  flat?: boolean;
}

export function previewAllowed(kind: string) {
  return kind === 'normal';
}

export function useFlat(p: Preferences) {
  return !!(p.width < 768 || !p.accelerated || p.forced || p.reduced || p.flat);
}

export function keyAction(key: string, index: number, n: number) {
  if (key === 'Escape') return 'restoreFocus';
  if (!n) return;
  switch (key) {
    case 'Enter': case ' ': return 'open';
    case 'ArrowLeft': case 'ArrowUp': return (index + n - 1) % n;
    case 'ArrowRight': case 'ArrowDown': return (index + 1) % n;
    case 'Home': return 0;
    case 'End': return n - 1;
  }
}

export function visible(index: number, n: number) {
  const count = Math.min(5,n);
  return Array.from({length:count}, (_,i) => (index + i - Math.floor(count/2) + n) % n);
}

export function element<K extends keyof HTMLElementTagNameMap>(tag: K, cls='', text='') {
  const e = document.createElement(tag);
  e.className = cls;
  e.textContent = text;
  return e;
}

export function page(tab: Tab) {
  if (!previewAllowed(tab.kind)) return element('div','protected','Preview unavailable · '+tab.kind);
  const page = element('article','fixture '+tab.art);
  page.append(element('header','',tab.origin.slice(8,-5).toUpperCase()+'    /    FIELD GUIDE'),
              element('h2','',tab.title), element('p','',tab.fact));
  return page;
}

// Retain only the visible nodes so moving between neighbors interpolates from
// their previous CSS transforms. Close and flat mode release the whole stack.
export function renderOverview(tabs: Tab[], selectedId: number, preferences: Preferences) {
  const list = document.querySelector<HTMLElement>('#previews')!;
  const flat = useFlat(preferences);
  const index = tabs.findIndex(t=>t.id===selectedId);
  const indices = flat ? tabs.map((_,i)=>i) : visible(index,tabs.length);
  const old = new Map(Array.from(list.children, e=>[e.id,e as HTMLElement]));
  list.classList.toggle('flat',flat);
  list.removeAttribute('aria-activedescendant');
  indices.forEach((idx,i)=>{
    const tab = tabs[idx];
    const key = 'option-'+tab.id;
    const item = old.get(key) ?? element('div','option');
    old.delete(key);
    item.id = key;
    item.dataset.index = String(idx);
    item.setAttribute('role','option');
    item.setAttribute('aria-label',tab.title+' '+tab.origin);
    item.setAttribute('aria-selected',String(idx===index));
    item.setAttribute('aria-setsize',String(tabs.length));
    item.setAttribute('aria-posinset',String(idx+1));
    if(idx===index) list.setAttribute('aria-activedescendant',key);
    const offset = i-Math.floor(indices.length/2);
    item.style.setProperty('--i',String(offset));
    item.style.setProperty('--d',String(Math.abs(offset)));
    if(flat) {
      item.replaceChildren(element('strong','',tab.title),element('small','',tab.origin));
    } else {
      const plane = item.querySelector<HTMLElement>('.plane') ?? element('div','plane');
      plane.setAttribute('aria-hidden','true');
      // Retain only the transform container. A recycled id may now refer
      // to a different document or have lost permission to display a preview.
      plane.replaceChildren(page(tab));
      if(plane.parentElement!==item)item.replaceChildren(plane);
    }
    list.append(item);
  });
  old.forEach(e=>e.remove());
  if(flat) list.querySelector('[aria-selected=true]')?.scrollIntoView({block:'nearest'});
  const tab = tabs[index];
  document.querySelector('#caption')!.textContent = tab?.title ?? 'No matching tabs';
  document.querySelector('#origin')!.textContent = tab?.origin ?? 'Try another search or group.';
  document.querySelector('#position')!.textContent = (index+1)+' / '+tabs.length;
  for (const id of ['prev','next','open']) document.querySelector<HTMLButtonElement>('#'+id)!.disabled = !tab;
}
