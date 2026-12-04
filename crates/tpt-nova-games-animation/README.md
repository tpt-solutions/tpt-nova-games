# tpt-nova-games-animation

Skeletal and procedural animation for games: skeletons, clips with step, linear and cubic channels,
weighted blending, keyframe events, morph targets, two-bone IK and look-at.

The crate works on plain data. Clips produce poses, poses produce skinning matrices, and everything
else (blending, IK, interpolation) is a function or a driver that the game can call or replace.

Part of [tpt-nova-games](https://github.com/tpt-solutions/tpt-nova-games). Pre-release (`0.1.0`), not
yet published to crates.io. The API may change.

## What it provides

| Area | Items |
|---|---|
| Skeleton | `Bone` (name, parent index, bind pose), `Skeleton::new` (computes inverse bind matrices), `skeleton_update_system` returning skinning matrices |
| Clips | `AnimationClip` (duration, channels, events), `AnimationChannel`, `Keyframe`, `AnimationProperty::{Translation, Rotation, Scale}`, `InterpolationMode::{Step, Linear, Cubic}` |
| Sampling | `sample_clip` produces a pose for a clip at time `t`, starting from the bind pose |
| Playback | `AnimationState` (clip index, playhead, speed, looping, weight), `animation_update_system`, `animation_event_system` |
| Blending | `AnimationController` with `BlendMode::{Linear, Additive}`, and `animation_blend_system` |
| Morph targets | `morph_blend(base, targets, weights)` |
| IK and aiming | `two_bone_ik` (analytic, 3D, with a pole vector), `look_at_rotation`, and `IkChain` with `AnalyticIkDriver` |
| Drivers | `NormalizedBlendDriver`, `AnalyticIkDriver`, `KeyframeInterpolationDriver` (swap easing without touching clip data) |
| Libraries | `ClipLibrary` with `insert`, `get` and hot-reloading `reload` |
| Plugin | `AnimationPlugin` installs the default drivers |

## Installation

```toml
[dependencies]
tpt-nova-games-animation = { git = "https://github.com/tpt-solutions/tpt-nova-games" }
```

## Example

```rust
use tpt_nova_games_animation::{
    morph_blend, sample_clip, skeleton_update_system, two_bone_ik, Skeleton,
};
use tpt_nova_games_math::Vec3;

// Sample a clip at 0.5 s, starting from the bind pose for bones it does not animate.
let pose = sample_clip(&walk_clip, 0.5, &bind_pose);

// Skinning matrices for the GPU: world * inverse bind, one per bone.
let skin = skeleton_update_system(&skeleton, &pose);

// Bend an arm so the hand reaches a target. Returns the elbow and hand positions.
let (elbow, hand) = two_bone_ik(shoulder, target, pole, upper_len, lower_len);

// Blend facial morph targets with weights.
let face = morph_blend(&base_vertices, &smile_and_blink, &[0.8, 0.2]);
```

## Design notes

- **Bones are ordered.** Parents come before children. The skeleton's world-matrix pass depends on that
  order.
- **Keyframes are sorted by time.** Sampling assumes this and does not re-sort.
- **Events fire on crossing.** `animation_event_system` reports events whose timestamps lie between the
  previous and current playhead, including across a loop wrap.
- **Blend modes.** Linear blending averages the sampled poses. Additive blending adds each clip's
  difference from the bind pose on top of the bind pose, so a "breathe" layer works on any base pose.
- **Swappable interpolation.** Changing `InterpolationMode` changes how a channel is evaluated, and a
  driver can replace the keyframe maths entirely.
- **Hot reload.** `ClipLibrary::reload` swaps a clip in place, and states refer to clips by index.

## Dependencies

- [`tpt-nova-games-math`](../tpt-nova-games-math), for vectors, quaternions, transforms and matrices.
- [`tpt-nova-games-drivers`](../tpt-nova-games-drivers), for driver hooks.

## Testing

```sh
cargo test -p tpt-nova-games-animation
```

## Changelog and licence

Release notes are in [CHANGELOG.md](CHANGELOG.md). Licensed under MIT OR Apache-2.0, at your option.
See [LICENSE-MIT](https://github.com/tpt-solutions/tpt-nova-games/blob/master/LICENSE-MIT) and
[LICENSE-APACHE](https://github.com/tpt-solutions/tpt-nova-games/blob/master/LICENSE-APACHE).
