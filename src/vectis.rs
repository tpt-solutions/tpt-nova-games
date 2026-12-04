//! Importers for Vectis, the asset pipeline (spec section 5.1). Enabled with the `vectis` feature.
//!
//! Vectis calls an importer to turn raw source bytes into a runtime-ready blob. Every importer here is
//! deterministic and writes a small header, so the runtime can check what it is reading. Formats with no
//! importer here yet (animation, scene) are listed in `vectis-domain.toml` only once they exist.

use tpt_vectis_dag::{ImportError, Importer, ImporterRegistry};

/// Header tag for texture blobs: `NTEX`, width (u32 LE), height (u32 LE), then RGBA8 rows, top first.
pub const TEXTURE_MAGIC: &[u8; 4] = b"NTEX";
/// Header tag for audio blobs: `NAUD`, sample rate (u32 LE), channels (u16 LE), frames (u32 LE), then
/// interleaved `f32` samples, little-endian.
pub const AUDIO_MAGIC: &[u8; 4] = b"NAUD";

fn fail(path: &str, reason: impl Into<String>) -> ImportError {
    ImportError { path: path.to_string(), reason: reason.into() }
}

/// Parse a binary PPM header. Returns width, height and the offset where pixel data starts.
fn parse_ppm_header(bytes: &[u8]) -> Result<(u32, u32, usize), String> {
    let mut pos = 0;
    let mut tokens: Vec<&[u8]> = Vec::with_capacity(4);
    while tokens.len() < 4 {
        // Skip whitespace and `#` comments.
        while pos < bytes.len() && (bytes[pos].is_ascii_whitespace() || bytes[pos] == b'#') {
            if bytes[pos] == b'#' {
                while pos < bytes.len() && bytes[pos] != b'\n' {
                    pos += 1;
                }
            } else {
                pos += 1;
            }
        }
        let start = pos;
        while pos < bytes.len() && !bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if start == pos {
            return Err("truncated PPM header".to_string());
        }
        tokens.push(&bytes[start..pos]);
    }
    if tokens[0] != b"P6".as_slice() {
        return Err("not a binary PPM (P6)".to_string());
    }
    let number = |t: &[u8]| {
        std::str::from_utf8(t)
            .ok()
            .and_then(|s| s.parse::<u32>().ok())
            .ok_or_else(|| "bad number in the PPM header".to_string())
    };
    let (width, height, maxval) = (number(tokens[1])?, number(tokens[2])?, number(tokens[3])?);
    if maxval != 255 {
        return Err("only 8-bit PPM (maxval 255) is supported".to_string());
    }
    // Exactly one whitespace byte separates the header from the pixels.
    Ok((width, height, pos + 1))
}

/// Binary PPM (`P6`, 8-bit) to an `NTEX` RGBA8 blob, with opaque alpha.
pub struct PpmTextureImporter;

impl Importer for PpmTextureImporter {
    fn name(&self) -> &str {
        "nova-texture-ppm"
    }

    fn accepts(&self, extension: &str) -> bool {
        extension == "ppm"
    }

    fn import(&self, path: &str, bytes: &[u8]) -> Result<Vec<u8>, ImportError> {
        let (width, height, data_start) = parse_ppm_header(bytes).map_err(|r| fail(path, r))?;
        let pixels = width as usize * height as usize;
        let data = &bytes[data_start..];
        if data.len() < pixels * 3 {
            return Err(fail(path, "pixel data is shorter than the header claims"));
        }
        let mut out = Vec::with_capacity(12 + pixels * 4);
        out.extend_from_slice(TEXTURE_MAGIC);
        out.extend_from_slice(&width.to_le_bytes());
        out.extend_from_slice(&height.to_le_bytes());
        for i in 0..pixels {
            out.extend_from_slice(&[data[i * 3], data[i * 3 + 1], data[i * 3 + 2], 255]);
        }
        Ok(out)
    }
}

/// WAV to an `NAUD` blob, decoded by tpt-media. Needs the `codecs` feature.
#[cfg(feature = "codecs")]
pub struct WavAudioImporter;

#[cfg(feature = "codecs")]
impl Importer for WavAudioImporter {
    fn name(&self) -> &str {
        "nova-audio-wav"
    }

    fn accepts(&self, extension: &str) -> bool {
        extension == "wav"
    }

    fn import(&self, path: &str, bytes: &[u8]) -> Result<Vec<u8>, ImportError> {
        let clip = crate::audio::codec::decode_wav(bytes).map_err(|e| fail(path, e))?;
        if clip.channels == 0 {
            return Err(fail(path, "WAV has no channels"));
        }
        let frames = clip.samples.len() / usize::from(clip.channels);
        let mut out = Vec::with_capacity(14 + clip.samples.len() * 4);
        out.extend_from_slice(AUDIO_MAGIC);
        out.extend_from_slice(&clip.sample_rate.to_le_bytes());
        out.extend_from_slice(&u16::from(clip.channels).to_le_bytes());
        out.extend_from_slice(&(frames as u32).to_le_bytes());
        for s in &clip.samples {
            out.extend_from_slice(&s.to_le_bytes());
        }
        Ok(out)
    }
}

