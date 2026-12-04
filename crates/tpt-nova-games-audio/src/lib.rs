//! Spatial audio: listener and source components, distance attenuation, panning, Doppler,
//! occlusion, streaming reads, audio zones and hot-reloadable clips.
//!
//! This crate computes mix parameters; it does not open an output device. A backend (cpal/ALSA)
//! consumes [`MixOutput`] and [`AudioStream`] chunks. Backend wiring is not in this crate yet.

#![warn(missing_docs)]

use std::sync::Arc;
use std::time::Duration;

use tpt_nova_games_drivers::{Driver, DriverContext, DriverRegistry};
use tpt_nova_games_math::{clamp01, Aabb, Vec3};

/// Speed of sound in air, m/s, used by the Doppler calculation.
pub const SPEED_OF_SOUND: f32 = 343.0;

/// Index of a clip in a `ClipStore`.
pub type AudioClipId = u32;

/// Interleaved f32 PCM samples.
#[derive(Clone, Debug, PartialEq)]
pub struct AudioBuffer {
    /// Interleaved samples: one `f32` per channel per frame.
    pub samples: Vec<f32>,
    /// Number of interleaved channels.
    pub channels: u8,
    /// Samples per second, per channel.
    pub sample_rate: u32,
}

impl AudioBuffer {
    /// Number of frames: samples divided by channels.
    pub fn frames(&self) -> usize {
        if self.channels == 0 {
            0
        } else {
            self.samples.len() / self.channels as usize
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
/// A decoded clip, shared between sources without copying.
pub struct AudioClip {
    /// Decoded samples.
    pub data: Arc<AudioBuffer>,
    /// Samples per second.
    pub sample_rate: u32,
    /// Interleaved channel count.
    pub channels: u8,
    /// Length of the clip.
    pub duration: Duration,
}

impl AudioClip {
    /// Build a clip from decoded samples, deriving its format and length.
    pub fn new(buffer: AudioBuffer) -> Self {
        let sample_rate = buffer.sample_rate;
        let channels = buffer.channels;
        let duration = Duration::from_secs_f64(buffer.frames() as f64 / sample_rate.max(1) as f64);
        Self { data: Arc::new(buffer), sample_rate, channels, duration }
    }
}

/// Hot-reload: swap the buffer for a clip id in a [`ClipStore`] while sources keep referencing the id.
#[derive(Clone, Debug, Default)]
pub struct ClipStore {
    clips: Vec<Option<AudioClip>>,
}

impl ClipStore {
    /// Add a clip and return its id.
    pub fn insert(&mut self, clip: AudioClip) -> AudioClipId {
        self.clips.push(Some(clip));
        (self.clips.len() - 1) as AudioClipId
    }
    /// The clip with this id, if it exists.
    pub fn get(&self, id: AudioClipId) -> Option<&AudioClip> {
        self.clips.get(id as usize)?.as_ref()
    }
    /// Replace the clip at `id`. Playing sources pick up the new data on their next read.
    pub fn reload(&mut self, id: AudioClipId, clip: AudioClip) -> bool {
        match self.clips.get_mut(id as usize) {
            Some(slot) => {
                *slot = Some(clip);
                true
            }
            None => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Whether a source is playing.
pub enum AudioPlaybackState {
    /// Not playing.
    Stopped,
    /// Playing: the playhead advances.
    Playing,
    /// Held at the current playhead.
    Paused,
}

#[derive(Clone, Copy, Debug, PartialEq)]
/// The listening point: where sound is heard from.
pub struct AudioListener {
    /// Position in world space.
    pub position: Vec3,
    /// Velocity in world units per second, for the Doppler effect.
    pub velocity: Vec3,
    /// (forward, up)
    pub orientation: (Vec3, Vec3),
    /// Overall listener gain.
    pub volume: f32,
}

impl Default for AudioListener {
    fn default() -> Self {
        Self { position: Vec3::ZERO, velocity: Vec3::ZERO, orientation: (-Vec3::Z, Vec3::Y), volume: 1.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
/// A sound emitter.
pub struct AudioSource {
    /// Id of the clip to play.
    pub clip: AudioClipId,
    /// Position in world space.
    pub position: Vec3,
    /// Velocity in world units per second, for the Doppler effect.
    pub velocity: Vec3,
    /// Gain applied to this source.
    pub volume: f32,
    /// Playback speed multiplier. Also shifts pitch.
    pub pitch: f32,
    /// Whether playback wraps at the end.
    pub looping: bool,
    /// Whether to apply distance, pan and Doppler.
    pub spatial: bool,
    /// Distance within which the source plays at full gain.
    pub min_distance: f32,
    /// Distance beyond which the source is silent.
    pub max_distance: f32,
    /// Playback state.
    pub state: AudioPlaybackState,
    /// Playhead in seconds.
    pub playhead: f32,
}

impl AudioSource {
    /// A stopped, non-looping source for `clip`, with unit volume and spatialisation on.
    pub fn new(clip: AudioClipId) -> Self {
        Self {
            clip,
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            volume: 1.0,
            pitch: 1.0,
            looping: false,
            spatial: true,
            min_distance: 1.0,
            max_distance: 50.0,
            state: AudioPlaybackState::Stopped,
            playhead: 0.0,
        }
    }

    /// Start, or resume, playback.
    pub fn play(&mut self) {
        self.state = AudioPlaybackState::Playing;
    }
}

/// Copy the listener pose from an entity transform (position, forward, up).
pub fn audio_listener_update_system(
    listener: &mut AudioListener,
    position: Vec3,
    forward: Vec3,
    up: Vec3,
    dt: Duration,
) {
    let dt = dt.as_secs_f32();
    if dt > 0.0 {
        listener.velocity = (position - listener.position) * (1.0 / dt);
    }
    listener.position = position;
    listener.orientation = (forward, up);
}

/// Advance playback: handle loop wrap and stop at the end of non-looping clips.
pub fn audio_source_update_system(source: &mut AudioSource, clip_duration: Duration, dt: Duration) {
    if source.state != AudioPlaybackState::Playing {
        return;
    }
    let total = clip_duration.as_secs_f32();
    source.playhead += dt.as_secs_f32() * source.pitch;
    if total <= 0.0 {
        source.state = AudioPlaybackState::Stopped;
        return;
    }
    if source.playhead >= total {
        if source.looping {
            source.playhead %= total;
        } else {
            source.playhead = total;
            source.state = AudioPlaybackState::Stopped;
        }
    }
}

/// Distance attenuation parameters and output, hot-swappable through `Driver<Attenuation>`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Attenuation {
    /// Distance from the listener to the source.
    pub distance: f32,
    /// Distance within which the gain is full.
    pub min_distance: f32,
    /// Distance beyond which the gain is zero.
    pub max_distance: f32,
    /// Output gain in [0, 1].
    pub gain: f32,
}

/// Inverse-distance falloff clamped to [min, max]: 1 inside min, 0 beyond max.
pub struct InverseDistanceDriver;

impl Driver<Attenuation> for InverseDistanceDriver {
    fn name(&self) -> &'static str {
        "inverse-distance"
    }
    fn update(&self, _ctx: &DriverContext, a: &mut Attenuation, _dt: Duration) {
        a.gain = if a.distance >= a.max_distance {
            0.0
        } else if a.distance <= a.min_distance {
            1.0
        } else {
            clamp01(a.min_distance / a.distance)
        };
    }
}

/// Linear falloff between min and max, for simpler, more predictable mixes.
pub struct LinearDistanceDriver;

impl Driver<Attenuation> for LinearDistanceDriver {
    fn name(&self) -> &'static str {
        "linear-distance"
    }
    fn update(&self, _ctx: &DriverContext, a: &mut Attenuation, _dt: Duration) {
        let range = (a.max_distance - a.min_distance).max(f32::EPSILON);
        a.gain = clamp01(1.0 - (a.distance - a.min_distance) / range);
    }
}

/// Spatialization output: per-channel gains and a pitch multiplier.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spatialization {
    /// Direction of the source relative to the listener: -1 left, +1 right.
    pub pan: f32,
    /// Gain for the left channel.
    pub left: f32,
    /// Gain for the right channel.
    pub right: f32,
    /// Pitch multiplier from the Doppler effect.
    pub pitch: f32,
}

/// Equal-power stereo panning from the listener's right vector.
pub struct EqualPowerPanDriver;

impl Driver<Spatialization> for EqualPowerPanDriver {
    fn name(&self) -> &'static str {
        "equal-power-pan"
    }
    fn update(&self, _ctx: &DriverContext, s: &mut Spatialization, _dt: Duration) {
        let pan = s.pan.clamp(-1.0, 1.0);
        let theta = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
        s.left = theta.cos();
        s.right = theta.sin();
    }
}

/// Final mix parameters for one source, consumed by the backend.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MixOutput {
    /// Final gain for the left channel.
    pub left: f32,
    /// Final gain for the right channel.
    pub right: f32,
    /// Playback pitch: the source's pitch times the Doppler factor.
    pub pitch: f32,
    /// Low-pass cutoff in Hz from occlusion or zones. `None` = unfiltered.
    pub lowpass_hz: Option<f32>,
    /// Reverb wet mix, in [0, 1].
    pub wet: f32,
}

/// Doppler pitch factor for a moving source and listener.
/// Uses `f' = f * (c + v_listener) / (c - v_source)`, where velocities are projected onto the
/// line between them. Clamped to avoid blow-ups near the speed of sound.
pub fn doppler_factor(listener: &AudioListener, source: &AudioSource) -> f32 {
    let to_listener = listener.position - source.position;
    let dist = to_listener.length();
    if dist <= f32::EPSILON {
        return 1.0;
    }
    let dir = to_listener * (1.0 / dist); // source -> listener
    let vl = listener.velocity.dot(dir);
    let vs = source.velocity.dot(dir);
    let num = SPEED_OF_SOUND + vl;
    let den = (SPEED_OF_SOUND - vs).max(SPEED_OF_SOUND * 0.1);
    (num / den).clamp(0.5, 2.0)
}

/// Compute the mix for a source. Runs the attenuation and spatialization drivers if registered,
/// otherwise the built-in defaults. `occlusion` is in [0, 1]; 1 is fully blocked.
pub fn audio_mix_system(
    registry: &DriverRegistry,
    ctx: &DriverContext,
    listener: &AudioListener,
    source: &AudioSource,
    occlusion: f32,
    zone: Option<&AudioZone>,
) -> MixOutput {
    let to_source = source.position - listener.position;
    let distance = to_source.length();

    let mut att = Attenuation {
        distance,
        min_distance: source.min_distance,
        max_distance: source.max_distance,
        gain: 1.0,
    };
    registry.run_or(ctx, &mut att, Duration::ZERO, |a, _| {
        InverseDistanceDriver.update(&DriverContext::new(), a, Duration::ZERO)
    });

    let (forward, up) = listener.orientation;
    let right = forward.cross(up).normalize_or_zero();
    let pan = if distance > f32::EPSILON && source.spatial {
        to_source.normalize_or_zero().dot(right)
    } else {
        0.0
    };
    let mut sp = Spatialization { pan, left: 1.0, right: 1.0, pitch: 1.0 };
    registry.run_or(ctx, &mut sp, Duration::ZERO, |s, _| {
        EqualPowerPanDriver.update(&DriverContext::new(), s, Duration::ZERO)
    });

    let occ = clamp01(occlusion);
    let mut out_gain = source.volume * listener.volume * att.gain * (1.0 - 0.5 * occ);
    if !source.spatial {
        out_gain = source.volume * listener.volume;
    }
    let mut lowpass_hz = if occ > 0.0 { Some(20_000.0 * (1.0 - 0.9 * occ)) } else { None };
    let mut wet = 0.0;
    if let Some(z) = zone.filter(|z| z.bounds.contains(source.position)) {
        wet = z.reverb_wet;
        lowpass_hz = Some(lowpass_hz.map_or(z.lowpass_hz, |l| l.min(z.lowpass_hz)));
    }

    let doppler = if source.spatial { doppler_factor(listener, source) } else { 1.0 };
    let mut out = MixOutput {
        left: out_gain * sp.left,
        right: out_gain * sp.right,
        pitch: source.pitch * doppler,
        lowpass_hz,
        wet,
    };
    registry.run(ctx, &mut out, Duration::ZERO);
    out
}

/// Region that changes the sound of sources inside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AudioZone {
    /// The region the zone covers.
    pub bounds: Aabb,
    /// Reverb wet mix in [0, 1].
    pub reverb_wet: f32,
    /// Low-pass cutoff inside the zone, in Hz.
    pub lowpass_hz: f32,
}

/// Streams a clip in fixed-size chunks so large files never need to be fully decoded at once.
#[derive(Clone, Debug)]
pub struct AudioStream {
    /// The buffer being streamed.
    pub clip: Arc<AudioBuffer>,
    /// Frames per chunk.
    pub chunk_frames: usize,
    cursor_frame: usize,
}

impl AudioStream {
    /// Stream `clip` in chunks of `chunk_frames` frames.
    pub fn new(clip: Arc<AudioBuffer>, chunk_frames: usize) -> Self {
        Self { clip, chunk_frames: chunk_frames.max(1), cursor_frame: 0 }
    }

    /// Next interleaved chunk, or `None` at end of stream. The final chunk may be shorter.
    pub fn next_chunk(&mut self) -> Option<&[f32]> {
        let ch = self.clip.channels.max(1) as usize;
        let total = self.clip.frames();
        if self.cursor_frame >= total {
            return None;
        }
        let end = (self.cursor_frame + self.chunk_frames).min(total);
        let slice = &self.clip.samples[self.cursor_frame * ch..end * ch];
        self.cursor_frame = end;
        Some(slice)
    }

    /// Start again from the first frame.
    pub fn rewind(&mut self) {
        self.cursor_frame = 0;
    }
}

/// Master volume read from the context by [`MixerDriver`]. Defaults to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MasterVolume(pub f32);

/// Final mix stage: applies the master volume to the per-channel gains.
pub struct MixerDriver;

impl Driver<MixOutput> for MixerDriver {
    fn name(&self) -> &'static str {
        "master-mixer"
    }
    fn update(&self, ctx: &DriverContext, out: &mut MixOutput, _dt: Duration) {
        let master = ctx.read::<MasterVolume>().map_or(1.0, |m| m.0.clamp(0.0, 1.0));
        out.left = clamp01(out.left * master);
        out.right = clamp01(out.right * master);
    }
}

/// Installs the audio's default drivers: attenuation, panning and the master mixer.
pub struct AudioPlugin;

impl tpt_nova_games_drivers::Plugin for AudioPlugin {
    fn name(&self) -> &'static str {
        "audio"
    }
    fn build(
        &self,
        registry: &mut tpt_nova_games_drivers::DriverRegistry,
    ) -> Result<(), tpt_nova_games_drivers::DriverError> {
        registry.register::<Attenuation>(InverseDistanceDriver)?;
        registry.register::<Spatialization>(EqualPowerPanDriver)?;
        registry.register::<MixOutput>(MixerDriver)
    }
}

