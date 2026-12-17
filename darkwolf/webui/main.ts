import { element, keyAction, page, previewAllowed, renderOverview, useFlat, type Tab } from './overview.ts';
import { canFinish, reviewFor, stillValid, renderPanel, type Phase, type RunState } from './panel.ts';

const tabs: Tab[]=[
  {id:0,title:'Field journal',origin:'https://waypoint.test',art:'journal',group:'Research',kind:'normal',fact:'Eight notes on the northern circuit.'},
  {id:1,title:'Tidal Sound',origin:'https://tidal.test',art:'tide',group:'Audio',kind:'normal',fact:'Ambient recordings from the coast · 42 min'},
  {id:2,title:'Alpine Pass',origin:'https://ridgeline.test',art:'alpine',group:'Research',kind:'normal',fact:'14 km loop · 860 m ascent · 6 hours',pinned:true},
  {id:3,title:'Cedar Lake',origin:'https://trailhead.test',art:'lake',group:'Research',kind:'normal',fact:'9 km loop · 240 m ascent · 3 hours',pinned:true},
  {id:4,title:'Route atlas',origin:'https://atlas.test',art:'map',group:'Research',kind:'normal',fact:'North range · Contour interval 50 m'},
  {id:5,title:'Private notes',origin:'Private tab',art:'',group:'Personal',kind:'private',fact:''},
  {id:6,title:'Screening room',origin:'https://cinema.test',art:'',group:'Personal',kind:'protected',fact:''},
].map(t=>({...t,documentId:'fixture-'+t.id+'-initial'}));
const $ = (id:string)=>document.getElementById(id)!;
const button = (id:string)=>$(id) as HTMLButtonElement;
const list=$('previews');
const search=document.querySelector('input')!;
const reduced=matchMedia('(prefers-reduced-motion: reduce)');
const forced=matchMedia('(forced-colors: active)');
const narrow=matchMedia('(width < 768px)');
const gl=document.createElement('canvas').getContext('webgl2',{failIfMajorPerformanceCaveat:true});
const accelerated=!!gl;
gl?.getExtension('WEBGL_lose_context')?.loseContext();
let current=2, selected=2, group='All tabs', flat=false;
let filtered=tabs;
const run:RunState={phase:'draft',tabs,ids:[],provider:'openai',task:'Compare distance, ascent and walking time.',elapsed:0,log:[]};
let opener:HTMLElement=$('overview');
const draft=()=>run.phase==='draft';
const announce=(msg:string)=>{$('announcement').textContent=msg;};
const isOverview=()=>!$('deck').hidden;

