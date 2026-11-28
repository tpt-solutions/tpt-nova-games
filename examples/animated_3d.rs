//! A three-bone chain animated with tpt-nova-games' animation system, drawn on the GPU through
//! tpt-nova-render. Each bone is a cube placed at the bone's world pose. The example renders two frames
//! at different times, checks that the pose changed on screen, and times the offscreen render.
//!
//! Needs a GPU adapter. Run with: `cargo run --release --example animated_3d --features render`

use std::time::{Duration, Instant};

use tpt_nova_games::animation::{
    animation_blend_system, animation_update_system, AnimationChannel, AnimationClip, AnimationController,
    AnimationProperty, AnimationState, BlendMode, Bone, InterpolationMode, Keyframe, Skeleton,
};
use tpt_nova_games::camera::{Camera, Projection};
use tpt_nova_games::drivers::{DriverContext, DriverRegistry};
use tpt_nova_games::math::{Mat4, Quat};
use tpt_nova_games::nova::NovaScene;
use tpt_nova_games::prelude::*;
use tpt_nova_render::OffscreenRenderer;

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const DURATION: f32 = 2.0;

/// Rotation about +Z by `angle` radians, as the `[x, y, z, w]` a Rotation keyframe holds.
fn rot_z(angle: f32) -> [f32; 4] {
    let q = Quat::from_axis_angle(Vec3::Z, angle);
    [q.x, q.y, q.z, q.w]
}

/// Keys for one bone: swing out and back over the clip.
fn swing(bone: u32, amplitude: f32) -> AnimationChannel {
    AnimationChannel {
        bone_index: bone,
        property: AnimationProperty::Rotation,
        keyframes: vec![
            Keyframe { time: 0.0, value: rot_z(0.0) },
            Keyframe { time: DURATION * 0.5, value: rot_z(amplitude) },
            Keyframe { time: DURATION, value: rot_z(0.0) },
        ],
        interpolation: InterpolationMode::Linear,
    }
}

fn render(scene: &NovaScene, renderer: &mut OffscreenRenderer) -> tpt_nova_render::offscreen::Frame {
    renderer.render(scene.world(), WIDTH, HEIGHT).expect("frame renders")
}

fn differing_pixels(a: &tpt_nova_render::offscreen::Frame, b: &tpt_nova_render::offscreen::Frame) -> usize {
    a.rgba.chunks_exact(4).zip(b.rgba.chunks_exact(4)).filter(|(p, q)| p != q).count()
}

fn write_ppm(frame: &tpt_nova_render::offscreen::Frame, name: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(name);
    let mut ppm = format!("P6\n{} {}\n255\n", frame.width, frame.height).into_bytes();
    for px in frame.rgba.chunks_exact(4) {
        ppm.extend_from_slice(&px[..3]);
    }
    std::fs::write(&path, ppm).expect("write frame");
    path
}

fn main() {
    // Skeleton: root, then two bones stacked 0.6 units up, each a child of the one below.
    let skeleton = Skeleton::new(vec![
        Bone { name: "root".into(), parent: None, bind: Transform::default() },
        Bone {
            name: "upper".into(),
            parent: Some(0),
            bind: Transform::from_translation(Vec3::new(0.0, 0.6, 0.0)),
        },
        Bone {
            name: "tip".into(),
            parent: Some(1),
            bind: Transform::from_translation(Vec3::new(0.0, 0.6, 0.0)),
        },
    ]);
    let clips = vec![AnimationClip {
        duration: DURATION,
        channels: vec![swing(1, 0.8), swing(2, -0.8)],
        events: vec![],
    }];
    let mut controller = AnimationController::new(BlendMode::Linear);
    controller.states.push(AnimationState { weight: 1.0, ..AnimationState::new(0) });
    let registry = DriverRegistry::new();
    let ctx = DriverContext::new();

    // The scene: a ground slab, one cube per bone, and a fixed camera looking at the chain.
    let mut scene = NovaScene::new();
    scene.spawn_cube(Transform {
        translation: Vec3::new(0.0, -0.5, 0.0),
        scale: Vec3::new(6.0, 1.0, 6.0),
        ..Transform::default()
    });
    let bone_cubes: Vec<_> =
        (0..skeleton.bones.len()).map(|_| scene.spawn_cube(Transform::default())).collect();
    let mut cam = Camera::new(Projection::Perspective {
        fov: 0.9,
        aspect: WIDTH as f32 / HEIGHT as f32,
        near: 0.1,
        far: 100.0,
    });
    cam.transform.translation = Vec3::new(0.0, 1.2, 5.0);
    cam.look_at(Vec3::new(0.0, 0.8, 0.0));
    scene.sync_camera(&cam).expect("perspective camera");

    // Advance the clip and pose the chain. Each bone's world matrix is its parent's times its local pose.
    // Pose the chain at an absolute time: reset the playhead, then advance it. Each bone's world matrix is
    // its parent's times its local pose.
    let pose_at = |scene: &mut NovaScene, controller: &mut AnimationController, seconds: f32| {
        controller.states[0].time = 0.0;
        animation_update_system(&mut controller.states[0], DURATION, Duration::from_secs_f32(seconds));
        let pose = animation_blend_system(&registry, &ctx, controller, &clips, &skeleton);
        let mut world = Mat4::IDENTITY;
        for (i, bone) in pose.iter().enumerate() {
            world = world * bone.to_matrix();
            // Draw a cube centred on the bone, 0.6 units long and thin.
            let cube = Transform {
                translation: Vec3::new(0.0, 0.3, 0.0),
                scale: Vec3::new(0.18, 0.6, 0.18),
                ..Transform::default()
            };
            scene.set_world_matrix(bone_cubes[i], world * cube.to_matrix());
        }
    };

    pose_at(&mut scene, &mut controller, 0.0);
    let mut renderer = OffscreenRenderer::new().expect("a GPU adapter is required for animated_3d");
    let early = render(&scene, &mut renderer);
    let early_path = write_ppm(&early, "tpt_animated_early.ppm");

    pose_at(&mut scene, &mut controller, 0.6);
    let later = render(&scene, &mut renderer);
    let later_path = write_ppm(&later, "tpt_animated_later.ppm");

    let changed = differing_pixels(&early, &later);
    println!("pixels that changed between t=0 and t=0.6s: {changed} of {}", WIDTH * HEIGHT);
    println!("frames written to {} and {}", early_path.display(), later_path.display());

    // Time the offscreen render, including the readback, on this GPU.
    let frames = 60;
    let start = Instant::now();
    for _ in 0..frames {
        render(&scene, &mut renderer);
    }
    let per_frame = start.elapsed() / frames;
    println!(
        "offscreen render {WIDTH}x{HEIGHT} with readback: {per_frame:?} per frame ({:.0} fps)",
        1.0 / per_frame.as_secs_f64()
    );

    assert!(changed > 1000, "the animated pose changed on screen ({changed} pixels)");
    println!("animated_3d ok");
}
