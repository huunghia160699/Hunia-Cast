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
