//! Multiplayer conventions: client-server replication, binary snapshot encoding, client-side
//! prediction with server reconciliation, snapshot interpolation, lag compensation and interest
//! management.
//!
//! The transport is an abstraction. [`InMemoryNetwork`] is provided for tests and local play.
//! [`net::TcpTransport`] is the socket implementation, built on `std::net` with no dependencies.
//! It is unauthenticated and unencrypted; see the module docs before using it over a network.

#![warn(missing_docs)]

use std::collections::{BTreeMap, VecDeque};
use std::time::Duration;

use tpt_nova_games_drivers::{Driver, DriverContext, DriverRegistry};
use tpt_nova_games_math::{Quat, Vec3};

/// Identifier of a networked entity, the same on every peer.
pub type NetworkId = u32;
/// Identifier of a participant.
pub type PeerId = u32;
/// Simulation tick number.
pub type Tick = u64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Who owns an entity's state, and how it is replicated.
pub enum ReplicationMode {
    /// The server owns the state; clients render it.
    Authoritative,
    /// The owner predicts locally and reconciles with the server.
    Predicted,
    /// Remote state is rendered a little behind, between received snapshots.
    Interpolated,
    /// Never replicated.
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// A replicated entity and its owner.
pub struct NetworkEntity {
    /// Network identifier.
    pub id: NetworkId,
    /// Peer that owns the entity.
    pub owner: PeerId,
    /// How the entity is replicated.
    pub replication: ReplicationMode,
}

#[derive(Clone, Copy, Debug, PartialEq)]
/// One entity's state in a snapshot.
pub struct EntityState {
    /// Network identifier.
    pub id: NetworkId,
    /// Position in world space.
    pub position: Vec3,
    /// Orientation.
    pub rotation: Quat,
    /// Velocity in world units per second.
    pub velocity: Vec3,
}

#[derive(Clone, Debug, PartialEq)]
/// A snapshot of every replicated entity at one tick.
pub struct NetworkState {
    /// The tick the snapshot describes.
    pub tick: Tick,
    /// Entity states, in id order.
    pub entities: Vec<EntityState>,
}

/// A game action identifier. Games map their own enum onto these codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct GameAction(pub u16);

#[derive(Clone, Debug, PartialEq)]
/// One peer's inputs for one tick.
pub struct NetworkInput {
    /// The tick these inputs apply to.
    pub tick: Tick,
    /// Game actions pressed on this tick.
    pub actions: Vec<GameAction>,
    /// Planar move direction, each axis in [-1, 1]. Kept separate from actions so the
    /// prediction step can use it directly.
    pub axis: (f32, f32),
}

// ---------------------------------------------------------------------------
// Binary encoding (little-endian, versioned)
// ---------------------------------------------------------------------------

const WIRE_VERSION: u8 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
/// Why a snapshot could not be decoded.
pub enum DecodeError {
    /// The data ended before the snapshot was complete.
    Truncated,
    /// The snapshot was written with a version this build does not understand.
    BadVersion(u8),
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Truncated => write!(f, "snapshot truncated"),
            Self::BadVersion(v) => write!(f, "unsupported snapshot version {v}"),
        }
    }
}

impl std::error::Error for DecodeError {}

fn put_f32(out: &mut Vec<u8>, v: f32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put_vec3(out: &mut Vec<u8>, v: Vec3) {
    put_f32(out, v.x);
    put_f32(out, v.y);
    put_f32(out, v.z);
}

/// Encode a snapshot: `version u8 | tick u64 | count u32 | (id u32, pos 3xf32, rot 4xf32, vel 3xf32)*`.
pub fn encode_state(state: &NetworkState) -> Vec<u8> {
    let mut out = Vec::with_capacity(13 + state.entities.len() * 52);
    out.push(WIRE_VERSION);
    out.extend_from_slice(&state.tick.to_le_bytes());
    out.extend_from_slice(&(state.entities.len() as u32).to_le_bytes());
    for e in &state.entities {
        out.extend_from_slice(&e.id.to_le_bytes());
        put_vec3(&mut out, e.position);
        for v in [e.rotation.x, e.rotation.y, e.rotation.z, e.rotation.w] {
            put_f32(&mut out, v);
        }
        put_vec3(&mut out, e.velocity);
    }
    out
}

struct Reader<'a> {
    buf: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], DecodeError> {
        let end = self.at.checked_add(N).ok_or(DecodeError::Truncated)?;
        let slice = self.buf.get(self.at..end).ok_or(DecodeError::Truncated)?;
        self.at = end;
        let mut out = [0u8; N];
        out.copy_from_slice(slice);
        Ok(out)
    }
    fn f32(&mut self) -> Result<f32, DecodeError> {
        Ok(f32::from_le_bytes(self.take::<4>()?))
    }
    fn vec3(&mut self) -> Result<Vec3, DecodeError> {
        Ok(Vec3::new(self.f32()?, self.f32()?, self.f32()?))
    }
}

