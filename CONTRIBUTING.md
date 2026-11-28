# Contributing

Thanks for helping with tpt-nova-games.

## Before you start

- Read [spec.txt](spec.txt) and [TODO.md](TODO.md). Work in TODO order, because the phases depend on
  each other (for example, camera and character rely on the drivers crate).
- Check the naming rule: every crate starts with `tpt-nova-games-`.
- Dependencies must be permissively licensed (MIT, Apache-2.0, BSD-2/3, ISC, Zlib, BSL-1.0). Run
  `cargo deny check licenses` after adding one.

## Workflow

1. Create a branch from `master`.
2. Make your change with tests. Put pure logic in the owning crate and drive it through the public API.
3. Run the checks:
   ```sh
   cargo fmt --all
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   bash scripts/check-naming.sh
   cargo deny check licenses
   ```
4. Open a pull request. Describe what changed and why. Link the TODO item it closes.

## Code guidelines

- Systems are plain functions over components. Don't hide state in globals.
- Put behaviour that games are expected to vary behind a `Driver<C>` and call it through
  `DriverRegistry::run_or`.
- Keep the simulation deterministic: no wall-clock reads and no unseeded randomness inside
  systems. Use `tpt_nova_games_math::Rng` with an explicit seed.
- Avoid `unwrap` and `expect` outside tests.

## Licensing

By contributing you agree that your contribution is licensed under MIT OR Apache-2.0, the same as
the project.