for(const name of ['All tabs','Pinned',...new Set(tabs.map(t=>t.group))]){
  const b=element('button','',name);
  b.onclick=()=>{if(!isOverview())showOverview(b);group=name;search.value=''; draw();list.focus();};
  $('groups').append(b);
}
for(const t of tabs){
  const b=element('button','',t.title);
  b.prepend(element('i',t.art));
  b.onclick=()=>openTab(t.id);
  $('tabs').append(b);
}
function draw(){
  if(run.review&&!stillValid(run,run.review)){invalidate();return;}
  const prefs={width:innerWidth,accelerated,forced:forced.matches,reduced:reduced.matches,flat};
  const mandatory=useFlat({...prefs,flat:false});
  button('flat').hidden=mandatory;
  $('flat').textContent=flat?'Stack view':'List view';
  $('address').textContent=tabs.find(t=>t.id===current)?.origin??'Tab unavailable';
  $('agent').setAttribute('aria-expanded',String(!$('panel').hidden));
  $('agent').querySelector('span')!.textContent=run.phase==='paused'?'Agent · Paused':'Agent';
  $('overview').setAttribute('aria-pressed',String(isOverview()));
  $('browser').hidden=narrow.matches&&!$('panel').hidden;
  Array.from($('tabs').children).forEach((b,i)=>b.setAttribute('aria-current',String(i===current)));
  Array.from($('groups').children).forEach(b=>b.setAttribute('aria-pressed',String(b.textContent===group)));
  if(!isOverview()) return;
  filtered=tabs.filter(t=>(group==='All tabs'||(group==='Pinned'?t.pinned:t.group===group))&&
    (t.title+' '+t.origin).toLowerCase().includes(search.value.trim().toLowerCase()));
  if(!filtered.some(t=>t.id===selected)) selected=filtered[0]?.id??-1;
  renderOverview(filtered,selected,prefs);
  const inScope=run.ids.includes(selected);
  const eligible=filtered.some(t=>t.id===selected&&previewAllowed(t.kind));
  button('select').disabled=!eligible||!draft()||(!inScope&&run.ids.length===2);
  $('select').textContent=!eligible?'Unavailable for agent':inScope?'Remove from agent':run.ids.length===2?'Two tabs selected':'Select for agent';
}
function openTab(id:number){
  const tab=tabs.find(t=>t.id===id);
  current=selected=id;
  $('deck').hidden=true;
  list.replaceChildren();
  $('page').replaceChildren(tab?page(tab):element('p','','Tab unavailable'));
  $('page').hidden=false;
  if(narrow.matches) hidePanel();
  draw();
  $('overview').focus();
}
function showOverview(from:HTMLElement=$('overview')){
  opener=from;
  if(narrow.matches) hidePanel();
  $('page').hidden=true;
  $('page').replaceChildren();
  $('deck').hidden=false;
  selected=current;
  search.value='';
  group='All tabs';
  draw();
  list.focus();
}
function closeOverview(){
  openTab(current);
  if(opener.dataset.action==='choose'){
    if($('panel').hidden)showPanel();
    ($('run').querySelector<HTMLElement>('[data-action=choose]')??$('back')).focus();
  }else if(opener.isConnected&&opener.getClientRects().length)opener.focus();
  opener=$('overview');
}
function move(key:string) {
  const a=keyAction(key,filtered.findIndex(t=>t.id===selected),filtered.length);
  if(a==='open') openTab(selected);
  else if(a==='restoreFocus') closeOverview();
  else if(typeof a==='number'){selected=filtered[a].id;draw();}
}
$('prev').onclick=()=>move('ArrowLeft');
$('next').onclick=()=>move('ArrowRight');
$('open').onclick=()=>openTab(selected);
$('overview').onclick=()=>isOverview()&&!$('browser').hidden?closeOverview():showOverview();
$('close').onclick=closeOverview;
$('flat').onclick=()=>{flat=!flat;draw();list.focus();};
search.oninput=draw;
document.onkeydown=e=>{
  if($('panel').contains(e.target as Node)||$('browser').hidden){
    if(e.key==='Escape') hidePanel();
    return;
  }
  if(!isOverview())return;
  if(e.key==='Escape' || (e.target===list && ['ArrowLeft','ArrowRight','ArrowUp','ArrowDown','Enter',' ','Home','End'].includes(e.key))){
    e.preventDefault();move(e.key);
  }
};
let startX:number|undefined;
let swiped=false;
list.onpointerdown=e=>{swiped=false;startX=e.clientX;};
list.onpointercancel=()=>{startX=undefined;};
list.onpointerup=e=>{
  if(startX!==undefined && Math.abs(e.clientX-startX)>45){
    swiped=true;
    move(e.clientX<startX?'ArrowRight':'ArrowLeft');
  }
  startX=undefined;
};
list.onclick=e=>{
  if(swiped)return;
  const idx=(e.target as Element).closest<HTMLElement>('.option')?.dataset.index;
  if(idx===undefined)return;
  if(selected===filtered[+idx].id) openTab(selected);
  else {selected=filtered[+idx].id;draw();list.focus();}
};
list.onpointermove=e=>{
  if(e.pointerType!=='mouse'||list.classList.contains('flat'))return;
  const p=list.querySelector<HTMLElement>('[aria-selected=true] article');
  if(!p)return;
  const r=list.getBoundingClientRect();
  p.style.transform='rotateY('+((e.clientX-r.left)/r.width*6-3)+'deg) rotateX('+(3-(e.clientY-r.top)/r.height*6)+'deg)';
};
list.onpointerleave=()=>list.querySelectorAll('article').forEach(a=>a.style.transform='');

