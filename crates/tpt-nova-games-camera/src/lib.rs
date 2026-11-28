//! Camera components and systems: projection, controller modes with damping, collision
//! avoidance, screen shake, transitions and split-screen viewports.

#![warn(missing_docs)]

use std::time::Duration;

use tpt_nova_games_drivers::{Driver, DriverContext, DriverRegistry};
use tpt_nova_games_math::{smoothstep, Color, Mat4, Rng, Transform, Vec2, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
/// How the camera maps view space to the screen.
pub enum Projection {
    /// Perspective projection with a vertical field of view.
    Perspective {
        /// Vertical field of view, in radians.
        fov: f32,
        /// Width over height.
        aspect: f32,
        /// Near clip distance.
        near: f32,
        /// Far clip distance.
        far: f32,
    },
    /// Orthographic projection over a clip box.
    Orthographic {
        /// Left edge of the clip box.
        left: f32,
        /// Right edge of the clip box.
        right: f32,
        /// Bottom edge of the clip box.
        bottom: f32,
        /// Top edge of the clip box.
        top: f32,
        /// Near clip distance.
        near: f32,
        /// Far clip distance.
        far: f32,
    },
}

impl Projection {
    /// The projection matrix for this projection.
    pub fn matrix(&self) -> Mat4 {
        match *self {
            Projection::Perspective { fov, aspect, near, far } => {
                Mat4::perspective_rh(fov, aspect, near, far)
            }
            Projection::Orthographic { left, right, bottom, top, near, far } => {
                Mat4::orthographic_rh(left, right, bottom, top, near, far)
            }
        }
    }
}

/// Normalised viewport rectangle in [0, 1] of the render target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    /// Left edge, as a fraction of the target width.
    pub x: f32,
    /// Top edge, as a fraction of the target height.
    pub y: f32,
    /// Width, as a fraction of the target width.
    pub w: f32,
    /// Height, as a fraction of the target height.
    pub h: f32,
}

impl Viewport {
    /// The whole render target.
    pub const FULL: Self = Self { x: 0.0, y: 0.0, w: 1.0, h: 1.0 };

