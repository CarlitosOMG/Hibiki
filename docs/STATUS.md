# 0.1.0 — Native window in progress

Phase 0 is complete. [PR #1](https://github.com/CarlitosOMG/Hibiki/pull/1)
established the workspace. The owner confirmed the [license](../LICENSE) and
[main rules](GOVERNANCE.md). The [foundation checks](https://github.com/CarlitosOMG/Hibiki/actions/runs/52868174000)
passed on `main` at `d45bf18`.

## First iteration

On `feat/native-window`, Hibiki opens a blank, resizable Windows window using
winit 0.30.13. The main thread waits between events. Run with `--version` or
`-V` for the version alone. The workspace remains at `0.1.0-dev.1`.

Local [checks](DEVELOPMENT.md) passed on Windows, including the interactive
resize, minimize, restore and close test. See the [idle measurements](PERFORMANCE.md).

## Next

Add a wgpu surface and verify transparent presentation on demand, including
recovery after zero-sized resizes. Desktop click-through is also required
before closing the [0.1 milestone](ROADMAP.md).
