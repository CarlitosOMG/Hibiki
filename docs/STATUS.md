# Phase 0 — Local foundation verified, GitHub pending

Base main, branch chore/project-foundation. No release yet. Windows MSVC
Rust 1.101.0 passed fmt, locked check, Clippy with warnings denied, one
startup integration test and cargo run on a clean export. The executable
prints Hibiki 0.1.0-dev.1. No graphical window or media features yet.

LICENSE contains project-specific noncommercial terms. Preserve source
availability, do not label the project open source. Review before publishing.

## Finish Phase 0

- Verify origin is CarlitosOMG/Hibiki, the working tree and local Git identity.
  Use the owner's GitHub noreply address for owner sessions only.
- With explicit authorization push the foundation branch, open its PR to main,
  check hosted CI, configure and verify docs/GOVERNANCE.md. Confirm that
  Windows Rust is the reported check name. Do not block solo PRs on self-review.
- Merge only with authorization. Sync main by fast-forward and record results.

## Next implementation

Branch feat/native-window from updated main. Add a minimal winit event loop,
one resizable window and clean exit. Preserve version output via --version
and update the startup test to pass that flag before the GUI launch changes.
Check resize, close and idle redraw behavior manually. Leave GPU transparency,
Spotify and audio for later tasks. See docs/ROADMAP.md.
