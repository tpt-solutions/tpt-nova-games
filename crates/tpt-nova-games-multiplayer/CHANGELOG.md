# Changelog

All notable changes to `tpt-nova-games-multiplayer` are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- Replication modes (server, owner-predicted, interpolated, local) and `NetworkEntity` ownership.
- Versioned binary snapshot encoding with `encode_state` and `decode_state`, which returns errors instead of panicking.
- `Transport` trait with `InMemoryNetwork` for tests and local play.
- `build_snapshot`, `network_send_system` and `network_receive_system`, with a replication driver.
- Client-side prediction and server reconciliation through `PredictionBuffer` and `Reconciliation`.
- Snapshot interpolation through `SnapshotBuffer` and `LerpInterpolationDriver`.
- Lag compensation through `PositionHistory` and `lag_compensated_position`.
- Radius-based interest management through `interest_filter`.
- `Server::tick` for the authoritative simulation step.
- `net::TcpTransport` over `std::net`, with length-prefixed frames and a 1 MiB frame limit.
- `MultiplayerPlugin` for the default drivers.

### Changed
- Crate docs name `net::TcpTransport` as the socket transport. The old note that it would come later is
  removed.
- The TCP transport is documented as unauthenticated and unencrypted, in the crate docs and the README.
