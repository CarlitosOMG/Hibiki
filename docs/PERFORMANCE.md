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