/// Decode a snapshot written by `encode_state`. Malformed input returns an error; it never panics.
pub fn decode_state(bytes: &[u8]) -> Result<NetworkState, DecodeError> {
    let mut r = Reader { buf: bytes, at: 0 };
    let version = r.take::<1>()?[0];
    if version != WIRE_VERSION {
        return Err(DecodeError::BadVersion(version));
    }
    let tick = u64::from_le_bytes(r.take::<8>()?);
    let count = u32::from_le_bytes(r.take::<4>()?) as usize;
    let mut entities = Vec::with_capacity(count.min(4096));
    for _ in 0..count {
        let id = u32::from_le_bytes(r.take::<4>()?);
        let position = r.vec3()?;
        let rotation = Quat::new(r.f32()?, r.f32()?, r.f32()?, r.f32()?);
        let velocity = r.vec3()?;
        entities.push(EntityState { id, position, rotation, velocity });
    }
    Ok(NetworkState { tick, entities })
}

// ---------------------------------------------------------------------------
// Transport
// ---------------------------------------------------------------------------

/// Byte-oriented transport. Implementations decide reliability and ordering.
pub trait Transport {
    /// Send `bytes` from `from` to `to`. Delivery and ordering depend on the transport.
    fn send(&mut self, from: PeerId, to: PeerId, bytes: &[u8]);
    /// Take everything delivered to `peer` since the last call, as `(sender, bytes)`.
    fn drain(&mut self, peer: PeerId) -> Vec<(PeerId, Vec<u8>)>;
}

/// Lossless, in-order, same-process transport for tests and local multiplayer.
#[derive(Default, Debug)]
pub struct InMemoryNetwork {
    inboxes: BTreeMap<PeerId, Vec<(PeerId, Vec<u8>)>>,
}

impl Transport for InMemoryNetwork {
    fn send(&mut self, from: PeerId, to: PeerId, bytes: &[u8]) {
        self.inboxes.entry(to).or_default().push((from, bytes.to_vec()));
    }
    fn drain(&mut self, peer: PeerId) -> Vec<(PeerId, Vec<u8>)> {
        self.inboxes.remove(&peer).unwrap_or_default()
    }
}

// ---------------------------------------------------------------------------
// Replication
// ---------------------------------------------------------------------------

/// Per-entity replication decision, hot-swappable via `Driver<Replication>`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Replication {
    /// How the entity is replicated.
    pub mode: ReplicationMode,
    /// Distance from the receiving peer, used by interest management.
    pub distance: f32,
    /// Interest radius, or 0 for no filtering.
    pub interest_radius: f32,
    /// Whether to send this entity to the observer.
    pub send: bool,
}

/// The default replication policy: send replicated entities that are in interest.
pub struct DefaultReplicationDriver;

impl Driver<Replication> for DefaultReplicationDriver {
    fn name(&self) -> &'static str {
        "default-replication"
    }
    fn update(&self, _ctx: &DriverContext, r: &mut Replication, _dt: Duration) {
        let replicated = r.mode != ReplicationMode::None;
        let relevant = r.interest_radius <= 0.0 || r.distance <= r.interest_radius;
        r.send = replicated && relevant;
    }
}

