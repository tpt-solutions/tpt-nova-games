# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Added
- Cargo workspace with the root facade `tpt-nova-games` and ten `tpt-nova-games-*` crates.
- `tpt-nova-games-math`: vectors, quaternions, transforms, matrices, colour, `Aabb`, SplitMix64 RNG.
- `tpt-nova-games-drivers`: `Driver<C>` trait, `DriverRegistry` with register, swap and run-or-fallback.
- `tpt-nova-games-loop`: fixed, variable and semi-fixed timing, pause, time scale, frame limiting.
- `tpt-nova-games-input`: keyboard, mouse, multi-gamepad, touch state; action mapping with hot reload;
  input buffering; deterministic record and replay; mouse and gamepad drivers.
- `tpt-nova-games-camera`: projection, controller modes, damped follow, collision, screen shake,
  transitions (cut, fade, blend), split-screen viewports.
- `tpt-nova-games-character`: character controller with multi-jump, ground and slope checks,
  collision response, health and damage, inventory, triggers, quest state, controller drivers.
- `tpt-nova-games-audio`: listener and sources, attenuation and panning drivers, Doppler, occlusion,
  zones, streaming reads, hot-reloadable clips.
- `tpt-nova-games-animation`: skeletons, clips with step, linear and cubic channels, linear and
  additive blending, events, morph targets, two-bone IK, look-at.
- `tpt-nova-games-ui`: element tree, anchored and flow layout, pointer and focus interaction,
  theming, declarative text format with hot reload, render-ready draw list.
- `tpt-nova-games-multiplayer`: replication policy, binary snapshots, prediction and
  reconciliation, snapshot interpolation, lag compensation, interest management, in-memory transport.
- `examples/headless_sim.rs`: fixed-step sample with a deterministic replay check.
- `vectis-domain.toml`, `schemas/*.nova.json`, `drivers/`, `docs/DRIVERS.md`.
- CI workflow, `deny.toml`, `scripts/check-naming.sh`.
- Per-crate `README.md` and `CHANGELOG.md` for all ten `tpt-nova-games-*` crates.
- Optional `nova` feature: bridge to tpt-nova's ECS (`src/nova.rs`), with the `basic_3d` example.
- Optional `nova-input` feature: keyboard and mouse state from `tpt-nova-input` (`src/nova_input.rs`).
- Optional `render` feature: UI compositing onto rendered frames (`src/render_ui.rs`), with the
  `render_3d` and `animated_3d` examples.
- Optional `text` feature: TrueType and OpenType rasterising for UI text through `fontdue`, with the
  `ui_overlay` example.
- Optional `vectis` and `vectis-build` features: texture, audio, font, animation and scene importers
  (`src/vectis.rs`), and the `vectis_build` example.
- `tpt-nova-games-audio` features `audio-out` (WASAPI and PipeWire playback, `play_tone` example) and
  `codecs` (WAV decoding, `play_wav` example).
- `examples/my-game/`: a game laid out as in spec section 7, which runs and asserts its own result.
- `mini_game` example.
- Rustdoc for every public item; `#![warn(missing_docs)]` in each crate.
- README code samples run as doctests (`readme_doctests` in `src/lib.rs`), so they stay compilable.
- README: a "Which crate do I need?" table, and CI and licence badges.
- `cargo xtask check`: a dependency-free workspace task that runs fmt, clippy, tests, rustdoc, the
  naming rule and `cargo deny` (when installed). It runs without bash. The alias is in
  `.cargo/config.toml`.
- CI: rustdoc with warnings as errors on Linux.
- Dependabot for Cargo and GitHub Actions dependencies, weekly (`.github/dependabot.yml`).
- Issue templates for bugs and feature requests (`.github/ISSUE_TEMPLATE/`). Blank issues are off.

### Changed
- `CONTRIBUTING.md` now accepts contributions through GitHub issues only.
- README: documents the optional features, the examples and the CI coverage.
- CI: checks out `tpt-nova`, `tpt-media`, `tpt-dsp` and `tpt-vectis` beside the workspace, so the
  `nova`, `codecs` and `vectis` features build in CI. Runs the `nova` tests and `basic_3d`, the
  `audio-out` tests, and a `render` compile check on Windows. The `cargo deny` job checks out the same
  siblings.
- CI: the four sibling checkouts are pinned to commit SHAs (`ref:`), so an upstream change cannot break
  this repository's builds without a deliberate update.
- Crate docs: the math crate no longer says it will be swapped for `tpt-math`. The multiplayer crate
  names its TCP transport and states that it is unauthenticated and unencrypted.
- `Cargo.lock` regenerated to include the `xtask` member and the resolved optional sibling dependencies.
- README: the Development section lists the new commands. The CI coverage text matches the workflow.

### Removed
- `SECURITY.md`.
