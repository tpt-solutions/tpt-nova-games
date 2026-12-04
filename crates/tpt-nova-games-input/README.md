# tpt-nova-games-input

Unified input for games: device state, platform-neutral events, action mapping, input buffering,
deterministic record and replay, and hot-swappable device drivers.

The crate does not read from operating-system APIs itself. A platform backend translates its native
events into `InputEvent` and passes them to `InputState::apply`. An optional gamepad backend on
[gilrs](https://crates.io/crates/gilrs) is included behind a feature flag.

Part of [tpt-nova-games](https://github.com/tpt-solutions/tpt-nova-games). Pre-release (`0.1.0`), not
yet published to crates.io. The API may change.

## What it provides

| Area | Items |
|---|---|
| Device state | `KeyboardState`, `MouseState`, `GamepadState`, `GamepadSet`, `TouchState`, and `InputState` for the whole frame |
| Events | `InputEvent`: key, mouse, scroll, gamepad button, stick axis, trigger and touch changes |
| Codes | `KeyCode` (with `KeyCode::parse`), `MouseButton`, `GamepadButton`, `axis::LEFT_X` and friends |
| Action mapping | `InputMap` with `parse`, `reload`, `bind`, `bindings`, `is_active` and `active_actions`. Bindings are `Binding::Key`, `Binding::Mouse` or `Binding::Gamepad`. |
| Buffering | `InputBuffer` for press-within-window and consume semantics (useful for jump buffering) |
| Replay | `InputRecorder` and `InputPlayer` for deterministic record and playback, and `InputHistory` |
| Gestures | `TapDetector` and `DragTracker` for touch input |
| Drivers | `DefaultKeyboardDriver`, `DefaultMouseDriver` (`MouseSettings`), `DefaultGamepadDriver` (`GamepadSettings`, stick shaping and dead zones) |
| Rumble | `set_rumble` on `InputState`, and `decay_rumble` per frame |
| Systems | `input_poll_system`, `input_device_system`, and `InputPlugin` |

### Action mapping file

Actions are bound to physical inputs in a plain text file that can be hot-reloaded with
`InputMap::reload`. Lines are `action = binding, binding`, and `#` starts a comment:

```text
# Movement
move_left  = a, left, dpadleft
jump       = space, south
fire       = Mouse(left), rightbumper
```

Accepted tokens:

- **Keys:** names such as `space`, `enter`, `esc`, `tab`, `shift`, `ctrl`, `left`, or a single character such as `a`. `Char(x)` also works.
- **Mouse:** `Mouse(left)`, `Mouse(right)`, `Mouse(middle)`, or `Mouse(N)` for another button.
- **Gamepad:** `south`, `east`, `north`, `west`, `start`, `select`, `leftbumper`, `rightbumper`, `dpadup`, `dpaddown`, `dpadleft`, `dpadright`.

`#` starts a comment, so it cannot be bound. A malformed file returns a `MapError` with the line
number, and nothing is half-applied.

## Installation

```toml
[dependencies]
tpt-nova-games-input = { git = "https://github.com/tpt-solutions/tpt-nova-games" }

# With the gilrs gamepad backend (needs libudev on Linux):
# tpt-nova-games-input = { git = "...", features = ["gilrs"] }
```

## Example

```rust
use tpt_nova_games_input::{input_poll_system, InputMap, InputState};

let map = InputMap::parse(&std::fs::read_to_string("controls.map")?)?;
let mut state = InputState::default();

// Once per frame:
state.begin_frame();
input_poll_system(&mut state, platform_events); // events from your backend

let jumping = map.is_active("jump", &state);
```

Recording and replaying a session:

```rust
let mut recorder = InputRecorder::default();
recorder.record(tick, &state);          // every tick while playing
let mut player = recorder.into_player();
if let Some(frame) = player.next_for(tick) {
    // feed the recorded state to the simulation
}
```

## Design notes

- **Platform-neutral.** Backends translate into `InputEvent`. Nothing in this crate depends on a window
  or OS library, so tests can drive it with plain values.
- **Deterministic.** Input state and replay are deterministic for the same event sequence. Collections
  that affect output are ordered, for example `GamepadSet`.
- **Buffering over timing.** `InputBuffer` remembers recent presses so that a jump pressed slightly
  early still counts.
- **Hot reload.** Mapping files can change while the game runs. A failed reload leaves the old map in
  place.

## Features

| Feature | Default | Effect |
|---|---|---|
| `gilrs` | off | Enables `gilrs_backend`, which translates gilrs events into `InputEvent`. Requires libudev on Linux. |

## Dependencies

- [`tpt-nova-games-math`](../tpt-nova-games-math), for `Vec2`.
- [`tpt-nova-games-drivers`](../tpt-nova-games-drivers), for device drivers.
- `gilrs` 0.11, only with the `gilrs` feature.

## Testing

```sh
cargo test -p tpt-nova-games-input
cargo test -p tpt-nova-games-input --features gilrs
```

## Changelog and licence

Release notes are in [CHANGELOG.md](CHANGELOG.md). Licensed under MIT OR Apache-2.0, at your option.
The optional `gilrs` dependency is used under its MIT licence option.
See [LICENSE-MIT](https://github.com/tpt-solutions/tpt-nova-games/blob/master/LICENSE-MIT) and
[LICENSE-APACHE](https://github.com/tpt-solutions/tpt-nova-games/blob/master/LICENSE-APACHE).
