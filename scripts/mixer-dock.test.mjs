import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import ts from 'typescript';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
async function tsModule(p){return import('data:text/javascript;base64,'+Buffer.from(ts.transpileModule(read(p),{compilerOptions:{module:ts.ModuleKind.ESNext}}).outputText).toString('base64'));}
const {defaultMixer,effectiveGain,audioBus,restoreMixer}=await tsModule('src/mixer-bus.ts');
const {physicalBounds}=await tsModule('src/website-bounds.ts');
test('bus and master gain multiply independently; muting preserves fader levels',()=>{
 const mix={levels:{video:100,background:35,effects:80,master:70},muted:{...defaultMixer.muted}};
 assert.ok(Math.abs(effectiveGain(mix,'background')-.245)<1e-10);
 assert.ok(Math.abs(effectiveGain(mix,'effects',50,.5)-.14)<1e-10);
 assert.equal(effectiveGain(mix,'video'),.7);
 mix.muted.effects=true;assert.equal(effectiveGain(mix,'effects'),0);assert.equal(mix.levels.effects,80);
 mix.muted.master=true;assert.equal(effectiveGain(mix,'video'),0);
 assert.equal(audioBus({id:'background'}),'background');assert.equal(audioBus({id:'applause'}),'effects');
 assert.equal(audioBus({id:'applause',bus:'background'}),'background');
});
test('saved mixer clamps corrupt levels and restores missing older settings',()=>{
 assert.deepEqual(restoreMixer(undefined),defaultMixer);
 const mix=restoreMixer({levels:{video:155,master:-10,background:35.4,effects:NaN},muted:{video:true,master:'yes'}});
 assert.deepEqual(mix.levels,{video:100,master:0,background:35,effects:100});
 assert.equal(mix.muted.video,true);assert.equal(mix.muted.master,false);
});
test('physical docking geometry rounds inward with fractional Windows scaling',()=>{
 assert.deepEqual(physicalBounds({left:10.2,top:20.2,right:510.8,bottom:300.8},1.25),{x:13,y:26,width:625,height:350});
});
test('mixer and website mode reuse real media paths and owned website window',()=>{
 const main=read('src/main.tsx'),board=read('src/soundboard.tsx'),backend=read('src-tauri/src/website_dock.rs'),hook=read('src/website-interaction.ts');
 assert.match(main,/<CompactMixer mix=/);assert.match(main,/videoGain=effectiveGain/);assert.match(main,/projectionVideoControl\(liveRevision, 'volume', videoGain\)/);
 assert.match(board,/effectiveGain\(mixer.current,audioBus\(s\)/);
 assert.match(backend,/GWLP_HWNDPARENT/);assert.match(backend,/primary_monitor\(\)/);assert.match(backend,/window.label\(\)!="main"/);
 assert.match(backend,/SWP_NOMOVE\|SWP_NOSIZE\|SWP_NOACTIVATE/);
 assert.doesNotMatch(backend,/SetParent\(/);
 assert.match(hook,/native.websiteDock\(id,null\)/);
 assert.match(main,/liveWebsite\?\?preparedWebsite/);
});

test('compact mixer is nested in playback below the monitor, not a third workspace column',()=>{
 const main=read('src/main.tsx'),css=read('src/style.css');
 const playback=main.slice(main.indexOf('<div className="playback-stack">'),main.indexOf('</main>'));
 assert.match(playback,/<div className="playback-controls">/);
 assert.match(playback,/<\/div>\s*<CompactMixer[^\n]+\/>\s*<\/div>\s*<\/section>/);
 assert.match(css,/\.playback-stack \{display:grid;grid-template-columns:minmax\(0,1fr\) clamp\(280px,35%,430px\)/);
 assert.doesNotMatch(css,/\.workspace\s*\{[^}]*grid-template-columns:[^;}]*minmax\(0,1fr\) clamp\(280px,35%,430px\)/);
});

test('bottom console groups short transports, tags and single-line wide mixer rows',()=>{
 const css=read('src/style.css'),board=read('src/soundboard.tsx'),mix=read('src/compact-mixer.tsx');
 assert.match(board,/<div className="media-transports"[^>]*>\s*\{videoTransport\}\s*<Transport label="Âm thanh"/);
 assert.match(board,/<div className="quick-audio">/);
 assert.match(css,/\.media-transports \{width:100%;max-width:365px/);
 assert.match(css,/@container playback-controls \(min-width:690px\)/);
 assert.match(css,/\.mix-channel \{display:grid;grid-template-columns:80px 24px minmax\(0,1fr\) 35px/);
 assert.match(mix,/<output className="mix-value">/);
});

test('quick audio header is button-free and new sounds can still be added as tags',()=>{
 const board=read('src/soundboard.tsx');
 const header=board.slice(board.indexOf('<div className="panel-head soundboard-title">'),board.indexOf('<input ref={input}'));
 assert.doesNotMatch(header,/<button/);
 assert.match(board,/className="sound-add-tag"[^\n]*choose\(null\)/);
 assert.match(board,/useImperativeHandle\(controls,\(\)=>\(\{stopAll/);
});
