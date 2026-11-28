//! Game loop timing: fixed / variable / semi-fixed stepping, pause, time scale, frame limiting.

#![warn(missing_docs)]

use std::time::Duration;

use tpt_nova_games_drivers::{DriverContext, DriverRegistry};

/// Upper bound on the time scale (slow-motion down to 0, fast-forward up to 8x).
pub const MAX_TIME_SCALE: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq)]
/// How the loop turns real time into updates.
pub enum LoopMode {
    /// One update per frame with the real frame delta.
    Variable,
    /// Zero or more fixed-size steps per frame, remainder carried as interpolation alpha.
    /// Run fixed-size steps of `timestep`, carrying the remainder as interpolation alpha.
    Fixed {
        /// Size of each fixed step.
        timestep: Duration,
    },
    /// One update per frame, with the delta capped at `max_timestep`.
    /// Run one update per frame, with the delta capped at `max_timestep`.
    SemiFixed {
        /// Largest delta a single update may use.
        max_timestep: Duration,
    },
}

/// Clock shared with systems.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Time {
    /// Time advanced by the most recent step or frame.
    pub delta: Duration,
    /// Size of one fixed step.
    pub fixed_delta: Duration,
    /// Total simulated time since the loop started.
    pub elapsed: Duration,
    /// Time scale: 0 freezes time, 1 is real time, larger is fast-forward.
    pub scale: f32,
}

impl Default for Time {
    fn default() -> Self {
        Self {
            delta: Duration::ZERO,
            fixed_delta: Duration::from_secs_f64(1.0 / 60.0),
            elapsed: Duration::ZERO,
            scale: 1.0,
        }
    }
}

/// What happened during one [`GameLoop::advance`] call.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameReport {
    /// Number of fixed steps to run this frame (always 0 outside `Fixed` mode).
    pub fixed_steps: u32,
    /// Variable delta to use for rendering-side updates.
    pub variable_dt: Duration,
    /// Fraction of a fixed step left over, in [0, 1). Use to interpolate between the last two physics states.
    pub alpha: f32,
}

#[derive(Clone, Debug)]
/// Frame timing and fixed-step accumulation for the game loop.
pub struct GameLoop {
    /// Stepping mode.
    pub mode: LoopMode,
    /// Real-time frames longer than this are clamped (spiral-of-death guard).
    pub max_frame_time: Duration,
    /// Unconsumed fixed-step time.
    pub accumulator: Duration,
    /// Minimum wall-clock duration of a frame when frame limiting is on.
    pub target_frame: Option<Duration>,
    /// The clock that systems read.
    pub time: Time,
    paused: bool,
}

impl GameLoop {
    /// A loop in the given mode, at 60 Hz for variable mode, with a 250 ms frame clamp.
    pub fn new(mode: LoopMode) -> Self {
        let fixed = match mode {
            LoopMode::Fixed { timestep } => timestep,
            _ => Duration::from_secs_f64(1.0 / 60.0),
        };
        Self {
            mode,
            max_frame_time: Duration::from_millis(250),
            accumulator: Duration::ZERO,
            target_frame: None,
            time: Time { fixed_delta: fixed, ..Time::default() },
            paused: false,
        }
    }

    /// Whether the loop is paused.
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Pause: time stops advancing until `resume`.
    pub fn pause(&mut self) {
        self.paused = true;
    }

    /// Resume after `pause`.
    pub fn resume(&mut self) {
        self.paused = false;
    }

    /// Set the time scale, clamped to `[0, MAX_TIME_SCALE]`.
    pub fn set_time_scale(&mut self, scale: f32) {
        self.time.scale = scale.clamp(0.0, MAX_TIME_SCALE);
    }

    /// Cap the frame rate. `0` disables limiting.
    pub fn set_max_fps(&mut self, fps: u32) {
        self.target_frame = if fps == 0 { None } else { Some(Duration::from_secs_f64(1.0 / fps as f64)) };
    }

    /// How long the caller should sleep so the frame takes at least `target_frame`.
    pub fn frame_wait(&self, frame_elapsed: Duration) -> Duration {
        self.target_frame.map_or(Duration::ZERO, |t| t.saturating_sub(frame_elapsed))
    }

    /// Advance the loop by one real frame of length `real_dt`.
    pub fn advance(&mut self, real_dt: Duration) -> FrameReport {
        let clamped = real_dt.min(self.max_frame_time);
        if self.paused {
            self.time.delta = Duration::ZERO;
            return FrameReport { fixed_steps: 0, variable_dt: Duration::ZERO, alpha: self.alpha() };
        }
        let scaled = clamped.mul_f32(self.time.scale);

        match self.mode {
            LoopMode::Variable => {
                self.time.delta = scaled;
                self.time.elapsed += scaled;
                FrameReport { fixed_steps: 0, variable_dt: scaled, alpha: 1.0 }
            }
            LoopMode::SemiFixed { max_timestep } => {
                let dt = scaled.min(max_timestep);
                self.time.delta = dt;
                self.time.elapsed += dt;
                FrameReport { fixed_steps: 0, variable_dt: dt, alpha: 1.0 }
            }
            LoopMode::Fixed { timestep } => {
                self.accumulator += scaled;
                let mut steps = 0u32;
                while self.accumulator >= timestep && !timestep.is_zero() {
                    self.accumulator -= timestep;
                    steps += 1;
                }
                self.time.fixed_delta = timestep;
                self.time.delta = timestep;
                self.time.elapsed += timestep * steps;
                FrameReport { fixed_steps: steps, variable_dt: scaled, alpha: self.alpha() }
            }
        }
    }

