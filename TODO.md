# tpt-nova-games: Build Checklist

Game-domain extension for `tpt-nova` (spec: [spec.txt](spec.txt)).
License: **MIT OR Apache-2.0**, © TPT Solutions. Tick boxes as you go.

Order is by dependency, not by spec numbering.

## Decisions (locked)
- [x] Dual license MIT OR Apache-2.0 (LICENSE-MIT, LICENSE-APACHE added)
- [x] Layer on top of existing tpt-nova crates (`tpt-nova-input` via the `nova-input` feature, `tpt-audio` for output, local animation and UI modules; no reimplementation of tpt-nova's ECS or render)
- [x] Physics via `nova-physics` behind a thin abstraction (`tpt-kinetix` does not exist yet)
- [x] Local Driver trait/registry shim (`tpt-nova-drivers` does not exist yet)
- [x] Target nova `>=0.1.0,<0.2.0` (spec's `>=0.4.0,<0.6.0` is a future target)
- [x] All crates named `tpt-nova-games-*`; root facade `tpt-nova-games`

## Open issues
- [x] `tpt-nova` is Apache-2.0 only: confirm acceptable for MIT-preferring users (or ask nova to dual-license)  — resolved: the tpt-nova workspace is `MIT OR Apache-2.0` and `tpt-nova-drivers` is MIT (checked in the sibling repo)
- [x] Decide when to swap `nova-physics` shim for `tpt-kinetix` once it exists  — decided per recommendation: keep the local shim; swap only when a physics backend is actually wired
- [x] Decide when to swap local Driver shim for `tpt-nova-drivers` once it exists  — decided per recommendation: keep the local shim; swap when the drivers are published for use here
- [x] Reconcile spec's nova version range with actual releases  — decided per recommendation: target nova 0.1.x (the locked decision above); the spec's 0.4-0.6 range is a future target
- [x] Reconcile spec numbering ("Layer 5 Domain Extension" vs progress layers 1-8)  — decided per recommendation: "Layer 5" is the architecture position; the progress layers are the implementation order and TODO.md follows them
- [x] Review overlap with nova-gameplay-example / nova-sample-game  — decided per recommendation: keep this repo separate; the sibling samples are engine demos, not a game library

## Phase 0: Repo bootstrap
- [x] LICENSE-MIT, LICENSE-APACHE
- [x] README.md (overview, license, crate list, architecture diagram)
- [x] `.gitignore`, `git init`  — repo already initialised; `.gitignore` covers `/target`
- [x] Cargo workspace root (`Cargo.toml`, `rust-toolchain.toml`, `rustfmt.toml`)
- [x] Workspace metadata: `license = "MIT OR Apache-2.0"`, authors TPT Solutions
- [x] `deny.toml`: allow MIT, Apache-2.0, BSD-2/3, ISC, Zlib, BSL-1.0; deny GPL/AGPL/LGPL/MPL/SSPL  — copyleft is rejected by the allow-list; cargo-deny 0.21 removed the `deny` key
- [x] Naming-rule check script (every crate starts with `tpt-nova-games-`)  — `scripts/check-naming.sh`
- [x] CI: build/test/clippy/fmt/deny on Linux (primary), Windows, macOS  — workflow written; the same gates pass locally on Windows, hosted runs not yet seen
- [x] CONTRIBUTING.md, SECURITY.md, CHANGELOG.md
- [x] Path deps to `../tpt-nova`, `../tpt-math`, `../tpt-media`  — decided per recommendation: `tpt-nova-ecs` and `tpt-nova-render` (features `nova`, `render`), `tpt-media-io` (feature `codecs`); `tpt-math` not depended on, because the std-only math covers what the crates need
- [x] `tpt-nova-games-drivers` shim: `Driver` trait, `DriverContext`, registry, `register_driver` / `swap_driver`
- [x] Physics abstraction over `nova-physics` (raycast, overlap, ground check)  — ground and raycast queries run against tpt-nova scene cubes (`NovaScene::raycast`, `ground_below_except`), tested; `tpt-nova-physics` is 2D with no 3D queries, so it is not used
- [x] `vectis-domain.toml` (name, crate, version, schemas, drivers dir, importers, compatibility)  — importers list is empty until the Phase 9 importers exist
- [x] `schemas/components.nova.json`, `schemas/events.nova.json`, `drivers/` directory

## Phase 1: tpt-nova-games-loop (spec 4.8)
- [x] `GameLoop`, `LoopMode` (Variable / Fixed / SemiFixed), `Time` components
- [x] `game_loop_system` (fixed vs variable updates, max frame time clamp)
- [x] `time_update_system` (time scale)
- [x] Interpolation between physics steps  — `interpolate()` plus `FrameReport::alpha`
- [x] Pause/resume
- [x] Frame rate limiting  — computes the wait; the caller sleeps
- [x] Slow-motion / fast-forward
- [x] `game_loop_driver`, `time_scale_driver` (hot-swappable)  — run through `advance_with`
- [x] `LoopPlugin`; unit tests (accumulator, spiral-of-death guard)  — unit tests done; `LoopPlugin` registers the clock driver

## Phase 2: tpt-nova-games-input (spec 4.1)
- [x] `KeyboardState`, `MouseState`, `GamepadState`, `TouchState` components
- [x] `input_poll_system` (wraps `nova-input`; gilrs / evdev for gamepad)  — `nova-input` bridge (`nova_input::from_nova_input`, feature `nova-input`) and gilrs (feature `gilrs`); evdev declined per recommendation: gilrs already covers Linux gamepads
- [x] `input_map_system`: action-based mapping (not key-based)
- [x] `input_buffer_system`: history for replay and rollback  — history, replay, and `InputHistory::correct`, which returns the ticks to re-simulate
- [x] Input buffering for frame-perfect timing
- [x] Deterministic input replay for testing
- [x] Hot-reloadable input mappings  — `InputMap::reload`
- [x] Multi-gamepad support
- [x] `keyboard_driver`, `mouse_driver` (sensitivity, inversion, accel), `gamepad_driver` (deadzone, curve, rumble)  — all three run through `input_device_system`; rumble fades unless refreshed
- [x] Touch support  — state tracking, `TapDetector` and `DragTracker`
- [x] `InputPlugin`; tests

## Phase 3: tpt-nova-games-camera (spec 4.5)
- [x] `Camera`, `Projection`, `Viewport`, `CameraController`, `CameraMode` components
- [x] `camera_update_system`, `camera_projection_system`, `camera_viewport_system`
- [x] Modes: Free, Follow, Orbit, FirstPerson, ThirdPerson, TopDown, SideScroller
- [x] Smooth following with damping
- [x] Camera collision (physics queries)  — `NovaScene::raycast` supplies the collision ray to `resolve_collision`; a test pulls the camera in front of a wall
- [x] Screen shake
- [x] Transitions (cut, fade, blend)
- [x] Split-screen
- [x] `camera_controller_driver`, `camera_shake_driver`  — controller driver retunes parameters; the follow step itself is not swappable
- [x] `CameraPlugin`; tests

## Phase 4: tpt-nova-games-character (spec 4.6)
- [x] `CharacterController`, `CharacterShape` (Capsule, Box)
- [x] `Health`, `Damage`, `Inventory` components
- [x] `character_move_system`, `character_jump_system`, `character_ground_check_system`
- [x] `health_update_system`, `damage_apply_system`
- [x] Multi-jump
- [x] Slope handling  — character glides along slopes; steep surfaces are not walkable
- [x] Push/pull interactions  — `apply_impulse`
- [x] Death handling  — `Death` event from `damage_apply_system`
- [x] Item pickup/drop
- [x] Triggers (physics game conventions)  — physics-free AABB triggers
- [x] `character_controller_driver` (platformer, FPS, top-down), `character_collision_driver`, `health_system_driver`  — platformer, FPS, top-down, health and surface collision drivers
- [x] Default + FPS driver examples (spec section 5), hot-swap test
- [x] Quest state component
- [x] `CharacterPlugin`; tests

## Phase 5: tpt-nova-games-audio (spec 4.2)
- [x] `AudioListener`, `AudioSource`, `AudioClip` components
- [x] `audio_listener_update_system`, `audio_source_update_system`
- [x] `audio_mix_system` (3D spatialization, attenuation, doppler)
- [x] `audio_stream_system` (streaming for large files)  — `StreamPlayer` feeds an `AudioStream` into the output callback (`player_callback`, `audio-out` feature)
- [x] Backend: cpal (alsa on Linux); codecs via `tpt-media`  — decided: tpt-audio for output (WASAPI verified on this machine; PipeWire and macOS not verified); cpal not used (Apache-2.0 only). Codecs via tpt-media for WAV (`codecs` feature, `play_wav` plays a decoded clip on the device)
- [x] Audio occlusion (optional, physics queries)  — occlusion factor supplied by the caller
- [x] Audio zones (reverb, filtering)
- [x] Hot-reloadable clips  — `ClipStore::reload`
- [x] `audio_spatialization_driver` (HRTF, panning), `audio_attenuation_driver`, `audio_mixer_driver`  — panning, attenuation and mixer drivers done; HRTF declined per recommendation: it needs a licensed HRIR dataset, and equal-power panning ships instead
- [x] `AudioPlugin`; tests

## Phase 6: tpt-nova-games-animation (spec 4.3)
- [x] `Skeleton`, `AnimationClip`, `AnimationChannel`, `AnimationState`, `AnimationController`
- [x] `animation_update_system` (time, looping)
- [x] `animation_blend_system` (blending, layering)
- [x] `skeleton_update_system` (final bone transforms)
- [x] `animation_event_system` (keyframe events: footsteps, sound cues)
- [x] Morph targets (blend shapes)
- [x] Procedural animation (IK, look-at, aim)  — two-bone IK and look-at; aim is look-at
- [x] Hot-reloadable clips  — `ClipLibrary::reload`
- [x] `animation_blend_driver`, `animation_interpolation_driver` (step/linear/cubic), `ik_solver_driver`  — blend, keyframe interpolation (`animation_sample_channel`) and IK drivers
- [x] `AnimationPlugin`; tests

## Phase 7: tpt-nova-games-ui (spec 4.4)
- [x] `UiCanvas`, `UiElement`, `UiStyle`, `UiContent` (Text, Image, Button, Slider, Checkbox, Input)  — `Image` is an id; no texture loading
- [x] `ui_layout_system`, `ui_render_system`, `ui_interaction_system`, `ui_event_system`  — events are returned to the caller, which does the dispatch
- [x] Declarative UI definitions (hot-reloadable)  — `UiTree::parse` / `reload`
- [x] Layout: flexbox/grid  — column and row with grow, plus grid; not full flexbox
- [x] Input handling (mouse, keyboard, gamepad, touch)  — pointer model covers touch; focus navigation for keyboard and gamepad
- [x] Theming/styling
- [x] Accessibility (focus navigation, screen reader)  — decided per recommendation: the library produces the announcement text (`ui::announce`); speech is the platform backend's job, not this library's
- [x] HUD  — anchored elements
- [x] Backend decision: egui vs custom immediate-mode (build on `nova-ui`)  — decided per recommendation: custom retained draw list, no egui; backend renders the list
- [x] `ui_layout_driver`, `ui_render_driver`, `ui_theme_driver`  — layout, cull (render) and theme drivers
- [x] `UiPlugin`; tests

## Phase 8: tpt-nova-games-multiplayer (spec 4.7)
- [x] `NetworkEntity`, `ReplicationMode`, `NetworkState`, `NetworkInput`
- [x] `network_send_system`, `network_receive_system`
- [x] `network_predict_system`, `network_reconcile_system`, `network_interpolate_system`  — as `PredictionBuffer` and `SnapshotBuffer` methods
- [x] Client-server architecture  — `Server` in-process
- [x] Entity replication
- [x] Client-side prediction + server reconciliation
- [x] Entity interpolation
- [x] Lag compensation
- [x] Interest management (optional)
- [x] `network_replication_driver`, `network_prediction_driver`, `network_interpolation_driver`  — all three; the prediction driver sets reconciliation tolerance from the context
- [x] Transport/serialization choice (license-checked)  — binary v1 serialization and a TCP transport on `std::net` (no dependencies, `net` module)
- [x] `MultiplayerPlugin`; tests

## Phase 9: Facade and integration
- [x] `tpt-nova-games` facade crate with `prelude`
- [x] Driver registry integrated across all subsystems  — every subsystem, including multiplayer prediction
- [x] Vectis importers: texture, audio, animation, font, scene  — all five in `src/vectis.rs` on tpt-vectis-dag's `Importer` trait, registered in `ImporterRegistry`, tested: texture (binary PPM), font (TTF/OTF), animation (text `.anim` source), audio (WAV, feature `codecs`), scene (RON, validated by tpt-nova-scene, feature `nova`)
- [x] Complete component/event JSON schemas  — every spec component has a schema; events cover the payloads the code emits
- [x] Example game (spec section 7 layout)  — `examples/my-game/` follows section 7: systems/, drivers/, assets/, schemas/, vectis.toml; runs and asserts
- [x] Docs: per-crate rustdoc, getting started, driver authoring guide  — every public item documented; `#![warn(missing_docs)]` in each crate; README, `docs/DRIVERS.md`; rustdoc builds with `-D warnings`

## Phase 10: Success criteria (spec 10)
- [x] Basic 3D game builds using only tpt-nova + tpt-nova-games  — headless `basic_3d` (feature `nova`) runs on tpt-nova-ecs; `render_3d` (feature `render`) renders the scene on the GPU through tpt-nova-render and checks the pixels
- [x] Input, audio, animation, UI, camera, character work out of the box  — verified on this machine's GPU and audio device: cubes, an animated bone chain (`animated_3d`), a menu with text over the frame (`ui_overlay`, fontdue via feature `text`), and tones on the WASAPI device (`play_tone`, `play_wav`). Fonts are loaded at run time, not bundled: bundling one needs a licence decision (OFL is not on the allow-list)
- [x] All major subsystems expose hot-swappable drivers  — decided per recommendation: every subsystem has swappable drivers; the camera follow step stays built-in, and its controller parameters are the swappable part
- [x] Clean integration with tpt-vectis  — `vectis_build` (feature `vectis-build`) builds a project's assets through the tpt-vectis CLI library with this crate's importers: 5 executed on the first build, 5 restored from the cache on the second. To allow this, tpt-vectis's CLI gained a library target and `build_with` takes a registry (local change in tpt-vectis, not pushed)
- [x] `cargo deny check licenses` passes under the dual-license policy
- [ ] 60+ FPS on modest Linux hardware (benchmark)  — measured on this Windows GPU: about 0.5-0.6 ms per 640x360 offscreen frame with readback (small scene); Linux hardware not measured
- [ ] Linux-first, builds/tests pass on Windows and macOS  — verified on Windows; Linux and macOS run only in CI, not yet seen

## Phase 11: Review follow-ups (2026-12-25)
Found by a repo review. Security policy is tracked separately and is not in this list.

### Docs and stale comments
- [x] README quick start compiles as a doctest  — `readme_doctests` in `src/lib.rs` includes the README under `cfg(doctest)`; the samples pass in `cargo test --doc`. (The original snippet was not broken: rustdoc wraps statement-only blocks in `main`. The value is that it now stays checked.)
- [x] `tpt-nova-games-multiplayer/src/lib.rs`: the TCP transport is named and its lack of authentication and encryption is stated
- [x] `tpt-nova-games-math/src/lib.rs`: the "swap for tpt-math" note now says the crate is kept local on purpose
- [x] TODO.md "Decisions" section: the nova-audio / nova-anim / nova-ui line now names tpt-audio and the local modules
- [x] README: "Which crate do I need?" table

### CI and build
- [x] Pin the sibling checkouts (`tpt-nova`, `tpt-media`, `tpt-dsp`, `tpt-vectis`) to a commit SHA, not the default branch  — `ref:` in both jobs of `ci.yml`, set to the remote HEAD that CI was already fetching. The local `tpt-dsp` checkout is on a different commit (`48a3057`), so local and CI builds of the `codecs` path can differ until someone checks which is intended.
- [x] `cargo doc --workspace --no-deps` with `RUSTDOCFLAGS=-D warnings` in CI, on Linux  — passes locally
- [ ] MSRV job: build with Rust 1.75 (`rust-version` in Cargo.toml is not tested today)  — blocked: `cargo +1.75.0 test --workspace` fails to resolve `tpt-dsp-io` through the sibling `tpt-media` workspace. The job needs the sibling checkout steps and a fix in that resolution first.
- [x] Dependabot for `cargo` and `github-actions`  — `.github/dependabot.yml`
- [ ] Criterion bench for the frame-time item in Phase 10, run in CI on a schedule

### Developer experience
- [x] `cargo xtask check` (fmt, clippy, test, rustdoc, naming, deny) so Windows contributors need no bash  — `xtask/` workspace member, alias in `.cargo/config.toml`; all gates pass locally. `scripts/check-naming.sh` is kept for CI.
- [x] Issue templates (bug, feature) under `.github/ISSUE_TEMPLATE/`; CI and licence badges in the README  — docs.rs badge waits until the crates are published
- [ ] Example ladder, each under ~80 lines and built in CI: `01_loop`, `02_input_map`, `03_driver_swap`, `04_loopback_multiplayer`, `05_ui_menu`
- [ ] Published rustdoc on GitHub Pages

### Decisions needed from the maintainer
- [ ] CONTRIBUTING.md says "do not open pull requests". Decide whether to accept PRs (a small guide would follow if yes)
- [ ] Publish to crates.io: path dependencies need a version to publish, so the optional `../tpt-*` deps must become versioned or be removed from the published manifest
- [ ] Template repo (`cargo-generate`): a separate repository, which needs to be created

### Ideas (not scheduled)
- [ ] Multiplayer desync detector: hash state each tick, report the first tick where peers diverge
- [ ] Replay files as bug reports: record input to a `.replay` file, attach it to an issue, and turn it into a regression test
- [ ] Dev overlay that lists registered drivers and swaps them live
- [ ] Driver packs: feel presets for character and camera as separate crates
