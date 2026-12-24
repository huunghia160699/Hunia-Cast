import { execFile, spawn } from 'node:child_process';
import { mkdtemp, open, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const exec = promisify(execFile);
const win = process.platform === 'win32';
const intervalMs = 10_000;

export function classifyChanges(files) {
  const dependencies = files.some(f => f === 'package.json' || f === 'package-lock.json');
  const restart = dependencies || files.some(f => f.startsWith('src-tauri/') || f === 'vite.config.ts' || f === 'tsconfig.json');
  return { dependencies, restart };
}

export async function tryAcquire(path) {
  try {
    const handle = await open(path, 'wx');
    await handle.close();
    return true;
  } catch (e) {
    if (e.code === 'EEXIST') return false;
    throw e;
  }
}

async function main() {
  const session = await mkdtemp(join(tmpdir(), 'hunia-cast-dev-'));
  const lockPath = join(session, 'projection-or-sync.lock');
  const env = { ...process.env, HUNIA_CAST_DEV_SYNC_LOCK: lockPath };
  const gitEnv = { ...process.env, GIT_TERMINAL_PROMPT: '0', GCM_INTERACTIVE: 'Never' };
  let child = null, installer = null, planned = false, closing = false, timer, pending = false, last = '';
  const log = message => { if (message !== last) console.log('[Dev Sync] ' + message); last = message; };
  const git = async (...args) => (await exec('git', args, { cwd: root, env: gitEnv, timeout: 25_000, windowsHide: true })).stdout.trim();
  function npm(args) {
    const command = win ? (process.env.ComSpec || 'cmd.exe') : 'npm';
    const argv = win ? ['/d','/s','/c','npm ' + args.join(' ')] : args;
    return spawn(command, argv, { cwd: root, env, stdio: 'inherit', windowsHide: false, detached: !win });
  }
  function launch() {
    if (closing) return;
    const proc = npm(['run', 'dev:desktop']);
    child = proc;
    proc.once('error', e => { console.error('[Dev Sync]', e.message); void shutdown(1); });
    proc.once('exit', code => {
      if (child === proc) child = null;
      if (!planned && !closing) void shutdown(code ?? 0);
    });
  }
  async function stop() {
    const proc = child;
    if (!proc || !proc.pid || proc.exitCode !== null) return;
    planned = true;
    const exited = new Promise(r => proc.once('exit', r));
    if (win) {
      await exec('taskkill', ['/PID', String(proc.pid), '/T', '/F'], { windowsHide: true }).catch(() => {});
    } else {
      try { process.kill(-proc.pid, 'SIGTERM'); } catch {}
    }
    await Promise.race([exited, new Promise(r => setTimeout(r, 5000))]);
    planned = false;
    if (child === proc) throw new Error('Could not stop the development process; update skipped.');
  }
  async function shutdown(code = 0) {
    if (closing) return;
    closing = true;
    clearTimeout(timer);
    try { await stop(); } catch (e) { console.error('[Dev Sync]', e.message); }
    if (installer?.pid && installer.exitCode === null) {
      if (win) await exec('taskkill', ['/PID', String(installer.pid), '/T', '/F'], { windowsHide: true }).catch(() => {});
      else { try { process.kill(-installer.pid, 'SIGTERM'); } catch {} }
    }
    // Wait for an in-flight fetch/merge rather than deleting a lock it owns.
    while (pending) await new Promise(r => setTimeout(r, 100));
    await rm(session, { recursive: true, force: true }).catch(() => {});
    process.exitCode = code;
  }
  async function install() {
    const proc = npm(['ci']);
    installer = proc;
    const code = await new Promise((res, rej) => { proc.once('error', rej); proc.once('exit', res); }).finally(() => { installer = null; });
    if (code !== 0) throw new Error('npm ci failed; restart after fixing dependencies.');
  }
  async function sync() {
    if (closing || pending) return;
    pending = true;
    let acquired = false, stopped = false, dependenciesChanged = false, merged = false;
    try {
      if (await git('branch', '--show-current') !== 'develop') { log('Auto sync paused: switch to develop.'); return; }
      if (await git('status', '--porcelain', '--untracked-files=normal')) { log('Auto sync paused: local changes are preserved.'); return; }
      await git('fetch', '--no-tags', 'origin', 'develop');
      const head = await git('rev-parse', 'HEAD');
      const remote = await git('rev-parse', 'FETCH_HEAD');
      if (head === remote) { log('Up to date.'); return; }
      try { await git('merge-base', '--is-ancestor', head, remote); }
      catch { log('Auto sync paused: local commits or divergent history.'); return; }
      if (closing) return;
      acquired = await tryAcquire(lockPath);
      if (!acquired) { log('Update waiting: projection is active.'); return; }
      // Recheck after network requests and before touching the checkout.
      if (await git('branch', '--show-current') !== 'develop' || await git('rev-parse', 'HEAD') !== head || await git('status', '--porcelain', '--untracked-files=normal')) {
        log('Auto sync paused: checkout changed.'); return;
      }
      const files = (await git('diff', '--name-only', head, remote)).split('\n').filter(Boolean);
      const mode = classifyChanges(files);
      dependenciesChanged = mode.dependencies;
      if (closing) return;
      log('Applying ' + remote.slice(0, 8) + '...');
      if (mode.restart) { await stop(); stopped = true; }
      await git('merge', '--ff-only', remote);
      merged = true;
      if (mode.dependencies && !closing) await install();
      if (stopped && !closing) launch();
      // Give Vite time to deliver a frontend-only hot update before unlocking.
      if (!mode.restart) await new Promise(r => setTimeout(r, 1500));
      log('Updated ' + remote.slice(0, 8) + (mode.restart ? ' (desktop restarted).' : ' (Vite hot reload).'));
    } catch (e) {
      log('Sync error: ' + (e.stderr?.trim() || e.message));
      if (stopped && !closing && !(merged && dependenciesChanged)) launch();
      if (stopped && merged && dependenciesChanged) { closing = true; process.exitCode = 1; }
    } finally {
      if (acquired) await rm(lockPath, { force: true }).catch(() => {});
      pending = false;
      if (!closing) timer = setTimeout(sync, intervalMs);
      else await rm(session, { recursive: true, force: true }).catch(() => {});
    }
  }
  process.once('SIGINT', () => void shutdown());
  process.once('SIGTERM', () => void shutdown());
  launch();
  timer = setTimeout(sync, intervalMs);
  console.log('[Dev Sync] Checking develop every 10 seconds. Ctrl+C to stop.');
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch(e => { console.error('[Dev Sync]', e.message); process.exitCode = 1; });
}
