//! Builds a small game's assets through the Vectis pipeline, using this crate's importers. A project is
//! written to the temp folder: a texture, a font, an animation, a scene and a WAV. The build runs twice. The
//! first run executes every importer; the second should restore everything from the content-addressed cache.
//!
//! Run with: `cargo run --example vectis_build --features vectis-build`

use std::fs;
use std::path::PathBuf;

use tpt_nova_games::vectis::importer_registry;
use tpt_vectis_cli::project::{build_with, template_config, Project};

fn wav() -> Vec<u8> {
    let samples = [0.0f32, 0.5, -0.5, 0.25];
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36u32 + 16).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&3u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&48_000u32.to_le_bytes());
    out.extend_from_slice(&(48_000u32 * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&16u32.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

fn write_project(root: &PathBuf) {
    let _ = fs::remove_dir_all(root);
    fs::create_dir_all(root.join("assets")).unwrap();
    fs::create_dir_all(root.join("drivers")).unwrap();
    fs::write(root.join("vectis.toml"), template_config("demo")).unwrap();
    fs::write(root.join("assets/hero.ppm"), b"P6\n2 1\n255\n\x10\x20\x30\x40\x50\x60").unwrap();
    fs::write(root.join("assets/ui.ttf"), [0u8, 1, 0, 0, 0, 0, 0, 0]).unwrap();
    fs::write(
        root.join("assets/sway.anim"),
        "duration 2.0\nchannel 1 rotation linear\nkey 0 0 0 0 1\nkey 1 0 0 0.38 0.92\n",
    )
    .unwrap();
    fs::write(root.join("assets/shot.wav"), wav()).unwrap();
    let scene = {
        let mut world = tpt_nova_ecs::World::new();
        let e = world.spawn();
        world.add_component(e, tpt_nova_ecs::Transform::default());
        tpt_nova_scene::to_string(&tpt_nova_scene::dump_world(&world), tpt_nova_scene::SceneFormat::Ron)
            .unwrap()
    };
    fs::write(root.join("assets/level.ron"), scene).unwrap();
}

fn main() {
    let root = std::env::temp_dir().join("tpt_vectis_demo");
    write_project(&root);
    let project = Project::load(&root).expect("the project loads");

    let first = build_with(&project, "dev", &[], importer_registry().unwrap()).expect("first build");
    println!(
        "first build: {} assets, {} executed, {} from cache",
        first.assets.len(),
        first.executed,
        first.cached
    );
    assert_eq!(first.assets.len(), 5, "all five assets were imported");
    assert_eq!(first.executed, 5);
    assert_eq!(first.cached, 0);

    let second = build_with(&project, "dev", &[], importer_registry().unwrap()).expect("second build");
    println!(
        "second build: {} assets, {} executed, {} from cache",
        second.assets.len(),
        second.executed,
        second.cached
    );
    assert_eq!(second.executed, 0, "nothing changed, so nothing ran");
    assert_eq!(second.cached, 5, "every asset came from the cache");
    println!("vectis_build ok");
}
