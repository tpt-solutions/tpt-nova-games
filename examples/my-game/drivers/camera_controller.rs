//! Camera controller drivers.

use std::time::Duration;

use tpt_nova_games::camera::CameraController;
use tpt_nova_games::character::MoveInput;
use tpt_nova_games::drivers::{Driver, DriverContext};

/// Chase: tighter damping while the player moves, looser when standing still.
pub struct ChaseDriver;

impl Driver<CameraController> for ChaseDriver {
    fn name(&self) -> &'static str {
        "chase"
    }
    fn update(&self, ctx: &DriverContext, c: &mut CameraController, _dt: Duration) {
        let moving = ctx.read::<MoveInput>().is_some_and(|m| m.horizontal != 0.0);
        c.smoothing = if moving { 14.0 } else { 6.0 };
    }
}
