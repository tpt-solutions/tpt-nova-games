//! Audio decoding through tpt-media (`tpt-media-io`). Enabled with the `codecs` feature.
//!
//! Decoded audio becomes an [`AudioBuffer`] ready for [`crate::AudioClip::new`]. Only WAV is wired so
//! far; tpt-media's other formats can be added the same way.

use crate::AudioBuffer;

/// Decode WAV bytes (integer or float PCM) into interleaved `f32` samples.
pub fn decode_wav(bytes: &[u8]) -> Result<AudioBuffer, String> {
    let frame = tpt_media_io::decode_wav_f32(bytes).map_err(|e| e.to_string())?;
    // Every fourth byte starts one little-endian f32 sample.
    let samples: Vec<f32> =
        frame.samples.windows(4).step_by(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
    Ok(AudioBuffer { samples, channels: frame.channel_layout.channels(), sample_rate: frame.sample_rate })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minimal IEEE-float WAV holding `samples` interleaved across `channels` at `rate`.
    fn float_wav(rate: u32, channels: u16, samples: &[f32]) -> Vec<u8> {
        let data_len = (samples.len() * 4) as u32;
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + data_len).to_le_bytes());
        out.extend_from_slice(b"WAVE");
        out.extend_from_slice(b"fmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&3u16.to_le_bytes()); // IEEE float
        out.extend_from_slice(&channels.to_le_bytes());
        out.extend_from_slice(&rate.to_le_bytes());
        out.extend_from_slice(&(rate * u32::from(channels) * 4).to_le_bytes());
        out.extend_from_slice(&(channels * 4).to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&data_len.to_le_bytes());
        for s in samples {
            out.extend_from_slice(&s.to_le_bytes());
        }
        out
    }

    #[test]
    fn decodes_float_wav_samples_rate_and_channels() {
        let wav = float_wav(48_000, 2, &[0.25, -0.5, 0.75, 0.0]);
        let clip = decode_wav(&wav).expect("valid WAV decodes");
        assert_eq!(clip.sample_rate, 48_000);
        assert_eq!(clip.channels, 2);
        assert_eq!(clip.samples, vec![0.25, -0.5, 0.75, 0.0]);
    }

    #[test]
    fn rejects_bytes_that_are_not_wav() {
        assert!(decode_wav(b"not a wav file at all").is_err());
    }
}
