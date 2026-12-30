# Contributing to Hibiki

Fork the project and branch from updated main. Use a short name such as
feat/media-events or fix/idle-redraw. Open one pull request per behavior.
Discuss substantial changes first. A license is pending, so please hold external
code contributions until the owner publishes the licensing terms.

## Commits

Use English Conventional Commits, lowercase type, optional scope, imperative
subject, no trailing period. Keep the header within 72 characters.
Use feat, fix, perf, refactor, test, docs, build, ci, chore, style or revert.
Mark breaking changes with ! and describe migration in the body.

Keep each commit independently reviewable and buildable. Include its tests.
Separate formatting, dependency upgrades and unrelated refactors.
At 200 handwritten changed lines, look for a smaller coherent split.
Explain exceptions in the PR. Generated lockfiles count separately.

## Review

Run the [local checks](docs/DEVELOPMENT.md). Include reproduction steps for
fixes and measurements for performance claims. The owner merges reviewed PRs.
Prefer rebase merge to retain focused commits. Avoid combining unrelated changes
into one squash. Never rewrite shared main history.
