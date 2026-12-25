# Changelog

All notable changes to `tpt-nova-games-math` are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- `Vec2` and `Vec3` with dot, length, normalisation, lerp and scaled-add operations. `Vec3` also has
  cross product and distance.
- `Quat` with axis-angle and shortest-arc construction, conjugate, normalised and linear
  interpolation, and vector rotation.
- `Mat4` with right-handed perspective and orthographic projections, look-at, and point transform.
- `Transform` (translation, rotation, scale) with forward, right and up axes, interpolation and
  conversion to a matrix.
- `Color` with RGBA construction, interpolation and the `WHITE`, `BLACK` and `TRANSPARENT` constants.
- `Aabb` with construction from centre and half extents, and point containment.
- `Rng`, a deterministic SplitMix64 generator with integer and float output.
- Scalar helpers `lerp`, `clamp01` and `smoothstep`.

### Changed
- Crate docs no longer say the crate will be swapped for `tpt-math`. The decision to keep it local
  is recorded in TODO.md.
