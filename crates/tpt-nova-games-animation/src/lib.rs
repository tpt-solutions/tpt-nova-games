//! Skeletal and procedural animation: clips with step / linear / cubic channels, weighted
//! blending (linear and additive), keyframe events, morph targets, two-bone IK and look-at.

#![warn(missing_docs)]

use tpt_nova_games_drivers::{Driver, DriverContext, DriverRegistry};
use tpt_nova_games_math::{lerp, Mat4, Quat, Transform, Vec3};

use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
/// A joint in a skeleton.
pub struct Bone {
    /// Name used to find the bone.
    pub name: String,
    /// Index of the parent bone, or `None` for a root. Parents come before children.
    pub parent: Option<usize>,
    /// Bind-pose local transform.
    pub bind: Transform,
}

#[derive(Clone, Debug, PartialEq)]
/// A bone hierarchy, with the inverse bind matrices needed for skinning.
pub struct Skeleton {
    /// Bones must be ordered so parents come before children.
    pub bones: Vec<Bone>,
    /// One inverse bind matrix per bone, mapping model space to bone space.
    pub inverse_bind_matrices: Vec<Mat4>,
}

impl Skeleton {
    /// Build a skeleton and compute inverse bind matrices from the bind pose.
    pub fn new(bones: Vec<Bone>) -> Self {
        let world = world_transforms(&bones, &bind_pose(&bones));
        let inverse_bind_matrices = world.iter().map(|m| invert_affine(*m)).collect();
        Self { bones, inverse_bind_matrices }
    }
}

fn bind_pose(bones: &[Bone]) -> Vec<Transform> {
    bones.iter().map(|b| b.bind).collect()
}

/// Accumulate local poses through the hierarchy into world matrices.
fn world_transforms(bones: &[Bone], local: &[Transform]) -> Vec<Mat4> {
    let mut world: Vec<Mat4> = Vec::with_capacity(bones.len());
    for (i, b) in bones.iter().enumerate() {
        let m = local[i].to_matrix();
        let w = match b.parent {
            Some(p) if p < i => world[p] * m,
            _ => m,
        };
        world.push(w);
    }
    world
}

/// Inverse of an affine matrix (rotation / scale / translation). Assumes no shear.
fn invert_affine(m: Mat4) -> Mat4 {
    let c = m.cols;
    let (x, y, z) = ([c[0][0], c[0][1], c[0][2]], [c[1][0], c[1][1], c[1][2]], [c[2][0], c[2][1], c[2][2]]);
    let len2 = |v: [f32; 3]| v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    let (sx, sy, sz) = (len2(x).max(1e-12), len2(y).max(1e-12), len2(z).max(1e-12));
    // Inverse of M = R*S is S^-1 * R^T. Columns of R^T scaled by 1/s.
    let rt = |v: [f32; 3], s: f32| [v[0] / s, v[1] / s, v[2] / s];
    let (ix, iy, iz) = (rt(x, sx), rt(y, sy), rt(z, sz));
    let t = [c[3][0], c[3][1], c[3][2]];
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let nt = [-dot(ix, t), -dot(iy, t), -dot(iz, t)];
    Mat4 {
        cols: [
            [ix[0], iy[0], iz[0], 0.0],
            [ix[1], iy[1], iz[1], 0.0],
            [ix[2], iy[2], iz[2], 0.0],
            [nt[0], nt[1], nt[2], 1.0],
        ],
    }
}

