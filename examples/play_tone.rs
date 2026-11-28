//! Plays a quiet 440 Hz tone for one second on the default output device, through the real platform
//! backend (WASAPI on Windows, PipeWire on Linux). It reports how many callbacks ran and any stream errors.
//!
//! You will hear a short tone. Run with: `cargo run --example play_tone --features audio-out`

use std::f32::consts::TAU;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tpt_nova_games::audio::output::{start_default_output, OutputCallback, StreamConfig};

fn main() {
    let config = StreamConfig::default_output();
    let sample_rate = config.sample_rate as f32;
    let callbacks = Arc::new(AtomicU64::new(0));
    let counter = Arc::clone(&callbacks);

    // Phase is kept across callbacks so the tone is continuous.
    let mut phase = 0.0f32;
    let step = TAU * 440.0 / sample_rate;
    let callback: OutputCallback = Box::new(move |buf| {
        counter.fetch_add(1, Ordering::Relaxed);
        for frame in buf.data.chunks_exact_mut(2) {
            let v = 0.1 * phase.sin();
            frame[0] = v;
            frame[1] = v;
            phase = (phase + step) % TAU;
        }
    });

    let mut handle = match start_default_output(config, callback) {
        Ok(h) => h,
        Err(e) => {
            println!("could not open the default output device: {e}");
            std::process::exit(1);
        }
    };
    std::thread::sleep(Duration::from_secs(1));
    handle.stop();

    let errors = handle.take_errors();
    let ran = callbacks.load(Ordering::Relaxed);
    println!(
        "output callbacks: {ran} (about {} expected for one second)",
        config.sample_rate as usize / config.buffer_size
    );
    for e in &errors {
        println!("stream error: {e}");
    }
    assert!(errors.is_empty(), "the stream reported errors");
    assert!(ran > 20, "the device pulled audio: {ran} callbacks");
    println!("play_tone ok");
}
