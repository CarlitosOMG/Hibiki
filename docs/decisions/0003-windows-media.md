# ADR 3 — Observe Windows media sessions on a dedicated worker

Accepted for the 0.2 prototype. [ADR 4](0004-media-commands.md) defines the
additional identity checks for commands.

A paused session can remain selected while another tab starts playing.
Reading only the system's current session would lose updates from the tab
the user chose. Use the Windows [session manager](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionmanager)
through the Rust `windows` bindings. Subscribe to the catalog, current session,
playback and metadata events. Read track fields on first observation, metadata
invalidation or explicit refresh. Keep asynchronous waits off the UI thread.
Idle sessions need neither a timer nor a render loop.

Keep WinRT handles and subscription revocation on the worker. Give each session
a process-local ID. The native menu returns that ID even if the list changes
while the menu is open. Prefer object identity. When Windows replaces wrappers,
reuse a missing ID only for a unique match on source, nonempty title and artist
field (which can be empty). Duplicate matches or concurrent metadata changes
can drop a pin. A replacement publishing identical fields may look like the
previous session. These IDs are suitable for display, not authorization to send
playback commands.

Prefer the pinned session, then the Windows current session, then a playing
session, then the first entry. Clear a missing pin and stale metadata on loss
of access. A manual refresh retries the manager after an access error. The
provider determines which sessions, fields and state changes are available.
Hibiki keeps this data in memory and exposes it in the native window title
and menu. This adapter requests no artwork, audio samples or service account.
