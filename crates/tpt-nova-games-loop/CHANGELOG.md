# Changelog

All notable changes to `tpt-nova-games-loop` are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- `LoopMode` with fixed, variable and semi-fixed stepping.
- `GameLoop` with `advance`, `advance_with` (driver-aware), pause and resume, time scale and frame limiting.
- `FrameReport` with fixed step count, variable delta and interpolation alpha.
- `Time` clock shared with systems.
- `interpolate` helper for rendering between physics states.
- `ClampTimeScaleDriver` and `LoopPlugin` for the default drivers.
- A 250 ms frame clamp that guards against the spiral of death.
