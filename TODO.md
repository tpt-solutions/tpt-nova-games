# tpt-nova-games: Build Checklist

Game-domain extension for `tpt-nova` (spec: [spec.txt](spec.txt)).
License: **MIT OR Apache-2.0**, © TPT Solutions. Tick boxes as you go.

Order is by dependency, not by spec numbering.

## Decisions (locked)
- [x] Dual license MIT OR Apache-2.0 (LICENSE-MIT, LICENSE-APACHE added)
- [x] Layer on top of existing `nova-input`, `nova-audio`, `nova-anim`, `nova-ui` (no reimplementation)
- [x] Physics via `nova-physics` behind a thin abstraction (`tpt-kinetix` does not exist yet)
- [x] Local Driver trait/registry shim (`tpt-nova-drivers` does not exist yet)
- [x] Target nova `>=0.1.0,<0.2.0` (spec's `>=0.4.0,<0.6.0` is a future target)
- [x] All crates named `tpt-nova-games-*`; root facade `tpt-nova-games`

## Open issues
- [ ] `tpt-nova` is Apache-2.0 only: confirm acceptable for MIT-preferring users (or ask nova to dual-license)
- [ ] Decide when to swap `nova-physics` shim for `tpt-kinetix` once it exists
- [ ] Decide when to swap local Driver shim for `tpt-nova-drivers` once it exists
- [ ] Reconcile spec's nova version range with actual releases
- [ ] Reconcile spec numbering ("Layer 5 Domain Extension" vs progress layers 1-8)
- [ ] Review overlap with nova-gameplay-example / nova-sample-game

## Phase 0: Repo bootstrap
- [x] LICENSE-MIT, LICENSE-APACHE
- [ ] README.md (overview, license, crate list, architecture diagram)
- [ ] `.gitignore`, `git init`
- [ ] Cargo workspace root (`Cargo.toml`, `rust-toolchain.toml`, `rustfmt.toml`)
- [ ] Workspace metadata: `license = "MIT OR Apache-2.0"`, authors TPT Solutions
- [ ] `deny.toml`: allow MIT, Apache-2.0, BSD-2/3, ISC, Zlib, BSL-1.0; deny GPL/AGPL/LGPL/MPL/SSPL
- [ ] Naming-rule check script (every crate starts with `tpt-nova-games-`)
- [ ] CI: build/test/clippy/fmt/deny on Linux (primary), Windows, macOS
- [ ] CONTRIBUTING.md, SECURITY.md, CHANGELOG.md
- [ ] Path deps to `../tpt-nova`, `../tpt-math`, `../tpt-media`
- [ ] `tpt-nova-games-drivers` shim: `Driver` trait, `DriverContext`, registry, `register_driver` / `swap_driver`
- [ ] Physics abstraction over `nova-physics` (raycast, overlap, ground check)
- [ ] `vectis-domain.toml` (name, crate, version, schemas, drivers dir, importers, compatibility)
- [ ] `schemas/components.nova.json`, `schemas/events.nova.json`, `drivers/` directory

## Phase 1: tpt-nova-games-loop (spec 4.8)
- [ ] `GameLoop`, `LoopMode` (Variable / Fixed / SemiFixed), `Time` components
- [ ] `game_loop_system` (fixed vs variable updates, max frame time clamp)
- [ ] `time_update_system` (time scale)
- [ ] Interpolation between physics steps
- [ ] Pause/resume
- [ ] Frame rate limiting
- [ ] Slow-motion / fast-forward
- [ ] `game_loop_driver`, `time_scale_driver` (hot-swappable)
- [ ] `LoopPlugin`; unit tests (accumulator, spiral-of-death guard)

## Phase 2: tpt-nova-games-input (spec 4.1)
- [ ] `KeyboardState`, `MouseState`, `GamepadState`, `TouchState` components
- [ ] `input_poll_system` (wraps `nova-input`; gilrs / evdev for gamepad)
- [ ] `input_map_system`: action-based mapping (not key-based)
- [ ] `input_buffer_system`: history for replay and rollback
- [ ] Input buffering for frame-perfect timing
- [ ] Deterministic input replay for testing
- [ ] Hot-reloadable input mappings
- [ ] Multi-gamepad support
- [ ] `keyboard_driver`, `mouse_driver` (sensitivity, inversion, accel), `gamepad_driver` (deadzone, curve, rumble)
- [ ] Touch support
- [ ] `InputPlugin`; tests

## Phase 3: tpt-nova-games-camera (spec 4.5)
- [ ] `Camera`, `Projection`, `Viewport`, `CameraController`, `CameraMode` components
- [ ] `camera_update_system`, `camera_projection_system`, `camera_viewport_system`
- [ ] Modes: Free, Follow, Orbit, FirstPerson, ThirdPerson, TopDown, SideScroller
- [ ] Smooth following with damping
- [ ] Camera collision (physics queries)
- [ ] Screen shake
- [ ] Transitions (cut, fade, blend)
- [ ] Split-screen
- [ ] `camera_controller_driver`, `camera_shake_driver`
- [ ] `CameraPlugin`; tests

## Phase 4: tpt-nova-games-character (spec 4.6)
- [ ] `CharacterController`, `CharacterShape` (Capsule, Box)
- [ ] `Health`, `Damage`, `Inventory` components
- [ ] `character_move_system`, `character_jump_system`, `character_ground_check_system`
- [ ] `health_update_system`, `damage_apply_system`
- [ ] Multi-jump
- [ ] Slope handling
- [ ] Push/pull interactions
- [ ] Death handling
- [ ] Item pickup/drop
- [ ] Triggers (physics game conventions)
- [ ] `character_controller_driver` (platformer, FPS, top-down), `character_collision_driver`, `health_system_driver`
- [ ] Default + FPS driver examples (spec section 5), hot-swap test
- [ ] Quest state component
- [ ] `CharacterPlugin`; tests

## Phase 5: tpt-nova-games-audio (spec 4.2)
- [ ] `AudioListener`, `AudioSource`, `AudioClip` components
- [ ] `audio_listener_update_system`, `audio_source_update_system`
- [ ] `audio_mix_system` (3D spatialization, attenuation, doppler)
- [ ] `audio_stream_system` (streaming for large files)
- [ ] Backend: cpal (alsa on Linux); codecs via `tpt-media`
- [ ] Audio occlusion (optional, physics queries)
- [ ] Audio zones (reverb, filtering)
- [ ] Hot-reloadable clips
- [ ] `audio_spatialization_driver` (HRTF, panning), `audio_attenuation_driver`, `audio_mixer_driver`
- [ ] `AudioPlugin`; tests

## Phase 6: tpt-nova-games-animation (spec 4.3)
- [ ] `Skeleton`, `AnimationClip`, `AnimationChannel`, `AnimationState`, `AnimationController`
- [ ] `animation_update_system` (time, looping)
- [ ] `animation_blend_system` (blending, layering)
- [ ] `skeleton_update_system` (final bone transforms)
- [ ] `animation_event_system` (keyframe events: footsteps, sound cues)
- [ ] Morph targets (blend shapes)
- [ ] Procedural animation (IK, look-at, aim)
- [ ] Hot-reloadable clips
- [ ] `animation_blend_driver`, `animation_interpolation_driver` (step/linear/cubic), `ik_solver_driver`
- [ ] `AnimationPlugin`; tests

## Phase 7: tpt-nova-games-ui (spec 4.4)
- [ ] `UiCanvas`, `UiElement`, `UiStyle`, `UiContent` (Text, Image, Button, Slider, Checkbox, Input)
- [ ] `ui_layout_system`, `ui_render_system`, `ui_interaction_system`, `ui_event_system`
- [ ] Declarative UI definitions (hot-reloadable)
- [ ] Layout: flexbox/grid
- [ ] Input handling (mouse, keyboard, gamepad, touch)
- [ ] Theming/styling
- [ ] Accessibility (focus navigation, screen reader)
- [ ] HUD
- [ ] Backend decision: egui vs custom immediate-mode (build on `nova-ui`)
- [ ] `ui_layout_driver`, `ui_render_driver`, `ui_theme_driver`
- [ ] `UiPlugin`; tests

## Phase 8: tpt-nova-games-multiplayer (spec 4.7)
- [ ] `NetworkEntity`, `ReplicationMode`, `NetworkState`, `NetworkInput`
- [ ] `network_send_system`, `network_receive_system`
- [ ] `network_predict_system`, `network_reconcile_system`, `network_interpolate_system`
- [ ] Client-server architecture
- [ ] Entity replication
- [ ] Client-side prediction + server reconciliation
- [ ] Entity interpolation
- [ ] Lag compensation
- [ ] Interest management (optional)
- [ ] `network_replication_driver`, `network_prediction_driver`, `network_interpolation_driver`
- [ ] Transport/serialization choice (license-checked)
- [ ] `MultiplayerPlugin`; tests

## Phase 9: Facade and integration
- [ ] `tpt-nova-games` facade crate with `prelude`
- [ ] Driver registry integrated across all subsystems
- [ ] Vectis importers: texture, audio, animation, font, scene
- [ ] Complete component/event JSON schemas
- [ ] Example game (spec section 7 layout)
- [ ] Docs: per-crate rustdoc, getting started, driver authoring guide

## Phase 10: Success criteria (spec 10)
- [ ] Basic 3D game builds using only tpt-nova + tpt-nova-games
- [ ] Input, audio, animation, UI, camera, character work out of the box
- [ ] All major subsystems expose hot-swappable drivers
- [ ] Clean integration with tpt-vectis
- [ ] `cargo deny check licenses` passes under the dual-license policy
- [ ] 60+ FPS on modest Linux hardware (benchmark)
- [ ] Linux-first, builds/tests pass on Windows and macOS
