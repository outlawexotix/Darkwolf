import { element, previewAllowed, type Tab } from './overview.ts';

export type Phase = 'draft'|'review'|'pending'|'running'|'paused'|'failed'|'completed'|'stopped';
export interface RunState {
  phase: Phase;
  provider: string;
  tabs: Tab[];
  ids: number[];
  task: string;
  elapsed: number;
  review?: Review;
  log: string[];
}
type Source = Pick<RunState,'tabs'|'ids'|'task'|'provider'>;
type Review = {payload:string; identity:string};
export function reviewFor(s:Source):Review|undefined {
  const documents=s.ids.map(id=>s.tabs.find(t=>t.id===id));
  if(documents.some(t=>!t?.documentId || !previewAllowed(t.kind)))return;
  try {
    return {
      payload:contextFor(s.tabs,s.ids,s.task),
      identity:JSON.stringify([s.provider,s.ids,documents.map(t=>t!.documentId)])
    };
  } catch {return;}
}
export function stillValid(s:Source,review:Review|undefined) {
  const current=reviewFor(s);
  return !!current && current.identity===review?.identity && current.payload===review.payload;
}

export function contextFor(tabs: Tab[], ids: number[], task: string) {
  if (ids.length!==2 || new Set(ids).size!==2 || !task.trim()) throw Error('Choose two tabs and enter a task.');
  const sources = ids.map(id=>{
    const tab=tabs.find(t=>t.id===id);
    if (!tab || !previewAllowed(tab.kind)) throw Error('Source unavailable.');
    return {title:tab.title,origin:tab.origin,text:tab.fact};
  });
  return JSON.stringify({task,sources},null,2);
}
export function canFinish(phase: string, current:number, ticket:number) {
  return phase==='running' && current===ticket;
}

function button(action:string,label:string,cls='') {
  const b=element('button',cls,label);
  b.dataset.action=action;
  return b;
}
export function renderPanel(s:RunState) {
  const body=document.querySelector<HTMLElement>('#run')!;
  const active=['running','paused','pending'].includes(s.phase);
  const selected=s.ids.map(id=>s.tabs.find(t=>t.id===id)).filter((t):t is Tab=>!!t&&previewAllowed(t.kind));
  const focused=body.contains(document.activeElement)?(document.activeElement as HTMLElement).dataset.action:undefined;
  document.querySelector<HTMLButtonElement>('#stop')!.hidden=!active;
  document.querySelector('#endpoint')!.textContent='mock://'+s.provider+' · On this device only';
  document.querySelector('#scope')!.textContent=selected.map(t=>t.title).join('  +  ')||'No tabs selected';
  document.querySelector<HTMLElement>('#scope')!.hidden=!(active||s.phase==='review');
  body.replaceChildren();
  const actions=element('div','actions');
  const title=element('h2','',({
    draft:'Compare two tabs', review:'Review request', pending:'Preparing comparison',
    running:'Comparing pages', paused:'Comparison paused', failed:'Connection failed',
    completed:'Comparison complete', stopped:'Comparison stopped'
  })[s.phase]);
  body.append(title);
  switch(s.phase) {
    case 'draft': {
      body.append(element('p','','Choose two sample pages. You can review the exact text before the local simulation starts.'));
      body.append(element('h3','','Sources · '+s.ids.length+' of 2'));
      for(const tab of selected) {
        const b=button('remove-'+tab.id,tab.title+'  ×','chip');
        b.setAttribute('aria-label','Remove '+tab.title);
        body.append(b);
      }
      if(selected.length<2) body.append(button('choose','Choose tabs'));
      const prompt=element('textarea');
      prompt.value=s.task;
      prompt.setAttribute('aria-label','Task');
      prompt.maxLength=500;
      const review=button('review','Review request','primary');
      function validate(){s.task=prompt.value;review.disabled=!s.task.trim()||s.ids.length!==2;}
      prompt.oninput=validate;
      validate();
      body.append(element('h3','','Task'),prompt);
      actions.append(review);
      break;
    }
    case 'review':
      body.append(element('p','','Read-only · Exact data for mock://'+s.provider),element('pre','',s.review?.payload??''));
      actions.append(button('approve','Approve once','primary'),button('edit','Edit'),button('decline','Decline'));
      break;
    case 'running': case 'paused': case 'pending':
      body.append(element('p','timer',s.elapsed+'s elapsed · '+(s.elapsed>=3?18:19)+' steps left'));
      actions.append(s.phase==='paused'?button('resume','Resume','primary'):button('pause','Pause'),button('take','Take over'));
      break;
    case 'completed':
      body.append(element('p','','Sample facts from the two selected pages'));
      for (const tab of selected) body.append(button('source-'+tab.id,tab.title+' ↗','link'),element('p','',tab.fact));
      actions.append(button('new','New comparison'));
      break;
    case 'failed':
      body.append(element('p','','mock://'+s.provider+' is unavailable. Your draft is saved in this view.'));
      actions.append(button('edit','Return to draft'));
      break;
    case 'stopped':
      body.append(element('p','','No requests are pending. No pages changed.'));
      actions.append(button('new','New comparison'));
  }
  body.append(actions);
  if (s.log.length) {
    body.append(element('h3','','Activity'));
    s.log.forEach(line=>body.append(element('p','event',line)));
  }
  if(focused)Array.from(body.querySelectorAll('button')).find(b=>b.dataset.action===focused)?.focus({preventScroll:true});
}
