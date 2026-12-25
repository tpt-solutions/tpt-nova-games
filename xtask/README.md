# xtask

Developer tasks for the `tpt-nova-games` workspace. This crate is not part of the library, is not
published (`publish = false`), and has no dependencies.

## Usage

```sh
cargo xtask check
```

`cargo xtask` is an alias defined in [`.cargo/config.toml`](../.cargo/config.toml). It runs
`cargo run --package xtask`, so it works on Windows, macOS and Linux without bash.

`check` runs the same gates as CI, in order:

| Gate | What it runs |
|---|---|
| `fmt` | `cargo fmt --all -- --check` |
| `clippy` | `cargo clippy --workspace --all-targets -- -D warnings` |
| `test` | `cargo test --workspace` |
| `rustdoc` | `cargo doc --workspace --no-deps`, with `RUSTDOCFLAGS=-D warnings` |
| `naming` | Every crate under `crates/` starts with `tpt-nova-games-`, and the facade is `tpt-nova-games` |
| `deny` | `cargo deny check licenses`, or skipped with a note if `cargo-deny` is not installed |

It prints a summary and exits non-zero if any gate fails. A skipped gate does not fail the run.

## Installing cargo-deny

```sh
cargo install cargo-deny
```

## Notes

- `scripts/check-naming.sh` runs the naming rule in bash for CI. `cargo xtask check` applies the same
  rule in Rust, so the two should agree. Change both if the rule changes.
- Gates run in the order above and do not stop at the first failure, so one run shows every problem.