#[cfg(feature = "audio-out")]
pub mod output;

/// Plays a clip through an [`AudioStream`] in output-sized chunks, scaled by per-channel gains.
/// The gains are usually the `left` / `right` of a [`MixOutput`]. Never allocates, so it is safe in
/// the audio callback.
pub struct StreamPlayer {
    stream: AudioStream,
    looping: bool,
    finished: bool,
}

impl StreamPlayer {
    /// `out_frames` must equal the output buffer size, so each callback consumes exactly one chunk.
    pub fn new(clip: Arc<AudioBuffer>, out_frames: usize, looping: bool) -> Self {
        Self { stream: AudioStream::new(clip, out_frames), looping, finished: false }
    }

    /// True once a non-looping clip has played to its end.
    pub fn finished(&self) -> bool {
        self.finished
    }

    /// Fill an interleaved stereo buffer. `gains` is `(left, right)`. Mono sources play in both
    /// channels. Anything past the end of the clip is silence.
    pub fn fill_stereo(&mut self, out: &mut [f32], gains: (f32, f32)) {
        out.fill(0.0);
        if self.finished || out.len() < 2 {
            return;
        }
        let src_ch = usize::from(self.stream.clip.channels.max(1));
        let looping = self.looping;
        let mut chunk = self.stream.next_chunk();
        if chunk.is_none() && looping {
            self.stream.rewind();
            chunk = self.stream.next_chunk();
        }
        let Some(chunk) = chunk else {
            self.finished = true;
            return;
        };
        let right_src = src_ch.min(2) - 1;
        for f in 0..out.len() / 2 {
            let base = f * src_ch;
            if base + src_ch > chunk.len() {
                break;
            }
            out[2 * f] = chunk[base] * gains.0;
            out[2 * f + 1] = chunk[base + right_src] * gains.1;
        }
    }
}

