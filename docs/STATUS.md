# Phase 0 — Repository foundation

Base: main. Topic: chore/project-foundation. No version has shipped.
The workspace contains only a version-printing binary. Windows CI, contribution
rules, roadmap and architecture notes are ready for review.

## Next session

1. Verify stable Rust MSVC and run [Windows checks](DEVELOPMENT.md).
   Cargo was unavailable during setup. Validate the initial lockfile with Cargo.
2. Confirm the owner's license choice and add the full license before release.
3. With owner authorization, push the branch and open a PR. Verify CI and
   configure [main protection](GOVERNANCE.md). Neither is confirmed active.
4. Begin 0.1 with a plain winit window. Validate close and resize before adding
   a transparent GPU surface. Record manual checks on Windows.

Local Git checks cover ignored artifacts and tracked sources. No runtime
measurements, hosted CI results or Spotify integration are available yet.
