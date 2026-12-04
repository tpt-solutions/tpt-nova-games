//! Decodes a WAV file with tpt-media, then plays it on the default output device through the platform
//! backend (WASAPI on Windows, PipeWire on Linux). The clip is a generated two-tone WAV so the example needs
//! no assets. It reports how many callbacks ran and any stream errors.
//!
//! You will hear the tones. Run with: `cargo run --example play_wav --features "audio-out codecs"`

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tpt_nova_games::audio::codec::decode_wav;
use tpt_nova_games::audio::output::{player_callback, start_default_output, OutputCallback, StreamConfig};
use tpt_nova_games::audio::{AudioBuffer, AudioClip, StreamPlayer};

const RATE: u32 = 48_000;

/// A one-second, quiet stereo WAV: 330 Hz in the left channel, 495 Hz in the right, as IEEE float.
fn two_tone_wav() -> Vec<u8> {
    let frames = RATE as usize;
    let mut samples = Vec::with_capacity(frames * 2);
    for i in 0..frames {
        let t = i as f32 / RATE as f32;
        samples.push(0.08 * (std::f32::consts::TAU * 330.0 * t).sin());
        samples.push(0.08 * (std::f32::consts::TAU * 495.0 * t).sin());
    }
    let data_len = (samples.len() * 4) as u32;
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&3u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2 * 4).to_le_bytes());
    out.extend_from_slice(&8u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

fn main() {
    let decoded = decode_wav(&two_tone_wav()).expect("tpt-media decodes the WAV");
    println!(
        "decoded {} frames at {} Hz, {} channels",
        decoded.samples.len() / decoded.channels as usize,
        decoded.sample_rate,
        decoded.channels
    );
    assert_eq!(decoded.sample_rate, RATE);
    assert_eq!(decoded.channels, 2);

    let config = StreamConfig::default_output();
    assert_eq!(config.sample_rate, RATE, "the device runs at the clip's rate");
    let clip = AudioClip::new(AudioBuffer {
        samples: decoded.samples,
        channels: decoded.channels,
        sample_rate: decoded.sample_rate,
    });
    let player = StreamPlayer::new(Arc::clone(&clip.data), config.buffer_size, false);
    // Count the callbacks the device actually pulls, around the player.
    let callbacks = Arc::new(AtomicU64::new(0));
    let counter = Arc::clone(&callbacks);
    let mut inner = player_callback(player);
    let callback: OutputCallback = Box::new(move |buf| {
        counter.fetch_add(1, Ordering::Relaxed);
        inner(buf);
    });

    let mut handle = match start_default_output(config, callback) {
        Ok(h) => h,
        Err(e) => {
            println!("could not open the default output device: {e}");
            std::process::exit(1);
        }
    };
    std::thread::sleep(Duration::from_millis(1200));
    handle.stop();

    let errors = handle.take_errors();
    let ran = callbacks.load(Ordering::Relaxed);
    println!("output callbacks while playing: {ran}");
    for e in &errors {
        println!("stream error: {e}");
    }
    assert!(errors.is_empty(), "the stream reported errors");
    assert!(ran > 20, "the device pulled audio: {ran} callbacks");
    println!("play_wav ok");
}
