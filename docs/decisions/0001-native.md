# ADR 1 — Native Rust desktop

Accepted for the prototype. Hibiki should run for hours and avoid a Node
toolchain. Start with Cargo, winit and wgpu. Evaluate egui for settings and
Glyphon for lyrics after proving surface transparency on Windows.

Tauri with React would simplify UI styling but introduces web tooling.
Tauri with WASM still requires a WebView. Native rendering costs more UI
engineering and does not guarantee lower memory use. Revisit if accessibility,
GPU compatibility or measurements make the tradeoff unfavorable.
