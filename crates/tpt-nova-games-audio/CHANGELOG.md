# Changelog

All notable changes to `tpt-nova-games-audio` are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- `AudioBuffer`, `AudioClip` and `ClipStore`, with hot reload of clip data by id.
- `AudioListener` and `AudioSource`, with play state, looping, spatialisation and distance range.
- `audio_listener_update_system` and `audio_source_update_system`.
- `Attenuation` with inverse-distance and linear falloff drivers.
- `Spatialization` with an equal-power panning driver.
- `doppler_factor` using the listener and source velocities.
- `audio_mix_system` producing `MixOutput`, including occlusion and zone effects.
- `AudioZone` for reverb and low-pass regions.
- `AudioStream` for chunked reads, with rewind, and `MasterVolume`.
- `MixerDriver` and `AudioPlugin` for the default drivers.
- Feature `codecs`: `decode_wav` through `tpt-media-io`.
- Feature `audio-out`: `output` module with playback through tpt-audio's WASAPI and PipeWire backends.
