# tpt-nova-games-character

Character controller, health and damage, inventory, triggers and quest state for games.

Each piece is a set of plain components and systems. Nothing here owns a world or a scheduler, so the
systems can run inside any ECS. Behaviour that games commonly vary (movement style, collision
response, health rules) is exposed as a hot-swappable driver.

Part of [tpt-nova-games](https://github.com/tpt-solutions/tpt-nova-games). Pre-release (`0.1.0`), not
yet published to crates.io. The API may change.

## What it provides

| Area | Items |
|---|---|
| Controller | `CharacterController` with shape, position, velocity, grounded flag, jump count, `max_jumps`, move speed, jump speed, gravity scale and `max_slope_deg` |
| Shapes | `CharacterShape::Capsule { radius, height }` and `CharacterShape::Box { half_extents }` |
| Movement | `character_ground_check_system` (through the `GroundProbe` trait), `character_move_system`, `character_jump_system` (multi-jump), `character_integrate`, `apply_impulse` |
| Collision | `CollisionResponse` (restitution and slide), `character_collision_response`, `SurfaceMaterial`, `SurfaceCollisionDriver`, `character_collide_system` |
| Drivers | `PlatformerDriver` (gravity and jumps), `FpsFlightDriver` (free flight along a `FlightBasis`), `TopDownDriver` (planar, no gravity) |
| Health | `Health { current, max, regeneration }`, `Damage { amount, kind, source }`, `DamageKind`, `Death`, `damage_apply_system`, `health_update_system`, `DefaultHealthDriver` |
| Inventory | `Inventory::new(max_slots)`, `pickup`, `drop_slot`, `InventoryItem`, `InventoryError` |
| Triggers | `Trigger` (an AABB), `update` which returns enter and exit events, `occupants` |
| Quests | `QuestState` with `start`, `advance`, `complete` and `stage`, where a stage is `QuestStage::Active(n)` or `Completed` |
| Plugin | `CharacterPlugin` installs the default drivers |

## Installation

```toml
[dependencies]
tpt-nova-games-character = { git = "https://github.com/tpt-solutions/tpt-nova-games" }
```

## Example

```rust
use std::time::Duration;
use tpt_nova_games_character::{
    character_integrate, character_jump_system, character_move_system, CharacterController,
    CharacterShape, Gravity, MoveInput,
};
use tpt_nova_games_math::Vec3;

let mut ctrl = CharacterController::new(CharacterShape::Capsule { radius: 0.4, height: 1.8 });
ctrl.max_jumps = 2; // double jump

let dt = Duration::from_secs_f64(1.0 / 60.0);
character_move_system(&mut ctrl, MoveInput { horizontal: 1.0, vertical: 0.0, jump_pressed: false });
character_jump_system(&mut ctrl, jump_pressed_this_frame);
character_integrate(&mut ctrl, Gravity(Vec3::new(0.0, -9.81, 0.0)), dt);
```

Health and damage:

```rust
use tpt_nova_games_character::{damage_apply_system, Damage, DamageKind, Health};

let mut health = Health::new(100.0);
let death = damage_apply_system(
    &mut health,
    Damage { amount: 30.0, kind: DamageKind::Fire, source: Some(enemy_id) },
    0.5, // resistance: halves the damage
);
if let Some(death) = death {
    // death.killer is the credited entity, if any
}
```

## Design notes

- **Ground is a probe, not a physics engine.** The controller asks a `GroundProbe` for the surface
  under it. Walkable means the normal is within `max_slope_deg` of vertical. Landing restores jumps.
- **Multi-jump is counted.** `jump_count` resets on landing, and jumps stop at `max_jumps`.
- **Regeneration stops at max.** `DefaultHealthDriver` never regenerates a dead character.
- **Resistance is a multiplier.** `damage_apply_system` takes a resistance factor, so armour and
  elemental rules stay in the game's own code.
- **Deterministic.** Given the same inputs and `dt`, the controller and health systems produce the
  same results. Camera shake and replay depend on this.

## Dependencies

- [`tpt-nova-games-math`](../tpt-nova-games-math), for vectors and AABBs.
- [`tpt-nova-games-drivers`](../tpt-nova-games-drivers), for driver hooks.

## Testing

```sh
cargo test -p tpt-nova-games-character
```

## Changelog and licence

Release notes are in [CHANGELOG.md](CHANGELOG.md). Licensed under MIT OR Apache-2.0, at your option.
See [LICENSE-MIT](https://github.com/tpt-solutions/tpt-nova-games/blob/master/LICENSE-MIT) and
[LICENSE-APACHE](https://github.com/tpt-solutions/tpt-nova-games/blob/master/LICENSE-APACHE).
