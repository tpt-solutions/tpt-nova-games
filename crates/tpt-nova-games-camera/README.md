# tpt-nova-games-camera

Camera components and systems for games: projection, controller modes with damping, collision
avoidance, screen shake, transitions between poses, and split-screen viewports.

The camera is data plus systems. Each system is a plain function over components, so it can run inside
any scheduler. The behaviour that games commonly change (how the camera follows its target, how it
shakes, how it resolves collisions) is exposed as a hot-swappable driver.

Part of [tpt-nova-games](https://github.com/tpt-solutions/tpt-nova-games). Pre-release (`0.1.0`), not
yet published to crates.io. The API may change.

## What it provides

| Area | Items |
|---|---|
| Projection | `Projection::Perspective { fov, aspect, near, far }` and `Projection::Orthographic { .. }`, each with `matrix()` |
| Camera | `Camera`: projection, pose, viewport, clear colour, active flag, and the cached view-projection matrix |
| Viewports | `Viewport` (normalised rectangle), `Viewport::FULL`, `to_pixels` |
| Controllers | `CameraController` with `CameraMode::{Free, Follow, Orbit, FirstPerson, ThirdPerson, TopDown}`, damping rate, offset, yaw and pitch |
| Follow | `camera_default_follow` and `camera_update_system` |
| Collision | `resolve_collision` pulls the camera in front of anything between it and its pivot |
| Shake | `ScreenShake` (trauma model), `add_trauma`, `camera_shake_system`, `DefaultShakeDriver` |
| Transitions | `CameraTransition` with `TransitionKind::{Cut, Fade { .. }, Blend { .. }}`, `advance`, `sample`, `finished` |
| Split-screen | `split_viewports(count, SplitLayout::{Horizontal, Vertical, Grid})` |
| Systems | `camera_update_system`, `camera_projection_system`, `camera_viewport_system`, `camera_shake_system` |
| Plugin | `CameraPlugin` installs the default drivers |

### Controller modes

| Mode | Behaviour |
|---|---|
| `Free` | Not driven by the target. The transform is left alone. |
| `Follow` | Trails the target at `offset`, with damping. |
| `Orbit` | Circles the target at a distance given by `offset`, using `yaw` and `pitch`. |
| `FirstPerson` | Sits at `offset` from the target, looking along `yaw` and `pitch`. |
| `ThirdPerson` | Sits behind the target, rotated by `yaw`, looking at it. |
| `TopDown` | Looks straight down from above the target. |

## Installation

```toml
[dependencies]
tpt-nova-games-camera = { git = "https://github.com/tpt-solutions/tpt-nova-games" }
```

## Example

```rust
use std::time::Duration;
use tpt_nova_games_camera::{
    split_viewports, Camera, CameraController, CameraMode, Projection, SplitLayout,
};

let mut camera = Camera::new(Projection::Perspective {
    fov: 1.0,
    aspect: 16.0 / 9.0,
    near: 0.1,
    far: 1000.0,
});
let mut controller = CameraController::new(CameraMode::ThirdPerson);

// Once per frame. `target` is the followed position, or None for a free camera.
camera_update_system(&registry, &ctx, &mut camera, &mut controller, Some(player_pos), dt);

// Two local players side by side.
let viewports = split_viewports(2, SplitLayout::Horizontal);
```

Camera cuts and fades:

```rust
use tpt_nova_games_camera::{CameraTransition, TransitionKind};

let mut cut = CameraTransition::start(TransitionKind::Cut, from_pose, to_pose);
cut.advance(Duration::from_millis(16));
let (pose, overlay_alpha) = cut.sample();
```

## Design notes

- **A driver cannot freeze the camera.** A registered `Driver<CameraController>` may retune the
  controller for a frame (mode, offset, smoothing, yaw and pitch). The built-in damped follow still
  runs afterwards.
- **Frame-rate independent damping.** Follow uses `1 - e^(-rate * dt)`, so the result does not depend
  on how often the system runs.
- **Reproducible shake.** `ScreenShake` takes a seed. Shake is squared trauma, so small impacts are
  subtle and large ones are strong.
- **Projection stays in sync.** `camera_viewport_system` keeps the aspect ratio matched to the
  viewport's pixel size.

## Dependencies

- [`tpt-nova-games-math`](../tpt-nova-games-math), for vectors, transforms and matrices.
- [`tpt-nova-games-drivers`](../tpt-nova-games-drivers), for driver hooks.

## Testing

```sh
cargo test -p tpt-nova-games-camera
```

## Changelog and licence

Release notes are in [CHANGELOG.md](CHANGELOG.md). Licensed under MIT OR Apache-2.0, at your option.
See [LICENSE-MIT](https://github.com/tpt-solutions/tpt-nova-games/blob/master/LICENSE-MIT) and
[LICENSE-APACHE](https://github.com/tpt-solutions/tpt-nova-games/blob/master/LICENSE-APACHE).
