//! Example game laid out as in spec section 7: `systems/` for game logic, `drivers/` for
//! hot-swappable behaviour, `assets/` and `schemas/` alongside. Headless; asserts its own result.
//!
//! Run with: `cargo run --example my-game`

mod drivers;
mod systems;

use std::time::Duration;

use tpt_nova_games::camera::{camera_update_system, Camera, CameraController, CameraMode, Projection};
use tpt_nova_games::character::{
    character_controller_system, character_ground_check_system, CharacterController, CharacterShape, Gravity,
    GroundHit, Health,
};
use tpt_nova_games::input::input_poll_system;
use tpt_nova_games::prelude::*;

use systems::{combat, enemy, player};

fn main() {
    // Plugins register the engine's default drivers. Game drivers then replace or extend them.
    let mut app = App::new();
    app.add_plugin(LoopPlugin)
        .unwrap()
        .add_plugin(InputPlugin)
        .unwrap()
        .add_plugin(CameraPlugin)
        .unwrap()
        .add_plugin(CharacterPlugin)
        .unwrap()
        .add_plugin(AudioPlugin)
        .unwrap()
        .add_plugin(AnimationPlugin)
        .unwrap()
        .add_plugin(UiPlugin)
        .unwrap()
        .add_plugin(MultiplayerPlugin)
        .unwrap();
    let previous = app
        .registry_mut()
        .swap::<CharacterController>(drivers::character_controller::GlideDriver)
        .expect("platformer driver was installed by CharacterPlugin");
    app.registry_mut()
        .register::<CameraController>(drivers::camera_controller::ChaseDriver)
        .expect("no camera controller driver yet");
    println!("character driver swapped: {previous} -> glide");

    let reg = app.registry();
    let step = Duration::from_secs_f64(1.0 / 60.0);
    let mut clock = GameLoop::new(LoopMode::Fixed { timestep: step });
    let mut ctx = DriverContext::new();
    ctx.insert(Gravity::default());
    let map = InputMap::parse("right = Right\nleft = Left\njump = Space\n").unwrap();
    let mut input = InputState::default();

    let ground = |_p: Vec3| Some(GroundHit { height: 0.0, normal: Vec3::Y });
    let mut hero = CharacterController::new(CharacterShape::Capsule { radius: 0.4, height: 1.8 });
    hero.max_jumps = 2;
    let mut hp = Health::new(20.0);
    let mut patrol = enemy::Patrol::new(Vec3::new(2.0, 0.0, 0.0), Vec3::new(8.0, 0.0, 0.0), 1.5);

    let mut cam =
        Camera::new(Projection::Perspective { fov: 1.0, aspect: 16.0 / 9.0, near: 0.1, far: 200.0 });
    let mut cam_ctl = CameraController::new(CameraMode::Follow);

    let mut contacts = 0u32;
    let mut was_touching = false;
    let mut deaths = 0u32;

    for frame in 0..600u32 {
        input.begin_frame();
        let events = match frame {
            0 => vec![InputEvent::KeyDown(KeyCode::Right)],
            180 => vec![InputEvent::KeyUp(KeyCode::Right), InputEvent::KeyDown(KeyCode::Left)],
            300 => vec![InputEvent::KeyUp(KeyCode::Left)],
            _ => vec![],
        };
        input_poll_system(&mut input, events);
        player::player_input_system(&map, &input, &mut ctx);

        let report = clock.advance_with(reg, &ctx, step);
        for _ in 0..report.fixed_steps {
            character_ground_check_system(&mut hero, &ground, 0.05);
            character_controller_system(reg, &ctx, &mut hero, step);
            enemy::enemy_ai_system(&mut patrol, step.as_secs_f32());
        }

        // A hit lands on the frame the enemy first touches the player.
        let touching = hero.position.distance(patrol.position) < 1.0;
        let new_contact = touching && !was_touching;
        was_touching = touching;
        if new_contact {
            contacts += 1;
            if combat::combat_system(&mut hp, true, 1).is_some() {
                deaths += 1;
            }
        }

        camera_update_system(reg, &ctx, &mut cam, &mut cam_ctl, Some(hero.position), step);
    }

    println!(
        "hero x = {:.2}, hp = {:.1}, contacts = {contacts}, deaths = {deaths}",
        hero.position.x, hp.current
    );
    println!("camera smoothing after the chase driver = {}", cam_ctl.smoothing);
    assert!(hero.position.x > 0.0, "the hero moved");
    assert!(contacts >= 1, "the patrol met the hero");
    assert!(hp.current < 20.0, "contact cost health");
    assert_eq!(deaths, 0, "one run of contacts does not kill the hero");
    println!("my-game ok");
}
