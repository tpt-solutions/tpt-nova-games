# tpt-nova-games-audio

Spatial audio for games: listener and source components, distance attenuation, stereo panning,
Doppler, occlusion, audio zones, streaming reads and hot-reloadable clips.

The crate computes **mix parameters**. Given a listener, a source and the environment, it returns the
gains, pitch and filter values that a playback backend should apply. Real output is optional and sits
behind feature flags, so the core logic builds and tests without a sound device.

Part of [tpt-nova-games](https://github.com/tpt-solutions/tpt-nova-games). Pre-release (`0.1.0`), not
yet published to crates.io. The API may change.

## What it provides

| Area | Items |
|---|---|
| Clips | `AudioBuffer` (interleaved `f32` PCM), `AudioClip` (shared through `Arc`), `ClipStore` with hot reload through `reload` |
| Listener | `AudioListener` (position, velocity, orientation, volume) and `audio_listener_update_system` |
| Sources | `AudioSource` (clip, position, velocity, volume, pitch, looping, spatial, min and max distance, state), `play`, `audio_source_update_system` |
| Attenuation | `Attenuation`, `InverseDistanceDriver` and `LinearDistanceDriver` |
| Panning | `Spatialization` and `EqualPowerPanDriver` |
| Doppler | `doppler_factor` |
| Mixing | `audio_mix_system` produces a `MixOutput` (left and right gain, pitch, optional low-pass cutoff, reverb wet mix) |
| Zones | `AudioZone` with bounds, reverb wet mix and low-pass cutoff |
| Streaming | `AudioStream` (chunked reads with `next_chunk` and `rewind`), `MasterVolume`, `MixerDriver` |
| Decoding | `decode_wav` in the `codec` module (feature `codecs`) |
| Output | `output` module (feature `audio-out`): `start_default_output`, `start_on`, `player_callback`, and `StreamPlayer` |
| Plugin | `AudioPlugin` installs the default drivers |

### Constants

- `SPEED_OF_SOUND` is 343 m/s, used by the Doppler calculation.

## Features

| Feature | Default | Effect |
|---|---|---|
| `audio-out` | off | Real playback through tpt-audio's OS backends: WASAPI on Windows and PipeWire on Linux. macOS has no output backend yet. Depends on a pinned git revision of `tpt-av-audio-io`. |
| `codecs` | off | WAV decoding through `tpt-media-io`. Depends on a sibling checkout at `../../../tpt-media`. Only WAV is wired so far. |

Without features the crate has no dependencies beyond `tpt-nova-games-math` and
`tpt-nova-games-drivers`.

## Installation

```toml
[dependencies]
tpt-nova-games-audio = { git = "https://github.com/tpt-solutions/tpt-nova-games" }

# Real playback and WAV decoding:
# tpt-nova-games-audio = { git = "...", features = ["audio-out", "codecs"] }
```

## Example

```rust
use tpt_nova_games_audio::{
    audio_mix_system, AudioBuffer, AudioClip, AudioListener, AudioSource, ClipStore,
};
use tpt_nova_games_math::Vec3;

let mut clips = ClipStore::default();
let clip_id = clips.insert(AudioClip::new(buffer));   // buffer: AudioBuffer

let mut source = AudioSource::new(clip_id);
source.position = enemy_position;
source.play();

let listener = AudioListener {
    position: player_position,
    velocity: Vec3::ZERO,
    orientation: (Vec3::new(0.0, 0.0, -1.0), Vec3::Y), // (forward, up)
    volume: 1.0,
};

// Occlusion is 0.0 for an open path and 1.0 for fully blocked.
let mix = audio_mix_system(&registry, &ctx, &listener, &source, 0.0, None);
// Hand `mix` to the backend, or drive a StreamPlayer with it.
```

## Design notes

- **Mix parameters, not output.** The mix is pure computation. A backend consumes `MixOutput` and
  `AudioStream` chunks. Keeping this boundary means the same logic serves tests, headless servers and
  real playback.
- **Real-time safe callbacks.** The `audio-out` callback runs on the backend's driver thread. It must not
  allocate, lock or block, so build it from prepared `MixOutput` values.
- **Hot reload.** `ClipStore::reload` swaps the samples for a clip id. Sources keep their id and pick up
  the new data on their next read.
- **Swappable falloff.** Attenuation and panning are drivers, so a game can change the falloff curve
  without touching sources.

## Dependencies

- [`tpt-nova-games-math`](../tpt-nova-games-math), for vectors and AABBs.
- [`tpt-nova-games-drivers`](../tpt-nova-games-drivers), for driver hooks.
- `tpt-av-audio-io` (optional, `audio-out`) and `tpt-media-io` (optional, `codecs`).

## Testing

```sh
cargo test -p tpt-nova-games-audio
cargo test -p tpt-nova-games-audio --features audio-out,codecs
```

The `audio-out` and `codecs` tests need the sibling checkouts described above.

## Changelog and licence

Release notes are in [CHANGELOG.md](CHANGELOG.md). Licensed under MIT OR Apache-2.0, at your option.
See [LICENSE-MIT](https://github.com/tpt-solutions/tpt-nova-games/blob/master/LICENSE-MIT) and
[LICENSE-APACHE](https://github.com/tpt-solutions/tpt-nova-games/blob/master/LICENSE-APACHE).
