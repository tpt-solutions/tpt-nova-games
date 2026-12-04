# Changelog

All notable changes to `tpt-nova-games-animation` are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- `Skeleton` and `Bone`, with inverse bind matrices and `skeleton_update_system` for skinning.
- `AnimationClip` and `AnimationChannel` for translation, rotation and scale.
- Step, linear and Catmull-Rom cubic interpolation, through `InterpolationMode`.
- `sample_clip` for sampling a whole pose from a clip.
- `AnimationState` and `AnimationController` with loop wrap, speed and weight.
- Linear and additive blending through `animation_blend_system`.
- Keyframe events with `animation_event_system`, including loop wrap-around.
- `morph_blend` for morph targets.
- `two_bone_ik` (analytic, 3D) and `look_at_rotation`.
- `IkChain` and `AnalyticIkDriver`, `KeyframeInterpolationDriver` and `NormalizedBlendDriver`.
- `ClipLibrary` with hot reload of clips by index.
- `AnimationPlugin` for the default drivers.
