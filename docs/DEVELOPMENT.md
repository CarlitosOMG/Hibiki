# Development on Windows

Install Visual Studio Build Tools with Desktop development with C++ and the
Windows SDK. Install stable Rust MSVC through https://rustup.rs. Reopen
PowerShell at the repository root. Verify the active toolchain is
`stable-x86_64-pc-windows-msvc` and includes rustfmt and Clippy.

~~~powershell
rustup show active-toolchain
rustup component list --installed
rustc -Vv
cargo -V
~~~

If needed, run `rustup override set stable-x86_64-pc-windows-msvc` at the
repository root and install missing components with
`rustup component add rustfmt clippy`. Run the checks:

~~~powershell
cargo fmt --all -- --check
cargo check --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo run --locked -p hibiki -- --version
cargo run --locked -p hibiki
~~~

`--version` and `-V` print Hibiki and the workspace version, then exit.
The window requires a DX12 adapter and Windows desktop composition. Place a
contrasting window behind Hibiki. Check the area outside the card and glow for
transparency. Check the title bar and resize border. Resize, minimize and
restore Hibiki. Check transparency again and try the shortcuts below.
Close the focused window with Alt+F4.
PowerShell should report `$LASTEXITCODE` as 0.
Commit Cargo.lock with dependency changes. No Node or web build step is needed.

## Testing strategy

Keep deterministic parsing and state transitions in unit tests. Use fake
providers for session loss, missing metadata and seeks. Keep CI independent of
Spotify accounts, audio hardware and real displays. Record manual GPU checks
separately using the [performance protocol](PERFORMANCE.md).

### Click-through and recovery

1. Focus Hibiki and press F8 once. Check the restore shortcut in the title.
2. Click in a test editor underneath. The editor should gain focus and place
   its caret. Press Ctrl+Shift+F8 and verify Hibiki can be moved and resized.
3. Repeat with Hibiki minimized via the taskbar. The global shortcut should
   restore the window and mouse input. Also try Alt+Tab to Hibiki and Escape.
4. If Ctrl+Shift+F8 is taken, the title reports the conflict and Hibiki stays
   interactive. Free the shortcut and press F8 to retry.

On an interactive Windows desktop, run the opt-in tests:

~~~powershell
cargo test --locked -p hibiki --test window -- --ignored
~~~

Keep the test windows unobstructed and Ctrl+Shift+F8 free. The tests serialize
access to the desktop. They place a 32 × 32 button behind the client area and
check both colors and the native target at the same point with `WindowFromPoint`.
Overlapping windows and color transforms can affect the pixel check.

The recovery test deliberately reserves the chord first. The initial Windows
error 1409 is expected. It then checks registration, Escape, F8, minimize,
restore, exit and shortcut release. It posts `WM_HOTKEY` to the child thread
to avoid injecting global keystrokes. Complete the physical shortcut and
editor click checks above on an interactive desktop.

### Local lyrics

Run `cargo test --locked -p hibiki --bin hibiki desktop::lyrics::tests` to
exercise delayed reads without a desktop. The tests control worker replies
through channels. They cover an open for A completing after a switch to B,
a queued replacement, a ready reply arriving with a new session, desktop
lock and Close. They also verify that a pending save finishes against its
original document and a failed save preserves the unsaved correction.

The ignored [media fixture](../apps/desktop/src/desktop/windows_media/tests.rs)
publishes paused positions of 2, 42 and 6 seconds. It checks the cue selected
from each Windows snapshot. The ignored [window suite](../apps/desktop/tests/window.rs)
opens a Unicode path with `--lrc`, adjusts timing with both arrows, saves
through F9 and reopens the file in a new process. It checks the original bytes
after each save. Run both suites in debug and release as described below.

For an end-to-end check, use a local silent test file at least 50 seconds
long in a player that reports its position to Windows. Save these labels
as UTF-8 in a temporary `timing.lrc` in a writable folder.

~~~text
[00:00.00]A
[00:05.00]B
[00:30.00]C
[00:45.00]
~~~

1. Select the player with F6. Open the file with F9. Pause at 2 s, seek to
   42 s, then back to 6 s. Expect A, C and B in that order. Resume at 4 s
   and watch A change to B at 5 s. Check the blank cue at 45 s.
2. Pause at 4.8 s. In Hibiki choose **Earlier 500 ms**. Expect B immediately.
   Press Right once. Save the +450 ms adjustment, quit and reopen the same
   file by dropping it on the window. Verify +450 ms and the same highlight.
   Reset, save and reopen. Expect 0 ms and A.