#[cfg(feature = "codecs")]
pub mod codec;

#[cfg(test)]
mod stream_player_tests {
    use super::*;

    fn mono(samples: Vec<f32>) -> Arc<AudioBuffer> {
        Arc::new(AudioBuffer { channels: 1, sample_rate: 1000, samples })
    }

    #[test]
    fn plays_chunks_scales_by_gain_and_ends() {
        let mut p = StreamPlayer::new(mono(vec![1.0, 2.0, 3.0]), 2, false);
        let mut out = [0.0f32; 4];
        p.fill_stereo(&mut out, (1.0, 0.5));
        assert_eq!(out, [1.0, 0.5, 2.0, 1.0]);
        p.fill_stereo(&mut out, (1.0, 0.5));
        assert_eq!(out, [3.0, 1.5, 0.0, 0.0], "tail of the clip, then silence");
        p.fill_stereo(&mut out, (1.0, 1.0));
        assert!(p.finished());
        assert_eq!(out, [0.0; 4]);
    }

    #[test]
    fn looping_clip_wraps_instead_of_finishing() {
        let mut p = StreamPlayer::new(mono(vec![1.0, 2.0]), 2, true);
        let mut out = [0.0f32; 4];
        p.fill_stereo(&mut out, (1.0, 1.0));
        p.fill_stereo(&mut out, (1.0, 1.0));
        assert_eq!(out, [1.0, 1.0, 2.0, 2.0]);
        assert!(!p.finished());
    }
}

