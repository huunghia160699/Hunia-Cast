# Alpha 0.1 acceptance on Windows

- Launch on Windows 10 and Windows 11 x64 with WebView2. No extra cmd windows.
- Verify application list with Word, Excel, PowerPoint, Chrome, PDF reader. Open, close, minimize and restore windows; refresh within configured interval. Verify generic fallback when process icons are unavailable.
- Connect a TV/projector in Extend mode and verify the distinct displays, mixed DPI, negative coordinates, primary selection and unplug/replug. Primary output is intentionally disabled.
- Search, select a window and secondary display; close the selected window or unplug display and confirm selections clear. Confirm no desktop/content is actually transmitted by this alpha.
- Change settings, restart and confirm persistence. Check that local logs avoid recording window titles.
- Test NSIS install/uninstall under a standard user, no Hunia UI modification.
- For a signed candidate test disabled configuration, valid signed update, bad signature, stale or changed version and cancelled installation confirmation. Do not publish until tested.
- Browser mode is intentionally limited to empty inventory and explicitly labeled; no test fixture masquerades as hardware.
- Dev sync (Windows): run the CMD launcher, push a frontend-only change and observe Vite HMR; push a Rust or dependency change and observe one desktop restart. Verify local edits are preserved, active projection defers sync until Stop, and Ctrl+C stops the launcher.
- Release updater: confirm that opening the installed app does not check for updates; only clicking Check for updates performs the check and installation requires confirmation.
