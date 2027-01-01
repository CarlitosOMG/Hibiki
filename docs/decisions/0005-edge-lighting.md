# ADR 5 — Finite edge lighting

Accepted for the 0.3 prototype.

Drive the light from the selected Windows session's playback state. Keep
the palette, thickness, preview and transition times in a Rust model. Sample
the current opacity before changing direction so a quick resume can reverse
a fade smoothly. Use monotonic time to skip missed frames after a stall.

Use the existing transparent surface. Draw four adjoining trapezoids in a
single instanced draw with an embedded WGSL shader. This leaves the center
clear and avoids shading the entire window. Scale the thickness with window
DPI and limit it to a quarter of the shorter side on small windows.

A fade requests wakeups at up to 60 Hz. A held preview needs one wakeup
for expiry. A steady light needs none. At zero opacity present one clear
without drawing the bands, then wait for an event. Resize and exposure
still redraw the current state on demand.
