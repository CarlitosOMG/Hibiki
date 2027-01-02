# Hibiki (響)

A Windows-first desktop companion for music, built in native Rust.
The goal is a customizable player, animated lyrics, lighting and wallpapers
with built-in styles and optional community themes.

**0.5 Lyrics complete locally.** Run `cargo run --locked -p hibiki`
on Windows to open the player over a transparent background. Close it with
the title bar or Alt+F4 while focused.
Use `cargo run --locked -p hibiki -- --version` to print the version and exit.

### Local lyrics

1. Start the track in a Windows media player and select it with **F6**.
   Focus Hibiki and press **F9 → Open local LRC…** or drop a `.lrc` file
   on the window. You can also start with a file in PowerShell.

   ~~~powershell
   cargo run --release --locked -p hibiki -- --lrc 'C:\Music\track.lrc'
   ~~~

2. Seek forward or backward in the player. Hibiki highlights the current
   line, including after a seek while paused. **Waiting for media position**
   shows a static preview until the player reports a usable timeline.
   A session or track change hides the lyrics. Return to the original track
   in that session or open a file for the new track.
3. With Hibiki focused, press **Left** to show lines 50 ms earlier or
   **Right** to show them 50 ms later. **F9** also offers 500 ms steps.
   The adjustment adds to the file's `[offset:…]` in milliseconds.
4. An asterisk marks unsaved changes. Choose **F9 → Save adjustment** to
   write `track.lrc.hibiki-offset` beside `track.lrc`. Reopening the LRC
   restores that value. To remove the correction, reset it and save again.
   Closing or replacing the file discards unsaved changes.

If you open several files in quick succession, Hibiki keeps the last
selection. **F9 → Close lyrics** cancels pending reads. A new file waits for
an explicit save to finish. If the save fails, Hibiki cancels the open and
keeps your adjustment. Check F9, retry saving and open the file again.

Use a local UTF-8 file or UTF-16 with a byte order mark, up to 1 MiB.
Each timed line starts with a timestamp such as `[00:12.50]`. Multiple
timestamps can share one line. A timed blank line clears the highlight.

### Player

- Drag the icon or track text to move the entire Hibiki window.
  The card stays near the top center, inside the illuminated edges.
- Use **Previous**, **Play/Pause** and **Next** for the selected session.
  Dimmed buttons are unavailable. Click **…** or press **F6** to select
  another session or see all supported controls.
- If clicks pass through, press **Ctrl+Shift+F8** to restore input first.

Hibiki remembers the window's top-left corner across restarts. If a display
disappears, Hibiki moves the window inside the nearest available work area.
To reset placement, close Hibiki and delete
`%LOCALAPPDATA%\Hibiki\player-position.txt`. The file contains only two
coordinates. [Try the placement checks](docs/DEVELOPMENT.md#player-placement).

### Media sessions

Play something in an app that publishes a Windows media session. Hibiki shows
its playback state, track, artist and source in the title bar. This information
can also appear in the task switcher. Changing tracks or pausing in the player
updates the card and title automatically.

- Focus Hibiki and press **F6** or right-click the transparent area.
- Choose a session to pin it, even while paused. In the menu, **1** through
  **9** select the corresponding rows. **Follow Windows** restores automatic
  selection, as does removing the pinned session from the Windows catalog.
- Reopen **F6** and check **Controls for** before choosing an action. Hibiki
  enables play, pause, toggle, stop, previous, next, rewind, fast forward and
  channel changes only when the selected player advertises each operation.
  A player can support **Toggle play/pause** independently of **Play** or
  **Pause**. The gray summaries also show reported capabilities for seeking,
  playback rate, repeat, shuffle and recording. These are informational.
- Each request stays with the player named when the menu opened. If you see
  **Command failed**, reopen the menu to check the session and its current
  controls. **Reselect** means you need to choose the session again.
- Choose **Refresh sessions** to retry access or reload missing metadata.
  Press **Esc** to dismiss the menu.

On desktop lock, the title switches to **Media suspended**. After unlocking,
Hibiki reloads the session list and checks the pinned player again. If a
player has disappeared, the selection returns to **Follow Windows**.

Selection lasts for the current run. See the
[Windows test steps](docs/DEVELOPMENT.md#media-sessions) for provider checks.

### Edge lighting

The inside edges of Hibiki light up when the selected session plays. Pause
or stop playback to fade them out over 500 ms. The rest of the window around the card
stays transparent.

- Focus Hibiki and press **F7**, or choose **Edge lighting…** from **F6**.
  If clicks pass through the window, restore control with **Ctrl+Shift+F8** first.
- Pick **Aurora** (cyan to violet), **Sunset** (amber to rose), **Lagoon**
  (mint to teal) or **Frost** (white). Choose **1** through **4** for a
  thickness of 4, 12, 24 or 40 device-independent pixels.
- With lighting enabled and playback idle, changing the style starts a
  two-second preview. Choose **Preview for 2 seconds** to replay it without
  a media session. The light fades out automatically.
- Toggle **Enable edge lighting** independently of playback. **Reset defaults**
  restores Aurora at 12 pixels and enables the effect for the current run.

### Mouse control

- Press **F8** with Hibiki focused to pass clicks through the whole window,
  including the frame, to the desktop or application underneath.
- Press **Ctrl+Shift+F8** to regain mouse control from another app or while
  minimized. Hibiki reserves this shortcut only during click-through.
- As a fallback, select Hibiki with **Alt+Tab** and press **Esc** or **F8**.

The title bar shows the current shortcut. If another program has reserved
Ctrl+Shift+F8, Hibiki reports the conflict and keeps accepting clicks.

[Build and test](docs/DEVELOPMENT.md) · [Roadmap](docs/ROADMAP.md) ·
[Architecture](docs/ARCHITECTURE.md) · [Current status](docs/STATUS.md) ·
[Contributing](CONTRIBUTING.md)

Hibiki is [source available](LICENSE) for noncommercial use. Commercial use and sales require prior written permission.
Hibiki is independent of music services and includes no music catalog.