/// Final skinning matrices: world * inverse-bind, one per bone.
pub fn skeleton_update_system(skeleton: &Skeleton, pose: &[Transform]) -> Vec<Mat4> {
    let world = world_transforms(&skeleton.bones, pose);
    world.iter().zip(&skeleton.inverse_bind_matrices).map(|(w, ib)| *w * *ib).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Which transform component a channel animates.
pub enum AnimationProperty {
    /// Position.
    Translation,
    /// Orientation, as a quaternion `[x, y, z, w]`.
    Rotation,
    /// Per-axis scale.
    Scale,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// How values are computed between keyframes.
pub enum InterpolationMode {
    /// Hold each value until the next keyframe.
    Step,
    /// Interpolate linearly between neighbouring keyframes.
    Linear,
    /// Catmull-Rom spline through neighbouring keyframes.
    Cubic,
}

/// A keyframe value. For translation / scale use `[x, y, z, _]`; for rotation use `[x, y, z, w]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Keyframe {
    /// Time in seconds.
    pub time: f32,
    /// Value: `[x, y, z, _]` for translation or scale, `[x, y, z, w]` for rotation.
    pub value: [f32; 4],
}

#[derive(Clone, Debug, PartialEq)]
/// One animated property of one bone.
pub struct AnimationChannel {
    /// Index into the skeleton's bones.
    pub bone_index: u32,
    /// The property that is animated.
    pub property: AnimationProperty,
    /// Keyframes, sorted by time.
    pub keyframes: Vec<Keyframe>,
    /// How to interpolate between keyframes.
    pub interpolation: InterpolationMode,
}

#[derive(Clone, Debug, PartialEq)]
/// A named moment in a clip, such as a footstep.
pub struct AnimationEvent {
    /// Time in seconds.
    pub time: f32,
    /// Event name delivered to the game.
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
/// A set of channels that together animate a pose over time.
pub struct AnimationClip {
    /// Length in seconds.
    pub duration: f32,
    /// The animated properties.
    pub channels: Vec<AnimationChannel>,
    /// Named events, sorted by time.
    pub events: Vec<AnimationEvent>,
}

impl AnimationChannel {
    /// Sample this channel at time `t` (seconds).
    pub fn sample(&self, t: f32) -> [f32; 4] {
        let k = &self.keyframes;
        match k.len() {
            0 => [0.0, 0.0, 0.0, 1.0],
            1 => k[0].value,
            _ => {
                if t <= k[0].time {
                    return k[0].value;
                }
                let last = k.len() - 1;
                if t >= k[last].time {
                    return k[last].value;
                }
                let i = k.partition_point(|kf| kf.time <= t).max(1) - 1;
                let (a, b) = (k[i], k[i + 1]);
                let span = (b.time - a.time).max(f32::EPSILON);
                let u = (t - a.time) / span;
                match self.interpolation {
                    InterpolationMode::Step => a.value,
                    InterpolationMode::Linear => lerp_vec4(a.value, b.value, u),
                    InterpolationMode::Cubic => {
                        let p0 = k[i.saturating_sub(1)].value;
                        let p3 = k[(i + 2).min(last)].value;
                        catmull_rom(p0, a.value, b.value, p3, u)
                    }
                }
            }
        }
    }
}

fn lerp_vec4(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t), lerp(a[3], b[3], t)]
}

fn catmull_rom(p0: [f32; 4], p1: [f32; 4], p2: [f32; 4], p3: [f32; 4], t: f32) -> [f32; 4] {
    let t2 = t * t;
    let t3 = t2 * t;
    let mut out = [0.0; 4];
    for i in 0..4 {
        out[i] = 0.5
            * ((2.0 * p1[i])
                + (-p0[i] + p2[i]) * t
                + (2.0 * p0[i] - 5.0 * p1[i] + 4.0 * p2[i] - p3[i]) * t2
                + (-p0[i] + 3.0 * p1[i] - 3.0 * p2[i] + p3[i]) * t3);
    }
    out
}

/// Playback of one clip on a controller.
#[derive(Clone, Debug, PartialEq)]
pub struct AnimationState {
    /// Index of the clip to play.
    pub clip: usize,
    /// Current playhead, in seconds.
    pub time: f32,
    /// Playback speed multiplier.
    pub speed: f32,
    /// Whether playback wraps at the end.
    pub looping: bool,
    /// Blend weight. Normalised across states before blending.
    pub weight: f32,
}

