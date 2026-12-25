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
 assert.match(backend,/assets:HashMap<String,PathBuf>/);
 assert.match(backend,/crate::video::import_path/);
});
test('website capture exemption is backend-owned, and PDF projection uses existing image staging',()=>{
 const backend=read('src-tauri/src/local_source.rs'),capture=read('src-tauri/src/capture.rs'),ui=read('src/main.tsx');
 assert.match(backend,/WebviewUrl::External/);assert.match(backend,/on_navigation/);assert.match(backend,/start_website\(app,token,source\)/);
 assert.match(capture,/source\.label\(\)\.starts_with\("website-"\)/);
 assert.match(capture,/validate_website/);assert.match(capture,/allow_own \|\| pid != std::process::id\(\)/);
 assert.match(ui,/native\.pdfPage/);assert.match(ui,/kind:'image',dataUrl:p.url/);
});
