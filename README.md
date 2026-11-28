# tpt-nova-games

Game domain extension for [tpt-nova](../tpt-nova). It adds the game-specific components, systems
and hot-swappable drivers that a game needs on top of the Nova runtime. It is a library, not an
engine. Rendering, physics and asset import live in other crates.

- Design spec: [spec.txt](spec.txt)
- Build checklist: [TODO.md](TODO.md)
- Driver authoring guide: [docs/DRIVERS.md](docs/DRIVERS.md)
- Contributing: [CONTRIBUTING.md](CONTRIBUTING.md) · Security: [SECURITY.md](SECURITY.md) · Changes: [CHANGELOG.md](CHANGELOG.md)

License: **MIT OR Apache-2.0**, © TPT Solutions.

## Crates

Every crate starts with `tpt-nova-games-`. The root facade is `tpt-nova-games`.

| Crate | Role |
|---|---|
| `tpt-nova-games` | Facade: re-exports and `prelude` |
| `tpt-nova-games-math` | Vectors, quaternions, transforms, matrices, colour, deterministic RNG |
| `tpt-nova-games-drivers` | `Driver<C>` trait and `DriverRegistry` (register / swap / run-or-fallback) |
| `tpt-nova-games-loop` | Fixed, variable and semi-fixed timing; pause; time scale; frame limiting |
| `tpt-nova-games-input` | Device state, platform-neutral events, action mapping, buffering, replay, device drivers |
| `tpt-nova-games-camera` | Projection, controller modes, damping, collision, shake, transitions, split-screen |
| `tpt-nova-games-character` | Character controller, health and damage, inventory, triggers, quests |
| `tpt-nova-games-audio` | Listener and sources, attenuation, panning, Doppler, occlusion, zones, streaming |
| `tpt-nova-games-animation` | Skeletons, clips, blending, events, morph targets, two-bone IK, look-at |
| `tpt-nova-games-ui` | Element tree, layout, interaction and focus, theming, declarative text format, draw list |
| `tpt-nova-games-multiplayer` | Replication, binary snapshots, prediction, reconciliation, interpolation, lag compensation |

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

- **No Apache-only dependencies.** The crates currently depend only on each other, so the dependency
  graph is trivially within policy. `cargo deny check licenses` enforces the allow-list in `deny.toml`.
- **Drivers everywhere.** Each subsystem's variable behaviour is a `Driver<C>`. Systems use
  `DriverRegistry::run_or`, so a missing driver falls back to built-in logic. Drivers can be swapped at runtime.
- **Platform-neutral.** Backends (evdev, gilrs, cpal, a socket transport) translate into this crate's
  types. They are not included yet.
- **Deterministic where it matters.** The loop, character, camera shake, and replay paths are
  deterministic for the same inputs.

## Development

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`
- `bash scripts/check-naming.sh` checks the crate naming rule.
- `cargo deny check licenses`

CI runs these on Linux, Windows and macOS: see [.github/workflows/ci.yml](.github/workflows/ci.yml).