#[cfg(test)]
mod plugin_tests {
    use super::*;
    use tpt_nova_games_drivers::{DriverRegistry, Plugin};

    #[test]
    fn master_volume_scales_the_mix_through_the_plugin() {
        let mut reg = DriverRegistry::new();
        AudioPlugin.build(&mut reg).unwrap();
        let listener = AudioListener::default();
        let mut src = AudioSource::new(0);
        src.position = Vec3::new(0.0, 0.0, -2.0);
        let full = audio_mix_system(&reg, &DriverContext::new(), &listener, &src, 0.0, None);
        let mut ctx = DriverContext::new();
        ctx.insert(MasterVolume(0.5));
        let half = audio_mix_system(&reg, &ctx, &listener, &src, 0.0, None);
        assert!((half.left - full.left * 0.5).abs() < 1e-5);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listener_at_origin() -> AudioListener {
        AudioListener::default()
    }

    #[test]
    fn inverse_distance_is_full_inside_min_and_silent_past_max() {
        let mut a = Attenuation { distance: 0.5, min_distance: 1.0, max_distance: 10.0, gain: 0.0 };
        InverseDistanceDriver.update(&DriverContext::new(), &mut a, Duration::ZERO);
        assert_eq!(a.gain, 1.0);
        a.distance = 20.0;
        InverseDistanceDriver.update(&DriverContext::new(), &mut a, Duration::ZERO);
        assert_eq!(a.gain, 0.0);
        a.distance = 2.0;
        InverseDistanceDriver.update(&DriverContext::new(), &mut a, Duration::ZERO);
        assert!((a.gain - 0.5).abs() < 1e-5);
    }

    #[test]
    fn source_to_listener_right_pans_right() {
        let l = listener_at_origin(); // forward -Z, up Y => right is +X
        let mut src = AudioSource::new(0);
        src.position = Vec3::new(5.0, 0.0, 0.0);
        let mix = audio_mix_system(&DriverRegistry::new(), &DriverContext::new(), &l, &src, 0.0, None);
        assert!(mix.right > mix.left, "right={} left={}", mix.right, mix.left);
    }

    #[test]
    fn occlusion_darkens_and_filters() {
        let l = listener_at_origin();
        let mut src = AudioSource::new(0);
        src.position = Vec3::new(0.0, 0.0, -2.0);
        let open = audio_mix_system(&DriverRegistry::new(), &DriverContext::new(), &l, &src, 0.0, None);
        let blocked = audio_mix_system(&DriverRegistry::new(), &DriverContext::new(), &l, &src, 1.0, None);
        assert!(blocked.left < open.left);
        assert!(open.lowpass_hz.is_none());
        assert!(blocked.lowpass_hz.unwrap() < 20_000.0);
    }

    #[test]
    fn doppler_raises_pitch_when_approaching() {
        let mut l = listener_at_origin();
        l.position = Vec3::ZERO;
        let mut src = AudioSource::new(0);
        src.position = Vec3::new(0.0, 0.0, -100.0);
        src.velocity = Vec3::new(0.0, 0.0, 30.0); // moving toward the listener
        assert!(doppler_factor(&l, &src) > 1.0);
        src.velocity = Vec3::new(0.0, 0.0, -30.0); // receding
        assert!(doppler_factor(&l, &src) < 1.0);
    }

    #[test]
    fn non_looping_source_stops_at_end_and_loop_wraps() {
        let mut src = AudioSource::new(0);
        src.play();
        audio_source_update_system(&mut src, Duration::from_secs(1), Duration::from_millis(1500));
        assert_eq!(src.state, AudioPlaybackState::Stopped);

        src.looping = true;
        src.play();
        audio_source_update_system(&mut src, Duration::from_secs(1), Duration::from_millis(1500));
        assert_eq!(src.state, AudioPlaybackState::Playing);
        assert!((src.playhead - 0.5).abs() < 1e-3);
    }

    #[test]
    fn zone_applies_reverb_and_lowpass_inside_only() {
        let zone = AudioZone {
            bounds: Aabb::from_center_half_extents(Vec3::ZERO, Vec3::new(5.0, 5.0, 5.0)),
            reverb_wet: 0.4,
            lowpass_hz: 2000.0,
        };
        let l = listener_at_origin();
        let mut src = AudioSource::new(0);
        src.position = Vec3::new(1.0, 0.0, 0.0);
        let inside =
            audio_mix_system(&DriverRegistry::new(), &DriverContext::new(), &l, &src, 0.0, Some(&zone));
        assert_eq!(inside.wet, 0.4);
        assert_eq!(inside.lowpass_hz, Some(2000.0));
        src.position = Vec3::new(50.0, 0.0, 0.0);
        let outside =
            audio_mix_system(&DriverRegistry::new(), &DriverContext::new(), &l, &src, 0.0, Some(&zone));
        assert_eq!(outside.wet, 0.0);
    }

    #[test]
    fn stream_yields_chunks_then_ends() {
        let buf = AudioBuffer { samples: vec![0.0; 10 * 2], channels: 2, sample_rate: 10 };
        let mut s = AudioStream::new(Arc::new(buf), 4);
        let lens: Vec<usize> = std::iter::from_fn(|| s.next_chunk().map(|c| c.len())).collect();
        assert_eq!(lens, vec![8, 8, 4]);
        assert!(s.next_chunk().is_none());
    }

    #[test]
    fn hot_reload_replaces_clip_under_same_id() {
        let mut store = ClipStore::default();
        let id =
            store.insert(AudioClip::new(AudioBuffer { samples: vec![0.0; 4], channels: 1, sample_rate: 4 }));
        assert_eq!(store.get(id).unwrap().duration, Duration::from_secs(1));
        assert!(store
            .reload(id, AudioClip::new(AudioBuffer { samples: vec![0.0; 8], channels: 1, sample_rate: 4 })));
        assert_eq!(store.get(id).unwrap().duration, Duration::from_secs(2));
    }
}
