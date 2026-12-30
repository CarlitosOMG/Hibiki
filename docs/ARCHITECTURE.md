# Target architecture

Only apps/desktop exists today. Extract crates when a boundary has a second
consumer or needs independent testing. See [ADR 1](decisions/0001-native.md).

Windows adapters publish media events to a state reducer. The reducer exposes
immutable snapshots to the player, lyrics and renderer. Keep platform handles
out of shared models. Estimate position from a monotonic clock and reset on
pause, seek or track change. Discard stale artwork by track generation.

Keep winit on the main thread. Use wgpu surfaces per window, sharing a device
where supported. Schedule redraws only while visible state changes. Handle
zero-sized windows and lost surfaces before drawing. Release surfaces on exit.
Do not block the event loop on disk, network or audio processing.

Theme files select built-in effects and validated parameters. Keep parsing,
timing and text layout separate. Cache glyphs and textures with explicit
budgets. Use bounded queues for worker updates and keep only the newest
visual snapshot. Preserve control events in order.
