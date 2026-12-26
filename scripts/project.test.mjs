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
  assert.equal(pkg.scripts.dev, 'node scripts/dev-sync.mjs');
  assert.equal(pkg.scripts['dev:desktop'], 'tauri dev');
  assert.equal(pkg.scripts['dev:ui'], 'vite');
  assert.equal(tauri.build.beforeDevCommand, 'npm run dev:ui');
  const config = readFileSync(new URL('../vite.config.ts', import.meta.url), 'utf8');
  assert.ok(config.includes("'**/src-tauri/**'"));
  assert.ok(config.includes("'**/target/**'"));
});

test('local image/video and soundboard use blob URLs without remote media access', () => {
  const app = json('src-tauri/tauri.conf.json').app;
  assert.equal(app.windows[0].dragDropEnabled, true);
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


test('event cue list has a separate preview and open windows are compact icon buttons', () => {
  const ui = readFileSync(new URL('../src/main.tsx', import.meta.url),'utf8');
  const css = readFileSync(new URL('../src/style.css', import.meta.url),'utf8');
  assert.match(ui, /<Scenario items=\{media\}/);
  assert.doesNotMatch(ui,/source-add-row|media-grid/);
  assert.match(ui, /className="app-grid"/);
  assert.match(ui, /aria-pressed=\{identity\(w\) === selectedWindow\}/);
  assert.match(css, /\.sources \.selected-preview \{[^}]*aspect-ratio:var\(--preview-ratio\)/);
  assert.match(css, /\.app-tile \{[^}]*width: 36px/);
});

test('preview canvas follows selected display aspect ratio within both available dimensions', () => {
  const ui = readFileSync(new URL('../src/main.tsx', import.meta.url),'utf8');
  const css = readFileSync(new URL('../src/style.css', import.meta.url),'utf8');
  assert.match(ui, /chosenDisplay\.width \/ chosenDisplay\.height/);
  assert.match(ui, /'--preview-ratio': previewRatio/);
  assert.match(css, /container-type: size/);
  assert.match(css, /width: min\(100cqw, calc\(100cqh \* var\(--preview-ratio\)\)\)/);
  assert.match(css, /aspect-ratio: var\(--preview-ratio\)/);
  assert.match(ui, /className="preview-stage" ref=\{previewRef\}/);
});


test('release updater is manual and dev sync is separate from the installed app', () => {
  const ui = readFileSync(new URL('../src/main.tsx', import.meta.url),'utf8');
  const rust = readFileSync(new URL('../src-tauri/src/updater.rs', import.meta.url),'utf8');
  const lock = readFileSync(new URL('../src-tauri/src/dev_sync.rs', import.meta.url),'utf8');
  assert.doesNotMatch(ui, /autoCheckUpdates|checkUpdate\(true\)/);
  assert.match(ui, /onClick=\{\(\) => void checkUpdate\(\)\}/);
  assert.match(rust, /!cfg!\(debug_assertions\)/);
  assert.match(lock, /#\[cfg\(not\(debug_assertions\)\)\]/);
  assert.match(lock, /create_new\(true\)/);
});


test('videos are loaded from explicitly selected local files using a range-capable loopback server', () => {
  const video = readFileSync(new URL('../src-tauri/src/video.rs', import.meta.url),'utf8');
  const rust = readFileSync(new URL('../src-tauri/src/projection.rs', import.meta.url),'utf8');
  const view = readFileSync(new URL('../src/projection.tsx', import.meta.url),'utf8');
  const ui = readFileSync(new URL('../src/main.tsx', import.meta.url),'utf8');
  assert.match(video, /GetOpenFileNameW/);
  assert.match(video, /TcpListener::bind\(\("127\.0\.0\.1", 0\)\)/);
  assert.match(video, /206 Partial Content/);
  assert.match(video, /io::copy\(&mut file\.take\(size\)/);
  assert.match(rust, /crate::video::source_url/);
  assert.match(rust, /projection_video_control/);
  assert.match(view, /projection-cleared/);
  assert.match(view, /onLoadedData=\{pending/);
  assert.match(ui, /native\.mediaPick/);
  assert.match(ui, /<Transport label="Video"/);
});



test('native file drops are authorized by the OS and video/audio transports share one control style', () => {
  const backend = readFileSync(new URL('../src-tauri/src/video.rs', import.meta.url),'utf8');
  const main = readFileSync(new URL('../src-tauri/src/main.rs', import.meta.url),'utf8');
  const ui = readFileSync(new URL('../src/main.tsx', import.meta.url),'utf8');
  const sound = readFileSync(new URL('../src/soundboard.tsx', import.meta.url),'utf8');
  const view = readFileSync(new URL('../src/projection.tsx', import.meta.url),'utf8');
  assert.match(main, /DragDropEvent\::Drop/);
  assert.match(backend, /data\.dropped\.remove\(&path\)/);
  assert.match(ui, /media-dropped/);
  assert.match(ui, /<CompactMixer mix=\{mix\} onLevel=\{setMixLevel\}/);
  assert.match(view, /video\.muted = video\.volume === 0/);
  assert.match(ui, /<Transport label="Video"/);
  assert.match(sound, /<Transport label="Âm thanh"/);
  assert.doesNotMatch(ui, /<footer>|<header className="topbar">|controls=\{!isLiveVideoPreview\}/);
});

test('compact projection toolbar, quick-audio tags beneath output and main-only fullscreen', () => {
  const ui = readFileSync(new URL('../src/main.tsx', import.meta.url),'utf8');
  const css = readFileSync(new URL('../src/style.css', import.meta.url),'utf8');
  const capability = json('src-tauri/capabilities/control-fullscreen.json');
  const toolbar = ui.slice(ui.indexOf('<div className="projection-toolbar">'), ui.indexOf('<div className="playback-stack">'));
  for (const label of ['Chiếu video', 'Kiểm tra', 'Màn hình đen', 'Dừng', 'Fill']) assert.ok(toolbar.includes(label));
  assert.doesNotMatch(ui, /output-caption|outputName/);
  assert.match(css, /\.projection-toolbar \{[^}]*flex-wrap: nowrap/);
  assert.match(css, /\.playback-stack \.sound-grid \{[^}]*flex-wrap: wrap/);
  assert.match(css, /\.playback-stack \.sound-pad \{[^}]*height: 26px/);
  assert.ok(ui.indexOf('<Soundboard videoTransport=')>ui.indexOf('<div className="playback-stack">'));
  assert.match(ui, /control\.label !== 'main'/);
  assert.match(ui, /control\.setFullscreen\(next\)/);
  assert.match(ui, /event\.key === 'Escape' && controlFullscreen/);
  assert.deepEqual(capability.windows, ['main']);
  assert.ok(capability.permissions.includes('core:window:allow-set-fullscreen'));
});

test('window projection uses selected window capture only, shared live preview and bounded memory', () => {
  const capture = readFileSync(new URL('../src-tauri/src/capture.rs', import.meta.url),'utf8');
  const main = readFileSync(new URL('../src/main.tsx', import.meta.url),'utf8');
  const view = readFileSync(new URL('../src/projection.tsx', import.meta.url),'utf8');
  const feed = readFileSync(new URL('../src/window-feed.tsx', import.meta.url),'utf8');
  const projection = readFileSync(new URL('../src-tauri/src/projection.rs', import.meta.url),'utf8');
  const lock = readFileSync(new URL('../src-tauri/Cargo.lock', import.meta.url),'utf8');
  assert.match(capture, /Window::from_raw_hwnd\(session\.hwnd/);
  assert.match(capture, /is_listed_window\(session.hwnd, session.pid\)/);
  assert.match(capture, /actual == pid/);
  assert.match(capture, /IsIconic/);
  assert.doesNotMatch(capture, /Monitor::|GetDesktopWindow|BitBlt/);
  assert.match(capture, /Response::new\(bytes\)/);
  assert.match(capture, /last_read.*Duration::from_secs\(5\)/);
  assert.match(capture, /capture.stop\(\)/);
  assert.match(projection, /crate::capture::validate/);
  assert.match(main, /Chiếu ứng dụng/);
  assert.match(main, /<WindowFeed/);
  assert.match(view, /frame.kind === 'window'.*<WindowFeed/);
  assert.match(feed, /createImageBitmap/);
  assert.match(feed, /bitmap.close\(\)/);
  assert.match(feed, /clearRect/);
  assert.match(lock, /name = "windows-capture"\r?\nversion = "1.5.0"/);
});

test('PowerPoint is a dedicated local COM source with native monitor placement and slide controls', () => {
  const worker = readFileSync(new URL('../src-tauri/src/powerpoint.ps1', import.meta.url),'utf8');
  const backend = readFileSync(new URL('../src-tauri/src/powerpoint.rs', import.meta.url),'utf8');
  const projection = readFileSync(new URL('../src-tauri/src/projection.rs', import.meta.url),'utf8');
  const video = readFileSync(new URL('../src-tauri/src/video.rs', import.meta.url),'utf8');
  const controls = readFileSync(new URL('../src/ppt-controls.tsx', import.meta.url),'utf8');
  const ui = readFileSync(new URL('../src/main.tsx', import.meta.url),'utf8');
  assert.match(worker,/PowerPoint.Application/);
  assert.match(worker,/AutomationSecurity = 3/);
  assert.match(worker,/Presentations.Open\(\$path, -1, -1, 0\)/);
  assert.match(worker,/\$settings.Run\(\)/);
  assert.match(worker,/SlideShowSettings/);
  assert.match(worker,/\.View\.GotoSlide/);
  assert.match(worker,/\.View\.Exit\(\)/);
  assert.doesNotMatch(worker,/\.Quit\(|Invoke-Expression/);
  assert.match(worker,/\[IO.File\]::Delete/);
  assert.match(backend,/SetWindowPos\(hwnd,HWND_TOPMOST/);
  assert.match(backend,/!before.contains/);
  assert.match(backend,/is_powerpoint_process/);
  assert.match(backend,/is_current\(app, revision\)/);
  assert.match(projection,/crate::powerpoint::start/);
  assert.match(projection,/crate::powerpoint::stop/);
  assert.match(video,/powerpoint::is_ppt/);
  assert.match(video,/data\.dropped\.remove\(&path\)/);
  assert.match(ui,/Chiếu PPT/);
  assert.match(controls,/ppt\.navigate\('goto',i\)/);
  assert.match(controls,/ppt-notes/);
});

test('PowerPoint recovers stale COM decks, rejects editor roots and falls back to safe stills', () => {
  const worker = readFileSync(new URL('../src-tauri/src/powerpoint.ps1', import.meta.url),'utf8');
  const backend = readFileSync(new URL('../src-tauri/src/powerpoint.rs', import.meta.url),'utf8');
  const projection = readFileSync(new URL('../src-tauri/src/projection.rs', import.meta.url),'utf8');
  const view = readFileSync(new URL('../src/projection.tsx', import.meta.url),'utf8');
  const controls = readFileSync(new URL('../src/ppt-controls.tsx', import.meta.url),'utf8');
  assert.match(worker,/Close-Deck \$oldId/);
  assert.match(worker,/\$slideIndex = \[int\]\$q.index/);
  assert.match(worker,/\$slideCount = \[int\]\(Invoke-Com \{ \$p.Slides.Count \}\)/);
  assert.doesNotMatch(backend,/EnumChildWindows/);
  assert.match(backend,/GetAncestor/);
  assert.match(backend,/visible.contains\(&hint\)/);
  assert.match(backend,/slideshow_window\(\*h\)/);
  assert.match(backend,/mode:"static"/);
  assert.match(projection,/pub fn ppt_static_frame/);
  assert.match(projection,/p.revision != revision \|\| !p.ready/);
  assert.match(view,/latest.current===payload.revision/);
  assert.match(controls,/setError\(''\)/);
  assert.match(controls,/Slide tĩnh/);
});

 test('PPT defaults to native effects and native slide loss recovers without hiding output', () => {
  const backend = readFileSync(new URL('../src-tauri/src/powerpoint.rs', import.meta.url),'utf8');
  const projection = readFileSync(new URL('../src-tauri/src/projection.rs', import.meta.url),'utf8');
  const ui = readFileSync(new URL('../src/main.tsx', import.meta.url),'utf8');
  assert.match(ui,/pptNative = true/);
  assert.match(ui,/startProjection\('ppt',false\)/);
  assert.match(backend,/if !native_show[\s\S]*?return Ok\(\(\)\);[\s\S]*?"op":"start"/);
  assert.match(backend,/root\(hwnd\)==hwnd && screen_class\(hwnd\) && powerpoint\(hwnd\)/);
  assert.match(backend,/visible.contains\(&hint\) && slideshow_window\(hint\)/);
  assert.match(backend,/!still_same\(a\) \|\| unsafe \{ IsWindowVisible/);
  assert.match(backend,/recover_static\(&app,&mut store,fallback/);
  assert.match(backend,/platform::cover\(&app\)/);
  assert.doesNotMatch(projection,/check_target[\s\S]{0,160}powerpoint::stop/);
});

 test('PPT preview exports use a distinct copy while effects run on the native default', () => {
  const worker = readFileSync(new URL('../src-tauri/src/powerpoint.ps1', import.meta.url),'utf8');
  const backend = readFileSync(new URL('../src-tauri/src/powerpoint.rs', import.meta.url),'utf8');
  const projection = readFileSync(new URL('../src-tauri/src/projection.rs', import.meta.url),'utf8');
  assert.match(worker,/\$script:showDeckId = 'show:'/);
  assert.match(worker,/Get-Deck \$script:showDeckId \$q.path/);
  assert.match(worker,/'slide' \{\s*\$p = Get-Deck \$q.id \$q.path/);
  assert.match(worker,/\$oldId = \$script:showDeckId/);
  assert.match(worker,/\$script:show.View.Next\(\)/);
  assert.match(worker,/ShowWithAnimation = -1/);
  assert.match(projection,/fn ppt_native_default\(\) -> bool \{ true \}/);
  assert.match(backend,/if let Ok\(url\) = &backup/);
});

 test('window capture prioritizes live output and optimizes the dev real-time path', () => {
  const capture = readFileSync(new URL('../src-tauri/src/capture.rs', import.meta.url),'utf8');
  const feed = readFileSync(new URL('../src/window-feed.tsx', import.meta.url),'utf8');
  const main = readFileSync(new URL('../src/main.tsx', import.meta.url),'utf8');
  const cargo = readFileSync(new URL('../src-tauri/Cargo.toml', import.meta.url),'utf8');
  assert.match(capture,/FRAME_INTERVAL: Duration = Duration::from_millis\(32\)/);
  assert.match(capture,/pub async fn window_capture_frame/);
  assert.match(capture,/Arc::clone\(&f.jpeg\)/);
  assert.match(capture,/self.rgb.clear\(\)/);
  assert.match(capture,/self.slow_frames >= threshold/);
  assert.match(capture,/self.fast_frames >= 120/);
  assert.match(feed,/performance.now\(\) - began/);
  assert.match(feed,/previewThrottled.current \? 100 : 42/);
  assert.match(main,/slowPreview=\{projection.ready && projection.kind === 'window'\}/);
  assert.match(cargo,/\[profile.dev.package.hunia-cast\]\s+opt-level = 2/);
  assert.match(cargo,/\[profile.dev.package.jpeg-encoder\]\s+opt-level = 3/);
  assert.match(cargo,/features = \["simd"\]/);
});

 test('window capture preserves 1080p detail before reducing dimensions', () => {
  const capture = readFileSync(new URL('../src-tauri/src/capture.rs', import.meta.url),'utf8');
  assert.match(capture,/\(2560,1440,90\),\(1920,1080,90\),\(1920,1080,88\),\(1600,900,88\)/);
  assert.match(capture,/level:1,slow_frames:0,fast_frames:0/);
  assert.match(capture,/if self.level == 2 \{ \(45,45\) \} else \{ \(34,30\) \}/);
  assert.match(capture,/self.level != 1 \|\| width > 1920 \|\| height > 1080/);
  assert.doesNotMatch(capture,/1280,720/);
  assert.match(capture,/Encoder::new\(&mut jpeg, jpeg_quality\)/);
});

 test('PowerPoint retries transient COM errors without replaying navigation or abandoning native animation', () => {
  const worker = readFileSync(new URL('../src-tauri/src/powerpoint.ps1', import.meta.url),'utf8');
  const backend = readFileSync(new URL('../src-tauri/src/powerpoint.rs', import.meta.url),'utf8');
  const controls = readFileSync(new URL('../src/ppt-controls.tsx', import.meta.url),'utf8');
  assert.match(worker,/RPC_E_CALL_REJECTED/);
  assert.match(worker,/RPC_E_SERVERCALL_RETRYLATER/);
  assert.match(worker,/function Invoke-Com\(/);
  assert.match(worker,/Start-Sleep -Milliseconds/);
  assert.match(worker,/Invoke-Com \{ \$settings.Run\(\) \}/);
  assert.match(worker,/Invoke-Com \{ \$script:show.View.Next\(\) \}/);
  assert.match(worker,/try \{ Show-State \} catch/);
  assert.match(worker,/busy = \(Test-ComBusy \$_\)/);
  assert.match(backend,/Err\(ref error\) if is_busy\(error\) && platform::valid_target/);
  assert.match(backend,/v\["busy"\].as_bool\(\)/);
  assert.match(controls,/busy \|\| requestLock.current/);
});

 test('PowerPoint uses native speaker fullscreen rather than an Office windowed frame', () => {
  const worker = readFileSync(new URL('../src-tauri/src/powerpoint.ps1', import.meta.url),'utf8');
  const backend = readFileSync(new URL('../src-tauri/src/powerpoint.rs', import.meta.url),'utf8');
  assert.match(worker,/Invoke-Com \{ \$settings.ShowType = 1 \}/);
  assert.doesNotMatch(worker,/\$settings.ShowType = 2/);
  assert.match(worker,/\$script:show.IsFullScreen/);
  assert.match(backend,/for _ in 0\.\.100/);
  assert.match(backend,/root\(hwnd\)==hwnd && screen_class\(hwnd\) && powerpoint\(hwnd\)/);
  assert.doesNotMatch(backend,/SetWindowLongPtrW|SWP_HIDEWINDOW/);
  assert.match(backend,/restore_main_focus\(app\)/);
  assert.match(backend,/COM fullscreen: \{\}; lớp cửa sổ mới: \{\}/);
});

 test('video and quick audio transports only seek; mixer handles volume', () => {
  const css = readFileSync(new URL('../src/style.css', import.meta.url),'utf8');
  const transport = readFileSync(new URL('../src/transport.tsx', import.meta.url),'utf8');
  const mixer = readFileSync(new URL('../src/compact-mixer.tsx', import.meta.url),'utf8');
  assert.match(css,/minmax\(42px,1fr\) 25px; align-items/);
  assert.match(css,/\.media-transport \.seek \{[^}]*max-width: 150px/);
  assert.doesNotMatch(css,/\.media-transport \.volume|volume-readout|volume-icon/);
  assert.doesNotMatch(transport,/onVolume|p\.volume|Volume2/);
  assert.equal((transport.match(/type="range"/g)||[]).length,1);
  assert.match(transport,/className="seek"/);
  assert.match(transport,/p\.onSeek\(value\)/);
  assert.match(mixer,/onLevel\(id,\+e.target.value\)/);
});
