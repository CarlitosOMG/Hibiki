# Development on Windows

Install Visual Studio Build Tools with Desktop development with C++ and the
Windows SDK. Install stable Rust MSVC through https://rustup.rs. Reopen
PowerShell at the repository root. Verify the active toolchain is
`stable-x86_64-pc-windows-msvc` and includes rustfmt and Clippy.

~~~powershell
rustup show active-toolchain
rustup component list --installed
rustc -Vv
cargo -V
~~~

If needed, run `rustup override set stable-x86_64-pc-windows-msvc` at the
repository root and install missing components with
`rustup component add rustfmt clippy`. Run the checks:

~~~powershell
cargo fmt --all -- --check
cargo check --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo run --locked -p hibiki -- --version
cargo run --locked -p hibiki
~~~

`--version` and `-V` print Hibiki and the workspace version, then exit.
The window requires a DX12 adapter and Windows desktop composition. Place a
contrasting window behind Hibiki. Its contents should show through the client
area, while the title bar and resize border stay usable. Resize, minimize and
restore Hibiki. Check transparency again, then close it with Alt+F4.
PowerShell should report `$LASTEXITCODE` as 0.
Commit Cargo.lock with dependency changes. No Node or web build step is needed.

## Testing strategy

Keep deterministic parsing and state transitions in unit tests. Use fake
providers for session loss, missing metadata and seeks. Keep CI independent of
Spotify accounts, audio hardware and real displays. Record manual GPU checks
separately using the [performance protocol](PERFORMANCE.md).

On an interactive Windows desktop, run the opt-in lifecycle test:

~~~powershell
cargo test --locked -p hibiki --test window -- --ignored
~~~

Keep the test window on screen and unobstructed. The test finds its child by
title and process ID, then places a 32 × 32 test patch behind its client area.
It checks that the same point shows both white and black at startup, after
resize and after minimize/restore. It also checks window bounds and clean exit.
An overlapping window or display color transform can affect this pixel check.
The default suite skips this desktop-only test.
