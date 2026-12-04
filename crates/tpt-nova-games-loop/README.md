# tpt-nova-games-loop

Game-loop timing: how real frame time becomes simulation time.

The loop turns each real frame into the work a game needs. Fixed-step mode runs a deterministic number
of steps per frame and reports the leftover fraction for interpolation. Variable mode runs one update
per frame with a capped delta. Semi-fixed mode combines the two. The loop also handles pause, a time
scale for slow motion and fast-forward, and frame-rate limiting.

Part of [tpt-nova-games](https://github.com/tpt-solutions/tpt-nova-games). Pre-release (`0.1.0`), not
yet published to crates.io. The API may change.

## What it provides

| Item | Role |
|---|---|
| `LoopMode::Variable` | One update per frame, using the real frame delta. |
| `LoopMode::Fixed { timestep }` | Runs `fixed_steps` steps of `timestep` per frame, carrying the remainder as `alpha`. |
| `LoopMode::SemiFixed { max_timestep }` | One update per frame, with the delta capped at `max_timestep`. |
| `GameLoop` | Owns the mode, clock and accumulator. `advance`, `advance_with`, `pause`, `resume`, `set_time_scale`, `set_max_fps`, `frame_wait`. |
| `Time` | The shared clock: last step size, fixed step size, total elapsed simulated time, and time scale. |
| `FrameReport` | What happened in one `advance`: `fixed_steps`, `variable_dt` and `alpha`. |
| `interpolate(prev, curr, alpha)` | Blends the previous and current physics state for rendering. |
| `MAX_TIME_SCALE` | Upper bound on the time scale (8x). |
| `ClampTimeScaleDriver` | Default `Driver<Time>` that keeps the scale within `[0, MAX_TIME_SCALE]`. |
| `LoopPlugin` | Installs the loop's default drivers. |

## Installation

```toml
[dependencies]
tpt-nova-games-loop = { git = "https://github.com/tpt-solutions/tpt-nova-games" }
```

## Example

```rust
use std::time::Duration;
use tpt_nova_games_loop::{interpolate, GameLoop, LoopMode};

let mut game_loop = GameLoop::new(LoopMode::Fixed {
    timestep: Duration::from_secs_f64(1.0 / 60.0),
});

// Call once per real frame, with the wall-clock time since the last frame.
let report = game_loop.advance(Duration::from_millis(16));

for _ in 0..report.fixed_steps {
    // run physics, character and gameplay systems with the fixed timestep
}

// Render between the last two physics states using the leftover fraction.
let x = interpolate(previous_x, current_x, report.alpha);
```

Slow motion and pausing:

```rust
game_loop.set_time_scale(0.25); // quarter speed
game_loop.pause();              // time stops advancing
game_loop.resume();
```

## Design notes

- **Spiral-of-death guard.** Real-time frames longer than 250 ms are clamped. A slow frame therefore
  cannot queue up so many fixed steps that the next frame is even slower.
- **Deterministic stepping.** For the same sequence of frame deltas, fixed mode produces the same
  number of steps. The replay path depends on this.
- **Drivers can adjust timing.** `advance_with` lets registered drivers change the loop and clock before
  stepping, for example to implement pause or slow-motion logic.

## Dependencies

- [`tpt-nova-games-drivers`](../tpt-nova-games-drivers), for the driver hooks.

## Testing

```sh
cargo test -p tpt-nova-games-loop
```

## Changelog and licence

Release notes are in [CHANGELOG.md](CHANGELOG.md). Licensed under MIT OR Apache-2.0, at your option.
See [LICENSE-MIT](https://github.com/tpt-solutions/tpt-nova-games/blob/master/LICENSE-MIT) and
[LICENSE-APACHE](https://github.com/tpt-solutions/tpt-nova-games/blob/master/LICENSE-APACHE).
