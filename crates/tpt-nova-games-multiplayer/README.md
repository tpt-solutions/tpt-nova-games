# tpt-nova-games-multiplayer

Multiplayer building blocks for games: client-server replication, binary snapshots, client-side
prediction with server reconciliation, snapshot interpolation, lag compensation and interest
management, plus a TCP transport.

The design is transport-agnostic. Everything is built on a `Transport` trait, `InMemoryNetwork` covers
tests and local play, and `net::TcpTransport` runs over `std::net` with no external dependencies.

Part of [tpt-nova-games](https://github.com/tpt-solutions/tpt-nova-games). Pre-release (`0.1.0`), not
yet published to crates.io. The API may change.

## What it provides

| Area | Items |
|---|---|
| Identifiers | `NetworkId`, `PeerId`, `Tick` |
| Replication | `NetworkEntity`, `ReplicationMode::{Authoritative, Predicted, Interpolated, None}`, `Replication`, `DefaultReplicationDriver` |
| State | `EntityState`, `NetworkState` (a snapshot at one tick) |
| Input | `GameAction`, `NetworkInput` (tick, actions, planar move) |
| Snapshots | `build_snapshot`, `encode_state`, `decode_state`, `DecodeError` |
| Transport | `Transport` trait, `InMemoryNetwork`, `network_send_system`, `network_receive_system` |
| Prediction | `PredictionBuffer`, `Reconciliation` (`predict`, `reconcile`, `pending_len`), `ReconcileTolerance`, `TolerancePredictionDriver`, `network_prediction_system` |
| Interpolation | `SnapshotBuffer`, `Interpolated`, `LerpInterpolationDriver` |
| Lag compensation | `PositionHistory`, `lag_compensated_position` |
| Interest | `interest_filter` (radius-based), used by the replication driver |
| Server | `Server::tick`, which applies inputs and returns the authoritative state |
| TCP | `net::TcpTransport` with `listen`, `connect`, `accept_pending`, `peers`, `take_errors` |
| Plugin | `MultiplayerPlugin` installs the default drivers |

### Wire format

A snapshot is encoded as:

```text
version: u8 | tick: u64 | count: u32 | (id: u32, position: 3 x f32, rotation: 4 x f32, velocity: 3 x f32) * count
```

All integers and floats are little-endian. `decode_state` returns an error for truncated or unknown
data and never panics.

The TCP transport frames each message as a little-endian `u32` length followed by the payload. Frames
larger than `MAX_FRAME` (1 MiB) are a protocol error. A connecting peer sends its `PeerId` first, so
the accepting side knows who it is talking to.

## Installation

```toml
[dependencies]
tpt-nova-games-multiplayer = { git = "https://github.com/tpt-solutions/tpt-nova-games" }
```

## Example

Client-side prediction and reconciliation:

```rust
use tpt_nova_games_multiplayer::Reconciliation;

let mut recon = Reconciliation::new(128); // keep at most 128 unacknowledged inputs

// Each local tick: apply the input now and remember the result.
let predicted = recon.predict(input, local_pos, |pos, input| move_step(pos, input));

// When an authoritative state arrives for `server_tick`:
let outcome = recon.reconcile(server_tick, server_pos, |pos, input| move_step(pos, input));
if outcome.corrected {
    // the prediction had drifted and was rebased on the server position
}
```

Snapshots over TCP:

```rust
use tpt_nova_games_multiplayer::net::TcpTransport;
use tpt_nova_games_multiplayer::{decode_state, encode_state, Transport};

let mut server = TcpTransport::new(0);
let addr = server.listen("127.0.0.1:0")?;

let mut client = TcpTransport::new(1);
client.connect(0, addr)?;

client.send(1, 0, &encode_state(&state));
server.accept_pending()?;
for (_sender, bytes) in server.drain(0) {
    let snapshot = decode_state(&bytes)?;
}
```

## Design notes

- **Owners predict, the server decides.** `Authoritative` entities are owned by the server and clients
  only render them. `Predicted` entities are simulated locally by their owner and corrected when the
  server disagrees. `Interpolated` entities are rendered a short delay behind, between snapshots, so
  motion stays smooth. `None` entities are never replicated.
- **Replication is a policy.** `Replication` is a driver, so a game can change which entities are sent
  to which peer without changing the snapshot code.
- **Interest management.** Only entities within an observer's radius are sent. A radius of `0` disables
  filtering.
- **Lag compensation.** `PositionHistory` records recent positions by tick, and
  `lag_compensated_position` looks up where a target was when the shooter fired.
- **Out-of-order snapshots are dropped.** `SnapshotBuffer` ignores any snapshot whose tick is not newer
  than the last one it holds.
- **TCP uses blocking writes and brief non-blocking reads.** `Transport::drain` never stalls a frame.
  Socket errors are recorded and can be read with `take_errors`.
- **The TCP transport is not secure.** It has no authentication and no encryption, and a peer names
  itself with the `PeerId` it sends first. Use it on trusted networks, or put it behind a tunnel or
  VPN. Do not expose it to the open internet.

## Dependencies

- [`tpt-nova-games-math`](../tpt-nova-games-math), for vectors and transforms.
- [`tpt-nova-games-drivers`](../tpt-nova-games-drivers), for replication, prediction and interpolation drivers.

## Testing

```sh
cargo test -p tpt-nova-games-multiplayer
```

## Changelog and licence

Release notes are in [CHANGELOG.md](CHANGELOG.md). Licensed under MIT OR Apache-2.0, at your option.
See [LICENSE-MIT](https://github.com/tpt-solutions/tpt-nova-games/blob/master/LICENSE-MIT) and
[LICENSE-APACHE](https://github.com/tpt-solutions/tpt-nova-games/blob/master/LICENSE-APACHE).
