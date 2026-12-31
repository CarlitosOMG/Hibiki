# 0.1.0 — Transparent window in progress

Phase 0 is complete. [PR #1](https://github.com/CarlitosOMG/Hibiki/pull/1)
established the workspace. The owner confirmed the [license](../LICENSE) and
[main rules](GOVERNANCE.md). The [foundation checks](https://github.com/CarlitosOMG/Hibiki/actions/runs/52868174000)
passed on `main` at `d45bf18`.

## Transparent client area

On `feat/native-window`, winit and wgpu present a transparent Windows client
area through [DirectComposition](decisions/0002-composition.md). The native
frame remains resizable. The loop waits between redraws and skips minimized
or zero-sized windows. The workspace version is still `0.1.0-dev.1`.

Local [checks](DEVELOPMENT.md) passed, including the interactive transparency
test before and after resize and minimize/restore. [Idle measurements](PERFORMANCE.md)
cover the release build. A separate test copy recovered from simulated
acquisition timeouts, surface loss and outdated configuration.

## Next

Implement desktop click-through with a reliable way to regain input before
closing the [0.1 milestone](ROADMAP.md). Test additional DPI settings and
graphics drivers. Full device loss remains unverified.
