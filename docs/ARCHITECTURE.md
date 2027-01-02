# Target architecture

Only apps/desktop exists today. Extract crates when a boundary has a second
consumer or needs independent testing. See [ADR 1](decisions/0001-native.md).

The [Windows media worker](../apps/desktop/src/desktop/windows_media.rs)
owns the session manager, event tokens and metadata cache. Callbacks signal a
bounded channel. The worker replaces one pending snapshot and wakes winit when
the slot goes from empty to full. The [selection model](../apps/desktop/src/media.rs)
chooses a session from owned data. Update the title when its caption changes.
Redraw the [player](../apps/desktop/src/player.rs) only when its visible
content, available commands or interaction state changes. A change in the
selected session's playing state also drives [edge lighting](decisions/0005-edge-lighting.md). See [ADR 3](decisions/0003-windows-media.md).

The worker reads playback status and [enabled controls](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionplaybackcontrols)
from the same playback info object. A failed capability read clears that
session's list while preserving any readable playback state. Each F6 popup
displays a fixed snapshot. Informational rows and disabled actions have no
command ID. The worker keeps one pending command separate from wakeups and
the latest snapshot. It checks the live session again before dispatch.
See [ADR 4](decisions/0004-media-commands.md) for endpoint identity and failure handling.

The [desktop listener](../apps/desktop/src/desktop/windows_media/desktop_session.rs)
registers the native window for [this Windows session](https://learn.microsoft.com/en-us/windows/win32/api/wtsapi32/nf-wtsapi32-wtsregistersessionnotification).
The UI callback handles [lock and unlock notifications](https://learn.microsoft.com/en-us/windows/win32/termserv/wm-wtssession-change)
and wakes the worker. Each transition clears the pending slot and increments
a revision. The worker drops an unsent command and retries its catalog read
when a transition interrupts metadata retrieval, including a coalesced pair
of events. Already dispatched requests stay with their original provider.

While locked, the worker skips catalog reads and the selection model retains
only the pin. Unlock forces a fresh catalog and metadata read even for quiet
players. Live handles keep their subscriptions. A lost pin falls back to
automatic selection and a metadata-only replacement needs confirmation.
Destroying the window removes the registration and releases its weak sender.

The media worker reads Windows timeline changes and publishes a
[monotonic clock](../apps/desktop/src/media/timeline.rs) for each session.
The [local lyrics controller](../apps/desktop/src/desktop/lyrics.rs) binds
the file to one session and track. It resolves the visible lines from the
absolute position and supplies the next line deadline to the renderer.
See [ADR 7](decisions/0007-local-lyrics.md) for seeks and offset storage.

The [Windows desktop handler](../apps/desktop/src/desktop.rs) creates one
hidden window on resume and shows it once the DX12 device is ready. Version
queries bypass both winit and wgpu. The [renderer](../apps/desktop/src/desktop/renderer.rs)
owns the surface and retains the window through an `Arc`. Closing drops the
surface before the last window reference and exits the event loop.

Creation, resize and re-exposure request a redraw. Only `RedrawRequested` can
acquire a frame. Skip minimized, occluded and zero-area windows. Read the latest
physical size when drawing so coalesced resizes need at most one configuration.
Clear to transparent black and draw the lit perimeter in the same
[DirectComposition](decisions/0002-composition.md) pass.
Composite the cached [player card](../apps/desktop/src/desktop/renderer/panel.rs)
last. Its texture survives both light transitions and window moves. The
[Windows placement adapter](../apps/desktop/src/desktop/placement.rs) restores
the window before first show and sends position changes to a bounded writer.
See [ADR 6](decisions/0006-player.md) for hit testing and display recovery.
Keep disk, network and audio processing off the event loop.

The [lighting model](../apps/desktop/src/lighting.rs) supplies opacity and
an optional wakeup time. The event loop uses `WaitUntil` for the earliest
lighting or lyrics deadline. With neither pending it returns to `Wait`.
Locking the desktop clears both effects.

A timeout, outdated configuration or
lost surface gets one delayed retry. Invalidate outdated sizes and recreate a
lost surface before configuring it again. Present a suboptimal frame and renew
the configuration on the next invalidation. Device loss is a separate failure.

Theme files select built-in effects and validated parameters. Keep parsing,
timing and text layout separate. Cache glyphs and textures with explicit
budgets. Use bounded queues for worker updates and keep only the newest
visual snapshot. Preserve control events in order.

## Future lyrics architecture

The current implementation opens local LRC files only. Keep these boundaries
when a second source or a richer display format needs them.

- **Document and storage.** Let a document carry text, timing and provenance.
  Keep the file path, companion format and write permissions in the local
  adapter. Treat user corrections as separate from cached content. Identify
  the recording and lyric revision before sharing a correction across files.
- **Search and source selection.** Support manual candidate selection and
  automatic matching using the selected session's metadata, including Spotify
  data exposed by Windows when available. Ask the user when recordings are
  ambiguous. Let users prioritize interchangeable providers. For both search
  modes, use only authorized sources. Review terms and content rights before
  enabling any source, including LRCLIB and community providers. Require opt-in
  before sending listening metadata and disclose the fields. Cache results
  only where permitted and respect expiry. See [requirements](REQUIREMENTS.md).
- **Request lifetime.** Keep each result tied to its request and selection.
  Before introducing parallel searches, add a request generation, invalidate
  it on replacement and reject stale successes and errors before updating the
  view. Cancel obsolete work when possible. Keep explicit writes independent.
- **Timing and presentation.** Preserve original text, translations and
  romanization as distinct variants of a line, even at identical timestamps.
  Retain optional word intervals and fall back to line timing. Keep untimed
  text available for manual reading. Let the renderer choose fonts, layout
  and highlights from a view of the data. Keep status messages separate from
  the lyrics. Reuse the playback clock and schedule the next visible change.

## Window input

The [Windows input adapter](../apps/desktop/src/desktop/input.rs) keeps mouse
hit testing separate from DirectComposition opacity. It reserves Ctrl+Shift+F8
on the event-loop thread before disabling hit testing. A conflict leaves the
window interactive. winit's message hook recognizes the thread's `WM_HOTKEY`
and defers restoration to `about_to_wait`. The event loop sleeps between events
without polling the keyboard. Recovery restores a minimized window before
changing its styles and releases the shortcut after mouse input is back.
Dropping the adapter also releases the registration on the same thread.