impl AnimationState {
    /// Play `clip` from the start, at normal speed, at full weight and looping.
    pub fn new(clip: usize) -> Self {
        Self { clip, time: 0.0, speed: 1.0, looping: true, weight: 1.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// How several states combine into one pose.
pub enum BlendMode {
    /// Weighted average of the sampled poses.
    Linear,
    /// Adds each clip's delta from the bind pose on top of the bind pose.
    Additive,
}

#[derive(Clone, Debug, PartialEq)]
/// Plays several clips at once and blends them.
pub struct AnimationController {
    /// The states to blend.
    pub states: Vec<AnimationState>,
    /// How the states combine.
    pub blend_mode: BlendMode,
}

impl AnimationController {
    /// A controller with no states, using `blend_mode`.
    pub fn new(blend_mode: BlendMode) -> Self {
        Self { states: Vec::new(), blend_mode }
    }
}

/// Advance a state's time. Returns `(previous_time, new_time)` in clip time, handling loop wrap.
pub fn animation_update_system(state: &mut AnimationState, clip_duration: f32, dt: Duration) -> (f32, f32) {
    let prev = state.time;
    if clip_duration <= 0.0 {
        return (prev, prev);
    }
    let mut t = state.time + dt.as_secs_f32() * state.speed;
    if state.looping {
        t = t.rem_euclid(clip_duration);
    } else {
        t = t.clamp(0.0, clip_duration);
    }
    state.time = t;
    (prev, t)
}

/// Events whose timestamps were crossed between `prev` and `now` (including wrap-around when looping).
pub fn animation_event_system(clip: &AnimationClip, prev: f32, now: f32, looping: bool) -> Vec<String> {
    let mut fired = Vec::new();
    let mut hit = |range_lo: f32, range_hi: f32| {
        for e in &clip.events {
            if e.time > range_lo && e.time <= range_hi {
                fired.push(e.name.clone());
            }
        }
    };
    if now >= prev {
        hit(prev, now);
    } else if looping {
        hit(prev, clip.duration);
        hit(-f32::EPSILON, now);
    }
    fired
}

/// Sample every state in the controller and blend them into one pose.
/// `clips[state.clip]` must exist; missing clips are skipped.
pub fn animation_blend_system(
    registry: &DriverRegistry,
    ctx: &DriverContext,
    controller: &mut AnimationController,
    clips: &[AnimationClip],
    skeleton: &Skeleton,
) -> Vec<Transform> {
    registry.run_or(ctx, controller, Duration::ZERO, |c, _| normalize_weights(c));
    let bind = bind_pose(&skeleton.bones);
    let mut out = bind.clone();
    let mut accum_weight = vec![0.0f32; bind.len()];

    for state in &controller.states {
        let Some(clip) = clips.get(state.clip) else { continue };
        let pose = sample_clip(clip, state.time, &bind);
        for (i, (sampled, base)) in pose.iter().zip(&bind).enumerate() {
            match controller.blend_mode {
                BlendMode::Linear => {
                    let w = state.weight;
                    let acc = accum_weight[i];
                    if acc == 0.0 {
                        out[i] = *sampled;
                    } else {
                        let t = w / (acc + w);
                        out[i] = out[i].lerp(*sampled, t);
                    }
                    accum_weight[i] += w;
                }
                BlendMode::Additive => {
                    let delta_t = sampled.translation - base.translation;
                    let delta_r = sampled.rotation * base.rotation.conjugate();
                    let delta_s = sampled.scale - base.scale;
                    let w = state.weight;
                    out[i].translation += delta_t * w;
                    out[i].rotation = Quat::IDENTITY.nlerp(delta_r, w) * out[i].rotation;
                    out[i].scale += delta_s * w;
                }
            }
        }
    }
    out
}

fn normalize_weights(c: &mut AnimationController) {
    let total: f32 = c.states.iter().map(|s| s.weight.max(0.0)).sum();
    if total > 0.0 {
        for s in &mut c.states {
            s.weight = s.weight.max(0.0) / total;
        }
    }
}

/// Sample a clip at time `t`, starting from `bind` for bones the clip does not animate.
pub fn sample_clip(clip: &AnimationClip, t: f32, bind: &[Transform]) -> Vec<Transform> {
    let mut pose = bind.to_vec();
    for ch in &clip.channels {
        let Some(slot) = pose.get_mut(ch.bone_index as usize) else { continue };
        let v = ch.sample(t);
        match ch.property {
            AnimationProperty::Translation => slot.translation = Vec3::new(v[0], v[1], v[2]),
            AnimationProperty::Rotation => slot.rotation = Quat::new(v[0], v[1], v[2], v[3]).normalize(),
            AnimationProperty::Scale => slot.scale = Vec3::new(v[0], v[1], v[2]),
        }
    }
    pose
}

/// Morph targets: blend per-vertex offsets from a base mesh. Each target is a full vertex list
/// with the same length as `base`.
pub fn morph_blend(base: &[Vec3], targets: &[Vec<Vec3>], weights: &[f32]) -> Vec<Vec3> {
    let mut out = base.to_vec();
    for (target, w) in targets.iter().zip(weights) {
        if *w == 0.0 {
            continue;
        }
        for ((o, b), t) in out.iter_mut().zip(base).zip(target) {
            *o += (*t - *b) * *w;
        }
    }
    out
}

/// Analytic two-bone IK in 3D. Returns `(mid, end)` joint positions.
/// `pole` picks which side the middle joint bends toward.
pub fn two_bone_ik(root: Vec3, target: Vec3, pole: Vec3, len_a: f32, len_b: f32) -> (Vec3, Vec3) {
    let to = target - root;
    let raw = to.length();
    let reach_min = (len_a - len_b).abs() + 1e-4;
    let reach_max = len_a + len_b - 1e-4;
    let d = raw.clamp(reach_min, reach_max);
    let dir = if raw > 1e-6 { to * (1.0 / raw) } else { Vec3::Y };
    let cos_a = ((len_a * len_a + d * d - len_b * len_b) / (2.0 * len_a * d)).clamp(-1.0, 1.0);
    let sin_a = (1.0 - cos_a * cos_a).sqrt();

    let towards_pole = pole - root;
    let mut perp = towards_pole - dir * towards_pole.dot(dir);
    if perp.length_squared() < 1e-8 {
        perp = dir.cross(Vec3::X);
        if perp.length_squared() < 1e-8 {
            perp = dir.cross(Vec3::Z);
        }
    }
    let perp = perp.normalize_or_zero();
    let mid = root + dir * (len_a * cos_a) + perp * (len_a * sin_a);
    let end = root + dir * d;
    (mid, end)
}

/// Rotation that points a bone's forward (`-Z`) at `target` from `from`, with `up` as a hint.
pub fn look_at_rotation(from: Vec3, target: Vec3) -> Quat {
    Quat::from_to(-Vec3::Z, target - from)
}

/// Hot-swappable blend logic is `Driver<AnimationController>` (see [`animation_blend_system`]).
pub struct NormalizedBlendDriver;

impl Driver<AnimationController> for NormalizedBlendDriver {
    fn name(&self) -> &'static str {
        "normalized-blend"
    }
    fn update(&self, _ctx: &DriverContext, c: &mut AnimationController, _dt: Duration) {
        normalize_weights(c);
    }
}

/// IK solver as a driver: `Driver<IkChain>` owns the chain state and solves it on update.
#[derive(Clone, Debug, PartialEq)]
pub struct IkChain {
    /// Root of the chain, such as a shoulder or hip.
    pub root: Vec3,
    /// Where the end of the chain should reach.
    pub target: Vec3,
    /// A point that sets which way the middle joint bends.
    pub pole: Vec3,
    /// Length of the first bone.
    pub len_a: f32,
    /// Length of the second bone.
    pub len_b: f32,
    /// Output: joint positions after solving.
    pub mid: Vec3,
    /// Output: where the end of the chain ends up.
    pub end: Vec3,
}

/// Solves a two-bone IK chain analytically.
pub struct AnalyticIkDriver;

impl Driver<IkChain> for AnalyticIkDriver {
    fn name(&self) -> &'static str {
        "analytic-two-bone"
    }
    fn update(&self, _ctx: &DriverContext, c: &mut IkChain, _dt: Duration) {
        let (mid, end) = two_bone_ik(c.root, c.target, c.pole, c.len_a, c.len_b);
        c.mid = mid;
        c.end = end;
    }
}

/// Keyframe interpolation as a driver: swap in a different easing without touching clip data.
pub struct InterpolationDriver;

/// Input and output for an interpolation driver: sample `a`..`b` at `u` in [0, 1].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelSample {
    /// Value at the first keyframe.
    pub a: [f32; 4],
    /// Value at the second keyframe.
    pub b: [f32; 4],
    /// Fraction between the keyframes, in [0, 1].
    pub u: f32,
    /// Interpolated value, written by the driver.
    pub out: [f32; 4],
}

