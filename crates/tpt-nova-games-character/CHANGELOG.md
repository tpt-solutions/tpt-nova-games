# Changelog

All notable changes to `tpt-nova-games-character` are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- `CharacterController` with capsule and box shapes and tunable movement, jump and slope values.
- Ground check through the `GroundProbe` trait, with a walkable-slope test.
- Planar movement, multi-jump, gravity integration and impulses.
- `CollisionResponse` with restitution and slide, and `SurfaceMaterial` with `SurfaceCollisionDriver`.
- Controller drivers: `PlatformerDriver`, `FpsFlightDriver` and `TopDownDriver`.
- `Health`, `Damage`, `DamageKind` and `Death`, with resistance-scaled damage and regeneration.
- `Inventory` with slot limits, pickup and drop.
- `Trigger` with enter and exit events, and `QuestState` for quest stages.
- `CharacterPlugin` for the default drivers.
