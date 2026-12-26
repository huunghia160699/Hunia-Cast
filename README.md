# Hunia Cast

Windows presentation studio · Alpha 0.1.0-alpha.1

**Development branch:** `develop`. Independent application; no Hunia UI installation required.

## Alpha 0.1 scope

- Real local monitor inventory (resolution, scale, primary/secondary).
- Windows top-level application window inventory (HWND + PID, title, process name, minimized state); filters hidden, cloaked and tool windows, excludes Hunia Cast.
- On-demand executable icon extraction; packaged apps or inaccessible processes may show a generic icon.
- Single-screen control UI: source list, display selection, local image/video preview, and configurable soundboard with local file playback, pause, stop, seek, loop and volume. Settings use a modal. Output supports still images, local videos and a test pattern on a selected secondary display, with blackout and stop. Video files are selected using the native multi-file picker and streamed directly from disk via a token-protected loopback URL; playback, seek and volume controls remain on the laptop. MP4 (H.264/AAC) and WebM are recommended; other containers depend on installed WebView2 codecs. Drag images and videos from Windows File Explorer into the application, or click the empty area of the event cue list. Video and audio use aligned external playback controls and the shared mixer; the audience video has no player controls. Application/window capture uses Windows Graphics Capture for a selected top-level window, with a live preview and the same fullscreen output. Use your own media; Ctrl+S saves the last scenario locally. The event cue list supports numbered entries, rename, reorder, duplicate (Shift + drag), delete, and multi-file import. Selection does not change the on-air output. Quick audio is a compact horizontal area beneath the live output with both transport rows.
- Local preferences and rotating diagnostic log.
- Separate alpha updater with Vercel Blob endpoint, public-key verification, manual check and explicit install confirmation in release builds only.
- Four CI workflows. Installer is only built manually.

## Run on Windows x64

Install Git, Node 22+, stable Rust (MSVC), Visual Studio Build Tools with Desktop development with C++, Windows SDK, and WebView2 Runtime.

```powershell
git clone -b develop https://github.com/huunghia160699/Hunia-Cast.git
cd Hunia-Cast
npm ci
npm run dev
```

Double-click `Chay-Hunia-Cast.cmd` to pull the latest develop branch and start the app. `npm run dev` checks for fast-forward updates every 10 seconds while running. It preserves local changes and waits while presentation output is active. Frontend updates use Vite HMR; Rust/config/dependency changes restart the dev process. `npm run dev:desktop` runs Tauri without Git auto-sync, and `npm run dev:ui` is frontend-only. Release installers use only the manual update button; they never run Git or npm. No fabricated devices in browser mode.
Checks: `npm test`, `npm run build`, `cargo check --locked --manifest-path src-tauri/Cargo.toml --all-targets`, `cargo test --locked --manifest-path src-tauri/Cargo.toml`.

Installer: `npm run build:installer` or GitHub Actions **Build Installer**. No signed or tested installer is implied by source availability. See [release setup](docs/RELEASE.md) and [validation checklist](docs/TESTING.md).

## Architecture

React/TypeScript/Vite · Tauri 2 · Rust · windows-sys/Win32. Window capture pilot: Windows Graphics Capture via windows-capture, JPEG frames in memory with a target of 30 fps and sharp 1920×1080 default bounds (up to 2560×1440 with sustained headroom, compression reduced before resolution, 1600×900 only under sustained heavy load), optimized JPEG encoding in dev/release, binary asynchronous Tauri IPC, shared preview/output capture with reduced preview polling while projecting, no desktop fallback. Minimized or closed sources go black; restore the window or select it again. PowerPoint slide show is a separate window: start Slide Show, refresh the source list and choose that window (not Presenter View). Browser capture is the whole selected browser window, including its active tab and chrome; use a separate browser window for private content. Application audio is not separately routed or mixed yet. The source does not use Seelen UI or ExtendScreen source files; no upstream proprietary asset was copied. Hunia UI remains unchanged. See [provenance](docs/PROVENANCE.md).




## PowerPoint pilot

On Windows with licensed desktop Microsoft PowerPoint installed, choose or drop a PPT, PPTX, PPS or PPSX file. A fixed, hidden Windows PowerShell STA helper invokes the installed Office COM object model; Rust owns the helper, file authorization, window selection and physical monitor placement. The default Chiếu PPT mode runs native PowerPoint speaker-mode fullscreen Slide Show with animations, transitions, narration and embedded media above Hunia Cast’s fullscreen audience backing. Preview exports use a separate read-only untitled presentation, never the live slideshow copy. The separate Slide tĩnh button explicitly uses still slides. On the laptop, the selected-source preview and thumbnails are exported as still images; the separate on-air monitor attempts window-only capture of the verified native Slide Show and explicitly labels still fallback; temporary PNGs are deleted immediately after reading. Slide notes, previous/next, numeric jump and nearby thumbnails are available without changing tabs. Macros are disabled while opening a read-only untitled copy; Protected View is not bypassed. No save to the original and no Quit of an existing Office instance. The helper requires Windows PowerShell and PowerPoint COM availability. Real Office and projector testing is required before event use.

