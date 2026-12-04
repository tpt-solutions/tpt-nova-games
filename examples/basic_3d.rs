//! A basic 3D game on tpt-nova: the game runs on tpt-nova-games' loop, drivers and plugins, and its
//! state is mirrored into a tpt-nova world each frame. No window or renderer is involved, so it runs
//! headless and asserts that the two worlds agree.
//!
//! Run with: `cargo run --example basic_3d --features nova`

use std::time::Duration;

use tpt_nova_games::camera::{camera_update_system, Camera, CameraController, CameraMode, Projection};
use tpt_nova_games::character::{
    character_controller_system, character_ground_check_system, CharacterController, CharacterShape, Gravity,
    MoveInput,
};
use tpt_nova_games::input::input_poll_system;
use tpt_nova_games::nova::NovaScene;
use tpt_nova_games::prelude::*;

fn main() {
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
    let reg = app.registry();

    // The tpt-nova world holds the ground, the player and the camera.
    let mut scene = NovaScene::new();
    let ground = scene.spawn_cube(Transform {
        translation: Vec3::new(0.0, -0.5, 0.0),
        scale: Vec3::new(40.0, 1.0, 4.0),
        ..Transform::default()
    });
    let player = scene.spawn_cube(Transform::default());

    // Game state.
    let step = Duration::from_secs_f64(1.0 / 60.0);
    let mut clock = GameLoop::new(LoopMode::Fixed { timestep: step });
    let mut ctx = DriverContext::new();
    ctx.insert(Gravity::default());
    let map = InputMap::parse("right = Right\n").unwrap();
    let mut input = InputState::default();
    let mut hero = CharacterController::new(CharacterShape::Capsule { radius: 0.4, height: 1.8 });
    let mut cam =
        Camera::new(Projection::Perspective { fov: 1.0, aspect: 16.0 / 9.0, near: 0.1, far: 200.0 });
    let mut cam_ctl = CameraController::new(CameraMode::Follow);

    for frame in 0..240u32 {
        input.begin_frame();
        let events = match frame {
            0 => vec![InputEvent::KeyDown(KeyCode::Right)],
            _ => vec![],
        };
        input_poll_system(&mut input, events);
        let held = map.active_actions(&input);
        ctx.insert(MoveInput {
            horizontal: if held.contains("right") { 1.0 } else { 0.0 },
            vertical: 0.0,
            jump_pressed: false,
        });

        let report = clock.advance_with(reg, &ctx, step);
        for _ in 0..report.fixed_steps {
            character_ground_check_system(
                &mut hero,
                &|p: Vec3| scene.ground_below_except(p, Some(player)),
                0.05,
            );
            character_controller_system(reg, &ctx, &mut hero, step);
        }
        camera_update_system(reg, &ctx, &mut cam, &mut cam_ctl, Some(hero.position), step);

        // Mirror the game state into the tpt-nova world.
        scene.sync_transform(player, Transform::from_translation(hero.position));
        scene.sync_camera(&cam).expect("perspective camera");
    }

    let nova_player = scene.transform(player).expect("player exists").translation;
    let nova_cam = tpt_nova_games::nova::from_nova_vec3(scene.camera().expect("camera synced").translation);
    println!("entities in the tpt-nova world: {}", scene.world().entity_count());
    println!("player: game x = {:.3}, tpt-nova x = {:.3}", hero.position.x, nova_player.x);
    println!("camera: tpt-nova position = {nova_cam:?}");
    println!("ground entity transform = {:?}", scene.transform(ground).unwrap().translation);

    assert_eq!(scene.world().entity_count(), 3, "ground, player and camera");
    assert!((nova_player - hero.position).length() < 1e-5, "the worlds agree on the player");
    assert!(hero.position.x > 5.0, "the player ran right");
    assert!(hero.position.y.abs() < 1e-3, "the player stands on the floor, y = {}", hero.position.y);
    assert!((nova_cam - cam.transform.translation).length() < 1e-5, "the worlds agree on the camera");
    println!("basic_3d ok");
}
