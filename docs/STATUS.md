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
check, Clippy, 13 automated tests, version output, startup and the release build.
Three window tests and a two-session Windows provider test passed in debug
and release. The fixtures exercised pause, resume, metadata-only changes,
session removal and selection while another session started.

The native menu lists each session's enabled controls. Windows Media Player
and a separate WinRT playlist passed the [two-player check](DEVELOPMENT.md#media-sessions).
Pause changed the reported play and pause flags. Stepping between playlist
entries swapped next and previous. The pin held across both changes.
See [measurements](PERFORMANCE.md) for a release smoke sample.

[0.2](ROADMAP.md) remains open. Next, define how to verify a command's target
after a catalog change and disable unsupported actions before enabling control
of playback. The current menu reports capabilities only.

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
