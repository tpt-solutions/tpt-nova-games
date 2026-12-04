//! Draw a UI onto a rendered frame. Enabled with the `render` feature.
//!
//! The offscreen renderer returns pixels on the CPU, so the UI's draw list is composited there: backgrounds,
//! borders and a focus ring, in paint order, with alpha blending. Text is not drawn, because this path has no
//! font. A windowed renderer draws UI through tpt-nova-ui instead.

use tpt_nova_render::offscreen::Frame;

use crate::math::Color;
use crate::ui::{DrawCmd, Rect};

/// Colour of the focus ring drawn around the focused element.
pub const FOCUS_RING: Color = Color { r: 1.0, g: 0.82, b: 0.0, a: 1.0 };
/// Width of the focus ring in pixels.
pub const FOCUS_WIDTH: u32 = 2;

fn blend(frame: &mut Frame, x: u32, y: u32, c: Color) {
    let i = ((y * frame.width + x) * 4) as usize;
    let a = c.a.clamp(0.0, 1.0);
    for (k, src) in [c.r, c.g, c.b].into_iter().enumerate() {
        let dst = f32::from(frame.rgba[i + k]) / 255.0;
        frame.rgba[i + k] = ((src.clamp(0.0, 1.0) * a + dst * (1.0 - a)) * 255.0).round() as u8;
    }
}

/// Visit the pixels of the rectangle `[x0, x1) x [y0, y1)` clipped to the frame.
fn fill(
    frame: &mut Frame,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    mut f: impl FnMut(&mut Frame, u32, u32),
) -> usize {
    let (w, h) = (frame.width as i64, frame.height as i64);
    let xs = (x0.floor() as i64).clamp(0, w);
    let xe = (x1.ceil() as i64).clamp(0, w);
    let ys = (y0.floor() as i64).clamp(0, h);
    let ye = (y1.ceil() as i64).clamp(0, h);
    let mut touched = 0;
    for y in ys..ye {
        for x in xs..xe {
            f(frame, x as u32, y as u32);
            touched += 1;
        }
    }
    touched
}

/// Composite draw commands onto `frame`, in order. Returns how many pixels were touched.
pub fn composite_ui(frame: &mut Frame, cmds: &[DrawCmd]) -> usize {
    let mut touched = 0;
    for cmd in cmds {
        let r = cmd.rect;
        if let Some(bg) = cmd.background {
            touched += fill(frame, r.x, r.y, r.x + r.w, r.y + r.h, |f, x, y| blend(f, x, y, bg));
        }
        if let Some(border) = cmd.border {
            touched +=
                outline(frame, r.x, r.y, r.x + r.w, r.y + r.h, border.width.max(1.0) as u32, border.color);
        }
        if cmd.focused {
            touched += outline(frame, r.x, r.y, r.x + r.w, r.y + r.h, FOCUS_WIDTH, FOCUS_RING);
        }
    }
    touched
}

/// Draw a `width`-pixel outline just inside the rectangle.
fn outline(frame: &mut Frame, x0: f32, y0: f32, x1: f32, y1: f32, width: u32, c: Color) -> usize {
    let t = width as f32;
    let mut touched = 0;
    touched += fill(frame, x0, y0, x1, y0 + t, |f, x, y| blend(f, x, y, c));
    touched += fill(frame, x0, y1 - t, x1, y1, |f, x, y| blend(f, x, y, c));
    touched += fill(frame, x0, y0 + t, x0 + t, y1 - t, |f, x, y| blend(f, x, y, c));
    touched += fill(frame, x1 - t, y0 + t, x1, y1 - t, |f, x, y| blend(f, x, y, c));
    touched
}

#[cfg(feature = "text")]
use std::collections::HashMap;

/// A font plus a cache of rasterised glyphs, for drawing UI text onto a frame. Enabled with the `text` feature.
/// Fonts are loaded from bytes at run time; none is bundled.
#[cfg(feature = "text")]
pub struct TextRenderer {
    font: fontdue::Font,
    glyphs: HashMap<(char, u32), (fontdue::Metrics, Vec<u8>)>,
}

#[cfg(feature = "text")]
impl TextRenderer {
    /// Load a TrueType or OpenType font from its bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let font =
            fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()).map_err(|e| e.to_string())?;
        Ok(Self { font, glyphs: HashMap::new() })
    }

    /// Draw `text` into `rect` on `frame`: left-aligned with 4 px of padding and vertically centred. Ink is
    /// clipped to the rectangle and to the frame. Returns how many pixels were touched.
    pub fn draw(&mut self, frame: &mut Frame, rect: Rect, text: &str, size: f32, color: Color) -> usize {
        let px = size.round().max(1.0) as u32;
        let Some(lines) = self.font.horizontal_line_metrics(px as f32) else {
            return 0;
        };
        let baseline = rect.y + (rect.h - (lines.ascent - lines.descent)) / 2.0 + lines.ascent;
        let right = (rect.x + rect.w).min(frame.width as f32);
        let bottom = (rect.y + rect.h).min(frame.height as f32);
        let mut cursor = rect.x + 4.0;
        let mut touched = 0;
        for c in text.chars() {
            let font = &self.font;
            let (m, bitmap) = self.glyphs.entry((c, px)).or_insert_with(|| font.rasterize(c, px as f32));
            let gx = cursor + m.xmin as f32;
            let gy = baseline - (m.ymin as f32 + m.height as f32);
            for row in 0..m.height {
                for col in 0..m.width {
                    let coverage = bitmap[row * m.width + col];
                    if coverage == 0 {
                        continue;
                    }
                    let (x, y) = (gx + col as f32, gy + row as f32);
                    if x < rect.x.max(0.0) || x >= right || y < rect.y.max(0.0) || y >= bottom {
                        continue;
                    }
                    let alpha = color.a * f32::from(coverage) / 255.0;
                    blend(frame, x as u32, y as u32, Color::rgba(color.r, color.g, color.b, alpha));
                    touched += 1;
                }
            }
            cursor += m.advance_width;
            if cursor >= right {
                break;
            }
        }
        touched
    }
}