/// Build the snapshot a peer should receive: only replicated, in-interest entities.
pub fn build_snapshot(
    registry: &DriverRegistry,
    ctx: &DriverContext,
    tick: Tick,
    observer: Vec3,
    entities: &[(NetworkEntity, EntityState, f32)],
) -> NetworkState {
    let mut out = Vec::new();
    for (ent, state, interest_radius) in entities {
        let mut rep = Replication {
            mode: ent.replication,
            distance: state.position.distance(observer),
            interest_radius: *interest_radius,
            send: false,
        };
        registry.run_or(ctx, &mut rep, Duration::ZERO, |r, dt| {
            DefaultReplicationDriver.update(&DriverContext::new(), r, dt)
        });
        if rep.send {
            out.push(*state);
        }
    }
    NetworkState { tick, entities: out }
}

/// Send `state` to each peer in `to`, encoded once.
pub fn network_send_system<T: Transport>(
    transport: &mut T,
    from: PeerId,
    to: &[PeerId],
    state: &NetworkState,
) {
    let bytes = encode_state(state);
    for peer in to {
        transport.send(from, *peer, &bytes);
    }
}

/// Decode everything waiting for `peer`. Malformed packets are dropped and reported.
pub fn network_receive_system<T: Transport>(
    transport: &mut T,
    peer: PeerId,
) -> (Vec<NetworkState>, Vec<DecodeError>) {
    let mut states = Vec::new();
    let mut errors = Vec::new();
    for (_, bytes) in transport.drain(peer) {
        match decode_state(&bytes) {
            Ok(s) => states.push(s),
            Err(e) => errors.push(e),
        }
    }
    (states, errors)
}

// ---------------------------------------------------------------------------
// Prediction and reconciliation
// ---------------------------------------------------------------------------

/// Client-side prediction: keeps unacknowledged inputs and their predicted results.
#[derive(Clone, Debug, Default)]
pub struct PredictionBuffer {
    pending: VecDeque<(NetworkInput, Vec3)>,
    /// Most unacknowledged inputs kept.
    pub max_pending: usize,
    /// Position error below this is treated as agreement.
    pub tolerance: f32,
}

/// Outcome of reconciling against an authoritative state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reconciliation {
    /// Position after reconciliation.
    pub position: Vec3,
    /// True if the prediction had diverged and was corrected.
    pub corrected: bool,
}

impl PredictionBuffer {
    /// A buffer that keeps at most `max_pending` unacknowledged inputs.
    pub fn new(max_pending: usize) -> Self {
        Self { pending: VecDeque::new(), max_pending: max_pending.max(1), tolerance: 1e-3 }
    }

    /// Number of unacknowledged inputs.
    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }

    /// Apply `input` locally with `step` and remember the result.
    pub fn predict(
        &mut self,
        input: NetworkInput,
        from: Vec3,
        step: impl Fn(Vec3, &NetworkInput) -> Vec3,
    ) -> Vec3 {
        let next = step(from, &input);
        self.pending.push_back((input, next));
        while self.pending.len() > self.max_pending {
            self.pending.pop_front();
        }
        next
    }

    /// Reconcile with the server's position at `server_tick`. Acknowledged inputs are dropped.
    /// If the server disagrees with our prediction at that tick, rebase on the server position
    /// and replay the still-unacknowledged inputs.
    pub fn reconcile(
        &mut self,
        server_tick: Tick,
        server_pos: Vec3,
        step: impl Fn(Vec3, &NetworkInput) -> Vec3,
    ) -> Reconciliation {
        let predicted_at = self.pending.iter().find(|(i, _)| i.tick == server_tick).map(|(_, p)| *p);
        while self.pending.front().is_some_and(|(i, _)| i.tick <= server_tick) {
            self.pending.pop_front();
        }
        let diverged = predicted_at.is_some_and(|p| p.distance(server_pos) > self.tolerance);
        if !diverged {
            let position = self.pending.back().map_or(server_pos, |(_, p)| *p);
            return Reconciliation { position, corrected: false };
        }
        let mut pos = server_pos;
        for (input, predicted) in self.pending.iter_mut() {
            pos = step(pos, input);
            *predicted = pos;
        }
        Reconciliation { position: pos, corrected: true }
    }
}

// ---------------------------------------------------------------------------
// Interpolation of remote entities
// ---------------------------------------------------------------------------

