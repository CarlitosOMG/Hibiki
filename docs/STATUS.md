# 0.1.0 — Transparent window milestone complete on main

Phase 0 is complete. [PR #1](https://github.com/CarlitosOMG/Hibiki/pull/1)
established the workspace. The owner confirmed the [license](../LICENSE) and
[main rules](GOVERNANCE.md). The [foundation checks](https://github.com/CarlitosOMG/Hibiki/actions/runs/52868174000)
passed on `main` at `d45bf18`.

## Windows acceptance

The owner verified click-through with F8 and recovery with Ctrl+Shift+F8 on
the release build. [PR #4](https://github.com/CarlitosOMG/Hibiki/pull/4) landed
on `main` by rebase at `d709f42`. The 11 commits preserved the reviewed file
contents. [Windows Rust](https://github.com/CarlitosOMG/Hibiki/actions/runs/52897563974)
passed on the integrated commit.

On that checkout, [local checks](DEVELOPMENT.md) passed, including seven
automated tests and two interactive tests in both debug and release. The
interactive checks covered [transparency](decisions/0002-composition.md)
after resize and restore, input recovery, shortcut conflicts and clean exit.
See [measurements](PERFORMANCE.md) for on-demand presentation and idle behavior.
A separate test build recovered from simulated timeouts, surface loss and
outdated configuration.

## Next

The workspace remains at `0.1.0-dev.1` pending a separate [release](GOVERNANCE.md#releases).
The [0.2 milestone](ROADMAP.md) awaits owner authorization. Additional DPI
settings, graphics drivers and full device loss remain unverified.
