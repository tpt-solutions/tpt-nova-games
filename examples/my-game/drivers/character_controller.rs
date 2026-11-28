//! Character controller drivers.

use std::time::Duration;

use tpt_nova_games::character::{character_integrate, CharacterController, Gravity, MoveInput};
use tpt_nova_games::drivers::{Driver, DriverContext};

/// Glide: stronger sideways control, with gravity reduced to 30%. Swapped in at runtime.
pub struct GlideDriver;

impl Driver<CharacterController> for GlideDriver {
    fn name(&self) -> &'static str {
        "glide"
    }
    fn update(&self, ctx: &DriverContext, c: &mut CharacterController, dt: Duration) {
        let input = ctx.read::<MoveInput>().copied().unwrap_or_default();
        c.velocity.x = input.horizontal * c.move_speed * 1.2;
        c.gravity_scale = 0.3;
        character_integrate(c, ctx.read::<Gravity>().copied().unwrap_or_default(), dt);
    }
}
