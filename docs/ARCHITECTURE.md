# Target architecture

Only apps/desktop exists today. Extract crates when a boundary has a second
consumer or needs independent testing. See [ADR 1](decisions/0001-native.md).

Windows adapters publish media events to a state reducer. The reducer exposes
immutable snapshots to the player, lyrics and renderer. Keep platform handles
out of shared models. Estimate position from a monotonic clock and reset on
pause, seek or track change. Discard stale artwork by track generation.

The [Windows desktop handler](../apps/desktop/src/desktop.rs) owns one winit
window on the main thread. It creates the window on resume, requests a redraw
on creation and nonzero resize, and waits for events between updates. Closing
the window releases it and exits the event loop. Version queries bypass winit.

When adding wgpu, keep the surface with its window and share the device where
supported. Reconfigure at a nonzero physical size, recover lost surfaces and
present only on `RedrawRequested`. Release the surface before its window.
Keep disk, network and audio processing off the event loop.

Theme files select built-in effects and validated parameters. Keep parsing,
timing and text layout separate. Cache glyphs and textures with explicit
budgets. Use bounded queues for worker updates and keep only the newest
visual snapshot. Preserve control events in order.