impl Driver<ChannelSample> for InterpolationDriver {
    fn name(&self) -> &'static str {
        "linear-sample"
    }
    fn update(&self, _ctx: &DriverContext, s: &mut ChannelSample, _dt: Duration) {
        s.out = lerp_vec4(s.a, s.b, s.u.clamp(0.0, 1.0));
    }
}

/// Library of clips that can be replaced at runtime. States refer to clips by index.
#[derive(Clone, Debug, Default)]
pub struct ClipLibrary {
    clips: Vec<AnimationClip>,
}

impl ClipLibrary {
    /// Add a clip and return its index.
    pub fn insert(&mut self, clip: AnimationClip) -> usize {
        self.clips.push(clip);
        self.clips.len() - 1
    }

    /// The clip at `index`, if any.
    pub fn get(&self, index: usize) -> Option<&AnimationClip> {
        self.clips.get(index)
    }

    /// Hot reload: swap the clip at `index`. Returns `false` if there is no such clip.
    pub fn reload(&mut self, index: usize, clip: AnimationClip) -> bool {
        match self.clips.get_mut(index) {
            Some(slot) => {
                *slot = clip;
                true
            }
            None => false,
        }
    }
}

/// Bracketing keys and the fraction between them, for keyframe interpolation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyframeSample {
    /// Interpolation mode to apply.
    pub mode: InterpolationMode,
    /// Key before the first, used by cubic interpolation.
    pub p0: [f32; 4],
    /// Value at the first bracketing keyframe.
    pub a: [f32; 4],
    /// Value at the second bracketing keyframe.
    pub b: [f32; 4],
    /// Key after the second, used by cubic interpolation.
    pub p3: [f32; 4],
    /// Fraction between `a` and `b`, in [0, 1].
    pub u: f32,
    /// Interpolated value, written by the driver.
    pub out: [f32; 4],
}

