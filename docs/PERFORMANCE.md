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
responded throughout and exited with code 0. This baseline predates GPU
presentation.

## Transparent client area

Release build `ecaeea8` used DX12 and DirectComposition with a visible,
stationary window on the same two-display setup and Balanced plan. The
single-display reference scenario and window DPI remain unverified.
After 30 s of warm-up, PowerShell recorded three 60 s samples.

| Metric | Sample 1 | Sample 2 | Sample 3 | Median |
| --- | ---: | ---: | ---: | ---: |
| Process CPU time added (ms) | 0 | 0 | 0 | 0 |
| Private working set (MiB) | 71.81 | 71.74 | 71.74 | 71.74 |
| Peak engine reading at sample time (%) | 0 | 0 | 0 | 0 |

CPU deltas use `Process.TotalProcessorTime` at Windows counter resolution.
Private working set uses the same counter as the native sample. GPU readings
are the maximum across the process's 13 GPU engines at each interval end
(`Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine`). Brief GPU
activity between readings can go undetected.
The process remained responsive and exited with code 0.

In a separate instrumented release copy, logging after each queue presentation
showed one frame at startup, one after resize and one after restore. There
were zero presentations during a 2.5 s idle interval and 1.2 s minimized.
The static clear has no continuous frame-time sample for a p95 estimate.

## Click-through idle sample

Release build `8ce9db7` ran on the same Windows workstation with click-through
enabled and the restore shortcut registered. After a 30 s warm-up, the same
PowerShell counters reported the following three idle samples.

| Metric | 60 s | 60 s | 60 s | Median |
| --- | ---: | ---: | ---: | ---: |
| Process CPU time added (ms) | 0 | 0 | 0 | 0 |
| Private working set (MiB) | 72.61 | 72.55 | 72.53 | 72.55 |
| Highest engine reading at sample time (%) | 0 | 0 | 0 | 0 |
| Process handles | 347 | 339 | 339 | 339 |

A temporary Rust probe posted F8 and Escape to its own Hibiki child before
warm-up. It checked the native transparent style after each transition. Across
100 cycles, handles started and ended at 350. Private bytes changed from
116,297,728 to 116,510,720. The child stayed responsive and exited with code 0.
The CPU and GPU readings are subject to the counter limits above.

## Windows media observer

Release build `42c525d` ran in a visible interactive window with media event
subscriptions. The title reported a paused session at two spot checks. After
a 30 s warm-up, PowerShell recorded three 60 s intervals.

| Metric | First | Second | Third | Median |
| --- | ---: | ---: | ---: | ---: |
| Process CPU time added (ms) | 0 | 0 | 0 | 0 |
| Private working set (MiB) | 72.20 | 72.17 | 72.17 | 72.17 |
| Highest engine reading at sample time (%) | 0 | 0 | 0 | 0 |
| Process handles | 382 | 380 | 380 | 380 |

The process responded at each sample and closed with code 0. CPU deltas use
`TotalProcessorTime` at counter resolution. GPU readings are point samples
across 13 process engines. This measures idle observation only. Event bursts,
provider churn and the single-display reference scenario still need profiling.

## Two-session capability smoke check

Release build `1ce024a` observed one playing session and one paused queue
after the selection check. With the window open, the menu closed and a 3 s
settling period, `TotalProcessorTime` added 0 ms at counter resolution over
12.014 s. The process responded with 390 handles at the final sample and
exited with code 0. This short check covers idle event handling. The full
reference protocol and high-frequency provider events remain outstanding.

## Idle after transport requests

Release build `cceeba7` ran with a single file playing and an independent
two-item queue paused. After sending transport requests, closing F6 and waiting
3 s, PowerShell measured a 0 ms change in process `TotalProcessorTime` over
12.009 s at counter resolution. The window responded with 398 handles at the
last sample and closed with code 0. This smoke check does not measure command
latency or the sustained cost of providers emitting frequent events.

## Recovery with a third-party session

Release build `9c6b7ff` used Chrome's local file player with a pinned,
silent WAV. Windows messages sent only to Hibiki simulated five lock/unlock
cycles. Polling the test window's title every 15 ms observed the playing pin
again in 24, 25, 24, 25 and 24 ms. These are approximate desktop observations.
They exclude Windows authentication and any time spent on the secure desktop.

After a 3 s settling period the process responded with 391 handles and added
0 ms of `TotalProcessorTime` over 12.015 s at counter resolution. A separate
41-cycle run sampled 380 handles after cycle 1 and 391 after cycles 10, 20,
30, 40 and 41. Both child processes closed with code 0. These short checks
cover simulated transitions and do not establish a long-term resource budget.

## Edge lighting

A local release build of `4174d36` used a temporary log immediately after
each `queue.present`, including transparent clears. PowerShell drained the
log and compared line counts during settled intervals with the window visible
and stationary. The workstation used the two displays, drivers and Balanced
plan recorded in the native window sample above.

Pin a silent local file in Chrome, pause it through F6, use the F7 preview
while paused, then resume through F6. The pause captured 31 presentations
from full brightness to transparent, including 28 intermediate readings.
Counts depend on scheduling and window invalidations.

| State after settling | Observed interval | Additional presentations |
| --- | ---: | ---: |
| Playing | 2.42 s | 0 |
| Paused after fade | 12.05 s | 0 |
| Preview at full brightness | 0.92 s | 0 |
| Preview after fade | 4.26 s | 0 |
| Playing after resume | 1.21 s | 0 |

The process responded throughout and exited with code 0. The process CPU
time delta was 0 ms at counter resolution in each interval. This check
counts application presentations. The compositor runs independently.
The full reference protocol, including frame-time percentiles, is pending.

## Player card

A local release probe during 0.4 development pinned a private, silent Windows
transport session by its unique test title. It sent mouse messages only to the
test window. The synthetic provider received Previous, Next, Pause and Play
from the card in that order. The pause changed its published state before the
second center click. The probe recorded a process CPU delta of 0 ms at Windows
counter resolution over 10 seconds each at steady brightness and after fading.
The GDI object count was 13 at both ends of each interval.

A separate release run of `60207ac` measured a stationary visible player
after four seconds of warm-up with placement storage disabled. PowerShell
sampled the child process before and after 12.047 s. Total processor time
stayed at 1,156.25 ms, handles stayed at 375 and private bytes went from
121,815,040 to 108,142,592. The window responded and exited with code 0.
These short samples cover idle behavior only. Sustained resizing and physical
monitor removal still need measurements under the reference protocol.

## Local lyrics

A local Windows release probe on `feat/lyrics` used a silent WinRT session
and a timed test file. With the visible window still and the fade complete,
process CPU time advanced by 0 ms at counter resolution during each of two
10 s samples. One ran while paused and the other while playing past the
last cue. Each started and ended with 12 GDI objects. These short samples
cover this machine only. For a repeat, use the [timing fixture](DEVELOPMENT.md#local-lyrics)
and compare process CPU time and GDI object counts before and after each
interval. Keep player updates, input and window movement out of the sample.
