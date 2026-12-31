# 0.2 — Windows media in progress

Local branch `feat/windows-media` starts at `680acfc` on `main`.
[PR #5](https://github.com/CarlitosOMG/Hibiki/pull/5) recorded the completed
0.1.0 milestone. The workspace still reports `0.1.0-dev.1` pending a separate
[release](GOVERNANCE.md#releases).

## Windows media

Press F6 or right-click the interactive client area to pin a session or
follow Windows. The title shows playback state, track, artist and source.
The [event worker](decisions/0003-windows-media.md) reads metadata locally.

[Local validation](DEVELOPMENT.md) passed on Windows MSVC, including format,
check, Clippy, 12 automated tests, version output, startup and the release build.
Three window tests and a two-session Windows provider test passed in debug
and release. The fixtures exercised pause, resume, metadata-only changes,
session removal and selection while another session started.

Next, verify two independent players and check providers with missing
capabilities before exposing playback commands. [0.2](ROADMAP.md) remains
open. See [idle samples](PERFORMANCE.md) for the local measurement conditions.

## Completed on main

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
