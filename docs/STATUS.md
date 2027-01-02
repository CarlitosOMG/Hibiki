# 0.5 — Local lyrics complete locally

Branch `feat/lyrics` starts at `c4c9f1d` on main after PR #11.
[Open a local LRC](../README.md#local-lyrics) with F9, file drop or `--lrc`.
The highlighted line follows the selected Windows timeline. Save a signed
adjustment per file with F9.

While a file operation runs, Hibiki queues the latest file selection.
Switching tracks or sessions invalidates pending reads. A failed save
preserves the edit and reports the canceled open.

[Windows checks](DEVELOPMENT.md#local-lyrics) passed at `0773a12` on stable
MSVC. Format, check, strict Clippy, version, startup and release build passed.
In debug and release, 52 automated tests, eight window tests and the silent
WinRT fixture passed. Six tests cover delayed replies and save ordering.
The fixture verified paused seeks from 2 to 42 to 6 s. The earlier window
probe covered timed transitions and [idle behavior](PERFORMANCE.md#local-lyrics).

The owner verified the offset and confirmed that lyrics stayed in sync
when seeking forward, seeking backward and pausing in their usual player.
The window test confirmed that reopening the LRC restores the saved offset.
Providers without a usable position show a static preview.

## 0.4 — Player complete on main

[PR #10](https://github.com/CarlitosOMG/Hibiki/pull/10) landed on `main` at
[`db1bf6c`](https://github.com/CarlitosOMG/Hibiki/commit/db1bf6c6b406be47325b2b85e305c2eab9a7b20c).
The rebase preserved all eight patches.
[Windows Rust](https://github.com/CarlitosOMG/Hibiki/actions/runs/53206836751)
passed on that commit after integration.

Drag the icon or track text to move Hibiki. The card follows F6 selection
and exposes supported transport controls. [Placement](decisions/0006-player.md)
survives a restart and keeps Hibiki visible after a display change.

[Local checks](DEVELOPMENT.md#player-placement) passed on Windows MSVC at
`60207ac`: format, check, Clippy, 32 automated tests, startup, version and
release build. Seven window tests and the silent two-session fixture passed
in debug and release. Native hit tests distinguished drag areas from buttons.
A simulated display change recovered a hidden window and saved its corrected
origin. A [transport probe](PERFORMANCE.md#player-card) exercised all three
buttons against a private provider.

The owner confirmed [physical display recovery](DEVELOPMENT.md#player-placement).
Hibiki moved to the remaining screen when the secondary display was unplugged
and returned to its original screen when it was reconnected.

## 0.3 — Edge lighting complete on main

[PR #8](https://github.com/CarlitosOMG/Hibiki/pull/8) landed on `main` at
[`9a0de55`](https://github.com/CarlitosOMG/Hibiki/commit/9a0de55ecdbfa6ad30e0d506bf539e7aaffcd336).
The rebase preserved all six patches.
[Windows Rust](https://github.com/CarlitosOMG/Hibiki/actions/runs/53112147523)
passed on that commit after integration.

F7 changes the palette and thickness or previews the effect without a player.
The selected session drives the glow. Pause, stop or disable lighting to fade
to a clear perimeter in 500 ms.

[Windows checks](DEVELOPMENT.md#edge-lighting) passed locally on MSVC:
format, check, Clippy, 27 automated tests, startup, version and release build.
Five window tests and the two-session fixture passed in debug and release.
A [release probe](PERFORMANCE.md#edge-lighting) recorded zero new presentations
over 12 s after pause and 4 s after preview expiry. The owner confirmed the
appearance of the edges at multiple Windows display scales.

## 0.2 — Windows media complete on main

The owner accepted [0.2](ROADMAP.md) on `feat/windows-media` at `74da689`.
[PR #6](https://github.com/CarlitosOMG/Hibiki/pull/6) landed on `main` at
[`0e56397`](https://github.com/CarlitosOMG/Hibiki/commit/0e56397f65ed80361cca7f844017271432d12acf).
The rebase preserved all 18 patches.
[Windows Rust](https://github.com/CarlitosOMG/Hibiki/actions/runs/53104177060)
passed on the integrated commit.

[PR #5](https://github.com/CarlitosOMG/Hibiki/pull/5) recorded the completed
0.1.0 milestone. The workspace still reports `0.1.0-dev.1` pending a separate
[release](GOVERNANCE.md#releases).

Press F6 or right-click the interactive client area to pin a session or
follow Windows. The title shows playback state, track, artist and source.
The [event worker](decisions/0003-windows-media.md) reads metadata locally.
The [command path](decisions/0004-media-commands.md) targets the original
session and rechecks support before each attempt. F6 grays out unavailable
actions. Reselect a pinned provider if the title asks for confirmation.

[0.2 validation](DEVELOPMENT.md) passed on Windows MSVC, including format,
check, Clippy, 22 automated tests, startup, version output and the release build.
Four window tests and a two-session fixture passed in debug and release.
The fixture verified all ten transport actions using Windows button events.

The [two-player check](DEVELOPMENT.md#command-routing-with-a-stale-menu)
used the Windows Media Player app and an independent WinRT queue. With F6
open, the queue moved from index 1 to 0. Pause still reached that queue.
A revoked Next and an instruction for a removed session both failed safely.
See [measurements](PERFORMANCE.md) for the release smoke sample.

[Third-party playback](DEVELOPMENT.md#third-party-media-with-restricted-controls)
passed in Chrome with a local silent WAV. All ten F6 rows matched Windows
in both playing and paused states. Next and Previous stayed disabled.

[Desktop recovery](DEVELOPMENT.md#desktop-lock-and-unlock) passed a physical Win+L
and sign-in cycle. The same release process recovered the pinned Chrome
session automatically. All ten menu flags matched Windows, and Pause from
F6 changed playback in Chrome. Separate synthetic checks covered provider
changes and removal during suspension.

## Earlier milestones on main

Phase 0 is complete. [PR #1](https://github.com/CarlitosOMG/Hibiki/pull/1)
established the workspace. The owner confirmed the [license](../LICENSE) and
[main rules](GOVERNANCE.md). The [foundation checks](https://github.com/CarlitosOMG/Hibiki/actions/runs/52868174000)
passed on `main` at `d45bf18`.

The owner verified click-through with F8 and recovery with Ctrl+Shift+F8 on
the release build. [PR #4](https://github.com/CarlitosOMG/Hibiki/pull/4) landed
on `main` by rebase at `d709f42`. The 11 commits preserved the reviewed file
contents. [Windows Rust](https://github.com/CarlitosOMG/Hibiki/actions/runs/52897563974)
passed on the integrated commit.
See [composition](decisions/0002-composition.md) and the [window checks](DEVELOPMENT.md)
for reproduction. Additional DPI settings, graphics drivers and full device loss
remain unverified.
