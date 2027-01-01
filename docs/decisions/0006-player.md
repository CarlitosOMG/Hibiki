# ADR 6 — One movable player surface

Accepted for the 0.4 prototype.

Use a single top-level window for the card and lighting. A second window
would need separate focus, stacking, per-monitor scaling and mouse recovery.
The card is centered near the top of the client area. Dragging moves the
whole window. The existing native frame remains available for resize and close.

One physical layout drives drawing, client input and Windows hit testing.
Only the non-button part of the card reports `HTCAPTION` over an existing
`HTCLIENT` hit. Windows handles native moves. A button release must match
the pressed action and session instance. The media worker still checks the
live controls before dispatch.

Use Windows GDI to draw system fonts and vector controls into a top-down
32-bit bitmap. Limit its dimensions to 1824 × 336 pixels. Upload the card
on a visual change and reuse one texture during edge fades. A small WGSL
pass supplies rounded corners and premultiplied coverage. No playback clock
or extra swap chain is needed.

Store the normal outer origin in signed physical pixels. Keep one pending
position and a bounded wake channel. The worker replaces the coordinate
file after 350 ms of quiet or on clean shutdown. Use the current window
extent and the nearest monitor's work area on startup, display and settings
changes, restore and exit from native move/resize. Shrink oversized bounds
when necessary. The recovered point becomes the new saved position. This
keeps recovery independent of display numbering and avoids storing session
metadata or a monitor inventory.
