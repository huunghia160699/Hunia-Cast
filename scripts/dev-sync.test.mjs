import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { classifyChanges, tryAcquire } from './dev-sync.mjs';

test('frontend changes use HMR and backend or dependency changes restart desktop', () => {
  assert.deepEqual(classifyChanges(['src/main.tsx', 'src/style.css']), { dependencies: false, restart: false });
  assert.deepEqual(classifyChanges(['src-tauri/src/main.rs']), { dependencies: false, restart: true });
  assert.deepEqual(classifyChanges(['src-tauri/Cargo.toml']), { dependencies: false, restart: true });
  assert.deepEqual(classifyChanges(['package-lock.json']), { dependencies: true, restart: true });
  assert.deepEqual(classifyChanges(['vite.config.ts']), { dependencies: false, restart: true });
});

test('sync and projection cannot acquire the same session lock simultaneously', async () => {
  const dir = await mkdtemp(join(tmpdir(), 'hunia-sync-test-'));
  const file = join(dir, 'active.lock');
  try {
    const attempts = await Promise.all([tryAcquire(file), tryAcquire(file)]);
    assert.equal(attempts.filter(Boolean).length, 1);
    assert.equal(await tryAcquire(file), false);
    await rm(file);
    assert.equal(await tryAcquire(file), true);
  } finally { await rm(dir, { recursive: true, force: true }); }
});
