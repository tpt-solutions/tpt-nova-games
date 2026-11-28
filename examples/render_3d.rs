//! Renders the basic scene on the GPU through tpt-nova-render's offscreen pass, writes the frame as a
//! PPM image, and checks that the cubes appear in it. The game runs on tpt-nova-games' loop and
//! plugins; its state is mirrored into a tpt-nova world, which the renderer reads.
//!
//! Needs a GPU adapter. Run with: `cargo run --example render_3d --features render`

use std::time::Duration;

use tpt_nova_games::camera::{camera_update_system, Camera, CameraController, CameraMode, Projection};
use tpt_nova_games::character::{
    character_controller_system, character_ground_check_system, CharacterController, CharacterShape, Gravity,
    GroundHit,
};
use tpt_nova_games::nova::NovaScene;
use tpt_nova_games::prelude::*;
use tpt_nova_render::OffscreenRenderer;

const WIDTH: u32 = 320;
const HEIGHT: u32 = 180;

fn main() {
    let mut app = App::new();
    app.add_plugin(LoopPlugin).unwrap().add_plugin(CharacterPlugin).unwrap();
    let reg = app.registry();

    // The scene: a flat ground slab and the player, both drawn as cubes.
    let mut scene = NovaScene::new();
    scene.spawn_cube(Transform {
        translation: Vec3::new(0.0, -0.5, 0.0),
        scale: Vec3::new(40.0, 1.0, 4.0),
        ..Transform::default()
    });
    let player = scene.spawn_cube(Transform::default());

    // Simulate three seconds of running right, mirroring the player into the scene each frame.
    let step = Duration::from_secs_f64(1.0 / 60.0);
    let mut clock = GameLoop::new(LoopMode::Fixed { timestep: step });
    let mut ctx = DriverContext::new();
    ctx.insert(Gravity::default());
    ctx.insert(MoveInput { horizontal: 1.0, vertical: 0.0, jump_pressed: false });
    let ground = |_p: Vec3| Some(GroundHit { height: 0.0, normal: Vec3::Y });
    let mut hero = CharacterController::new(CharacterShape::Capsule { radius: 0.4, height: 1.8 });
    let mut cam = Camera::new(Projection::Perspective {
        fov: 1.0,
        aspect: WIDTH as f32 / HEIGHT as f32,
        near: 0.1,
        far: 200.0,
    });
    let mut cam_ctl = CameraController::new(CameraMode::Follow);
    let reg_empty = tpt_nova_games::drivers::DriverRegistry::new();

    for _ in 0..180 {
        let report = clock.advance_with(reg, &ctx, step);
        for _ in 0..report.fixed_steps {
            character_ground_check_system(&mut hero, &ground, 0.05);
            character_controller_system(reg, &ctx, &mut hero, step);
        }
        camera_update_system(
            &reg_empty,
            &DriverContext::new(),
            &mut cam,
            &mut cam_ctl,
            Some(hero.position),
            step,
        );
        scene.sync_transform(player, Transform::from_translation(hero.position));
        scene.sync_camera(&cam).expect("perspective camera");
    }
    println!("player at x = {:.2}; {} entities in the scene", hero.position.x, scene.world().entity_count());

    // Render offscreen on the GPU and read the pixels back.
    let mut renderer = OffscreenRenderer::new().expect("a GPU adapter is required for render_3d");
    let frame = renderer.render(scene.world(), WIDTH, HEIGHT).expect("frame renders");
    assert_eq!((frame.width, frame.height), (WIDTH, HEIGHT));

    // The background is whatever the corner pixel is. Anything else is geometry.
    let background = frame.pixel(0, 0).expect("corner exists");
    let drawn = (0..HEIGHT)
        .flat_map(|y| (0..WIDTH).map(move |x| (x, y)))
        .filter(|&(x, y)| frame.pixel(x, y) != Some(background))
        .count();

    let path = std::env::temp_dir().join("tpt_render_3d.ppm");
    let mut ppm = format!("P6\n{WIDTH} {HEIGHT}\n255\n").into_bytes();
    for px in frame.rgba.chunks_exact(4) {
        ppm.extend_from_slice(&px[..3]);
    }
    std::fs::write(&path, ppm).expect("write the frame");
    println!(
        "{drawn} of {} pixels differ from the background; frame written to {}",
        WIDTH * HEIGHT,
        path.display()
    );

    assert!(drawn > 500, "the cubes are visible in the frame ({drawn} pixels)");
    println!("render_3d ok");
}
