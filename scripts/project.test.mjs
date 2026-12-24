import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, existsSync } from 'node:fs';
const json = p => JSON.parse(readFileSync(new URL('../'+p, import.meta.url), 'utf8'));
test('product version and identifier remain isolated', () => {
  const pkg = json('package.json'), tauri = json('src-tauri/tauri.conf.json');
  assert.equal(pkg.version, tauri.version);
  assert.equal(tauri.identifier, 'com.hunia.cast');
  assert.equal(tauri.bundle.createUpdaterArtifacts, false);
  assert.equal(tauri.bundle.windows.nsis.installMode, 'currentUser');
  assert.ok(readFileSync(new URL('../src-tauri/Cargo.toml', import.meta.url), 'utf8').includes('version = "'+pkg.version+'"'));
});
test('workflow names and installer manual dispatch', () => {
  for (const name of ['fast-check','frontend-check','backend-check','build-installer']) assert.ok(existsSync(new URL('../.github/workflows/'+name+'.yml', import.meta.url)));
  const installer = readFileSync(new URL('../.github/workflows/build-installer.yml',import.meta.url),'utf8');
  assert.match(installer,/workflow_dispatch:/);
  assert.doesNotMatch(installer,/^  push:/m);
});
test('no legacy updater or UI product IDs', () => {
  const source=readFileSync(new URL('../src-tauri/src/updater.rs',import.meta.url),'utf8');
  assert.ok(source.includes('hunia-cast/alpha/latest.json'));
  assert.doesNotMatch(source,/ONEISLAND_|seelen-ui|hunia\/latest/);
});

test('desktop dev starts Vite without recursion and ignores Rust build output', () => {
  const pkg = json('package.json'), tauri = json('src-tauri/tauri.conf.json');
  assert.equal(pkg.scripts.dev, 'tauri dev');
  assert.equal(pkg.scripts['dev:desktop'], 'tauri dev');
  assert.equal(pkg.scripts['dev:ui'], 'vite');
  assert.equal(tauri.build.beforeDevCommand, 'npm run dev:ui');
  const config = readFileSync(new URL('../vite.config.ts', import.meta.url), 'utf8');
  assert.ok(config.includes("'**/src-tauri/**'"));
  assert.ok(config.includes("'**/target/**'"));
});

test('local image/video and soundboard use blob URLs without remote media access', () => {
  const app = json('src-tauri/tauri.conf.json').app;
  assert.equal(app.windows[0].dragDropEnabled, false);
  const csp = app.security.csp;
  assert.match(csp, /img-src 'self' data: blob:/);
  assert.match(csp, /media-src 'self' blob:/);
  const ui = readFileSync(new URL('../src/main.tsx', import.meta.url),'utf8');
  assert.match(ui, /<Soundboard/);
  assert.match(ui, /role="dialog"/);
  assert.doesNotMatch(ui, /setPage\(/);
});

test('projection uses a dedicated output surface and excludes the primary monitor', () => {
  const rust = readFileSync(new URL('../src-tauri/src/projection.rs', import.meta.url),'utf8');
  assert.match(rust, /primary\.position\(\) != p/);
  assert.match(rust, /visible\(false\)/);
  assert.match(rust, /projection_ready/);
  assert.match(rust, /set_fullscreen\(true\)/);
  assert.match(rust, /wait_until/);
  assert.match(rust, /current_monitor/);
  assert.match(rust, /projection_stop/);
  const ui = readFileSync(new URL('../src/main.tsx', import.meta.url),'utf8');
  assert.match(ui, /getCurrentWindow\(\)\.label === 'projection'/);
});


test('same-display source changes reuse fullscreen output and stage the next image', () => {
  const rust = readFileSync(new URL('../src-tauri/src/projection.rs', import.meta.url),'utf8');
  const reuse = rust.slice(rust.indexOf('if reuse {'), rust.indexOf('// Clear the previous state'));
  assert.match(reuse, /p\.frame = Some\(frame\)/);
  assert.match(reuse, /return Ok\(\(\)\)/);
  assert.doesNotMatch(reuse, /clear\(&app\)|\.hide\(|\.set_fullscreen\(/);
  assert.match(rust, /if !p\.ready \{ window\.show\(/);
  const view = readFileSync(new URL('../src/projection.tsx', import.meta.url),'utf8');
  assert.match(view, /await image\.decode\(\)/);
  assert.match(view, /\[layers\.current, layers\.pending\]/);
  assert.match(view, /key=\{data\.revision\}/);
  assert.match(view, /native\.projectionRejected/);
  assert.match(view, /prev\.pending\?\.revision === data\.revision/);
});
