//! Renders the scene on the GPU, then draws a menu over it. The menu's layout and draw list come from the
//! game's UI system and are composited onto the frame: backgrounds, the focus ring, and text when a font is
//! found. The example checks the button colours at their centres and writes the frame as a PPM.
//!
//! Needs a GPU adapter. Run with: `cargo run --example ui_overlay --features "render text"`

use std::time::Duration;

use tpt_nova_games::camera::{Camera, Projection};
use tpt_nova_games::nova::NovaScene;
use tpt_nova_games::prelude::*;
use tpt_nova_games::render_ui::{composite_ui, composite_ui_with_text, TextRenderer};
use tpt_nova_games::ui::{ui_draw_system, ui_layout_system};
use tpt_nova_render::offscreen::Frame;
use tpt_nova_render::OffscreenRenderer;

const WIDTH: u32 = 480;
const HEIGHT: u32 = 270;

/// A UI font for the example: `TPT_FONT` if set, else a common system font. Fonts are not bundled.
fn font_bytes() -> Option<Vec<u8>> {
    const CANDIDATES: &[&str] = &[
        "C:/Windows/Fonts/arial.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/System/Library/Fonts/Supplemental/Arial.ttf",
    ];
    std::env::var_os("TPT_FONT")
        .and_then(|p| std::fs::read(p).ok())
        .or_else(|| CANDIDATES.iter().find_map(|p| std::fs::read(p).ok()))
}

fn main() {
    // The scene: a floor and one cube, seen from a little above.
    let mut scene = NovaScene::new();
    scene.spawn_cube(Transform {
        translation: Vec3::new(0.0, -0.5, 0.0),
        scale: Vec3::new(10.0, 1.0, 10.0),
        ..Transform::default()
    });
    scene.spawn_cube(Transform::from_translation(Vec3::new(0.0, 0.5, 0.0)));
    let mut cam = Camera::new(Projection::Perspective {
        fov: 0.9,
        aspect: WIDTH as f32 / HEIGHT as f32,
        near: 0.1,
        far: 100.0,
    });
    cam.transform.translation = Vec3::new(0.0, 2.5, 6.0);
    cam.look_at(Vec3::new(0.0, 0.5, 0.0));
    scene.sync_camera(&cam).expect("perspective camera");

    let mut renderer = OffscreenRenderer::new().expect("a GPU adapter is required for ui_overlay");
    let mut frame = renderer.render(scene.world(), WIDTH, HEIGHT).expect("frame renders");

    // The menu: a panel in the top-left corner with two buttons, the first focused.
    let mut menu = UiTree::parse(
        "menu - panel anchor=top-left w=160 h=96 bg=#202830\n\
         play menu button focus=true bg=#3070d0 h=40 click=play text=Play\n\
         quit menu button focus=true bg=#a03030 h=40 click=quit text=Quit\n",
    )
    .expect("the menu parses");
    menu.canvas.size = Vec2::new(WIDTH as f32, HEIGHT as f32);
    let registry = DriverRegistry::new();
    let ctx = DriverContext::new();
    ui_layout_system(&registry, &ctx, &mut menu, Duration::ZERO);
    menu.focus = menu.elements.iter().find(|e| e.name == "play").map(|e| e.id);

    let commands = ui_draw_system(&registry, &ctx, &menu);
    // Shapes alone, for comparison with the text pass.
    let mut scratch = Frame { width: WIDTH, height: HEIGHT, rgba: vec![0; (WIDTH * HEIGHT * 4) as usize] };
    let shapes_only = composite_ui(&mut scratch, &commands);
    let font = font_bytes();
    let touched = match &font {
        Some(bytes) => {
            let mut text = TextRenderer::from_bytes(bytes).expect("the font loads");
            composite_ui_with_text(&mut frame, &commands, &mut text)
        }
        None => {
            println!("no font found (set TPT_FONT to a .ttf or .otf file): drawing shapes only");
            composite_ui(&mut frame, &commands)
        }
    };
    if font.is_some() {
        println!("text added {} pixels on top of the {shapes_only} shape pixels", touched - shapes_only);
        assert!(touched > shapes_only, "the labels were drawn");
    }

    // Check the colour at the centre of each button.
    let centre = |name: &str| {
        let r = menu.elements.iter().find(|e| e.name == name).expect("element exists").rect;
        ((r.x + r.w / 2.0) as u32, (r.y + r.h / 2.0) as u32)
    };
    let (px, py) = centre("play");
    let (qx, qy) = centre("quit");
    let play = frame.pixel(px, py).expect("inside the frame");
    let quit = frame.pixel(qx, qy).expect("inside the frame");
    println!(
        "play button centre {:?} = {:?}; quit button centre {:?} = {:?}",
        (px, py),
        &play[..3],
        (qx, qy),
        &quit[..3]
    );
    println!("{touched} pixels touched by the overlay");

    let path = std::env::temp_dir().join("tpt_ui_overlay.ppm");
    let mut ppm = format!("P6\n{WIDTH} {HEIGHT}\n255\n").into_bytes();
    for px in frame.rgba.chunks_exact(4) {
        ppm.extend_from_slice(&px[..3]);
    }
    std::fs::write(&path, ppm).expect("write the frame");
    println!("frame written to {}", path.display());

    assert_eq!(&play[..3], &[0x30, 0x70, 0xd0], "the play button's colour");
    assert_eq!(&quit[..3], &[0xa0, 0x30, 0x30], "the quit button's colour");
    println!("ui_overlay ok");
}
