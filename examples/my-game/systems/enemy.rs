//! Enemy behaviour: a patrol that walks between two points and turns at each end.

use tpt_nova_games::math::Vec3;

/// Patrol state for one enemy.
pub struct Patrol {
    pub a: Vec3,
    pub b: Vec3,
    pub speed: f32,
    pub towards_b: bool,
    pub position: Vec3,
}

impl Patrol {
    pub fn new(a: Vec3, b: Vec3, speed: f32) -> Self {
        Self { a, b, speed, towards_b: true, position: a }
    }
}

/// Advance the patrol by `dt` seconds, turning around when it reaches its target.
pub fn enemy_ai_system(patrol: &mut Patrol, dt: f32) {
    let target = if patrol.towards_b { patrol.b } else { patrol.a };
    let to = target - patrol.position;
    let dist = to.length();
    if dist < 0.05 {
        patrol.towards_b = !patrol.towards_b;
        return;
    }
    let step = (patrol.speed * dt / dist).min(1.0);
    patrol.position += to * step;
}
