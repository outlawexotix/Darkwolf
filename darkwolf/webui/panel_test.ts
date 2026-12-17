import { test } from 'node:test';
import assert from 'node:assert/strict';
import { contextFor, canFinish, reviewFor, stillValid } from './panel.ts';
const tabs = ['normal','normal','protected','normal'].map((kind,id)=>({
  id,kind,documentId:'document-'+id,title:'Tab '+id,origin:'https://tab'+id+'.test',fact:'fact-'+id,group:'Test',art:'art'
}));
test('Only two distinct eligible tabs can enter a request', () => {
  for (const ids of [[0,0],[0,2],[0,4],[0,1,3]]) assert.throws(()=>contextFor(tabs,ids,'Compare'));
  const output = contextFor(tabs,[0,1],'Compare');
  assert.match(output,/fact-1/);
  assert.doesNotMatch(output,/fact-3|art|group/);
});
test('Review is bound to documents even if the replacement looks identical',()=>{
  const run={tabs,ids:[0,1],task:'Compare',provider:'first'};
  const review=reviewFor(run);
  assert.ok(review);
  assert.ok(stillValid(run,review));
  for(const patch of [{documentId:'new'},{kind:'protected'},{origin:'https://other.test'},{fact:'changed'}]){
    assert.equal(stillValid({...run,tabs:[{...tabs[0],...patch},tabs[1]]},review),false);
  }
  assert.equal(stillValid({...run,tabs:tabs.slice(1)},review),false);
  assert.equal(stillValid({...run,provider:'second'},review),false);
  assert.equal(reviewFor({...run,tabs:[]}),undefined);
});
test('Stop, pause and provider changes reject late completion', () => {
  assert.ok(canFinish('running',1,1));
  for(const phase of ['paused','stopped','review']) assert.equal(canFinish(phase,1,1),false);
  assert.equal(canFinish('running',2,1),false);
});