    /// Pixel rectangle `(x, y, w, h)` inside a target of `target_w` x `target_h` pixels.
    pub fn to_pixels(&self, target_w: u32, target_h: u32) -> (u32, u32, u32, u32) {
        let tw = target_w as f32;
        let th = target_h as f32;
        (
            (self.x * tw).round() as u32,
            (self.y * th).round() as u32,
            (self.w * tw).round().max(1.0) as u32,
            (self.h * th).round().max(1.0) as u32,
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
/// A camera: projection, pose, viewport and the cached view-projection matrix.
pub struct Camera {
    /// How the scene is projected.
    pub projection: Projection,
    /// Position and orientation.
    pub transform: Transform,
    /// Part of the render target this camera draws into.
    pub viewport: Viewport,
    /// Colour the viewport is cleared to.
    pub clear_color: Color,
    /// Inactive cameras are skipped.
    pub active: bool,
    /// Cached view-projection, refreshed by [`camera_projection_system`].
    pub view_projection: Mat4,
}

impl Camera {
    /// A camera with this projection at the origin, full viewport and black clear colour.
    pub fn new(projection: Projection) -> Self {
        Self {
            projection,
            transform: Transform::default(),
            viewport: Viewport::FULL,
            clear_color: Color::BLACK,
            active: true,
            view_projection: Mat4::IDENTITY,
        }
    }

    /// Direction the camera looks.
    pub fn forward(&self) -> Vec3 {
        self.transform.forward()
    }

    /// Direction to the camera's right.
    pub fn right(&self) -> Vec3 {
        self.transform.right()
    }

    /// Point the camera at `target` from its current position (shortest-arc rotation).
    pub fn look_at(&mut self, target: Vec3) {
        self.transform = look_transform(self.transform, target);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// How a camera follows its target.
pub enum CameraMode {
    /// Not driven by the target; the transform is left alone.
    Free,
    /// Trail the target at `offset`, with damping.
    Follow,
    /// Circle the target at a distance given by `offset`, using `yaw` and `pitch`.
    Orbit,
    /// Sit at `offset` from the target, looking along `yaw` and `pitch`.
    FirstPerson,
    /// Sit behind the target, rotated by `yaw`, looking at it.
    ThirdPerson,
    /// Look straight down from above the target.
    TopDown,
    /// Look along -Z at the target from the side, keeping its x and y.
    SideScroller,
}

/// Drives a camera from a target position.
#[derive(Clone, Debug, PartialEq)]
pub struct CameraController {
    /// How the camera follows the target.
    pub mode: CameraMode,
    /// Offset from the target (meaning depends on mode; for Orbit the length is the distance).
    pub offset: Vec3,
    /// Damping rate per second. `0` snaps instantly; higher follows tighter.
    pub smoothing: f32,
    /// Yaw / pitch in radians for Orbit, FirstPerson and ThirdPerson.
    pub yaw: f32,
    /// Pitch in radians, for `Orbit` and `FirstPerson`.
    pub pitch: f32,
}

impl CameraController {
    /// A controller in `mode`, with a default offset and smoothing of 8 per second.
    pub fn new(mode: CameraMode) -> Self {
        Self { mode, offset: Vec3::new(0.0, 2.0, 6.0), smoothing: 8.0, yaw: 0.0, pitch: 0.0 }
    }

    /// Desired pose for this mode given the target position.
    pub fn desired(&self, target: Vec3) -> Transform {
        use tpt_nova_games_math::Quat;
        let orbit_rot = Quat::from_axis_angle(Vec3::Y, self.yaw) * Quat::from_axis_angle(Vec3::X, self.pitch);
        match self.mode {
            CameraMode::Free => Transform::default(),
            CameraMode::Follow => look_transform(Transform::from_translation(target + self.offset), target),
            CameraMode::Orbit => {
                let dist = self.offset.length().max(0.01);
                let back = orbit_rot.rotate(Vec3::Z) * dist;
                Transform { translation: target + back, rotation: orbit_rot, ..Transform::default() }
            }
            CameraMode::FirstPerson => Transform {
                translation: target + self.offset,
                rotation: Quat::from_axis_angle(Vec3::Y, self.yaw)
                    * Quat::from_axis_angle(Vec3::X, self.pitch),
                ..Transform::default()
            },
            CameraMode::ThirdPerson => {
                let yaw_rot = Quat::from_axis_angle(Vec3::Y, self.yaw);
                let eye = target + yaw_rot.rotate(self.offset);
                look_transform(
                    Transform { translation: eye, rotation: yaw_rot, ..Transform::default() },
                    target,
                )
            }
            CameraMode::TopDown => Transform {
                translation: target + Vec3::new(0.0, self.offset.y.max(1.0), 0.0),
                rotation: Quat::from_axis_angle(Vec3::X, -std::f32::consts::FRAC_PI_2),
                ..Transform::default()
            },
            CameraMode::SideScroller => Transform {
                translation: Vec3::new(target.x, target.y + self.offset.y, target.z + self.offset.z),
                ..Transform::default()
            },
        }
    }
}

/// Rotate `t` so its `-Z` axis points at `target` from its current translation.
fn look_transform(mut t: Transform, target: Vec3) -> Transform {
    t.rotation = tpt_nova_games_math::Quat::from_to(-Vec3::Z, target - t.translation);
    t
}

/// Built-in controller update: moves the camera toward the desired pose with frame-rate
/// independent exponential damping (`1 - e^(-rate * dt)`).
pub fn camera_default_follow(controller: &CameraController, camera: &mut Camera, target: Vec3, dt: Duration) {
    let desired = controller.desired(target);
    if controller.mode == CameraMode::Free {
        return;
    }
    let k = if controller.smoothing <= 0.0 {
        1.0
    } else {
        1.0 - (-controller.smoothing * dt.as_secs_f32()).exp()
    };
    camera.transform.translation = camera.transform.translation.lerp(desired.translation, k);
    camera.transform.rotation = camera.transform.rotation.nlerp(desired.rotation, k);
}

/// Resolve camera position against the world. `raycast(origin, dir, max_len)` returns the hit
/// distance along `dir` if something blocks the line of sight. The camera is pulled in front of
/// the hit by `margin`.
pub fn resolve_collision<F>(pivot: Vec3, desired: Vec3, margin: f32, raycast: F) -> Vec3
where
    F: Fn(Vec3, Vec3, f32) -> Option<f32>,
{
    let to = desired - pivot;
    let len = to.length();
    if len <= f32::EPSILON {
        return desired;
    }
    let dir = to * (1.0 / len);
    match raycast(pivot, dir, len) {
        Some(hit) => pivot + dir * (hit - margin).clamp(0.0, len),
        None => desired,
    }
}

/// Update the camera from its controller, then refresh the cached view-projection.
///
/// A registered `Driver<CameraController>` runs first and may retune the controller (mode, offset,
/// smoothing, yaw / pitch) for this frame. The built-in damped follow then moves the camera. The
/// driver does not replace the follow step, so registering one cannot freeze the camera.
pub fn camera_update_system(
    registry: &DriverRegistry,
    ctx: &DriverContext,
    camera: &mut Camera,
    controller: &mut CameraController,
    target: Option<Vec3>,
    dt: Duration,
) {
    registry.run(ctx, controller, dt);
    if let Some(target) = target {
        camera_default_follow(controller, camera, target, dt);
    }
    camera_projection_system(camera);
}

/// Recompute the view-projection matrix from the transform and projection.
pub fn camera_projection_system(camera: &mut Camera) {
    let view = camera.transform.to_matrix().inverse_rigid();
    camera.view_projection = camera.projection.matrix() * view;
}

/// Keep the projection aspect ratio in sync with the viewport's pixel size.
pub fn camera_viewport_system(camera: &mut Camera, target_w: u32, target_h: u32) {
    let (_, _, w, h) = camera.viewport.to_pixels(target_w, target_h);
    if let Projection::Perspective { aspect, .. } = &mut camera.projection {
        *aspect = w as f32 / h.max(1) as f32;
    }
}

// Helper on Mat4 for camera view matrices (inverse of a rigid transform matrix).
trait InverseRigid {
    fn inverse_rigid(self) -> Mat4;
}

impl InverseRigid for Mat4 {
    fn inverse_rigid(self) -> Mat4 {
        // Rigid part is the upper 3x3 (orthonormal up to scale); invert by transposing the rotation
        // and re-projecting the translation. Scale is assumed to be 1 for cameras.
        let c = self.cols;
        let mut out = Mat4::IDENTITY;
        for (col, out_col) in out.cols.iter_mut().enumerate().take(3) {
            for (row, cell) in out_col.iter_mut().enumerate().take(3) {
                *cell = c[row][col];
            }
        }
        let t = Vec3::new(c[3][0], c[3][1], c[3][2]);
        let nt = Vec3::new(
            -t.dot(Vec3::new(c[0][0], c[0][1], c[0][2])),
            -t.dot(Vec3::new(c[1][0], c[1][1], c[1][2])),
            -t.dot(Vec3::new(c[2][0], c[2][1], c[2][2])),
        );
        out.cols[3] = [nt.x, nt.y, nt.z, 1.0];
        out
    }
}

/// Screen shake using trauma (0..1) squared for the amplitude, the standard perceptual curve.
#[derive(Clone, Debug)]
pub struct ScreenShake {
    /// Current trauma in [0, 1]. Shake amplitude scales with its square.
    pub trauma: f32,
    /// Trauma lost per second.
    pub decay: f32,
    /// Largest offset, in screen units.
    pub max_offset: f32,
    /// Output of the last update, applied as a view offset.
    pub offset: Vec2,
    /// Random source for the offsets. Seeded, so shake is reproducible.
    pub rng: Rng,
}

impl ScreenShake {
    /// Shake with the given seed and default decay.
    pub fn new(seed: u64) -> Self {
        Self { trauma: 0.0, decay: 1.5, max_offset: 0.2, offset: Vec2::ZERO, rng: Rng::new(seed) }
    }
    /// Add `amount` of trauma, clamped to [0, 1].
    pub fn add_trauma(&mut self, amount: f32) {
        self.trauma = (self.trauma + amount).clamp(0.0, 1.0);
    }
}

/// Default shake: amplitude = trauma², random offset each step, trauma decays over time.
pub struct DefaultShakeDriver;

impl Driver<ScreenShake> for DefaultShakeDriver {
    fn name(&self) -> &'static str {
        "default-shake"
    }
    fn update(&self, _ctx: &DriverContext, s: &mut ScreenShake, dt: Duration) {
        let dt = dt.as_secs_f32();
        let amp = s.trauma * s.trauma * s.max_offset;
        s.offset = Vec2::new(s.rng.range_f32(-1.0, 1.0) * amp, s.rng.range_f32(-1.0, 1.0) * amp);
        s.trauma = (s.trauma - s.decay * dt).max(0.0);
        if s.trauma == 0.0 {
            s.offset = Vec2::ZERO;
        }
    }
}

/// Run the registered shake driver (or the default one if none) and return the offset.
pub fn camera_shake_system(
    registry: &DriverRegistry,
    ctx: &DriverContext,
    shake: &mut ScreenShake,
    dt: Duration,
) -> Vec2 {
    registry.run_or(ctx, shake, dt, |s, dt| DefaultShakeDriver.update(&DriverContext::new(), s, dt));
    shake.offset
}

#[derive(Clone, Copy, Debug, PartialEq)]
/// How the camera moves from one pose to another.
pub enum TransitionKind {
    /// Jump to the new pose immediately.
    Cut,
    /// Fade out to `fade_color`, switch pose at the midpoint, fade back in.
    Fade {
        /// Length of the fade, in seconds.
        duration: f32,
    },
    /// Blend pose from start to end with smoothstep easing.
    Blend {
        /// Length of the blend, in seconds.
        duration: f32,
    },
}

/// Transition between two camera poses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraTransition {
    /// Which transition this is.
    pub kind: TransitionKind,
    /// Pose to start from.
    pub from: Transform,
    /// Pose to end at.
    pub to: Transform,
    /// Seconds elapsed so far.
    pub elapsed: f32,
}

impl CameraTransition {
    /// Begin a transition from `from` to `to`.
    pub fn start(kind: TransitionKind, from: Transform, to: Transform) -> Self {
        Self { kind, from, to, elapsed: 0.0 }
    }

    fn duration(&self) -> f32 {
        match self.kind {
            TransitionKind::Cut => 0.0,
            TransitionKind::Fade { duration } | TransitionKind::Blend { duration } => duration.max(0.0),
        }
    }

    /// Advance the transition by `dt`.
    pub fn advance(&mut self, dt: Duration) {
        self.elapsed = (self.elapsed + dt.as_secs_f32()).min(self.duration());
    }

    /// Whether the transition has reached its end.
    pub fn finished(&self) -> bool {
        self.elapsed >= self.duration()
    }

    /// Current pose and fade overlay alpha in [0, 1] (0 = no overlay).
    pub fn sample(&self) -> (Transform, f32) {
        let d = self.duration();
        let t = if d <= 0.0 { 1.0 } else { (self.elapsed / d).clamp(0.0, 1.0) };
        match self.kind {
            TransitionKind::Cut => (self.to, 0.0),
            TransitionKind::Blend { .. } => (self.from.lerp(self.to, smoothstep(t)), 0.0),
            TransitionKind::Fade { .. } => {
                let overlay = 1.0 - (2.0 * t - 1.0).abs();
                let pose = if t < 0.5 { self.from } else { self.to };
                (pose, smoothstep(overlay))
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// How split-screen viewports are arranged.
pub enum SplitLayout {
    /// Side by side, left to right.
    Horizontal,
    /// Stacked top to bottom.
    Vertical,
    /// A near-square grid.
    Grid,
}

/// Viewports for `count` players in the given layout. Grid fills a near-square arrangement.
pub fn split_viewports(count: usize, layout: SplitLayout) -> Vec<Viewport> {
    if count == 0 {
        return Vec::new();
    }
    match layout {
        SplitLayout::Horizontal => (0..count)
            .map(|i| Viewport { x: i as f32 / count as f32, y: 0.0, w: 1.0 / count as f32, h: 1.0 })
            .collect(),
        SplitLayout::Vertical => (0..count)
            .map(|i| Viewport { x: 0.0, y: i as f32 / count as f32, w: 1.0, h: 1.0 / count as f32 })
            .collect(),
        SplitLayout::Grid => {
            let cols = (count as f32).sqrt().ceil() as usize;
            let rows = count.div_ceil(cols);
            (0..count)
                .map(|i| {
                    let (c, r) = (i % cols, i / cols);
                    Viewport {
                        x: c as f32 / cols as f32,
                        y: r as f32 / rows as f32,
                        w: 1.0 / cols as f32,
                        h: 1.0 / rows as f32,
                    }
                })
                .collect()
        }
    }
}

/// Installs the camera's default drivers.
pub struct CameraPlugin;

impl tpt_nova_games_drivers::Plugin for CameraPlugin {
    fn name(&self) -> &'static str {
        "camera"
    }
    fn build(
        &self,
        registry: &mut tpt_nova_games_drivers::DriverRegistry,
    ) -> Result<(), tpt_nova_games_drivers::DriverError> {
        registry.register::<ScreenShake>(DefaultShakeDriver)
    }
}

#[cfg(test)]
mod plugin_tests {
    use super::*;
    use tpt_nova_games_drivers::{DriverRegistry, Plugin};

    #[test]
    fn plugin_registers_shake_driver() {
        let mut reg = DriverRegistry::new();
        CameraPlugin.build(&mut reg).unwrap();
        assert_eq!(reg.driver_name::<ScreenShake>(), Some("default-shake"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cam() -> Camera {
        Camera::new(Projection::Perspective { fov: 1.0, aspect: 1.0, near: 0.1, far: 100.0 })
    }

    #[test]
    fn follow_converges_to_target_offset() {
        let mut c = cam();
        let mut ctl = CameraController::new(CameraMode::Follow);
        ctl.smoothing = 10.0;
        let target = Vec3::new(5.0, 0.0, 0.0);
        let reg = DriverRegistry::new();
        for _ in 0..600 {
            camera_update_system(
                &reg,
                &DriverContext::new(),
                &mut c,
                &mut ctl,
                Some(target),
                Duration::from_millis(16),
            );
        }
        let want = target + ctl.offset;
        assert!(c.transform.translation.distance(want) < 0.05);
    }

    struct Snappy;
    impl Driver<CameraController> for Snappy {
        fn name(&self) -> &'static str {
            "snappy"
        }
        fn update(&self, _: &DriverContext, c: &mut CameraController, _: Duration) {
            c.smoothing = 0.0;
        }
    }

    #[test]
    fn registered_controller_driver_retunes_but_does_not_freeze_follow() {
        let mut reg = DriverRegistry::new();
        reg.register::<CameraController>(Snappy).unwrap();
        let mut c = cam();
        let mut ctl = CameraController::new(CameraMode::Follow);
        camera_update_system(
            &reg,
            &DriverContext::new(),
            &mut c,
            &mut ctl,
            Some(Vec3::ZERO),
            Duration::from_millis(16),
        );
        assert_eq!(ctl.smoothing, 0.0);
        assert!(c.transform.translation.distance(ctl.offset) < 1e-4, "follow still ran");
    }

    #[test]
    fn zero_smoothing_snaps() {
        let mut c = cam();
        let mut ctl = CameraController::new(CameraMode::Follow);
        ctl.smoothing = 0.0;
        camera_default_follow(&ctl, &mut c, Vec3::ZERO, Duration::from_millis(1));
        assert!(c.transform.translation.distance(ctl.offset) < 1e-4);
    }

    #[test]
    fn collision_pulls_camera_in_front_of_hit() {
        let pivot = Vec3::ZERO;
        let desired = Vec3::new(0.0, 0.0, 10.0);
        let wall = |_o: Vec3, _d: Vec3, _max: f32| Some(4.0);
        let r = resolve_collision(pivot, desired, 0.5, wall);
        assert!((r.z - 3.5).abs() < 1e-4);
        let clear = resolve_collision(pivot, desired, 0.5, |_, _, _| None);
        assert_eq!(clear, desired);
    }

    #[test]
    fn shake_decays_to_zero() {
        let mut s = ScreenShake::new(1);
        s.add_trauma(1.0);
        let reg = DriverRegistry::new();
        let ctx = DriverContext::new();
        let mut max_seen = 0.0f32;
        for _ in 0..200 {
            let off = camera_shake_system(&reg, &ctx, &mut s, Duration::from_millis(16));
            max_seen = max_seen.max(off.length());
        }
        assert!(max_seen > 0.0);
        assert_eq!(s.trauma, 0.0);
        assert_eq!(s.offset, Vec2::ZERO);
    }

    #[test]
    fn cut_and_blend_transitions() {
        let a = Transform::from_translation(Vec3::ZERO);
        let b = Transform::from_translation(Vec3::new(10.0, 0.0, 0.0));
        let cut = CameraTransition::start(TransitionKind::Cut, a, b);
        assert_eq!(cut.sample().0, b);
        let mut blend = CameraTransition::start(TransitionKind::Blend { duration: 1.0 }, a, b);
        blend.advance(Duration::from_millis(500));
        let mid = blend.sample().0.translation.x;
        assert!((mid - 5.0).abs() < 1e-3);
        blend.advance(Duration::from_secs(2));
        assert!(blend.finished());
    }

    #[test]
    fn fade_overlay_peaks_at_midpoint() {
        let a = Transform::default();
        let mut fade = CameraTransition::start(TransitionKind::Fade { duration: 2.0 }, a, a);
        fade.advance(Duration::from_secs(1));
        assert!((fade.sample().1 - 1.0).abs() < 1e-4);
    }

    #[test]
    fn split_grid_covers_all_players_without_overlap() {
        let vps = split_viewports(3, SplitLayout::Grid);
        assert_eq!(vps.len(), 3);
        let (x, y, w, h) = vps[2].to_pixels(200, 200);
        assert_eq!((x, y), (0, 100));
        assert_eq!((w, h), (100, 100));
        assert_eq!(split_viewports(2, SplitLayout::Horizontal)[1].x, 0.5);
    }

    #[test]
    fn viewport_resize_updates_aspect() {
        let mut c = cam();
        c.viewport = Viewport { x: 0.0, y: 0.0, w: 0.5, h: 1.0 };
        camera_viewport_system(&mut c, 800, 600);
        match c.projection {
            Projection::Perspective { aspect, .. } => assert!((aspect - 400.0 / 600.0).abs() < 1e-4),
            _ => panic!("expected perspective"),
        }
    }
}
