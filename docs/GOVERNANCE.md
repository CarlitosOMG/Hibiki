# Repository administration

Owner: @CarlitosOMG. These are setup instructions, not active GitHub settings.

1. Keep write access exclusive to the owner. Accept public contributions via forks.
2. In Settings > General enable rebase merging and automatic head branch deletion.
3. Once CI has run, create an active branch ruleset targeting main. Require
   pull requests, resolved conversations, linear history and the Windows Rust
   status check from GitHub Actions. Block deletions and force pushes.
4. Use zero required approvals while solo. The owner cannot approve their own PR.
   CODEOWNERS requests reviews but cannot grant or restrict merge rights.
   Reassess before granting write access or adding bypass actors.
5. Check ruleset evaluation and test with a disposable PR before relying on it.

## Releases

Cargo.toml workspace.package.version is authoritative. Keep Cargo.lock in sync.
Use SemVer and matching vMAJOR.MINOR.PATCH tags. Before 1.0 use minor bumps
for features or breaking changes, patches for compatible fixes. After 1.0,
breaking changes require a major bump. Use -rc.1 for release candidates.

Release via a dedicated PR. Move Unreleased notes to a dated section, check
the packaged executable on a clean Windows machine and wait for green CI.
Only the owner authorizes an annotated tag on the merged commit and a GitHub
release. Never move a published tag. Ship a patch for corrections.
