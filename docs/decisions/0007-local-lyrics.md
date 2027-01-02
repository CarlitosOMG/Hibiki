# ADR 7 — Local lyrics and playback time

## Decision

Load one user-selected LRC on a worker. Limit input to 1 MiB, 16,384
timestamps and 512 characters per displayed line. Share text across repeated
timestamps. Sort once and let the last entry win at a shared timestamp.
A blank timed line clears the active text.

Bind the document to the selected Windows session instance and track at
open, or to the first selection if none exists yet. Hide it on a mismatch
or desktop lock. Matching title and artist alone cannot distinguish players.

Keep one file operation in flight and one waiting path. F9 and file drops
replace the waiting path with the most recent choice. The UI first applies
the latest Windows snapshot, then checks the request's session and track,
then consumes the worker reply. Closing lyrics, locking Windows or losing the
binding invalidates the request. Let a started read finish off the UI thread
and discard its result, including any error. A later return to the same track
can reveal an installed document but cannot revive an invalidated read.

Finish an explicit save against its original document before starting the
waiting read. This also orders a reopen of the same file after the write.
On save failure, cancel the waiting open, keep the edit and report it in F9.

Use the provider's position relative to its start time. Account for sample
age once while playing, then advance a monotonic anchor at the reported
rate. Keep a paused sample fixed. A fresh timeline reading replaces the
anchor even during pause. Resolve each view by binary search at the current
position plus the LRC offset and user adjustment. Positive values advance
the lines. A seek in either direction costs the same lookup.

Cache the caption bitmap separately from the player. Wake for the next
line boundary or an earlier lighting deadline. A paused clock, missing
timeline or final line contributes no timer. A provider that delays seek
notifications also delays the visible correction.

## Consequences

Opening a file is explicit. The user can preview a file offline and choose
a different one for a new track. Playback position remains provider-owned.
Hibiki needs neither a polling loop nor an external lyrics service.

Save only on request. Store the signed adjustment in a versioned companion
beside the LRC. A move requires carrying both files. The folder must be
writable to save. Refuse an unrecognized companion and report the error
through F9. Closing after Save waits for that write to finish. The source
file stays read-only throughout.