PowerPoint compatibility fallback: when the native Slide Show HWND cannot safely be identified, placed or maintained, Hunia Cast uses still PNG slides exported by PowerPoint in the existing fullscreen audience surface. The controller announces **Slide tĩnh**; animation, embedded playback and narration are not supported in this mode. The same slide navigation remains available. Chiếu PPT retries native mode. The audience surface stays open when the native show is lost; only standalone screenClass roots may be moved, never Office editor roots or parent windows of slide children. Static mode does not play animation, embedded video or narration.

## Event tools (develop)
- The narrow scenario pane includes a separate selected-source preview. Quick audio is again a compact horizontal tag area below the on-air monitor; the video and current audio transport remain adjacent.
- Mixer: independent concurrent local audio channels, per-channel volume/loop/fade-in/fade-out (0–30 s), immediate stop-all, master mute for Hunia-managed audio/video, and video volume. Choose audio output when WebView2 exposes an output device and supports setSinkId; Windows default is the fallback. External Windows application audio sessions are independently adjustable by session (volume/mute), not rerouted or globally muted.
- Keyboard shortcuts in the controller: F5 project selected source, F6 blackout current output, F7 Stop, F8 stop all quick audio, arrows/PageUp/PageDown navigate live PPT/PDF, Ctrl+1–9 trigger corresponding audio cue, Ctrl+S save the last event scenario. Save/open the last scenario using the icons in the scenario header; missing local files are reported. The last scenario auto-saves (500 ms debounce), restores at startup and flushes on a normal window close. The manifest, backup and copied files stay in app-local data, not the cloud. Missing entries stay in the scenario and are marked rather than discarded.
- PDF uses the Windows PDF renderer via a fixed hidden PowerShell WinRT helper; the local page preview and projector page controls include first/last/previous/next and numeric jump. PDF pages go through the existing staged image projection path. Password-protected/unsupported PDFs can fail with an explicit error.
- Add website by HTTP(S) URL. A distinct WebView2 source window opens on the primary display and is captured window-only; websites do not receive controller or projection capabilities. Browser interactions happen in that source window. A registered .lnk/.url shortcut launches only after explicit user action; a unique matching application window is captured automatically, otherwise the operator selects the intended window from the inventory. Closing a website invalidates its capture session.
- These Windows-native features need Windows 10/11, WebView2 and Windows PowerShell integration testing. No installer has been built by the frontend checks.

### Compact mixer and website interaction
The controller has a compact bottom console with a responsive 280–430 px mixer, four single-line faders, short seek bars and quick-audio tags that sit alongside playback controls on wide screens and below them on smaller screens: Video, Background, Effects, and Master. A channel can be muted independently without resetting its fader. Effective output gain is the product of master, bus, individual cue level, and fade; the Video mixer row is the single main-screen volume control for video. The two transports only control playback, seeking and looping; per-cue gain remains in the advanced mixer. The default Background bus contains Nhạc nền and Đón khách; all other/new quick sounds default to Effects and can be reassigned in the advanced mixer. The last saved scenario records the mixer levels, mute state and cue bus assignments. Master controls Hunia-managed quick audio and video only; external application/PowerPoint/website audio is available through advanced Windows Audio Session controls, not automatically mixed by these faders.

Open a website cue, then use **Tương tác / Chỉ xem** above the large monitor. The same native WebView2 source window is aligned over the monitor region on the primary controller screen; WGC continues to capture that HWND to the projector. In view-only mode it is lowered behind the controller without changing its viewport dimensions or reloading. Settings and the advanced mixer temporarily undock the website. The controller's other buttons remain usable; keyboard focus inside the website belongs to the website. The initial docking or controller resize can change the actual page viewport and capture resolution. No iframe, second browser rendering, desktop capture, or synthetic mouse events are used. Native Windows docking and live WGC behavior still require integration testing.

### Local event library and recovery
All supported desktop imports (drag/drop, picker and quick-audio picker) copy the original into `%LOCALAPPDATA%\com.hunia.cast\assets\<UUID>\<original filename>`. The managed copy is registered only after copying and flushing; imports run off the UI thread, and drop batches are processed sequentially. Original files are never changed or moved. Duplicating a cue reuses its asset ID. Files with identical names remain isolated by UUID. Reopening a scenario reuses managed copies. The version-2 manifest uses relative managed paths and migrates accessible legacy absolute references on load. Missing old references are retained, not silently discarded. `scenario.json` uses a staged write and `scenario.backup.json` retains the previous readable version. A failed restore does not silently overwrite the saved scenario. Settings can open the library folder and check whether referenced files are readable. Local asset checks do not verify codecs or linked presentation resources. Websites require network access as appropriate; shortcuts still depend on their original target. PowerPoint external links may require the original linked resources.
Removing a cue does not delete local copies. No automatic purge is performed; the library consumes additional disk space. Do not delete managed files needed by a scenario. Only one last event scenario is saved at present. Per-sound advanced settings remain available from each quick-sound menu; the compact mixer has no expansion button.
