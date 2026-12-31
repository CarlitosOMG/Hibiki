# 0.1.0 — Click-through implemented locally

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

## Click-through and recovery

Press F8 with Hibiki focused to pass clicks through the window. Ctrl+Shift+F8
restores input globally. Alt+Tab back to Hibiki and press Escape as a fallback.
If Windows refuses the shortcut, the window stays interactive.

Debug and release tests verified the target behind the window, local recovery,
shortcut conflicts and release, and the recovery message while minimized.
Next, [verify the physical shortcut and mouse](DEVELOPMENT.md) before closing
the [0.1 milestone](ROADMAP.md). Additional DPI settings, graphics drivers
and full device loss remain unverified.
