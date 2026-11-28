//! Single-file game built on the `App` host: every plugin installed, a scripted player that runs and
//! jumps, a follow camera, a focusable menu with screen-reader text, and a positional sound.
//! Runs headless and asserts what it does.
//!
//! Run with: `cargo run --example mini_game`

use std::time::Duration;

use tpt_nova_games::audio::{audio_listener_update_system, audio_mix_system, audio_source_update_system};
use tpt_nova_games::camera::{camera_shake_system, camera_update_system};
use tpt_nova_games::character::{
    character_controller_system, character_ground_check_system, Gravity, GroundHit,
};
use tpt_nova_games::input::input_poll_system;
use tpt_nova_games::prelude::*;
use tpt_nova_games::ui::{announce, focus_next, ui_draw_system};

fn main() {
    // 1. Install the game's plugins. Each one registers its default drivers.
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

    // 2. World state.
    let step = Duration::from_secs_f64(1.0 / 60.0);
    let mut clock = GameLoop::new(LoopMode::Fixed { timestep: step });
    let mut ctx = DriverContext::new();
    ctx.insert(Gravity::default());
    let map = InputMap::parse("right = Right\nleft = Left\njump = Space\n").unwrap();
    let mut input = InputState::default();

    let ground = |_p: Vec3| Some(GroundHit { height: 0.0, normal: Vec3::Y });
    let mut hero = CharacterController::new(CharacterShape::Capsule { radius: 0.4, height: 1.8 });
    hero.max_jumps = 2;

    let mut cam =
        Camera::new(Projection::Perspective { fov: 1.0, aspect: 16.0 / 9.0, near: 0.1, far: 200.0 });
    let mut cam_ctl = CameraController::new(CameraMode::Follow);
    let mut shake = ScreenShake::new(7);

    let mut menu = UiTree::parse(
        "pause - button focus=true label=Pause text=Pause\nquit - button focus=true label=Quit text=Quit\n",
    )
    .unwrap();
    menu.canvas.size = Vec2::new(640.0, 360.0);

    let mut listener = AudioListener::default();
    let mut coin = AudioSource::new(0);
    coin.position = Vec3::new(5.0, 0.0, 0.0);
    coin.looping = true;
    coin.play();

    // 3. Scripted session: run right, jump, run back left, then move focus in the menu.
    let mut jumps = 0u32;
    let mut announcements = Vec::new();
    let mut last_gain = 0.0f32;
    let mut draw_commands = 0usize;

    for frame in 0..300u32 {
        input.begin_frame();
        let events = match frame {
            0 => vec![InputEvent::KeyDown(KeyCode::Right)],
            60 => vec![InputEvent::KeyDown(KeyCode::Space)],
            61 => vec![InputEvent::KeyUp(KeyCode::Space)],
            120 => vec![InputEvent::KeyUp(KeyCode::Right), InputEvent::KeyDown(KeyCode::Left)],
            180 => vec![InputEvent::KeyUp(KeyCode::Left)],
            _ => vec![],
        };
        input_poll_system(&mut input, events);

        let held = map.active_actions(&input);
        let horizontal = match (held.contains("right"), held.contains("left")) {
            (true, false) => 1.0,
            (false, true) => -1.0,
            _ => 0.0,
        };
        ctx.insert(MoveInput {
            horizontal,
            vertical: 0.0,
            jump_pressed: input.keyboard.just_pressed.contains(&KeyCode::Space),
        });

        // The fixed step is exactly one tick per frame here, so no input is dropped.
        let report = clock.advance_with(reg, &ctx, step);
        for _ in 0..report.fixed_steps {
            character_ground_check_system(&mut hero, &ground, 0.05);
            let before = hero.jump_count;
            character_controller_system(reg, &ctx, &mut hero, step);
            if hero.jump_count > before {
                jumps += 1;
                shake.add_trauma(0.2);
            }
        }

        let _offset = camera_shake_system(reg, &ctx, &mut shake, step);
        camera_update_system(reg, &ctx, &mut cam, &mut cam_ctl, Some(hero.position), step);
        audio_listener_update_system(
            &mut listener,
            cam.transform.translation,
            cam.forward(),
            cam.transform.up(),
            step,
        );
        audio_source_update_system(&mut coin, Duration::from_secs(1), step);
        last_gain = audio_mix_system(reg, &ctx, &listener, &coin, 0.0, None).left;
        draw_commands = ui_draw_system(reg, &ctx, &menu).len();

        if frame == 200 {
            for ev in focus_next(&mut menu) {
                if let Some(text) = announce(&menu, &ev) {
                    announcements.push(text);
                }
            }
        }
    }

    println!("hero x = {:.2}, grounded = {}, jumps = {}", hero.position.x, hero.grounded, jumps);
    println!("camera x = {:.2}", cam.transform.translation.x);
    println!("coin left gain = {last_gain:.3}, ui draw commands = {draw_commands}");
    for a in &announcements {
        println!("announce: {a}");
    }
    println!("plugins: {}", app.plugins().join(", "));

    assert_eq!(jumps, 1, "exactly one jump was scripted");
    assert!(hero.position.x > 0.0, "the hero ran right");
    assert!(announcements.iter().any(|a| a.contains("Pause")), "focus was announced");
    println!("mini_game ok");
}
