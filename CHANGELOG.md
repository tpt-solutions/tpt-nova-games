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
