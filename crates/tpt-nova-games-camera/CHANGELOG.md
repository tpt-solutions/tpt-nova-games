# Changelog

All notable changes to `tpt-nova-games-camera` are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- `Projection` with perspective and orthographic variants, and `Camera` with a cached view-projection matrix.
- `Viewport` in normalised coordinates, with `FULL` and conversion to pixels.
- `CameraController` with six modes (`Free`, `Follow`, `Orbit`, `FirstPerson`, `ThirdPerson`, `TopDown`), damping, offset, yaw and pitch.
- `camera_update_system`, which runs the registered controller driver and then the damped follow.
- `resolve_collision` for pulling the camera in front of blocking geometry.
- `ScreenShake` with seeded, trauma-based shake and `DefaultShakeDriver`.
- `CameraTransition` with cut, fade and blend transitions.
- `split_viewports` for horizontal, vertical and grid split-screen layouts.
- `CameraPlugin` for the default drivers.
