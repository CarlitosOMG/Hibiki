# ADR 2 — Transparent presentation on Windows

Accepted for the 0.1 prototype.

The default DX12 swap chain attached directly to a window handle is opaque.
Select [wgpu's DirectComposition visual](https://docs.rs/wgpu/31.0.1/wgpu/enum.Dx12SwapchainKind.html)
and disable the window's redirection bitmap through winit. This keeps the
composition tree and native handle lifetimes inside the Rust libraries.

Require premultiplied alpha and clear the client area to transparent black.
Fail with a diagnostic if the backend cannot supply this mode. A silent
opaque fallback would hide the desktop. Keep the standard Windows frame for
resize and close. Input hit testing remains independent of visual opacity.

The Windows build enables only the DX12 backend. This limits the prototype
to DX12-capable environments and excludes the standard HWND RenderDoc path.
Revisit the backend if driver testing exposes compatibility problems.