/// TrueType / OpenType font. The bytes pass through unchanged once the magic number checks out.
pub struct FontImporter;

impl Importer for FontImporter {
    fn name(&self) -> &str {
        "nova-font"
    }

    fn accepts(&self, extension: &str) -> bool {
        extension == "ttf" || extension == "otf"
    }

    fn import(&self, path: &str, bytes: &[u8]) -> Result<Vec<u8>, ImportError> {
        let known =
            bytes.starts_with(&[0, 1, 0, 0]) || bytes.starts_with(b"true") || bytes.starts_with(b"OTTO");
        if !known {
            return Err(fail(path, "not a TrueType or OpenType font"));
        }
        Ok(bytes.to_vec())
    }
}

/// Header tag for animation blobs: `NANM`, duration (f32 LE), channel count (u32 LE), then per channel: bone
/// (u32), property (u8: 0 translation, 1 rotation, 2 scale), interpolation (u8: 0 step, 1 linear, 2 cubic), key
/// count (u32), and keys of five f32 each (time, then the four components). Events follow: count (u32), then
/// per event time (f32), name length (u32) and UTF-8 name.
pub const ANIM_MAGIC: &[u8; 4] = b"NANM";

struct Channel {
    bone: u32,
    property: u8,
    interpolation: u8,
    keys: Vec<(f32, [f32; 4])>,
}

fn number<T: std::str::FromStr>(token: Option<&str>, what: &str, line: usize) -> Result<T, String> {
    token.and_then(|t| t.parse::<T>().ok()).ok_or_else(|| format!("line {line}: expected {what}"))
}

/// Text animation source to an `NANM` blob. The format is one directive per line, `#` starts a comment:
///
/// ```text
/// duration 2.0
/// channel 1 rotation linear
/// key 0.0 0 0 0 1
/// key 1.0 0 0 0.38 0.92
/// event 0.5 footstep
/// ```
///
/// Keys belong to the most recent channel and must be in increasing time order.
pub struct AnimTextImporter;

impl Importer for AnimTextImporter {
    fn name(&self) -> &str {
        "nova-anim-text"
    }

    fn accepts(&self, extension: &str) -> bool {
        extension == "anim"
    }

    fn import(&self, path: &str, bytes: &[u8]) -> Result<Vec<u8>, ImportError> {
        let text = std::str::from_utf8(bytes).map_err(|_| fail(path, "animation source is not UTF-8"))?;
        parse_anim(text).map_err(|r| fail(path, r))
    }
}

