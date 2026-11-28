//! Headless sample: a fixed-step loop driving a platformer character, a follow camera, and a
//! scripted input recording that is replayed to prove determinism.
//!
//! Run with: `cargo run --example headless_sim`

use std::time::Duration;

use tpt_nova_games::camera::{camera_update_system, Camera, CameraController, CameraMode, Projection};
use tpt_nova_games::character::{
    character_controller_system, character_ground_check_system, CharacterController, CharacterShape, Gravity,
    GroundHit, MoveInput, PlatformerDriver,
};
use tpt_nova_games::drivers::{DriverContext, DriverRegistry};
use tpt_nova_games::game_loop::{GameLoop, LoopMode};
use tpt_nova_games::input::{InputEvent, InputRecorder, InputState, KeyCode};
use tpt_nova_games::math::Vec3;

const STEP: Duration = Duration::from_micros(16_667);

fn run(frames: u32, inputs: impl Fn(u64, &InputState) -> MoveInput, rec: &mut InputRecorder) -> (Vec3, Vec3) {
    let mut registry = DriverRegistry::new();
    registry.register::<CharacterController>(PlatformerDriver).unwrap();
    let mut ctx = DriverContext::new();
    ctx.insert(Gravity::default());

    let mut lp = GameLoop::new(LoopMode::Fixed { timestep: STEP });
    let mut player = CharacterController::new(CharacterShape::Capsule { radius: 0.4, height: 1.8 });
    player.position = Vec3::new(0.0, 5.0, 0.0);
    player.max_jumps = 2;

    let mut cam =
        Camera::new(Projection::Perspective { fov: 1.0, aspect: 16.0 / 9.0, near: 0.1, far: 500.0 });
    let mut cam_ctl = CameraController::new(CameraMode::Follow);

    let mut input = InputState::default();
    let ground = |_p: Vec3| Some(GroundHit { height: 0.0, normal: Vec3::Y });
    let mut tick = 0u64;

    for _ in 0..frames {
        let report = lp.advance_with(&registry, &ctx, Duration::from_millis(16));
        input.begin_frame();
        rec.record(tick, &input);
        let mv = inputs(tick, &input);
        ctx.insert(mv);
        for _ in 0..report.fixed_steps {
            character_ground_check_system(&mut player, &ground, 0.05);
            character_controller_system(&registry, &ctx, &mut player, STEP);
            tick += 1;
        }
        camera_update_system(
            &DriverRegistry::new(),
            &DriverContext::new(),
            &mut cam,
            &mut cam_ctl,
            Some(player.position),
            STEP,
        );
    }
    (player.position, cam.transform.translation)
}

fn main() {
    // Scripted input: run right, then jump once.
    let script =
        |tick: u64, _: &InputState| MoveInput { horizontal: 1.0, vertical: 0.0, jump_pressed: tick == 30 };

    let mut rec = InputRecorder::default();
    let (pos, cam) = run(120, script, &mut rec);
    println!("player ended at {pos:?}, camera at {cam:?}");
    println!("recorded {} input frames", rec.frames().len());

    // Keyboard events go through the same InputState the game would use.
    let mut state = InputState::default();
    state.apply(InputEvent::KeyDown(KeyCode::Right));
    println!("right held: {}", state.keyboard.keys.contains(&KeyCode::Right));

    // Determinism: the same script gives the same result.
    let mut rec2 = InputRecorder::default();
    let (pos2, _) = run(120, script, &mut rec2);
    assert_eq!(pos, pos2, "simulation must be deterministic");
    println!("replay matched");
}
