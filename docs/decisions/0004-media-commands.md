# ADR 4 — Address a live Windows session from a frozen menu

Accepted for the 0.2 prototype. Complements [ADR 3](0003-windows-media.md).

A popup can outlive the list it displays. A player can also revoke Next
while the popup is open. A row number, Windows' active player or a title can
therefore identify an unintended destination.

Each selectable action captures an instance ID and one exact control from
the displayed session. The worker allocates increasing IDs across manager
restarts. It reconciles a fresh catalog before resolving the request. Only the
worker holds WinRT objects. It never simulates a system media key.

Windows can recreate the catalog wrappers of surviving sessions. Keep a
catalog reference for observation and a separate original reference for
commands. A unique presentation match can preserve a pin. Keep the old
command ID only together with its original object, after checking the full
app ID and confirming that the original still reports an open state.
Matching metadata cannot grant the old ID to a different playback object.
A replacement with only display continuity requires explicit reselection.

Read playback info and check the exact capability again on that original
object. Send one session-specific request. Missing, closed or inaccessible
objects, revoked capabilities, errors and false results end the attempt.
Never redirect to another session or retry a toggle. Windows may still
decline a request between the check and the call. Provider events drive
the title, including when a provider accepts a request asynchronously.

The worker keeps one pending request alongside the existing coalesced wakeup.
An occupied slot rejects a second pending action. A failed manager restart
discards stale work. The native title reports failure until the next popup.
This keeps the window responsive without a timer or a new rendering path.