    /// Like [`Self::advance`], but first lets registered drivers adjust the loop
    /// (`Driver<GameLoop>`) and the clock (`Driver<Time>`), e.g. for slow-motion or pause logic.
    pub fn advance_with(
        &mut self,
        registry: &DriverRegistry,
        ctx: &DriverContext,
        real_dt: Duration,
    ) -> FrameReport {
        registry.run(ctx, self, real_dt);
        registry.run(ctx, &mut self.time, real_dt);
        self.advance(real_dt)
    }

    fn alpha(&self) -> f32 {
        match self.mode {
            LoopMode::Fixed { timestep } if !timestep.is_zero() => {
                (self.accumulator.as_secs_f64() / timestep.as_secs_f64()) as f32
            }
            _ => 1.0,
        }
    }
}

/// Linearly interpolate a value between the previous and current physics state.
pub fn interpolate(prev: f32, curr: f32, alpha: f32) -> f32 {
    prev + (curr - prev) * alpha.clamp(0.0, 1.0)
}

/// Default clock driver: keeps the time scale within `[0, MAX_TIME_SCALE]`.
pub struct ClampTimeScaleDriver;

impl tpt_nova_games_drivers::Driver<Time> for ClampTimeScaleDriver {
    fn name(&self) -> &'static str {
        "clamp-time-scale"
    }
    fn update(&self, _ctx: &DriverContext, time: &mut Time, _dt: Duration) {
        time.scale = time.scale.clamp(0.0, MAX_TIME_SCALE);
    }
}

/// Installs the loop's default drivers.
pub struct LoopPlugin;

impl tpt_nova_games_drivers::Plugin for LoopPlugin {
    fn name(&self) -> &'static str {
        "loop"
    }
    fn build(
        &self,
        registry: &mut tpt_nova_games_drivers::DriverRegistry,
    ) -> Result<(), tpt_nova_games_drivers::DriverError> {
        registry.register::<Time>(ClampTimeScaleDriver)
    }
}

#[cfg(test)]
mod plugin_tests {
    use super::*;

    #[test]
    fn plugin_clamps_scale_through_registry() {
        let mut reg = tpt_nova_games_drivers::DriverRegistry::new();
        tpt_nova_games_drivers::Plugin::build(&LoopPlugin, &mut reg).unwrap();
        let mut lp = GameLoop::new(LoopMode::Variable);
        lp.time.scale = 50.0;
        let r = lp.advance_with(&reg, &DriverContext::new(), Duration::from_millis(10));
        assert_eq!(lp.time.scale, MAX_TIME_SCALE);
        assert_eq!(r.variable_dt, Duration::from_millis(80));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixed(hz: f64) -> GameLoop {
        GameLoop::new(LoopMode::Fixed { timestep: Duration::from_secs_f64(1.0 / hz) })
    }

    #[test]
    fn accumulator_produces_expected_steps_and_alpha() {
        let mut l = fixed(60.0);
        let r = l.advance(Duration::from_millis(34)); // just over two 60 Hz steps
        assert_eq!(r.fixed_steps, 2);
        assert!(r.alpha < 0.1, "alpha {}", r.alpha);
        let r = l.advance(Duration::from_secs_f64(1.0 / 120.0)); // half a step
        assert_eq!(r.fixed_steps, 0);
        // 0.67 ms carried over from the previous frame + 8.33 ms = 9.0 ms of a 16.67 ms step.
        assert!((0.4..0.7).contains(&r.alpha), "alpha {}", r.alpha);
    }

    #[test]
    fn spiral_of_death_is_clamped() {
        let mut l = fixed(60.0);
        let r = l.advance(Duration::from_secs(10));
        // max_frame_time is 250 ms -> at most 15 steps at 60 Hz.
        assert!(r.fixed_steps <= 15, "got {}", r.fixed_steps);
    }

    #[test]
    fn pause_stops_time_and_resume_restores_it() {
        let mut l = GameLoop::new(LoopMode::Variable);
        l.pause();
        l.advance(Duration::from_millis(16));
        assert_eq!(l.time.elapsed, Duration::ZERO);
        l.resume();
        l.advance(Duration::from_millis(16));
        assert_eq!(l.time.elapsed, Duration::from_millis(16));
    }

    #[test]
    fn time_scale_slows_and_speeds_and_is_clamped() {
        let mut l = GameLoop::new(LoopMode::Variable);
        l.set_time_scale(0.5);
        let r = l.advance(Duration::from_millis(100));
        assert_eq!(r.variable_dt, Duration::from_millis(50));
        l.set_time_scale(100.0);
        assert_eq!(l.time.scale, MAX_TIME_SCALE);
    }

    #[test]
    fn semi_fixed_caps_delta() {
        let mut l = GameLoop::new(LoopMode::SemiFixed { max_timestep: Duration::from_millis(20) });
        assert_eq!(l.advance(Duration::from_millis(200)).variable_dt, Duration::from_millis(20));
    }

    #[test]
    fn frame_wait_hits_target() {
        let mut l = GameLoop::new(LoopMode::Variable);
        l.set_max_fps(100);
        assert_eq!(l.frame_wait(Duration::from_millis(4)), Duration::from_millis(6));
        assert_eq!(l.frame_wait(Duration::from_millis(50)), Duration::ZERO);
    }
}
