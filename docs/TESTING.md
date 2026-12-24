# Alpha 0.1 acceptance on Windows

- Launch on Windows 10 and Windows 11 x64 with WebView2. No extra cmd windows.
- Verify application list with Word, Excel, PowerPoint, Chrome, PDF reader. Open, close, minimize and restore windows; refresh within configured interval. Verify generic fallback when process icons are unavailable.
- Connect a TV/projector in Extend mode and verify the distinct displays, mixed DPI, negative coordinates, primary selection and unplug/replug. Primary output is intentionally disabled.
- Search, select a window and secondary display; close the selected window or unplug display and confirm selections clear. Confirm that selecting a window does not capture its content or the desktop.
- Change settings, restart and confirm persistence. Check that local logs avoid recording window titles.
- Test NSIS install/uninstall under a standard user, no Hunia UI modification.
- For a signed candidate test disabled configuration, valid signed update, bad signature, stale or changed version and cancelled installation confirmation. Do not publish until tested.
- Browser mode is intentionally limited to empty inventory and explicitly labeled; no test fixture masquerades as hardware.
- Dev sync (Windows): run the CMD launcher, push a frontend-only change and observe Vite HMR; push a Rust or dependency change and observe one desktop restart. Verify local edits are preserved, active projection defers sync until Stop, and Ctrl+C stops the launcher.
- Release updater: confirm that opening the installed app does not check for updates; only clicking Check for updates performs the check and installation requires confirmation.
- Video: add a locally authorized MP4 (H.264/AAC) or WebM through the native picker, project fullscreen on the selected secondary display, verify pause/resume, seek, volume and end of playback. Verify the preview is muted and no player controls appear on the audience display. Try unsupported codecs, cancel selection, switch image → video → image, blackout and stop; no desktop flashes or residual video audio. Use a large local video and verify bounded memory usage and seeking near the end. Verify the loopback server rejects unknown tokens and uses partial content ranges.
- Drag/drop: drop several local image and video files from File Explorer; verify thumbnails, local playback, projection and mixed-file rejection. Confirm that the native import command rejects paths not supplied by a native drop.
- Transport: test both the silent synchronized preview and actual audience audio at 0%, 25%, 75% and 100% while video is playing. Verify volume slider follows the user's input immediately; test independent quick-audio volume, pause/seek outside the video, narrow and maximized controller layouts.
- Controller fullscreen: toggle using the button next to settings, exit with Escape or the same button, verify the secondary output is uninterrupted. At minimum and maximized controller sizes, check the projection actions and Fit/Fill occupy one row, the canvas keeps the selected display ratio, and all six default sound cues occupy two visible rows.
