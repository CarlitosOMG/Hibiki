# 0.1.0 — Transparent window milestone complete

Phase 0 is complete. [PR #1](https://github.com/CarlitosOMG/Hibiki/pull/1)
established the workspace. The owner confirmed the [license](../LICENSE) and
[main rules](GOVERNANCE.md). The [foundation checks](https://github.com/CarlitosOMG/Hibiki/actions/runs/52868174000)
passed on `main` at `d45bf18`.

## Windows acceptance

The owner accepted the 0.1.0 milestone on `feat/native-window` after testing
the release build. With Hibiki focused, F8 passed clicks to the window below.
Ctrl+Shift+F8 restored mouse control. The test instance closed normally.

Local [checks](DEVELOPMENT.md) passed. Debug and release tests verified
[transparency](decisions/0002-composition.md) after resize and minimize/restore,
shortcut conflicts, recovery while minimized and clean exit. [Measurements](PERFORMANCE.md)
confirmed on-demand presentation and idle behavior. A separate test copy
recovered from simulated timeouts, surface loss and outdated configuration.

## Next

The workspace remains at `0.1.0-dev.1` pending a separate [release](GOVERNANCE.md#releases).
The [0.2 milestone](ROADMAP.md) awaits owner authorization. Additional DPI
settings, graphics drivers and full device loss remain unverified.
