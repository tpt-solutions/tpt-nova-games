# tpt-nova-games

[![CI](https://github.com/tpt-solutions/tpt-nova-games/actions/workflows/ci.yml/badge.svg)](https://github.com/tpt-solutions/tpt-nova-games/actions/workflows/ci.yml)
![Licence](https://img.shields.io/badge/licence-MIT%20OR%20Apache--2.0-blue)

Game domain extension for [tpt-nova](../tpt-nova). It adds the game-specific components, systems
and hot-swappable drivers that a game needs on top of the Nova runtime. It is a library, not an
engine. Rendering, physics and asset import live in other crates.

- Design spec: [spec.txt](spec.txt)
- Build checklist: [TODO.md](TODO.md)
- Driver authoring guide: [docs/DRIVERS.md](docs/DRIVERS.md)
- Contributing: [CONTRIBUTING.md](CONTRIBUTING.md) · Changes: [CHANGELOG.md](CHANGELOG.md)

License: **MIT OR Apache-2.0**, © TPT Solutions.

## Crates

Every crate starts with `tpt-nova-games-`. The root facade is `tpt-nova-games`.

| Crate | Role |
|---|---|
| `tpt-nova-games` | Facade: re-exports, `prelude`, `App` plugin host, and the optional bridges |
| `tpt-nova-games-math` | Vectors, quaternions, transforms, matrices, colour, `Aabb`, deterministic RNG |
| `tpt-nova-games-drivers` | `Driver<C>` trait, `DriverRegistry` (register / swap / run-or-fallback), `Plugin` |
| `tpt-nova-games-loop` | Fixed, variable and semi-fixed timing; pause; time scale; frame limiting |
| `tpt-nova-games-input` | Device state, platform-neutral events, action mapping, buffering, replay, device drivers, optional gilrs backend |
| `tpt-nova-games-camera` | Projection, controller modes, damping, collision, shake, transitions, split-screen |
| `tpt-nova-games-character` | Character controller, health and damage, inventory, triggers, quests |
| `tpt-nova-games-audio` | Listener and sources, attenuation, panning, Doppler, occlusion, zones, streaming; optional WAV decoding and output |
| `tpt-nova-games-animation` | Skeletons, clips, blending, events, morph targets, two-bone IK, look-at |
| `tpt-nova-games-ui` | Element tree, layout, interaction and focus, theming, declarative text format, draw list |
| `tpt-nova-games-multiplayer` | Replication, binary snapshots, prediction, reconciliation, interpolation, lag compensation, TCP transport |

```text
tpt-nova-games (facade)
 ├─ loop ──────────┐
 ├─ input          │
 ├─ camera         ├──► drivers ──► math
 ├─ character      │
 ├─ audio          │
 ├─ animation      │
 ├─ ui             │
 └─ multiplayer ───┘
```

### Which crate do I need?

Depend on the facade for everything, or on one crate for only what you use. Every subsystem crate
depends on `tpt-nova-games-drivers` and `tpt-nova-games-math`, so Cargo pulls those in for you.

| I want to… | Depend on |
|---|---|
| Run a fixed-step simulation with replay | `tpt-nova-games-loop` |
| Map keys and gamepads to actions, record input | `tpt-nova-games-input` |
| Add a camera with follow, shake and split-screen | `tpt-nova-games-camera` |
| Add a character controller, health, inventory, quests | `tpt-nova-games-character` |
| Mix 3D audio with panning and attenuation | `tpt-nova-games-audio` |
| Blend skeletal animation and run IK | `tpt-nova-games-animation` |
| Lay out a UI tree with theming and focus | `tpt-nova-games-ui` |
| Sync entities over the network with prediction | `tpt-nova-games-multiplayer` |
| Use all of the above with the `App` host and Vectis importers | `tpt-nova-games` (facade) |

## Features

The facade has optional features. Without any of them, the crates build with no sibling checkouts.

| Feature | Effect |
|---|---|
| `nova` | Bridge to tpt-nova's ECS (`src/nova.rs`). Needs the sibling checkout `../tpt-nova` |
| `nova-input` | Keyboard and mouse state from `tpt-nova-input`, bridged into the input layer (implies `nova`) |
| `render` | Composites UI onto frames through `tpt-nova-render` (wgpu). Needs a GPU at run time (implies `nova`) |
| `text` | Rasterises TrueType and OpenType fonts for UI text with `fontdue`. Fonts are loaded at run time (implies `render`) |
| `vectis` | Vectis importers for texture, audio, font, animation and scene (`src/vectis.rs`) |
| `vectis-build` | Runs the Vectis build pipeline with these importers (implies `vectis`) |
| `audio-out` | Real playback through `tpt-audio`'s OS backends (WASAPI on Windows, PipeWire on Linux) |
| `codecs` | WAV decoding through `tpt-media` |

## Examples

Run with `cargo run --example <name>`. Examples that need a feature say so in their `required-features`.

| Example | Needs | What it shows |
|---|---|---|
| `headless_sim` | none | Fixed-step simulation with a deterministic replay check |
| `mini_game` | none | Small game loop built from the subsystems |
| `my-game` | none | Game laid out as in spec section 7: `systems/`, `drivers/`, `assets/`, `schemas/` |
| `basic_3d` | `nova` | 3D scene on tpt-nova's ECS |
| `render_3d` | `render` | Offscreen GPU render (needs a GPU) |
| `animated_3d` | `render` | Animated skeleton rendering |
| `ui_overlay` | `render`, `text` | UI drawn over a rendered frame |
| `play_tone` | `audio-out` | Plays a generated tone on the output device |
| `play_wav` | `audio-out`, `codecs` | Decodes and plays a WAV file |
| `vectis_build` | `vectis-build`, `codecs` | Runs the Vectis asset build with this crate's importers |

## Quick start

```sh
cargo test --workspace
cargo run --example headless_sim
```

```rust
use tpt_nova_games::prelude::*;
use std::time::Duration;

let mut game_loop = GameLoop::new(LoopMode::Fixed { timestep: Duration::from_secs_f64(1.0 / 60.0) });
let report = game_loop.advance(Duration::from_millis(16));
for _ in 0..report.fixed_steps {
    // run fixed-step systems: physics, character, gameplay
}
```

## Design notes

- **Few dependencies.** The core crates depend only on each other. External crates appear only behind
  the optional features above. `cargo deny check licenses` enforces the allow-list in `deny.toml`,
  which rejects copyleft licenses.
- **Drivers everywhere.** Each subsystem's variable behaviour is a `Driver<C>`. Systems use
  `DriverRegistry::run_or`, so a missing driver falls back to built-in logic. Drivers can be swapped at runtime.
- **Platform-neutral core.** The crates work on plain data and the input layer defines its own event
  types. Backends translate into those types: gilrs for gamepads, `nova-input` for keyboard and mouse,
  `tpt-audio` for output, and `std::net` for the TCP transport.
- **Deterministic where it matters.** The loop, character, camera shake, and replay paths are
  deterministic for the same inputs.

## Development

- `cargo xtask check` runs every gate below in one command, and needs no bash. `cargo-deny` is skipped
  with a note if it is not installed.
- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace` (includes the README code samples as doctests)
- `cargo doc --workspace --no-deps` with `RUSTDOCFLAGS="-D warnings"`
- `cargo test --workspace --features nova` (needs `../tpt-nova`)
- `cargo test -p tpt-nova-games-audio --features audio-out`
- `bash scripts/check-naming.sh` checks the crate naming rule (`cargo xtask check` does the same in Rust).
- `cargo deny check licenses`

CI runs the build, test and clippy checks on Linux, Windows and macOS. The `nova` tests, the
`audio-out` tests and the `headless_sim` example run on all three. Formatting, the naming rule and
rustdoc run on Linux only. The `render` feature is only compile-checked on Windows, because
`render_3d` needs a GPU. The `cargo deny` licence check runs on Linux. CI checks out `tpt-nova`,
`tpt-media`, `tpt-dsp` and `tpt-vectis` beside this repository, each pinned to a commit SHA in
[.github/workflows/ci.yml](.github/workflows/ci.yml). Update a pin deliberately, and test the change.

Dependabot checks Cargo and GitHub Actions dependencies each week.

## Contributing

Contributions are through GitHub issues. Use the bug or feature templates. See
[CONTRIBUTING.md](CONTRIBUTING.md).
