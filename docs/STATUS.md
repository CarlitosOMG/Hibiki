# Phase 0 — Foundation under review

[PR #1](https://github.com/CarlitosOMG/Hibiki/pull/1) proposes
`chore/project-foundation` into `main`. The executable prints
`Hibiki 0.1.0-dev.1`. The project is source available under the
[Hibiki Noncommercial License](../LICENSE).

## Verified

- A clean Windows checkout with Rust and Cargo 1.101.0, MSVC 14.44 and
  Windows SDK 10.0.26100.0 passed [local checks](DEVELOPMENT.md), a locked
  workspace build and the startup integration test.
- GitHub Actions passed `Windows Rust` on both push and pull request.
  [Main rules](https://github.com/CarlitosOMG/Hibiki/rules/30938355) require
  that check from GitHub Actions, a PR, resolved conversations and linear
  history. Deletion and force pushes are blocked. Solo PRs need zero approvals.
  Only the owner has write access. Rebase merging and automatic head branch
  deletion are enabled.
- [Disposable PR #2](https://github.com/CarlitosOMG/Hibiki/pull/2) was blocked
  while CI was pending. With CI green, an open thread blocked merging until
  resolution. The test PR was closed unmerged and its branch deleted.

## Finish Phase 0

- Obtain owner confirmation of the license and [main rules](GOVERNANCE.md).
- Wait for explicit merge authorization. After integration, fast-forward
  local `main` and record the result before starting the next milestone.
