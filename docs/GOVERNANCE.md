# Repository administration

Owner: @CarlitosOMG. Check [project status](STATUS.md) for the last verification.

1. Keep write access exclusive to the owner. Accept public contributions via forks.
2. In Settings > General enable rebase merging and automatic head branch deletion.
3. After [CI](../.github/workflows/ci.yml) passes, confirm the check name
   (`Windows Rust`) and GitHub Actions app ID on the tested commit. Require
   that check from that app in an active branch ruleset for `refs/heads/main`.
   Require pull requests, resolved conversations and linear history. Block
   deletions and force pushes.
4. Use zero required approvals while solo. The owner cannot approve their own PR.
   CODEOWNERS requests reviews but cannot grant or restrict merge rights.
   Reassess before granting write access or adding bypass actors.
5. Check the effective rules with `gh api repos/{owner}/{repo}/rules/branches/main`.
   Test with a disposable PR before relying on them. Confirm the required
   check appears on the PR and an unresolved thread blocks merging. Resolve
   the thread and close the test PR without merging.

## Releases

Cargo.toml workspace.package.version is authoritative. Keep Cargo.lock in sync.
Use SemVer and matching vMAJOR.MINOR.PATCH tags. Before 1.0 use minor bumps
for features or breaking changes, patches for compatible fixes. After 1.0,
breaking changes require a major bump. Use -rc.1 for release candidates.

Release via a dedicated PR. Move Unreleased notes to a dated section, check
the packaged executable on a clean Windows machine and wait for green CI.
Only the owner authorizes an annotated tag on the merged commit and a GitHub
release. Never move a published tag. Ship a patch for corrections.