/// Holds recent snapshots so remote entities can be rendered smoothly, a fixed delay behind.
#[derive(Clone, Debug, Default)]
pub struct SnapshotBuffer {
    snapshots: VecDeque<NetworkState>,
    /// Most snapshots kept.
    pub capacity: usize,
}

/// Per-entity interpolation input / output, hot-swappable via `Driver<Interpolated>`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interpolated {
    /// Value at the earlier snapshot.
    pub from: Vec3,
    /// Value at the later snapshot.
    pub to: Vec3,
    /// Fraction between them, in [0, 1].
    pub t: f32,
    /// Interpolated value, written by the driver.
    pub out: Vec3,
}

/// Linear interpolation between two snapshots.
pub struct LerpInterpolationDriver;

impl Driver<Interpolated> for LerpInterpolationDriver {
    fn name(&self) -> &'static str {
        "lerp"
    }
    fn update(&self, _ctx: &DriverContext, i: &mut Interpolated, _dt: Duration) {
        i.out = i.from.lerp(i.to, i.t.clamp(0.0, 1.0));
    }
}

impl SnapshotBuffer {
    /// A buffer that keeps the most recent `capacity` snapshots.
    pub fn new(capacity: usize) -> Self {
        Self { snapshots: VecDeque::new(), capacity: capacity.max(2) }
    }

    /// Add a snapshot. Out-of-order and duplicate ticks are ignored.
    pub fn push(&mut self, state: NetworkState) {
        // Ignore out-of-order or duplicate snapshots.
        if self.snapshots.back().is_some_and(|b| b.tick >= state.tick) {
            return;
        }
        self.snapshots.push_back(state);
        while self.snapshots.len() > self.capacity {
            self.snapshots.pop_front();
        }
    }

    /// Sample every entity at `render_tick` (fractional). Returns `None` until two snapshots bracket it.
    pub fn sample(
        &self,
        render_tick: f64,
        registry: &DriverRegistry,
        ctx: &DriverContext,
    ) -> Option<Vec<EntityState>> {
        let idx = self.snapshots.iter().position(|s| s.tick as f64 > render_tick)?;
        if idx == 0 {
            return None;
        }
        let (a, b) = (&self.snapshots[idx - 1], &self.snapshots[idx]);
        let span = (b.tick - a.tick) as f64;
        let t = ((render_tick - a.tick as f64) / span) as f32;
        let mut out = Vec::new();
        for ea in &a.entities {
            let Some(eb) = b.entities.iter().find(|e| e.id == ea.id) else { continue };
            let mut i = Interpolated { from: ea.position, to: eb.position, t, out: Vec3::ZERO };
            registry.run_or(ctx, &mut i, Duration::ZERO, |i, dt| {
                LerpInterpolationDriver.update(&DriverContext::new(), i, dt)
            });
            out.push(EntityState {
                id: ea.id,
                position: i.out,
                rotation: ea.rotation.nlerp(eb.rotation, t),
                velocity: ea.velocity.lerp(eb.velocity, t),
            });
        }
        Some(out)
    }
}

// ---------------------------------------------------------------------------
// Lag compensation
// ---------------------------------------------------------------------------

/// Recent positions of an entity, so hits can be checked against where the shooter saw it.
#[derive(Clone, Debug, Default)]
pub struct PositionHistory {
    samples: VecDeque<(Tick, Vec3)>,
    /// Oldest history to keep, in ticks.
    pub max_ticks: u64,
}

impl PositionHistory {
    /// A history that keeps `max_ticks` ticks.
    pub fn new(max_ticks: u64) -> Self {
        Self { samples: VecDeque::new(), max_ticks: max_ticks.max(1) }
    }

    /// Record `pos` for `tick`, dropping samples older than `max_ticks`.
    pub fn record(&mut self, tick: Tick, pos: Vec3) {
        self.samples.push_back((tick, pos));
        while self.samples.front().is_some_and(|(t, _)| tick - *t > self.max_ticks) {
            self.samples.pop_front();
        }
    }

