import { test } from 'node:test';
import assert from 'node:assert/strict';
import { previewAllowed, useFlat, keyAction, visible } from './overview.ts';

test('Only normal tabs can show thumbnails', () => {
  for (const kind of ['private','protected','restricted','missing','internal','file']) {
    assert.equal(previewAllowed(kind), false);
  }
  assert.ok(previewAllowed('normal'));
});
test('Keyboard selection wraps without granting scope', () => {
  assert.equal(keyAction('ArrowRight', 4, 5), 0);
  assert.equal(keyAction('ArrowLeft', 0, 5), 4);
  assert.equal(keyAction('Enter', 1, 5), 'open');
  assert.equal(keyAction('Escape', 1, 5), 'restoreFocus');
  assert.equal(keyAction('Enter', 0, 0), undefined);
});
test('Only five images are retained, with no repeated tabs', () => {
  assert.deepEqual(visible(0, 8), [6,7,0,1,2]);
  for (let n=0;n<12;n++) assert.equal(new Set(visible(0,n)).size, Math.min(n,5));
});
test('Flat fallback and viewport boundary', () => {
  const base = {width:768, accelerated:true};
  assert.equal(useFlat(base),false);
  for (const prefs of [{width:767},{accelerated:false},{flat:true},{forced:true},{reduced:true}]) {
    assert.ok(useFlat({...base,...prefs}));
  }
});
