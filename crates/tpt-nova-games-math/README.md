# tpt-nova-games-math

Dependency-free math, colour and random-number primitives shared by the `tpt-nova-games-*` crates.

This crate is deliberately small. It covers the handful of types that every game system needs and
nothing more: no SIMD, no generics over scalar types, and no external crates. Everything uses `f32`.

Part of [tpt-nova-games](https://github.com/tpt-solutions/tpt-nova-games). The crate is pre-release
(`0.1.0`) and not yet published to crates.io, so the API may still change.

## What it provides

| Area | Items |
|---|---|
| Scalar helpers | `lerp`, `clamp01`, `smoothstep` |
| Vectors | `Vec2`, `Vec3`: `dot`, `cross`, `length`, `distance`, `normalize_or_zero`, `lerp`, `add_scaled` |
| Rotations | `Quat`: `from_axis_angle`, `from_to`, `dot`, `normalize`, `conjugate`, `nlerp`, `rotate` |
| Matrices | `Mat4`: `IDENTITY`, `perspective_rh`, `orthographic_rh`, `look_at_rh`, `transform_point` |
| Poses | `Transform`: `from_translation`, `lerp`, `forward`, `right`, `up`, `to_matrix` |
| Colour | `Color`: `rgba`, `lerp`, and the `WHITE`, `BLACK`, `TRANSPARENT` constants |
| Bounds | `Aabb`: `from_center_half_extents`, `contains` |
| Randomness | `Rng`: a SplitMix64 generator with `new`, `next_u64`, `next_f32`, `range_f32` |

## Installation

Until the crate is published, depend on it through git or a path:

```toml
[dependencies]
tpt-nova-games-math = { git = "https://github.com/tpt-solutions/tpt-nova-games" }
```

## Example

```rust
use std::f32::consts::FRAC_PI_2;
use tpt_nova_games_math::{Quat, Rng, Vec3};

// Deterministic: the same seed always produces the same sequence.
let mut rng = Rng::new(42);
let jitter = rng.range_f32(-0.1, 0.1);

// Rotate the +X axis a quarter turn around +Y.
let turn = Quat::from_axis_angle(Vec3::Y, FRAC_PI_2);
let facing = turn.rotate(Vec3::X).normalize_or_zero();
```

## Design notes

- **Right-handed coordinates.** Matrix helpers follow the `_rh` convention (`perspective_rh`,
  `orthographic_rh`, `look_at_rh`).
- **Deterministic RNG.** `Rng` is a SplitMix64 generator. Given the same seed it produces the same
  stream on every platform, which the replay and networking code relies on.
- **Kept local on purpose.** The crate does not depend on a shared math crate such as `tpt-math`. The
  decision and its reasons are recorded in the repository's
  [TODO.md](https://github.com/tpt-solutions/tpt-nova-games/blob/master/TODO.md).

## Dependencies

None outside the standard library. Other `tpt-nova-games-*` crates depend on this one, so it sits at
the bottom of the dependency graph.

## Testing

```sh
cargo test -p tpt-nova-games-math
```

## Changelog and licence

Release notes are in [CHANGELOG.md](CHANGELOG.md). Licensed under MIT OR Apache-2.0, at your option.
See [LICENSE-MIT](https://github.com/tpt-solutions/tpt-nova-games/blob/master/LICENSE-MIT) and
[LICENSE-APACHE](https://github.com/tpt-solutions/tpt-nova-games/blob/master/LICENSE-APACHE).