    /// Position at `tick`, or the nearest earlier sample. `None` if `tick` is older than the buffer.
    pub fn at(&self, tick: Tick) -> Option<Vec3> {
        self.samples.iter().rev().find(|(t, _)| *t <= tick).map(|(_, p)| *p)
    }
}

/// Where to test a hit: the target as the shooter saw it at `shooter_tick`, rewinding at most
/// `max_rewind` ticks so high latency cannot rewind indefinitely.
pub fn lag_compensated_position(
    history: &PositionHistory,
    shooter_tick: Tick,
    server_tick: Tick,
    max_rewind: u64,
) -> Option<Vec3> {
    let oldest_allowed = server_tick.saturating_sub(max_rewind);
    history.at(shooter_tick.max(oldest_allowed))
}

// ---------------------------------------------------------------------------
// Interest management
// ---------------------------------------------------------------------------

/// Ids of entities within `radius` of `observer`. Radius <= 0 means no filtering.
pub fn interest_filter(observer: Vec3, radius: f32, entities: &[EntityState]) -> Vec<NetworkId> {
    entities
        .iter()
        .filter(|e| radius <= 0.0 || e.position.distance(observer) <= radius)
        .map(|e| e.id)
        .collect()
}

// ---------------------------------------------------------------------------
// Authoritative server
// ---------------------------------------------------------------------------

/// Minimal authoritative simulation: applies each peer's inputs in tick order and emits snapshots.
#[derive(Clone, Debug, Default)]
pub struct Server {
    /// The current server tick.
    pub tick: Tick,
    /// Authoritative positions, by entity id.
    pub positions: BTreeMap<NetworkId, Vec3>,
    /// Last input tick acknowledged per owning peer.
    pub acked: BTreeMap<PeerId, Tick>,
}

impl Server {
    /// Advance one tick: apply `inputs` (per entity) with `step`, then return the snapshot.
    pub fn tick(
        &mut self,
        inputs: &[(NetworkId, PeerId, NetworkInput)],
        step: impl Fn(Vec3, &NetworkInput) -> Vec3,
    ) -> NetworkState {
        self.tick += 1;
        for (id, peer, input) in inputs {
            if let Some(p) = self.positions.get_mut(id) {
                *p = step(*p, input);
            }
            let ack = self.acked.entry(*peer).or_insert(0);
            *ack = (*ack).max(input.tick);
        }
        NetworkState {
            tick: self.tick,
            entities: self
                .positions
                .iter()
                .map(|(id, p)| EntityState {
                    id: *id,
                    position: *p,
                    rotation: Quat::IDENTITY,
                    velocity: Vec3::ZERO,
                })
                .collect(),
        }
    }
}

/// Installs the multiplayer's default drivers: replication policy and snapshot interpolation.
pub struct MultiplayerPlugin;

impl tpt_nova_games_drivers::Plugin for MultiplayerPlugin {
    fn name(&self) -> &'static str {
        "multiplayer"
    }
    fn build(&self, registry: &mut DriverRegistry) -> Result<(), tpt_nova_games_drivers::DriverError> {
        registry.register::<Replication>(DefaultReplicationDriver)?;
        registry.register::<Interpolated>(LerpInterpolationDriver)?;
        registry.register::<PredictionBuffer>(TolerancePredictionDriver)
    }
}

/// Reconciliation tolerance supplied through the driver context.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReconcileTolerance(pub f32);

/// Prediction driver: sets the buffer's reconciliation tolerance from [`ReconcileTolerance`].
pub struct TolerancePredictionDriver;

impl Driver<PredictionBuffer> for TolerancePredictionDriver {
    fn name(&self) -> &'static str {
        "tolerance-from-context"
    }
    fn update(&self, ctx: &DriverContext, buffer: &mut PredictionBuffer, _dt: Duration) {
        if let Some(t) = ctx.read::<ReconcileTolerance>() {
            buffer.tolerance = t.0.max(0.0);
        }
    }
}

/// Run the registered prediction driver on the buffer before reconciling.
pub fn network_prediction_system(
    registry: &DriverRegistry,
    ctx: &DriverContext,
    buffer: &mut PredictionBuffer,
    dt: Duration,
) {
    registry.run(ctx, buffer, dt);
}

pub mod net;

