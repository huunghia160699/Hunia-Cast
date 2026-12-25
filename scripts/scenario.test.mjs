import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import ts from 'typescript';
const source=readFileSync(new URL('../src/scenario-order.ts',import.meta.url),'utf8');
const {moveCue}=await import('data:text/javascript;base64,'+Buffer.from(ts.transpileModule(source,{compilerOptions:{module:ts.ModuleKind.ESNext}}).outputText).toString('base64'));
const items=['a','b','c'].map(id=>({id,name:id,url:id,type:'ppt'}));
test('cue reorder does not mutate input; shift-copy retains original asset identity',()=>{
  assert.deepEqual(moveCue(items,'a','c',true).map(x=>x.id),['b','c','a']);
  assert.deepEqual(moveCue(items,'c','a',false).map(x=>x.id),['c','a','b']);
  assert.deepEqual(moveCue(items,'a',null,true).map(x=>x.id),['b','c','a']);
  const copy=moveCue(items,'b','b',true,'d');
  assert.deepEqual(copy.map(x=>x.id),['a','b','d','c']);
  assert.equal(copy[2].sourceId,'b');
  assert.equal(moveCue(copy,'d',null,true,'e').at(-1).sourceId,'b');
  assert.deepEqual(items.map(x=>x.id),['a','b','c']);
});
test('output reads only committed presentation, not selection or pending frame',()=>{
 const main=readFileSync(new URL('../src/main.tsx',import.meta.url),'utf8');
 const rust=readFileSync(new URL('../src-tauri/src/projection.rs',import.meta.url),'utf8');
 assert.match(main,/<LiveOutput status=\{projection\} ppt=\{livePpt\}/);
 assert.match(main,/cueId: \['image','video','ppt','window'\]/);
 const committed=rust.slice(rust.indexOf('pub fn projection_live_frame'),rust.indexOf('pub async fn projection_ready'));
 assert.match(committed,/p\.presented\.clone\(\)/);
 assert.doesNotMatch(committed,/p\.frame/);
});
