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
contrasting window behind Hibiki. Its contents should show through the client
area, while the title bar and resize border stay usable. Resize, minimize and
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

### Media sessions

The window suite opens the native session menu with F6 and cancels it. With
a session available it also checks right-click, pinning and automatic selection.
For an opt-in Windows provider test, run the following on an interactive desktop
with access to system media sessions. The fixture publishes temporary track
names and playback states from two hidden windows. It produces no audio and
sends no commands to other players.

~~~powershell
cargo test --locked -p hibiki --bin hibiki observe_desktop_session_changes -- --ignored
~~~

Repeat both interactive commands with `--release` immediately after `test`.
The provider test waits for Windows events covering discovery, pause,
selection across a second session, playback resumption, a metadata-only change
and removal. Run the following manual check with two different players too.

1. Run `cargo run --locked -p hibiki`. With no providers, expect **No media
   sessions**. With access denied, expect **Windows media unavailable**.
   Verify that resizing and closing still work.
2. Start playback in a participating app. Check title, artist (if supplied)
   and playback state in the title bar. Press F6, choose the session with the
   arrow keys and Enter, and check for **Pinned**.
3. Pause in that player. Start a second player and verify the original
   session stays selected. Resume the first player and change tracks.
4. Right-click the client area and select the other session. Close its
   provider, then check that the pin clears after Windows removes the session.
   Try **Follow Windows** and **Refresh sessions**. A provider may keep a
   paused or closed tab in the catalog until its process exits.
5. Verify F8 and recovery during playback. Restore input before opening the
   session menu. Confirm that opening or dismissing it leaves playback alone.
