# Changelog

All notable changes to `tpt-nova-games-input` are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- Device state for keyboard, mouse, multiple gamepads and touch, collected in `InputState`.
- Platform-neutral `InputEvent` and `input_poll_system` as the backend boundary.
- `KeyCode`, `MouseButton` and `GamepadButton`, with `KeyCode::parse` for mapping files.
- `InputMap` action mapping, parsed from text, with hot reload through `reload`.
- `InputBuffer` for press-within-window and consume semantics.
- `InputRecorder`, `InputPlayer` and `InputHistory` for deterministic record and replay.
- `TapDetector` and `DragTracker` for touch gestures.
- Default keyboard, mouse and gamepad drivers, including stick shaping, and rumble with decay.
- Optional `gilrs` feature with a gamepad backend in `gilrs_backend`.
