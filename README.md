# Hunia Cast

Windows presentation studio · Alpha 0.1.0-alpha.1

**Development branch:** `develop`. Independent application; no Hunia UI installation required.

## Alpha 0.1 scope

- Real local monitor inventory (resolution, scale, primary/secondary).
- Windows top-level application window inventory (HWND + PID, title, process name, minimized state); filters hidden, cloaked and tool windows, excludes Hunia Cast.
- On-demand executable icon extraction; packaged apps or inaccessible processes may show a generic icon.
- Single-screen control UI: source list, display selection, local image/video preview, and configurable soundboard with local file playback, pause, stop, seek, loop and volume. Settings use a modal. Pilot output supports still images and a test pattern on a selected secondary display, with blackout and stop. No application/window capture or video output yet. Media and soundboard files are session-only; add your own files.
- Local preferences and rotating diagnostic log.
- Separate alpha updater with Vercel Blob endpoint, public-key verification, automatic startup check when configured, explicit install confirmation.
- Four CI workflows. Installer is only built manually.

## Run on Windows x64

Install Git, Node 22+, stable Rust (MSVC), Visual Studio Build Tools with Desktop development with C++, Windows SDK, and WebView2 Runtime.

```powershell
git clone -b develop https://github.com/huunghia160699/Hunia-Cast.git
cd Hunia-Cast
npm ci
npm run dev
```

Frontend preview only: `npm run dev:ui`. `npm run dev:desktop` remains an alias for desktop development. No fabricated devices in browser mode.
Checks: `npm test`, `npm run build`, `cargo check --locked --manifest-path src-tauri/Cargo.toml --all-targets`, `cargo test --locked --manifest-path src-tauri/Cargo.toml`.

Installer: `npm run build:installer` or GitHub Actions **Build Installer**. No signed or tested installer is implied by source availability. See [release setup](docs/RELEASE.md) and [validation checklist](docs/TESTING.md).

## Architecture

React/TypeScript/Vite · Tauri 2 · Rust · windows-sys/Win32. No application capture engine yet. Alpha 0.2 will introduce Windows Graphics Capture and a dedicated GPU output surface. The source does not use Seelen UI or ExtendScreen source files; no upstream proprietary asset was copied. Hunia UI remains unchanged. See [provenance](docs/PROVENANCE.md).