fn interpolate_keyframes(
    mode: InterpolationMode,
    p0: [f32; 4],
    a: [f32; 4],
    b: [f32; 4],
    p3: [f32; 4],
    u: f32,
) -> [f32; 4] {
    match mode {
        InterpolationMode::Step => a,
        InterpolationMode::Linear => lerp_vec4(a, b, u),
        InterpolationMode::Cubic => catmull_rom(p0, a, b, p3, u),
    }
}

/// Default keyframe interpolation: step, linear, or Catmull-Rom cubic.
pub struct KeyframeInterpolationDriver;

impl Driver<KeyframeSample> for KeyframeInterpolationDriver {
    fn name(&self) -> &'static str {
        "keyframe-default"
    }
    fn update(&self, _ctx: &DriverContext, s: &mut KeyframeSample, _dt: Duration) {
        s.out = interpolate_keyframes(s.mode, s.p0, s.a, s.b, s.p3, s.u.clamp(0.0, 1.0));
    }
}

impl AnimationChannel {
    /// Bracketing keys around `t`, or `None` outside the key range or with fewer than two keys.
    pub fn bracket(&self, t: f32) -> Option<KeyframeSample> {
        let k = &self.keyframes;
        let last = k.len().checked_sub(1)?;
        if last < 1 || t < k[0].time || t >= k[last].time {
            return None;
        }
        let i = k.partition_point(|kf| kf.time <= t).max(1) - 1;
        let (a, b) = (k[i], k[i + 1]);
        let span = (b.time - a.time).max(f32::EPSILON);
        Some(KeyframeSample {
            mode: self.interpolation,
            p0: k[i.saturating_sub(1)].value,
            a: a.value,
            b: b.value,
            p3: k[(i + 2).min(last)].value,
            u: (t - a.time) / span,
            out: [0.0; 4],
        })
    }
}

/// Sample one channel through the registered keyframe driver. Falls back to
/// [`AnimationChannel::sample`] outside the key range.
pub fn animation_sample_channel(
    registry: &DriverRegistry,
    ctx: &DriverContext,
    channel: &AnimationChannel,
    t: f32,
) -> [f32; 4] {
    match channel.bracket(t) {
        Some(mut s) => {
            registry.run_or(ctx, &mut s, Duration::ZERO, |s, dt| {
                KeyframeInterpolationDriver.update(&DriverContext::new(), s, dt)
            });
            s.out
        }
        None => channel.sample(t),
    }
}

