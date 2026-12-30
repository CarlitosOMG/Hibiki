# Hibiki working agreement

## Start

Read docs/STATUS.md and the active milestone in docs/ROADMAP.md. Inspect
git status -sb and recent commits. Reconcile stale notes against the checkout.
Read relevant module instructions and docs only as needed. Preserve user edits.
Communicate with Carlos in Spanish. Prioritize implementation and concise updates.
Write code, commits and repository documentation in English.

## Implementation

Use native Rust and Cargo. Keep OS adapters separate. Do not introduce Node,
web frameworks or a WebView without owner approval. Avoid speculative crates.
Document unsafe invariants. Keep work off the render loop and measure performance.
See docs/ARCHITECTURE.md, docs/REQUIREMENTS.md and docs/PERFORMANCE.md.

## Git

For owner-requested development, make small local commits on a topic branch.
Never commit directly on main. Follow CONTRIBUTING.md. Stage only task files,
inspect the staged diff and run git diff --cached --check. Split independent
changes and include matching tests. Use the owner's configured Git identity
for their session. Never impersonate contributors or add AI attribution or
Co-authored-by trailers. Verify author, committer and full message after commit.
Do not rewrite history, push, merge, tag or publish without explicit permission.

## Finish

Run applicable checks in docs/DEVELOPMENT.md. Never claim unrun checks passed.
Update docs/STATUS.md when work changes, keeping it short. Update the roadmap
on milestone changes and add ADRs for substantial decisions. Report remaining
risks, checks, branch and next action. GitHub settings require separate verification.