/// Composite the draw list, then draw each element's text with `text`. Returns pixels touched.
#[cfg(feature = "text")]
pub fn composite_ui_with_text(frame: &mut Frame, cmds: &[DrawCmd], text: &mut TextRenderer) -> usize {
    let mut touched = composite_ui(frame, cmds);
    for cmd in cmds {
        if let Some((s, color, size)) = &cmd.text {
            touched += text.draw(frame, cmd.rect, s, *size, *color);
        }
    }
    touched
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{DrawCmd, Rect};

    fn blank(w: u32, h: u32) -> Frame {
        Frame { width: w, height: h, rgba: vec![0; (w * h * 4) as usize] }
    }

    fn cmd(rect: Rect, background: Option<Color>, focused: bool) -> DrawCmd {
        DrawCmd { element: 0, rect, background, border: None, text: None, focused }
    }

    #[test]
    fn background_fills_its_rectangle_and_nothing_else() {
        let mut f = blank(8, 8);
        let red = Color::rgba(1.0, 0.0, 0.0, 1.0);
        composite_ui(&mut f, &[cmd(Rect { x: 2.0, y: 2.0, w: 3.0, h: 2.0 }, Some(red), false)]);
        assert_eq!(f.pixel(2, 2), Some([255, 0, 0, 0]));
        assert_eq!(f.pixel(4, 3), Some([255, 0, 0, 0]));
        assert_eq!(f.pixel(5, 2), Some([0, 0, 0, 0]), "just outside");
        assert_eq!(f.pixel(2, 4), Some([0, 0, 0, 0]), "below");
    }

    #[test]
    fn half_transparent_blends_with_what_is_there() {
        let mut f = blank(2, 2);
        let white_half = Color::rgba(1.0, 1.0, 1.0, 0.5);
        composite_ui(&mut f, &[cmd(Rect { x: 0.0, y: 0.0, w: 2.0, h: 2.0 }, Some(white_half), false)]);
        let p = f.pixel(0, 0).unwrap();
        assert!((126..=128).contains(&p[0]), "half of white over black, got {p:?}");
    }

    #[test]
    fn focus_ring_is_drawn_inside_the_edge_and_clipped_to_the_frame() {
        let mut f = blank(10, 10);
        composite_ui(&mut f, &[cmd(Rect { x: -2.0, y: 0.0, w: 6.0, h: 6.0 }, None, true)]);
        assert_eq!(f.pixel(0, 0), Some([255, 209, 0, 0]), "ring on the visible edge");
        assert_eq!(f.pixel(1, 3), Some([0, 0, 0, 0]), "interior untouched");
        assert_eq!(f.pixel(3, 3), Some([255, 209, 0, 0]), "right-hand ring");
    }
}

#[cfg(all(test, feature = "text"))]
mod text_tests {
    use super::*;
    use crate::ui::Rect;

    /// A font for tests: `TPT_TEST_FONT` if set, else the first common system font that exists.
    fn font_bytes() -> Option<Vec<u8>> {
        const CANDIDATES: &[&str] = &[
            "C:/Windows/Fonts/arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/System/Library/Fonts/Supplemental/Arial.ttf",
        ];
        std::env::var_os("TPT_TEST_FONT")
            .and_then(|p| std::fs::read(p).ok())
            .or_else(|| CANDIDATES.iter().find_map(|p| std::fs::read(p).ok()))
    }

    fn blank(w: u32, h: u32) -> Frame {
        Frame { width: w, height: h, rgba: vec![0; (w * h * 4) as usize] }
    }

    #[test]
    fn text_puts_ink_inside_its_rectangle() {
        let Some(bytes) = font_bytes() else {
            eprintln!("skipped: no font found (set TPT_TEST_FONT to a .ttf or .otf file)");
            return;
        };
        let mut text = TextRenderer::from_bytes(&bytes).expect("the font loads");
        let mut frame = blank(160, 40);
        let rect = Rect { x: 10.0, y: 5.0, w: 100.0, h: 30.0 };
        let touched = text.draw(&mut frame, rect, "Hello", 18.0, Color::rgba(1.0, 1.0, 1.0, 1.0));
        assert!(touched > 40, "some ink was drawn: {touched}");
        for y in 0..40 {
            for x in 0..160 {
                let inside = (10..110).contains(&x) && (5..35).contains(&y);
                if !inside {
                    assert_eq!(frame.pixel(x, y), Some([0, 0, 0, 0]), "ink outside the rectangle at {x},{y}");
                }
            }
        }
    }

    #[test]
    fn text_is_clipped_at_the_rectangle_edge() {
        let Some(bytes) = font_bytes() else {
            eprintln!("skipped: no font found (set TPT_TEST_FONT)");
            return;
        };
        let mut text = TextRenderer::from_bytes(&bytes).unwrap();
        let mut frame = blank(200, 40);
        text.draw(
            &mut frame,
            Rect { x: 0.0, y: 0.0, w: 30.0, h: 40.0 },
            "WWWWWWWW",
            20.0,
            Color::rgba(1.0, 1.0, 1.0, 1.0),
        );
        assert_eq!(frame.pixel(30, 20), Some([0, 0, 0, 0]), "nothing past the right edge");
    }
}
