# Windows measurement plan

Use release builds. Record commit, CPU, GPU, driver, power mode, DPI, refresh
rate and resolution. Start with one 1080p display at 60 Hz. Warm up for 30 s,
then sample for 60 s three times per scenario. Report median CPU, private
working set, GPU engine load and p95 frame time with the tool used.

Compare idle, active lighting, paused after fade, hidden and two displays.
Verify no continuous redraws when idle. Target 16.7 ms per frame at 60 Hz.
Initial hypotheses for basic effects are under 100 MiB private working set
and 2% total CPU. Record actual baselines before enforcing budgets in CI.
Check handle and memory growth after 100 enable/disable cycles.

## Native window idle sample

Release build `86aec44` ran with one visible, blank window on a Core i5-12500H
(16 logical processors), Balanced power plan. Windows reported two display
modes, 2560×1440 at 143 Hz (RTX 3050 Laptop, 32.0.16.2147) and 1920×1080
at 120 Hz (Iris Xe, 31.0.101.4255). This is a local observation. Window DPI
and the single-display 1080p/60 Hz reference scenario remain unverified.

After 30 s of warm-up, PowerShell sampled the process three times over 60 s
each. The change in `Process.TotalProcessorTime` was 0 ms in each interval
at the counter's resolution. The median private working set was 1.94 MiB
(`Win32_PerfFormattedData_PerfProc_Process.WorkingSetPrivate`). The window
responded throughout and exited with code 0. GPU load and frame time remain
unmeasured until a renderer is available.
