import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import ts from 'typescript';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const {fadeFactor,routeMedia}=await import('data:text/javascript;base64,'+Buffer.from(ts.transpileModule(read('src/audio-routing.ts'),{compilerOptions:{module:ts.ModuleKind.ESNext}}).outputText).toString('base64'));
test('fade envelope clamps progress and keeps independent channel gain bounded',()=>{
 assert.equal(fadeFactor(0,1,0),0);assert.equal(fadeFactor(0,1,.25),.25);assert.equal(fadeFactor(1,0,.25),.75);assert.equal(fadeFactor(.4,1,2),1);assert.equal(fadeFactor(1,0,2),0);
});
test('device routing uses setSinkId when supported and rejects unsupported nondefault devices',async()=>{
 const calls=[];await routeMedia({setSinkId:async(id)=>calls.push(id)},'headphones');assert.deepEqual(calls,['headphones']);
 await routeMedia({},'');await assert.rejects(routeMedia({},'headphones'),/không hỗ trợ/);
});
test('event keyboard mappings, multiple independent players, and save/restore are connected',()=>{
 const ui=read('src/main.tsx'),audio=read('src/soundboard.tsx'),backend=read('src-tauri/src/local_source.rs');
 for(const key of ['F5','F6','F7','F8'])assert.ok(ui.includes("e.key==='"+key+"'"));
 assert.match(ui,/native\.saveScenario/);assert.match(ui,/native\.loadScenario/);
 assert.match(audio,/new Map<string,HTMLAudioElement>/);assert.match(audio,/stopAll/);
 assert.match(audio,/fade\(s.id,1,s.fadeIn\)/);
 assert.match(backend,/assets:BTreeMap<String,PathBuf>/);
 assert.match(backend,/crate::video::import_path/);
});
test('website capture exemption is backend-owned, and PDF projection uses existing image staging',()=>{
 const backend=read('src-tauri/src/local_source.rs'),capture=read('src-tauri/src/capture.rs'),ui=read('src/main.tsx');
 assert.match(backend,/WebviewUrl::External/);assert.match(backend,/on_navigation/);assert.match(backend,/start_website\(app,token,source\)/);
 assert.match(capture,/source\.label\(\)\.starts_with\("website-"\)/);
 assert.match(capture,/validate_website/);assert.match(capture,/allow_own \|\| pid != std::process::id\(\)/);
 assert.match(ui,/native\.pdfPage/);assert.match(ui,/kind:'image',dataUrl:p.url/);
});

test('managed assets copy on all native import routes and publish complete snapshots only',()=>{
 const video=read('src-tauri/src/video.rs'),ppt=read('src-tauri/src/powerpoint.rs'),library=read('src-tauri/src/asset_library.rs'),backend=read('src-tauri/src/local_source.rs');
 assert.match(video,/let managed=crate::local_source::store_asset/);
 assert.match(video,/import_asset\(app,id.clone\(\),managed.clone\(\)\)/);
 assert.match(video,/remember\(app,&id,managed\)/);
 assert.match(video,/spawn_blocking\(move\|\|import_path\(&app,id,path\)\)/);
 assert.match(ppt,/crate::video::import_path\(&app,id,p\)/);
 assert.match(library,/fs::copy\(&source, &staged\)/);
 assert.ok(library.indexOf('sync_all()?;')<library.indexOf('fs::rename(&stage, &dest_dir)?;'));
 assert.match(library,/fs::remove_dir_all\(&stage\)/);
 assert.match(backend,/version:2,data,assets/);
 assert.match(backend,/asset_library::saved_path/);
 assert.match(backend,/resolve_saved/);
 assert.match(backend,/scenario.backup.json/);
});
test('scenario auto-restores without dropping missing items, queues writes and checks local assets',()=>{
 const ui=read('src/main.tsx'),board=read('src/soundboard.tsx'),mixer=read('src/compact-mixer.tsx');
 assert.match(ui,/void loadScenario\(true\)/);
 assert.match(ui,/saveTail.current.then\(\(\)=>native.saveScenario/);
 assert.match(ui,/const restored=data.cues.map/);
 assert.match(ui,/missing:!found\|\|found.kind!==c.type/);
 assert.match(ui,/onCloseRequested/);
 assert.match(ui,/scenarioLoadingRef.current\|\|importBusy.current/);
 assert.match(ui,/native.checkScenario\(\[chosenMedia.sourceId\?\?chosenMedia.id\]\)/);
 assert.match(ui,/native.openAssetDirectory/);
 assert.match(board,/beginImport\(\)/);
 assert.doesNotMatch(mixer,/onAdvanced|Mixer nâng cao/);
});
