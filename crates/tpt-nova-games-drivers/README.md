# tpt-nova-games-drivers

A hot-swappable driver registry. A **driver** supplies the behaviour for one component type, and the
registry lets you replace that behaviour at run time without touching the systems that call it.

Every other `tpt-nova-games-*` crate builds on this one. Each subsystem's variable behaviour
(movement style, falloff curve, camera follow, and so on) is expressed as a driver.

Part of [tpt-nova-games](https://github.com/tpt-solutions/tpt-nova-games). Pre-release (`0.1.0`), not
yet published to crates.io. The API may change.

> This crate is a local stand-in for `tpt-nova-drivers`. Its surface matches the spec's
> `register_driver` and `swap_driver`, so it can be replaced later without changing callers.

## Concepts

| Item | Role |
|---|---|
| `Driver<C>` | Trait with `name()` and `update(ctx, component, dt)`. Implement it once per component type `C`. |
| `DriverContext` | Typed, read-only resources such as gravity, settings or input snapshots. Insert with `insert`, read with `read`. |
| `DriverRegistry` | Holds at most one driver per component type. Supports `register`, `swap`, `unregister`, `driver_name`, `run` and `run_or`. |
| `DriverError` | Returned when registering a second driver for a type, or swapping or running one that is not registered. |
| `Plugin` | A named bundle that registers its default drivers with `build(&mut registry)`. |

Systems call `DriverRegistry::run_or`. If a driver is registered it runs, otherwise the built-in
fallback closure runs. Games therefore get working defaults with no setup.

## Installation

```toml
[dependencies]
tpt-nova-games-drivers = { git = "https://github.com/tpt-solutions/tpt-nova-games" }
```

## Example

```rust
use std::time::Duration;
use tpt_nova_games_drivers::{Driver, DriverContext, DriverRegistry};

struct Doubler;

impl Driver<f32> for Doubler {
    fn name(&self) -> &'static str { "doubler" }
    fn update(&self, _ctx: &DriverContext, value: &mut f32, _dt: Duration) {
        *value *= 2.0;
    }
}

let mut registry = DriverRegistry::new();
registry.register(Doubler)?;

let ctx = DriverContext::new();
let mut speed = 1.5_f32;

// Runs the registered driver if there is one, otherwise the fallback.
registry.run_or(&ctx, &mut speed, Duration::from_millis(16), |v, _dt| *v += 1.0);
```

Swapping at run time returns the name of the driver it replaced:

```rust
let previous = registry.swap(Halver)?; // returns "doubler"
```

## Design notes

- **One driver per type.** `register` fails if a driver already exists. Use `swap` to replace it. This
  keeps behaviour unambiguous: there is never a question of which driver won.
- **Fallbacks are part of the contract.** A missing driver must never stop a system from running.
- **Context is read-only.** Drivers read shared resources from `DriverContext` and write only to the
  component they are given.

## Dependencies

None outside the standard library. Depended on by every other `tpt-nova-games-*` crate except
`tpt-nova-games-math`.

## Testing

```sh
cargo test -p tpt-nova-games-drivers
```

## Changelog and licence

Release notes are in [CHANGELOG.md](CHANGELOG.md). Licensed under MIT OR Apache-2.0, at your option.
See [LICENSE-MIT](https://github.com/tpt-solutions/tpt-nova-games/blob/master/LICENSE-MIT) and
[LICENSE-APACHE](https://github.com/tpt-solutions/tpt-nova-games/blob/master/LICENSE-APACHE).
