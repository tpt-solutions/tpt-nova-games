# Driver authoring guide

Every game subsystem exposes its behaviour as drivers. A driver is hot-swappable: the game can
replace it at runtime without changing the systems that call it.

## 1. Implement `Driver<C>`

```rust
use std::time::Duration;
use tpt_nova_games::character::{character_integrate, CharacterController, Gravity, MoveInput};
use tpt_nova_games::drivers::{Driver, DriverContext};

pub struct SlowWalkDriver;

impl Driver<CharacterController> for SlowWalkDriver {
    fn name(&self) -> &'static str {
        "slow-walk"
    }
    fn update(&self, ctx: &DriverContext, c: &mut CharacterController, dt: Duration) {
        let input = ctx.read::<MoveInput>().copied().unwrap_or_default();
        c.velocity.x = input.horizontal * c.move_speed * 0.5;
        character_integrate(c, ctx.read::<Gravity>().copied().unwrap_or_default(), dt);
    }
}
```

## 2. Feed it resources through `DriverContext`

Drivers read shared state with `ctx.read::<T>()`. The game inserts resources each frame, for
example `ctx.insert(MoveInput { .. })` or `ctx.insert(Theme::default())`.

## 3. Register and swap

```rust
let mut registry = DriverRegistry::new();
registry.register::<CharacterController>(PlatformerDriver)?; // first driver for this component
let previous = registry.swap::<CharacterController>(SlowWalkDriver)?; // returns "platformer"
```

Systems call `registry.run_or(ctx, component, dt, fallback)`, so a missing driver falls back to the
built-in behaviour rather than failing.

## Rules

- Drivers must be deterministic for the same inputs if the game uses replay or networking.
- Keep drivers free of I/O. Load data through resources instead.
- One driver per component type. For two behaviours on one component, split the component or
  compose both inside one driver.