#[cfg(test)]
mod prediction_driver_tests {
    use super::*;

    #[test]
    fn context_tolerance_controls_correction() {
        let mut reg = DriverRegistry::new();
        reg.register::<PredictionBuffer>(TolerancePredictionDriver).unwrap();
        let step = |p: Vec3, i: &NetworkInput| p + Vec3::new(i.axis.0, 0.0, i.axis.1) * 0.1;
        let mut ctx = DriverContext::new();
        ctx.insert(ReconcileTolerance(0.5));
        let mut pb = PredictionBuffer::new(8);
        pb.predict(NetworkInput { tick: 1, actions: vec![], axis: (1.0, 0.0) }, Vec3::ZERO, step);
        network_prediction_system(&reg, &ctx, &mut pb, Duration::ZERO);
        assert_eq!(pb.tolerance, 0.5);
        // Predicted 0.1, server says 0.2: a 0.1 gap is inside the loose tolerance, so no correction.
        let r = pb.reconcile(1, Vec3::new(0.2, 0.0, 0.0), step);
        assert!(!r.corrected);
    }
}

#[cfg(test)]
mod plugin_tests {
    use super::*;
    use tpt_nova_games_drivers::Plugin;

    #[test]
    fn plugin_installs_replication_and_lerp_once() {
        let mut reg = DriverRegistry::new();
        MultiplayerPlugin.build(&mut reg).unwrap();
        assert_eq!(reg.driver_name::<Replication>(), Some("default-replication"));
        assert_eq!(reg.driver_name::<Interpolated>(), Some("lerp"));
        assert!(MultiplayerPlugin.build(&mut reg).is_err());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(p: Vec3, i: &NetworkInput) -> Vec3 {
        p + Vec3::new(i.axis.0, 0.0, i.axis.1) * 0.1
    }

    fn input(tick: Tick, x: f32) -> NetworkInput {
        NetworkInput { tick, actions: vec![], axis: (x, 0.0) }
    }

    #[test]
    fn snapshot_round_trips_through_binary() {
        let s = NetworkState {
            tick: 42,
            entities: vec![EntityState {
                id: 7,
                position: Vec3::new(1.0, 2.0, 3.0),
                rotation: Quat::new(0.0, 0.0, 0.0, 1.0),
                velocity: Vec3::new(-1.0, 0.0, 0.5),
            }],
        };
        assert_eq!(decode_state(&encode_state(&s)).unwrap(), s);
        assert_eq!(decode_state(&[9]), Err(DecodeError::BadVersion(9)));
        let bytes = encode_state(&s);
        assert_eq!(decode_state(&bytes[..bytes.len() - 1]), Err(DecodeError::Truncated));
    }

    #[test]
    fn replication_filters_by_mode_and_interest() {
        let reg = DriverRegistry::new();
        let ctx = DriverContext::new();
        let mk = |id, mode| {
            (
                NetworkEntity { id, owner: 0, replication: mode },
                EntityState {
                    id,
                    position: Vec3::new(id as f32 * 10.0, 0.0, 0.0),
                    rotation: Quat::IDENTITY,
                    velocity: Vec3::ZERO,
                },
                15.0,
            )
        };
        let ents = [
            mk(1, ReplicationMode::Authoritative),
            mk(2, ReplicationMode::None),
            mk(3, ReplicationMode::Authoritative),
        ];
        let snap = build_snapshot(&reg, &ctx, 5, Vec3::ZERO, &ents);
        let ids: Vec<_> = snap.entities.iter().map(|e| e.id).collect();
        assert_eq!(ids, vec![1]); // 2 is not replicated, 3 is out of interest range
    }

    #[test]
    fn reconcile_keeps_prediction_when_server_agrees() {
        let mut pb = PredictionBuffer::new(64);
        let mut p = Vec3::ZERO;
        for t in 1..=3 {
            p = pb.predict(input(t, 1.0), p, step);
        }
        let server = Vec3::new(0.1, 0.0, 0.0); // server confirms input 1
        let r = pb.reconcile(1, server, step);
        assert!(!r.corrected);
        assert_eq!(pb.pending_len(), 2);
        assert!(r.position.distance(p) < 1e-5);
    }

    #[test]
    fn reconcile_rebases_and_replays_on_mismatch() {
        let mut pb = PredictionBuffer::new(64);
        let mut p = Vec3::ZERO;
        for t in 1..=3 {
            p = pb.predict(input(t, 1.0), p, step);
        }
        // Server says we were blocked at tick 1.
        let r = pb.reconcile(1, Vec3::new(-5.0, 0.0, 0.0), step);
        assert!(r.corrected);
        // Two unacknowledged inputs (ticks 2 and 3) replayed from the server position.
        assert!((r.position.x - (-5.0 + 0.2)).abs() < 1e-4);
    }

    #[test]
    fn snapshot_interpolation_is_delayed_and_smooth() {
        let reg = DriverRegistry::new();
        let ctx = DriverContext::new();
        let at = |tick, x| NetworkState {
            tick,
            entities: vec![EntityState {
                id: 1,
                position: Vec3::new(x, 0.0, 0.0),
                rotation: Quat::IDENTITY,
                velocity: Vec3::ZERO,
            }],
        };
        let mut buf = SnapshotBuffer::new(8);
        buf.push(at(10, 0.0));
        assert!(buf.sample(10.0, &reg, &ctx).is_none());
        buf.push(at(20, 10.0));
        let mid = buf.sample(15.0, &reg, &ctx).unwrap();
        assert!((mid[0].position.x - 5.0).abs() < 1e-4);
        buf.push(at(20, 99.0)); // duplicate tick ignored
        assert_eq!(buf.sample(15.0, &reg, &ctx).unwrap()[0].position.x, mid[0].position.x);
    }

    #[test]
    fn lag_compensation_rewinds_but_is_bounded() {
        let mut h = PositionHistory::new(100);
        for t in 0..=10u64 {
            h.record(t, Vec3::new(t as f32, 0.0, 0.0));
        }
        // Shooter saw tick 4 while server is at 10: target was at x=4.
        assert_eq!(lag_compensated_position(&h, 4, 10, 20).unwrap().x, 4.0);
        // Claim from tick 0 with a 3-tick rewind limit is clamped to tick 7.
        assert_eq!(lag_compensated_position(&h, 0, 10, 3).unwrap().x, 7.0);
    }

    #[test]
    fn client_server_loop_converges() {
        let mut net = InMemoryNetwork::default();
        let mut server = Server::default();
        server.positions.insert(1, Vec3::ZERO);
        let mut client_pb = PredictionBuffer::new(64);
        let mut client_pos = Vec3::ZERO;
        let mut corrections = 0;
        for t in 1..=20u64 {
            let i = input(t, 1.0);
            client_pb.predict(i.clone(), client_pos, step);
            // The server applies the same input this tick and broadcasts its snapshot.
            let snapshot = server.tick(&[(1, 2, i)], step);
            network_send_system(&mut net, 1, &[2], &snapshot);
            let (states, errs) = network_receive_system(&mut net, 2);
            assert!(errs.is_empty());
            let server_pos = states.last().unwrap().entities[0].position;
            let r = client_pb.reconcile(server.acked[&2], server_pos, step);
            corrections += usize::from(r.corrected);
            client_pos = r.position;
        }
        // Deterministic step on both sides, so prediction never diverges.
        assert_eq!(corrections, 0);
        assert!(client_pos.distance(*server.positions.get(&1).unwrap()) < 1e-3);
        assert!(client_pb.pending_len() <= 1);
    }

    #[test]
    fn interest_filter_respects_radius() {
        let ents = [
            EntityState {
                id: 1,
                position: Vec3::new(1.0, 0.0, 0.0),
                rotation: Quat::IDENTITY,
                velocity: Vec3::ZERO,
            },
            EntityState {
                id: 2,
                position: Vec3::new(100.0, 0.0, 0.0),
                rotation: Quat::IDENTITY,
                velocity: Vec3::ZERO,
            },
        ];
        assert_eq!(interest_filter(Vec3::ZERO, 10.0, &ents), vec![1]);
        assert_eq!(interest_filter(Vec3::ZERO, 0.0, &ents), vec![1, 2]);
    }
}