3. Select another session or change the track. Check that the previous text
   disappears. Reopen the file for the new track. If Windows supplies no
   position, expect a stationary preview and **Waiting for media position**.
   Check the F9 status after a failed read or a save in a read-only folder.

### Player placement

Run the ignored window suite in both profiles. Each child uses isolated
settings. The placement test seeds an unreachable origin, moves to a visible
point, waits for the write and restarts. It then moves the child off screen
and posts `WM_DISPLAYCHANGE` only to that window. It checks visibility and
the final saved origin on exit. The card test samples the drag icon over two
backgrounds, opens the dots menu and queries native hit targets on both the
drag area and the buttons.

For physical acceptance, use two displays and an interactive release build.

1. Drag the icon or text to the secondary display. Confirm the window
   follows the pointer, including across different scale factors. Click the
   dots to open F6. Check that transport controls leave the window in place.
2. Close Hibiki immediately after a move. Reopen it and check the position.
   Repeat after minimizing and restoring. Switch F8 on and verify clicks
   pass through the card. Restore input with Ctrl+Shift+F8.
3. Put Hibiki on the secondary display and unplug that display while the
   window is open. Check that the card, title bar and controls are reachable
   above the remaining taskbar. Relaunch with only the remaining screen attached.
4. Reconnect the secondary display and record where Hibiki appears before
   moving it manually. Place it on the secondary display and exit. Disconnect
   that display before relaunching to check the startup fallback. Also try
   disconnecting while minimized and restoring from the taskbar.

The owner tested 0.4 with two physical displays. When the secondary display
was disconnected, Hibiki moved to the remaining active screen. On reconnect,
it returned to the original display on this setup.

To verify transport, pin a private test session using F6. Exercise Previous,
Next, Pause and Play on the card, checking the receiving session after each
click. Disable Next in the provider and check that its icon dims. Switch
providers while holding a button and verify that release sends no command
to a replacement. Check that lock clears the displayed metadata.

### Edge lighting

Run the opt-in window suite above in debug and release. The edge test opens
F7 on its own window, switches from Frost to Sunset and narrows the band
from 40 to 4 logical pixels. It samples the rim and an inset pixel over a
black backdrop, then checks both are clear after disabling the light.
With no playing session it also checks preview expiry and replay.

1. Pause playback. Press F7 and choose **Preview for 2 seconds**. Check all
   four edges and corners over a contrasting background. Expect a clear center
   throughout and a clear perimeter after 2.5 seconds. The card stays visible.
2. Pin a playing test session with F6. Change the palette and thickness with
   F7. Resize the window, minimize and restore it. Check the selected style
   and repeat on displays with different scale factors when available.
