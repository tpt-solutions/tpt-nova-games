//! Playback through tpt-audio's OS backends: WASAPI on Windows, PipeWire on Linux. Enabled with the
//! `audio-out` feature. macOS has no output backend yet (its CoreAudio code is a stub upstream).
//!
//! The callback runs on the backend's driver thread and must be real-time safe: no allocation, no
//! locks, no blocking. Build it from the [`crate::MixOutput`] values that [`crate::audio_mix_system`]
//! produces.

pub use tpt_av_audio_io::{AudioBackend, AudioError, OutputCallback, StreamConfig, StreamHandle};

use tpt_av_audio_io::backend::default_backend;
use tpt_av_audio_io::{default_output_device, AudioDevice, OutputStream};

/// Start playback on the default output device through the platform's default backend.
pub fn start_default_output(
    config: StreamConfig,
    callback: OutputCallback,
) -> Result<StreamHandle, AudioError> {
    let backend = default_backend()?;
    let device = default_output_device()?;
    start_on(backend.as_ref(), &device, config, callback)
}

/// Start playback on a chosen device through a chosen backend. Games use this to let the player pick
/// a device; tests use it with [`tpt_av_audio_io::NullBackend`], which needs no hardware.
pub fn start_on(
    backend: &dyn AudioBackend,
    device: &AudioDevice,
    config: StreamConfig,
    callback: OutputCallback,
) -> Result<StreamHandle, AudioError> {
    let writer = backend.open_output_writer(device, config)?;
    OutputStream::start(device, config, writer, callback)
}

/// Output callback that plays a [`crate::StreamPlayer`] at unit gain. Move it into
/// [`start_default_output`] or [`start_on`].
pub fn player_callback(mut player: crate::StreamPlayer) -> OutputCallback {
    Box::new(move |buf| player.fill_stereo(&mut buf.data, (1.0, 1.0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::time::Duration;
    use tpt_av_audio_io::{Direction, NullBackend};

    #[test]
    fn callback_runs_and_frames_reach_the_device() {
        let backend = NullBackend::new();
        let stats = backend.stats();
        let device = AudioDevice::simple("null-output", "Null output", Direction::Output, 2, true);
        let config = StreamConfig { sample_rate: 48_000, channels: 2, buffer_size: 256 };

        let called = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&called);
        let callback: OutputCallback = Box::new(move |buf| {
            flag.store(true, Ordering::SeqCst);
            buf.data.fill(0.0);
        });

        let mut handle = start_on(&backend, &device, config, callback).expect("null stream starts");
        std::thread::sleep(Duration::from_millis(50));
        handle.stop();

        assert!(called.load(Ordering::SeqCst), "the callback ran");
        assert!(stats.frames_written.load(Ordering::Relaxed) > 0, "frames reached the writer");
    }

    #[test]
    fn a_clip_plays_through_the_null_backend() {
        use std::sync::Arc;
        let backend = NullBackend::new();
        let stats = backend.stats();
        let device = AudioDevice::simple("null-output", "Null output", Direction::Output, 2, true);
        let config = StreamConfig { sample_rate: 48_000, channels: 2, buffer_size: 256 };
        // A 256-frame stereo clip of a constant level, played once.
        let data = crate::AudioBuffer { samples: vec![0.25; 256 * 2], channels: 2, sample_rate: 48_000 };
        let player = crate::StreamPlayer::new(Arc::new(data), 256, false);
        let mut handle = start_on(&backend, &device, config, player_callback(player)).expect("starts");
        std::thread::sleep(Duration::from_millis(50));
        handle.stop();
        assert!(stats.frames_written.load(Ordering::Relaxed) > 0);
    }
}