/// Installs the animation's default drivers: blend normalisation, analytic IK and keyframe interpolation.
pub struct AnimationPlugin;

impl tpt_nova_games_drivers::Plugin for AnimationPlugin {
    fn name(&self) -> &'static str {
        "animation"
    }
    fn build(&self, registry: &mut DriverRegistry) -> Result<(), tpt_nova_games_drivers::DriverError> {
        registry.register::<AnimationController>(NormalizedBlendDriver)?;
        registry.register::<IkChain>(AnalyticIkDriver)?;
        registry.register::<KeyframeSample>(KeyframeInterpolationDriver)
    }
}

#[cfg(test)]
mod plugin_tests {
    use super::*;
    use tpt_nova_games_drivers::{DriverRegistry, Plugin};

    #[test]
    fn library_hot_reloads_and_plugin_sampling_matches_linear() {
        let empty = |d| AnimationClip { duration: d, channels: vec![], events: vec![] };
        let mut lib = ClipLibrary::default();
        let idx = lib.insert(empty(1.0));
        assert!(lib.reload(idx, empty(2.0)));
        assert!(!lib.reload(idx + 5, empty(2.0)));
        assert_eq!(lib.get(idx).unwrap().duration, 2.0);

        let ch = AnimationChannel {
            bone_index: 0,
            property: AnimationProperty::Translation,
            keyframes: vec![
                Keyframe { time: 0.0, value: [0.0; 4] },
                Keyframe { time: 1.0, value: [10.0; 4] },
            ],
            interpolation: InterpolationMode::Linear,
        };
        let mut reg = DriverRegistry::new();
        AnimationPlugin.build(&mut reg).unwrap();
        let v = animation_sample_channel(&reg, &DriverContext::new(), &ch, 0.25);
        assert!((v[0] - 2.5).abs() < 1e-5);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kf(time: f32, v: f32) -> Keyframe {
        Keyframe { time, value: [v, 0.0, 0.0, 0.0] }
    }

    #[test]
    fn linear_and_step_sampling() {
        let ch = AnimationChannel {
            bone_index: 0,
            property: AnimationProperty::Translation,
            keyframes: vec![kf(0.0, 0.0), kf(1.0, 10.0)],
            interpolation: InterpolationMode::Linear,
        };
        assert!((ch.sample(0.25)[0] - 2.5).abs() < 1e-5);
        let step = AnimationChannel { interpolation: InterpolationMode::Step, ..ch.clone() };
        assert_eq!(step.sample(0.99)[0], 0.0);
    }

    #[test]
    fn cubic_passes_through_keyframes() {
        let ch = AnimationChannel {
            bone_index: 0,
            property: AnimationProperty::Scale,
            keyframes: vec![kf(0.0, 0.0), kf(1.0, 1.0), kf(2.0, 4.0), kf(3.0, 9.0)],
            interpolation: InterpolationMode::Cubic,
        };
        assert!((ch.sample(1.0)[0] - 1.0).abs() < 1e-5);
        assert!((ch.sample(2.0)[0] - 4.0).abs() < 1e-5);
    }

    #[test]
    fn update_loops_and_clamps() {
        let mut s = AnimationState::new(0);
        let (_, t) = animation_update_system(&mut s, 1.0, Duration::from_millis(1500));
        assert!((t - 0.5).abs() < 1e-4);
        s.looping = false;
        let (_, t) = animation_update_system(&mut s, 1.0, Duration::from_secs(5));
        assert_eq!(t, 1.0);
    }

    #[test]
    fn events_fire_once_across_loop_boundary() {
        let clip = AnimationClip {
            duration: 1.0,
            channels: vec![],
            events: vec![
                AnimationEvent { time: 0.1, name: "footstep".into() },
                AnimationEvent { time: 0.9, name: "land".into() },
            ],
        };
        assert_eq!(animation_event_system(&clip, 0.05, 0.2, true), vec!["footstep".to_string()]);
        assert_eq!(
            animation_event_system(&clip, 0.8, 0.2, true),
            vec!["land".to_string(), "footstep".to_string()]
        );
        assert!(animation_event_system(&clip, 0.2, 0.3, true).is_empty());
    }

    fn two_bone_skeleton() -> Skeleton {
        Skeleton::new(vec![
            Bone { name: "root".into(), parent: None, bind: Transform::default() },
            Bone {
                name: "child".into(),
                parent: Some(0),
                bind: Transform::from_translation(Vec3::new(0.0, 1.0, 0.0)),
            },
        ])
    }

    #[test]
    fn bind_pose_skinning_is_identity() {
        let sk = two_bone_skeleton();
        let mats = skeleton_update_system(&sk, &bind_pose(&sk.bones));
        for m in mats {
            for (c, col) in m.cols.iter().enumerate() {
                for (r, v) in col.iter().enumerate() {
                    let want = if c == r { 1.0 } else { 0.0 };
                    assert!((v - want).abs() < 1e-4, "{m:?}");
                }
            }
        }
    }

    #[test]
    fn additive_blend_adds_delta_from_bind() {
        let sk = two_bone_skeleton();
        let clip = AnimationClip {
            duration: 1.0,
            channels: vec![AnimationChannel {
                bone_index: 0,
                property: AnimationProperty::Translation,
                keyframes: vec![Keyframe { time: 0.0, value: [1.0, 0.0, 0.0, 0.0] }],
                interpolation: InterpolationMode::Step,
            }],
            events: vec![],
        };
        let mut ctrl = AnimationController::new(BlendMode::Additive);
        ctrl.states.push(AnimationState { weight: 1.0, ..AnimationState::new(0) });
        let pose =
            animation_blend_system(&DriverRegistry::new(), &DriverContext::new(), &mut ctrl, &[clip], &sk);
        assert!((pose[0].translation.x - 1.0).abs() < 1e-5);
        assert!((pose[1].translation.y - 1.0).abs() < 1e-5);
    }

    #[test]
    fn linear_blend_averages_two_clips() {
        let sk = two_bone_skeleton();
        let make = |x: f32| AnimationClip {
            duration: 1.0,
            channels: vec![AnimationChannel {
                bone_index: 0,
                property: AnimationProperty::Translation,
                keyframes: vec![Keyframe { time: 0.0, value: [x, 0.0, 0.0, 0.0] }],
                interpolation: InterpolationMode::Step,
            }],
            events: vec![],
        };
        let mut ctrl = AnimationController::new(BlendMode::Linear);
        ctrl.states.push(AnimationState { weight: 1.0, ..AnimationState::new(0) });
        ctrl.states.push(AnimationState { weight: 1.0, ..AnimationState::new(1) });
        let pose = animation_blend_system(
            &DriverRegistry::new(),
            &DriverContext::new(),
            &mut ctrl,
            &[make(0.0), make(4.0)],
            &sk,
        );
        assert!((pose[0].translation.x - 2.0).abs() < 1e-4);
    }

    #[test]
    fn morph_targets_blend_offsets() {
        let base = vec![Vec3::ZERO, Vec3::X];
        let target = vec![Vec3::Y, Vec3::new(1.0, 1.0, 0.0)];
        let out = morph_blend(&base, &[target], &[0.5]);
        assert_eq!(out[0], Vec3::new(0.0, 0.5, 0.0));
        assert_eq!(out[1], Vec3::new(1.0, 0.5, 0.0));
    }

    #[test]
    fn two_bone_ik_reaches_target_when_in_range() {
        let root = Vec3::ZERO;
        let target = Vec3::new(1.0, 1.0, 0.0);
        let (mid, end) = two_bone_ik(root, target, Vec3::new(0.0, 0.0, 1.0), 1.0, 1.0);
        assert!(end.distance(target) < 1e-3);
        assert!((mid.distance(root) - 1.0).abs() < 1e-3);
        assert!((mid.distance(end) - 1.0).abs() < 1e-3);
    }

    #[test]
    fn ik_driver_is_swappable_output_struct() {
        let mut c = IkChain {
            root: Vec3::ZERO,
            target: Vec3::new(0.0, 5.0, 0.0),
            pole: Vec3::Z,
            len_a: 1.0,
            len_b: 1.0,
            mid: Vec3::ZERO,
            end: Vec3::ZERO,
        };
        AnalyticIkDriver.update(&DriverContext::new(), &mut c, Duration::ZERO);
        assert!((c.end.y - 2.0).abs() < 1e-3, "target beyond reach clamps to full extension");
    }
}