fn parse_anim(text: &str) -> Result<Vec<u8>, String> {
    let mut duration: Option<f32> = None;
    let mut channels: Vec<Channel> = Vec::new();
    let mut events: Vec<(f32, String)> = Vec::new();
    for (index, raw) in text.lines().enumerate() {
        let line_no = index + 1;
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let mut words = line.split_whitespace();
        match words.next() {
            Some("duration") => {
                let d: f32 = number(words.next(), "a duration in seconds", line_no)?;
                if d.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
                    return Err(format!("line {line_no}: duration must be positive"));
                }
                duration = Some(d);
            }
            Some("channel") => {
                let bone: u32 = number(words.next(), "a bone index", line_no)?;
                let property = match words.next() {
                    Some("translation") => 0,
                    Some("rotation") => 1,
                    Some("scale") => 2,
                    _ => {
                        return Err(format!(
                            "line {line_no}: property must be translation, rotation or scale"
                        ))
                    }
                };
                let interpolation = match words.next() {
                    Some("step") => 0,
                    Some("linear") => 1,
                    Some("cubic") => 2,
                    _ => return Err(format!("line {line_no}: interpolation must be step, linear or cubic")),
                };
                channels.push(Channel { bone, property, interpolation, keys: Vec::new() });
            }
            Some("key") => {
                let channel =
                    channels.last_mut().ok_or_else(|| format!("line {line_no}: key before any channel"))?;
                let time: f32 = number(words.next(), "a key time", line_no)?;
                let mut value = [0.0f32; 4];
                for slot in value.iter_mut() {
                    *slot = number(words.next(), "four key values", line_no)?;
                }
                if let Some((last, _)) = channel.keys.last() {
                    if time <= *last {
                        return Err(format!("line {line_no}: key times must increase"));
                    }
                }
                channel.keys.push((time, value));
            }
            Some("event") => {
                let time: f32 = number(words.next(), "an event time", line_no)?;
                let name: Vec<&str> = words.collect();
                if name.is_empty() {
                    return Err(format!("line {line_no}: event needs a name"));
                }
                events.push((time, name.join(" ")));
            }
            Some(other) => return Err(format!("line {line_no}: unknown directive `{other}`")),
            None => {}
        }
    }
    let duration = duration.ok_or("no `duration` line")?;
    if channels.is_empty() {
        return Err("no channels".to_string());
    }
    let mut out = Vec::new();
    out.extend_from_slice(ANIM_MAGIC);
    out.extend_from_slice(&duration.to_le_bytes());
    out.extend_from_slice(&(channels.len() as u32).to_le_bytes());
    for ch in &channels {
        out.extend_from_slice(&ch.bone.to_le_bytes());
        out.push(ch.property);
        out.push(ch.interpolation);
        out.extend_from_slice(&(ch.keys.len() as u32).to_le_bytes());
        for (time, value) in &ch.keys {
            out.extend_from_slice(&time.to_le_bytes());
            for v in value {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
    }
    out.extend_from_slice(&(events.len() as u32).to_le_bytes());
    for (time, name) in &events {
        out.extend_from_slice(&time.to_le_bytes());
        out.extend_from_slice(&(name.len() as u32).to_le_bytes());
        out.extend_from_slice(name.as_bytes());
    }
    Ok(out)
}

/// Scene source (`.ron`) to canonical JSON. The scene is parsed, migrated to the current version and
/// validated by tpt-nova-scene, so only scenes the runtime can load get through.
#[cfg(feature = "nova")]
pub struct SceneImporter;

#[cfg(feature = "nova")]
impl Importer for SceneImporter {
    fn name(&self) -> &str {
        "nova-scene"
    }

    fn accepts(&self, extension: &str) -> bool {
        extension == "ron"
    }

    fn import(&self, path: &str, bytes: &[u8]) -> Result<Vec<u8>, ImportError> {
        use tpt_nova_scene::{from_str, migrate, to_string, validate, SceneFormat};
        let text = std::str::from_utf8(bytes).map_err(|_| fail(path, "scene is not UTF-8"))?;
        let mut scene = from_str(text, SceneFormat::Ron).map_err(|e| fail(path, e.to_string()))?;
        migrate(&mut scene).map_err(|e| fail(path, e.to_string()))?;
        validate(&scene).map_err(|e| fail(path, e.to_string()))?;
        to_string(&scene, SceneFormat::Json).map(String::into_bytes).map_err(|e| fail(path, e.to_string()))
    }
}

/// Every importer this crate provides, registered in a fixed order. Audio is included when the `codecs`
/// feature is on.
pub fn importer_registry() -> Result<ImporterRegistry, String> {
    let mut registry = ImporterRegistry::new();
    let mut add = |importer: Box<dyn Importer>| registry.register(importer).map_err(|e| e.to_string());
    add(Box::new(PpmTextureImporter))?;
    #[cfg(feature = "codecs")]
    add(Box::new(WavAudioImporter))?;
    add(Box::new(FontImporter))?;
    add(Box::new(AnimTextImporter))?;
    #[cfg(feature = "nova")]
    add(Box::new(SceneImporter))?;
    drop(add);
    Ok(registry)
}

#[cfg(test)]
mod anim_scene_tests {
    use super::*;

    const CLIP: &str = "# a sway\nduration 2.0\nchannel 1 rotation linear\nkey 0.0 0 0 0 1\nkey 1.0 0 0 0.38 0.92\nevent 0.5 footstep step\n";

    #[test]
    fn animation_text_becomes_an_nanm_blob() {
        let blob = AnimTextImporter.import("sway.anim", CLIP.as_bytes()).unwrap();
        assert_eq!(&blob[..4], ANIM_MAGIC);
        assert_eq!(f32::from_le_bytes(blob[4..8].try_into().unwrap()), 2.0);
        assert_eq!(u32::from_le_bytes(blob[8..12].try_into().unwrap()), 1, "one channel");
        assert_eq!(u32::from_le_bytes(blob[12..16].try_into().unwrap()), 1, "bone 1");
        assert_eq!(&blob[16..18], &[1, 1], "rotation, linear");
        assert_eq!(u32::from_le_bytes(blob[18..22].try_into().unwrap()), 2, "two keys");
        let events_at = blob.len() - (4 + 4 + 4 + "footstep step".len());
        assert_eq!(u32::from_le_bytes(blob[events_at..events_at + 4].try_into().unwrap()), 1, "one event");
    }

    #[test]
    fn animation_errors_name_the_line() {
        let unsorted = "duration 1\nchannel 0 scale step\nkey 1 1 1 1 1\nkey 0.5 1 1 1 1\n";
        let err = AnimTextImporter.import("a.anim", unsorted.as_bytes()).unwrap_err();
        assert!(err.reason.contains("line 4"), "{}", err.reason);
        assert!(
            AnimTextImporter.import("a.anim", b"duration 1\nkey 0 0 0 0 0\n").is_err(),
            "key before channel"
        );
        assert!(AnimTextImporter.import("a.anim", b"channel 0 spin step\n").is_err(), "unknown property");
    }

    #[cfg(feature = "nova")]
    #[test]
    fn scene_round_trips_to_canonical_json() {
        use tpt_nova_ecs::{Transform, Vec3, World};
        let mut world = World::new();
        let e = world.spawn();
        world.add_component(
            e,
            Transform::new(Vec3::new(1.0, 2.0, 3.0), tpt_nova_ecs::Quat::IDENTITY, Vec3::ONE),
        );
        let ron =
            tpt_nova_scene::to_string(&tpt_nova_scene::dump_world(&world), tpt_nova_scene::SceneFormat::Ron)
                .unwrap();
        let json = SceneImporter.import("level.ron", ron.as_bytes()).unwrap();
        let text = String::from_utf8(json.clone()).unwrap();
        assert!(text.contains("\"version\""));
        assert_eq!(json, SceneImporter.import("level.ron", ron.as_bytes()).unwrap(), "deterministic");
        assert!(SceneImporter.import("bad.ron", b"(not a scene").is_err());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ppm(width: u32, height: u32, pixels: &[u8]) -> Vec<u8> {
        let mut out = format!("P6\n# made by a test\n{width} {height}\n255\n").into_bytes();
        out.extend_from_slice(pixels);
        out
    }

    #[test]
    fn ppm_becomes_an_rgba_blob_with_a_header() {
        let blob = PpmTextureImporter.import("a.ppm", &ppm(2, 1, &[1, 2, 3, 4, 5, 6])).unwrap();
        assert_eq!(&blob[..4], TEXTURE_MAGIC);
        assert_eq!(u32::from_le_bytes(blob[4..8].try_into().unwrap()), 2);
        assert_eq!(u32::from_le_bytes(blob[8..12].try_into().unwrap()), 1);
        assert_eq!(&blob[12..], &[1, 2, 3, 255, 4, 5, 6, 255]);
    }

    #[test]
    fn bad_ppm_is_rejected_with_a_reason() {
        let wrong_magic = b"P3\n1 1\n255\n\x00\x00\x00".to_vec();
        assert!(PpmTextureImporter.import("x.ppm", &wrong_magic).unwrap_err().reason.contains("P6"));
        let short = ppm(4, 4, &[0; 3]);
        assert!(PpmTextureImporter.import("x.ppm", &short).unwrap_err().reason.contains("shorter"));
    }

    #[test]
    fn fonts_need_a_known_magic_number() {
        assert!(FontImporter.import("f.ttf", &[0, 1, 0, 0, 9, 9]).is_ok());
        assert!(FontImporter.import("f.otf", b"OTTO....").is_ok());
        assert!(FontImporter.import("f.ttf", b"not a font").is_err());
    }

    #[test]
    fn registry_routes_extensions_and_is_deterministic() {
        let registry = importer_registry().unwrap();
        assert!(registry.find("art/hero.ppm").is_some());
        assert!(registry.find("ui/mono.ttf").is_some());
        assert!(registry.find("scene.gltf").is_none(), "no importer for that format yet");
        let first = PpmTextureImporter.import("a.ppm", &ppm(1, 1, &[7, 8, 9])).unwrap();
        let second = PpmTextureImporter.import("a.ppm", &ppm(1, 1, &[7, 8, 9])).unwrap();
        assert_eq!(first, second, "the same input gives the same output");
    }

    #[cfg(feature = "codecs")]
    #[test]
    fn wav_becomes_an_audio_blob() {
        let mut wav = Vec::new();
        let samples = [0.25f32, -0.5];
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36u32 + 8).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&3u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&22_050u32.to_le_bytes());
        wav.extend_from_slice(&(22_050u32 * 4).to_le_bytes());
        wav.extend_from_slice(&4u16.to_le_bytes());
        wav.extend_from_slice(&32u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&8u32.to_le_bytes());
        for s in samples {
            wav.extend_from_slice(&s.to_le_bytes());
        }
        let blob = WavAudioImporter.import("a.wav", &wav).unwrap();
        assert_eq!(&blob[..4], AUDIO_MAGIC);
        assert_eq!(u32::from_le_bytes(blob[4..8].try_into().unwrap()), 22_050);
        assert_eq!(u16::from_le_bytes(blob[8..10].try_into().unwrap()), 1);
        assert_eq!(u32::from_le_bytes(blob[10..14].try_into().unwrap()), 2);
        assert_eq!(&blob[14..18], &0.25f32.to_le_bytes());
    }
}
