# Target architecture

Only apps/desktop exists today. Extract crates when a boundary has a second
consumer or needs independent testing. See [ADR 1](decisions/0001-native.md).

The [Windows media worker](../apps/desktop/src/desktop/windows_media.rs)
owns the session manager, event tokens and metadata cache. Callbacks signal a
bounded channel. The worker replaces one pending snapshot and wakes winit when
the slot goes from empty to full. The [selection model](../apps/desktop/src/media.rs)
chooses a session from owned data. The window updates its native title without
requesting a GPU frame. See [ADR 3](decisions/0003-windows-media.md).

The worker reads playback status and [enabled controls](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionplaybackcontrols)
from the same playback info object. A failed capability read clears that
session's list while preserving any readable playback state. Each F6 popup
displays a fixed snapshot. Informational rows and disabled actions have no
command ID. The worker keeps one pending command separate from wakeups and
the latest snapshot. It checks the live session again before dispatch.
See [ADR 4](decisions/0004-media-commands.md) for endpoint identity and failure handling.

Future timing consumers should estimate position from a monotonic clock and
reset on pause, seek or track change. Discard stale artwork by track generation.

The [Windows desktop handler](../apps/desktop/src/desktop.rs) creates one
hidden window on resume and shows it once the DX12 device is ready. Version
queries bypass both winit and wgpu. The [renderer](../apps/desktop/src/desktop/renderer.rs)
owns the surface and retains the window through an `Arc`. Closing drops the
surface before the last window reference and exits the event loop.

Creation, resize and re-exposure request a redraw. Only `RedrawRequested` can
acquire a frame. Skip minimized, occluded and zero-area windows. Read the latest
physical size when drawing so coalesced resizes need at most one configuration.
Present a transparent clear through [DirectComposition](decisions/0002-composition.md).
Keep disk, network and audio processing off the event loop.

The event loop sleeps after presentation. A timeout, outdated configuration or
lost surface gets one delayed retry. Invalidate outdated sizes and recreate a
lost surface before configuring it again. Present a suboptimal frame and renew
the configuration on the next invalidation. Device loss is a separate failure.

Theme files select built-in effects and validated parameters. Keep parsing,
timing and text layout separate. Cache glyphs and textures with explicit
budgets. Use bounded queues for worker updates and keep only the newest
visual snapshot. Preserve control events in order.

## Window input

The [Windows input adapter](../apps/desktop/src/desktop/input.rs) keeps mouse
hit testing separate from DirectComposition opacity. It reserves Ctrl+Shift+F8
on the event-loop thread before disabling hit testing. A conflict leaves the
window interactive. winit's message hook recognizes the thread's `WM_HOTKEY`
and defers restoration to `about_to_wait`. The event loop sleeps between events
without polling the keyboard. Recovery restores a minimized window before
changing its styles and releases the shortcut after mouse input is back.
Dropping the adapter also releases the registration on the same thread.