3. Pause the pinned player and resume mid-fade. Expect a smooth reversal.
   Pause again and let the glow disappear. Check [presentation counts](PERFORMANCE.md#edge-lighting)
   while the window stays still. Resume and disable lighting during playback.
   The player should keep playing. Reset defaults to restore the light.

### Media sessions

The window suite opens the native session menu with F6 and cancels it. With
a session available it also checks right-click, pinning and automatic selection.
For an opt-in Windows provider test, run the following on an interactive desktop
with access to system media sessions. The fixture publishes temporary track
names and playback states from two hidden windows. It checks all ten native
button events on its own temporary player, then repeats Play after removing
the other session. Both windows are silent.

~~~powershell
cargo test --locked -p hibiki --bin hibiki observe_desktop_session_changes -- --ignored
~~~

Repeat both interactive commands with `--release` immediately after `test`.
The provider test switches Next on and off without changing tracks. It also
checks that a second session can report a different set of controls. Windows
events cover discovery, pause, selection across a second session, playback
resumption, a metadata-only change and removal.

1. Run `cargo run --locked -p hibiki`. With no providers, expect **No media
   sessions**. With access denied, expect **Windows media unavailable**.
   Verify that resizing and closing still work.
2. Start playback in a participating app. Check title, artist (if supplied)
   and playback state in the title bar. Press F6, choose the session with the
   arrow keys and Enter, and check for **Pinned**.
3. Pause in that player. Start a second player and verify the original
   session stays selected. Resume the first player and change tracks.
4. Right-click the transparent area and select the other session. Close its
   provider, then check that the pin clears after Windows removes the session.
   Try **Follow Windows** and **Refresh sessions**. A provider may keep a
   paused or closed tab in the catalog until its process exits.
5. Verify F8 and recovery during playback. Restore input before opening the
   session menu. Confirm that opening or dismissing it leaves playback alone.

### Two-player capability check

Use silent local files with distinct names. Open one file in the Windows
Media Player app and a two-item queue in an independent player. For the local test the
second player was a separate WinRT `MediaPlayer` with a `MediaPlaybackList`.
Set the display title of each queue item to its file stem.

1. Start both players. Open F6 and compare each gray summary with the session's
   Windows playback controls. Pin the first player, then the playlist.
2. Pause the playlist in its own player. Reopen F6. Check for **Play** in
   place of **Pause** and keep **Toggle play/pause** separate.
3. Advance to the last entry while paused. Check that the pinned title changes
   and compare **Next** and **Previous** with the new queue position.
4. Resume the playlist. Pin the single file and pause the playlist. Expect the
   single file to stay pinned and playing. Choose **Follow Windows** to clear
   the pin. Close the test players and remove the temporary files.

The observed single-file session offered neither Next nor Previous. The queue
offered Next at the start and Previous at the end. Providers can differ when
repeat or shuffle is enabled. Treat an empty set (**No controls enabled**) and
a failed read (**Controls unavailable**) as distinct states.

### Command routing with a stale menu

Use the two local test players above. Reopen F6 after each step except for
the explicit stale-menu cases. Check both players after every action.

1. Pin the queue. Use Pause, Next, Previous, Play and Toggle play/pause from
   **Controls for**. The single file should keep playing. Check the disabled
   Play and Pause rows against the provider, including its separate toggle.
2. With the queue playing at its first item, leave F6 open. Close the
   single-file player. When the queue moves up one position, select Pause
   from the original popup. The queue should pause if its original Windows
   object remains open. After an identity loss, check for **Reselect**.
3. Restart the single file and pin the queue again. Leave F6 open on the first
   item. In the queue player move to its last item so Next becomes unavailable.
   Invoke the previously enabled Next. Expect **Command failed** and no skip.
4. Open the menu again, remove the queue session, then invoke the old Pause.
   The single file must stay playing. Dismiss or reopen F6 to clear the error.
   Check the no-session state after closing the remaining test player.

Run the workspace tests for deterministic permutations of the same live
sessions, identical metadata on different instances, missing permissions,
revoked support and refusal without retry.

### Third-party media with restricted controls

1. Use Chrome's built-in file player in a temporary profile with a local
   silent PCM WAV. Start it in its own window. Leave personal sessions alone.
2. Match the test file and app in F6, pin it and reopen the menu. Compare
   each of the ten selectable rows with the corresponding flag from the
   session's Windows playback info. Next and Previous should be gray for
   this single-file provider.
3. Pause from F6, check the title and reopen the menu. Verify Play becomes
   available, Pause becomes unavailable and the separate toggle follows its
   own flag. Use Play and verify that the pinned session resumes.
4. Close the test browser and remove the temporary profile and silent file.
   Different providers and queues may advertise different controls.

The local Chrome check used version 159.0.8154.113. In debug and release, all
ten transport rows agreed with Windows during playback and pause. The file
offered Pause, Toggle play/pause, Stop and Seek while playing. Seek remains
informational in Hibiki. Pausing enabled Play and disabled Pause.

### Desktop lock and unlock

The ignored window test `desktop_notifications_suspend_and_refresh_the_media_catalog`
posts two pairs of synthetic `WM_WTSSESSION_CHANGE` messages to the child
window only. It checks the suspended title, return of the catalog and normal
exit. This path is independent of OS authentication.

To check the refresh with a live provider, start the local file above and
pin it. Send the lock notification with F6 open. Wait for **Media suspended**,
pause the file in the player and confirm that the title stays suspended.
Send the unlock notification. Expect the paused pin, Play enabled and Pause
disabled. Resume the test file from F6. Repeat the cycle, this time closing
the player during suspension. Expect a fresh catalog with the old pin gone.

For the physical check, use an interactive Windows session where the operator
can sign back in. Start Hibiki and pin a local test player. Press Win+L, wait
at least five seconds and unlock in Windows. The same process should show
the current player state without manual refresh. Reopen F6 and compare the
enabled actions with Windows. Exercise an enabled command on the test player.
If the provider was replaced, reselect it first. Also test a player that
exits during the lock interval. Check for a cleared pin and stale metadata
removal when the refreshed catalog arrives.

#### Physical check result

On local release build `9c6b7ff`, the operator locked Windows with Win+L
and signed back in. A temporary Chrome profile was playing a silent local
WAV pinned in Hibiki. The test observed the title enter **Media suspended**
and then return to **Pinned** and **Playing** for that file in the same
process. It sent no synthetic session notifications during this cycle.

Without a manual refresh or reselection, all ten F6 actions matched the
live Windows capability flags. Pause from F6 changed both the pinned title
and Chrome's Windows session to **Paused**. Hibiki responded and exited with
code 0. The player stayed open throughout the physical cycle. The separate
synthetic check covered removal during suspension.
