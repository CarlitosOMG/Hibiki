# Changelog

## Unreleased

- Added local LRC lyrics with line highlighting after forward and backward
  seeks in the selected player. Use F9 to open a file, adjust timing and
  save the correction beside the original. Drop a file or use `--lrc FILE`
  to load it directly.

- Added a draggable player card for the selected Windows session. It remembers
  its position across restarts and returns to a visible work area when a
  display disappears. Use the dots to open the session menu.

- Added edge lighting for the selected session. F7 offers four palettes,
  four thicknesses and a preview. The window stops requesting frames when
  the light reaches full brightness or finishes fading out.

- Suspend media updates on Windows desktop lock, discard queued commands and
  reload session metadata and controls on unlock.
- Added session-specific playback and navigation to F6. Unsupported controls
  are disabled. A stale request never falls back to a different player.
- Listed the controls currently enabled in each player under its session
  in the native Windows menu.
- Added a Windows media session picker (F6 or right-click). The title bar
  follows track, artist and playback changes for the selected session.

- Added optional click-through with F8, a temporary global recovery shortcut
  (Ctrl+Shift+F8) and an Escape fallback when focused.
- Added a transparent wgpu client area on Windows. Frames are presented on
  demand, including after resizing and restoring the window.
- Added a resizable native window on Windows. Use `--version` or `-V` to
  print the workspace version and exit.
- Added the Rust workspace, version output and startup integration test.
- Defined contribution, review and release procedures.
- Adopted noncommercial source-available terms.