let ticket=0, timer:number|undefined;
function cancel(){
  ticket++;
  clearInterval(timer);
}
function change(phase:Phase, message:string){
  const moveFocus=$('run').contains(document.activeElement)||
    (document.activeElement===$('stop')&&!['running','paused','pending'].includes(phase));
  cancel();
  run.phase=phase;
  if(!['review','pending','running','paused'].includes(phase))run.review=undefined;
  if(message)run.log.push(run.elapsed+'s   '+message);
  renderPanel(run);
  draw();
  announce(message||phase);
  if(moveFocus&&!$('panel').hidden) ($('run').querySelector('button:not(:disabled)') as HTMLElement|null)?.focus({preventScroll:true});
}
function invalidate(){
  run.ids=[];
  change('stopped','Source changed or unavailable. Select tabs again.');
}
function start(){
  if(!stillValid(run,run.review)){invalidate();return;}
  change('pending','Preparing local fixture');
  const own=ticket;
  timer=window.setInterval(()=>{
    if(own!==ticket)return;
    if(!stillValid(run,run.review)){invalidate();return;}
    ++run.elapsed;
    if(run.provider==='offline'){change('failed','Mock provider offline');return;}
    if(run.phase==='pending'){
      run.phase='running';
      run.log.push(run.elapsed+'s   Reading two approved samples');
      renderPanel(run);
    }
    if(run.elapsed>=6&&canFinish(run.phase,ticket,own)){change('completed','Compared both sources');return;}
    $('run').querySelector('.timer')!.textContent=run.elapsed+'s elapsed · '+(run.elapsed>=3?18:19)+' steps left';
  },1000);
}
function hidePanel(){
  if(['running','pending'].includes(run.phase))change('paused','Panel closed');
  $('panel').hidden=true;
  draw();
  $('agent').focus();
}
function showPanel(){
  $('panel').hidden=false;
  renderPanel(run); draw();
  $('back').focus();
}
$('agent').onclick=()=>$('panel').hidden?showPanel():hidePanel();
$('back').onclick=hidePanel;
$('stop').onclick=()=>change('stopped','Stopped by you');
$('provider').onchange=e=>{
  run.provider=(e.target as HTMLSelectElement).value;
  run.log=[];run.elapsed=0;
  change('draft','Provider changed · Review required');
};
$('select').onclick=()=>{
  if(run.ids.includes(selected))run.ids=run.ids.filter(id=>id!==selected);
  else run.ids.push(selected);
  if(!narrow.matches||run.ids.length===2)showPanel();
  else {draw();announce('One tab selected. Choose a second.');}
};
$('run').onclick=e=>{
  const a=(e.target as HTMLElement).dataset.action;
  if(!a)return;
  if(a.startsWith('remove-')){run.ids=run.ids.filter(id=>id!==+a.slice(7));change('draft','');}
  if(a.startsWith('source-'))openTab(+a.slice(7));
  switch(a){
    case 'choose': showOverview(e.target as HTMLElement);break;
    case 'review':
      run.review=reviewFor(run);
      if(!run.review){invalidate();return;}
      change('review','Prepared read-only request'); break;
    case 'approve': case 'resume':start();break;
    case 'pause':change('paused','Paused by you');break;
    case 'take':change('stopped','Control returned to you');hidePanel();break;
    case 'new':run.ids=[];run.log=[];run.elapsed=0;run.task='';change('draft','');break;
    case 'edit':case 'decline':run.elapsed=0;change('draft','');break;
  }
};
window.onresize=draw;
reduced.onchange=forced.onchange=draw;
showOverview();
