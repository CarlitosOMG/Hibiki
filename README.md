# Hibiki (響)

A Windows-first desktop companion for music, built in native Rust.
The goal is a customizable player, animated lyrics, lighting and wallpapers
with built-in styles and optional community themes.

**0.1.0 milestone complete on main.** Run `cargo run --locked -p hibiki` on Windows to
open a resizable window with a transparent client area. It starts interactive.
Close it with the title bar or Alt+F4 while focused.
Use `cargo run --locked -p hibiki -- --version` to print the version and exit.

### Mouse control

- Press **F8** with Hibiki focused to pass clicks through the whole window,
  including the frame, to the desktop or application underneath.
- Press **Ctrl+Shift+F8** to regain mouse control from another app or while
  minimized. Hibiki reserves this shortcut only during click-through.
- As a fallback, select Hibiki with **Alt+Tab** and press **Esc** or **F8**.

The title bar shows the current shortcut. If another program has reserved
Ctrl+Shift+F8, Hibiki reports the conflict and keeps accepting clicks.

[Build and test](docs/DEVELOPMENT.md) · [Roadmap](docs/ROADMAP.md) ·
[Architecture](docs/ARCHITECTURE.md) · [Current status](docs/STATUS.md) ·
[Contributing](CONTRIBUTING.md)

Hibiki is [source available](LICENSE) for noncommercial use. Commercial use and sales require prior written permission.
Hibiki is independent of music services and includes no music catalog.
