//! Character controller, health and damage, inventory, triggers and quest state.
//!
//! Systems are plain functions over components so they can run inside any scheduler. Each
//! behaviour that is expected to vary by game (movement style, collision response, health rules)
//! has a hot-swappable driver registered in a [`DriverRegistry`].

#![warn(missing_docs)]

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use tpt_nova_games_drivers::{Driver, DriverContext, DriverRegistry};
use tpt_nova_games_math::{Aabb, Vec3};

/// Opaque entity handle used for damage sources and trigger occupants.
pub type EntityId = u64;

#[derive(Clone, Copy, Debug, PartialEq)]
/// The collision shape of a character.
pub enum CharacterShape {
    /// A capsule with rounded ends.
    Capsule {
        /// Radius of the rounded ends and body.
        radius: f32,
        /// Total height, including the caps.
        height: f32,
    },
    /// An axis-aligned box.
    Box {
        /// Half the size along each axis.
        half_extents: Vec3,
    },
}

#[derive(Clone, Debug, PartialEq)]
/// Movement state of a character: position, velocity and tuning.
pub struct CharacterController {
    /// Collision shape.
    pub shape: CharacterShape,
    /// Position in world space.
    pub position: Vec3,
    /// Velocity in world units per second.
    pub velocity: Vec3,
    /// Whether the character is standing on walkable ground.
    pub grounded: bool,
    /// Jumps used since the last landing.
    pub jump_count: u32,
    /// Jumps allowed before landing again.
    pub max_jumps: u32,
    /// Planar speed at full input.
    pub move_speed: f32,
    /// Upward velocity at the start of a jump.
    pub jump_speed: f32,
    /// Multiplier on world gravity.
    pub gravity_scale: f32,
    /// Steepest walkable slope, in degrees.
    pub max_slope_deg: f32,
}

impl CharacterController {
    /// A character at the origin with default tuning.
    pub fn new(shape: CharacterShape) -> Self {
        Self {
            shape,
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            grounded: false,
            jump_count: 0,
            max_jumps: 1,
            move_speed: 5.0,
            jump_speed: 6.0,
            gravity_scale: 1.0,
            max_slope_deg: 45.0,
        }
    }
}

/// Gravity vector shared through the [`DriverContext`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gravity(pub Vec3);

impl Default for Gravity {
    fn default() -> Self {
        Gravity(Vec3::new(0.0, -9.81, 0.0))
    }
}

/// Input for one character step, already resolved from the input layer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MoveInput {
    /// Desired planar direction, each component in [-1, 1].
    pub horizontal: f32,
    /// Planar input on the z axis, in [-1, 1].
    pub vertical: f32,
    /// True on the frame the jump button went down.
    pub jump_pressed: bool,
}

/// Result of a ground probe: height of the surface under the character and its normal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroundHit {
    /// Height of the surface below the probe point.
    pub height: f32,
    /// Surface normal; `Vec3::Y` is flat ground.
    pub normal: Vec3,
}

/// Probe the ground under `position`. Return `None` for no ground in range.
pub trait GroundProbe {
    /// Probe the ground under `position`. `None` means no ground is in range.
    fn probe(&self, position: Vec3) -> Option<GroundHit>;
}

impl<F: Fn(Vec3) -> Option<GroundHit>> GroundProbe for F {
    fn probe(&self, position: Vec3) -> Option<GroundHit> {
        self(position)
    }
}

/// Ground check: marks the controller grounded when it is within `skin` of a walkable surface.
/// Walkable means the surface normal is within `max_slope_deg` of vertical. Landing restores jumps.
pub fn character_ground_check_system(ctrl: &mut CharacterController, probe: &dyn GroundProbe, skin: f32) {
    let walkable_cos = ctrl.max_slope_deg.to_radians().cos();
    ctrl.grounded = false;
    if let Some(hit) = probe.probe(ctrl.position) {
        let gap = ctrl.position.y - hit.height;
        if gap <= skin && ctrl.velocity.y <= 0.0 && hit.normal.y >= walkable_cos {
            ctrl.grounded = true;
            ctrl.position.y = hit.height;
            // Slope handling: strip the into-surface component so the character glides along the slope.
            let n = hit.normal.normalize_or_zero();
            ctrl.velocity = ctrl.velocity - n * ctrl.velocity.dot(n);
            ctrl.jump_count = 0;
        }
    }
}

/// Planar movement: sets horizontal velocity from input. Vertical velocity is untouched.
pub fn character_move_system(ctrl: &mut CharacterController, input: MoveInput) {
    let dir = Vec3::new(input.horizontal, 0.0, input.vertical);
    let len = dir.length();
    let dir = if len > 1.0 { dir * (1.0 / len) } else { dir };
    ctrl.velocity.x = dir.x * ctrl.move_speed;
    ctrl.velocity.z = dir.z * ctrl.move_speed;
}

/// Jump with multi-jump support. Returns `true` if a jump was started.
pub fn character_jump_system(ctrl: &mut CharacterController, jump_pressed: bool) -> bool {
    if jump_pressed && ctrl.jump_count < ctrl.max_jumps {
        ctrl.velocity.y = ctrl.jump_speed;
        ctrl.jump_count += 1;
        ctrl.grounded = false;
        return true;
    }
    false
}

/// Apply gravity and integrate position for one step.
pub fn character_integrate(ctrl: &mut CharacterController, gravity: Gravity, dt: Duration) {
    let dt = dt.as_secs_f32();
    if !ctrl.grounded {
        ctrl.velocity += gravity.0 * (ctrl.gravity_scale * dt);
    }
    ctrl.position += ctrl.velocity * dt;
}

/// Push / pull: add an impulse to the velocity.
pub fn apply_impulse(ctrl: &mut CharacterController, impulse: Vec3) {
    ctrl.velocity += impulse;
    if impulse.y > 0.0 {
        ctrl.grounded = false;
    }
}

/// Collision response for walls and ceilings, hot-swappable.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CollisionResponse {
    /// Fraction of the normal velocity that bounces back, in [0, 1].
    pub restitution: f32,
    /// If true, tangential velocity is preserved so the character slides along the surface.
    pub slide: bool,
}

impl Default for CollisionResponse {
    fn default() -> Self {
        Self { restitution: 0.0, slide: true }
    }
}

/// Resolve a collision with a surface of normal `normal` according to `response`.
pub fn character_collision_response(
    ctrl: &mut CharacterController,
    normal: Vec3,
    response: CollisionResponse,
) {
    let n = normal.normalize_or_zero();
    let vn = ctrl.velocity.dot(n);
    if vn >= 0.0 {
        return; // already separating
    }
    let normal_part = n * vn;
    let tangent = ctrl.velocity - normal_part;
    let bounce = -normal_part * response.restitution;
    ctrl.velocity = if response.slide { tangent + bounce } else { bounce };
}

/// Default platformer style: gravity, jumps, and planar move. Ground check is separate.
pub struct PlatformerDriver;

impl Driver<CharacterController> for PlatformerDriver {
    fn name(&self) -> &'static str {
        "platformer"
    }
    fn update(&self, ctx: &DriverContext, c: &mut CharacterController, dt: Duration) {
        let g = ctx.read::<Gravity>().copied().unwrap_or_default();
        let input = ctx.read::<MoveInput>().copied().unwrap_or_default();
        c.velocity.x = input.horizontal.clamp(-1.0, 1.0) * c.move_speed;
        character_jump_system(c, input.jump_pressed);
        character_integrate(c, g, dt);
    }
}

/// Free-flight FPS style: no gravity, movement follows the camera's forward / right vectors
/// (read from the context as `FlightBasis`).
pub struct FpsFlightDriver;

/// Camera basis used by [`FpsFlightDriver`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlightBasis {
    /// Forward direction, in world space.
    pub forward: Vec3,
    /// Right direction, in world space.
    pub right: Vec3,
}

impl Driver<CharacterController> for FpsFlightDriver {
    fn name(&self) -> &'static str {
        "fps-flight"
    }
    fn update(&self, ctx: &DriverContext, c: &mut CharacterController, dt: Duration) {
        let input = ctx.read::<MoveInput>().copied().unwrap_or_default();
        let basis =
            ctx.read::<FlightBasis>().copied().unwrap_or(FlightBasis { forward: -Vec3::Z, right: Vec3::X });
        let dir = basis.forward * input.vertical + basis.right * input.horizontal;
        c.velocity = dir.normalize_or_zero() * c.move_speed;
        c.position += c.velocity * dt.as_secs_f32();
        c.grounded = false;
    }
}

/// Top-down style: planar movement with no gravity.
pub struct TopDownDriver;

impl Driver<CharacterController> for TopDownDriver {
    fn name(&self) -> &'static str {
        "top-down"
    }
    fn update(&self, ctx: &DriverContext, c: &mut CharacterController, dt: Duration) {
        let input = ctx.read::<MoveInput>().copied().unwrap_or_default();
        character_move_system(c, input);
        c.velocity.y = 0.0;
        c.position += c.velocity * dt.as_secs_f32();
    }
}

/// Run the registered controller driver (platformer, FPS, top-down, ...), or the platformer fallback.
pub fn character_controller_system(
    registry: &DriverRegistry,
    ctx: &DriverContext,
    ctrl: &mut CharacterController,
    dt: Duration,
) {
    registry.run_or(ctx, ctrl, dt, |c, dt| PlatformerDriver.update(&DriverContext::new(), c, dt));
}

// ---------------------------------------------------------------------------
// Health and damage
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
/// The type of damage. Resistances can depend on it.
pub enum DamageKind {
    /// Blunt or sharp damage.
    Physical,
    /// Fire damage.
    Fire,
    /// Cold damage.
    Cold,
    /// Poison damage.
    Poison,
    /// Damage from falling.
    Fall,
}

#[derive(Clone, Copy, Debug, PartialEq)]
/// A damage event.
pub struct Damage {
    /// Raw damage before resistances.
    pub amount: f32,
    /// What kind of damage this is.
    pub kind: DamageKind,
    /// Who dealt the damage, if known.
    pub source: Option<EntityId>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
/// Hit points and regeneration.
pub struct Health {
    /// Hit points left. Zero or less is dead.
    pub current: f32,
    /// Maximum hit points.
    pub max: f32,
    /// Hit points regenerated per second.
    pub regeneration: f32,
    /// Fractional regen accumulated below one whole point.
    regen_carry: f32,
}

/// Emitted by [`damage_apply_system`] when a character's health reaches zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Death {
    /// Entity credited with the kill, if known.
    pub killer: Option<EntityId>,
}

impl Health {
    /// Full health for a character with `max` hit points and no regeneration.
    pub fn new(max: f32) -> Self {
        Self { current: max, max, regeneration: 0.0, regen_carry: 0.0 }
    }
    /// Whether the character is dead.
    pub fn is_dead(&self) -> bool {
        self.current <= 0.0
    }
}

/// Default health rules: regeneration stops at max and never runs once dead.
pub struct DefaultHealthDriver;

impl Driver<Health> for DefaultHealthDriver {
    fn name(&self) -> &'static str {
        "default-health"
    }
    fn update(&self, _ctx: &DriverContext, h: &mut Health, dt: Duration) {
        if h.is_dead() || h.regeneration <= 0.0 {
            return;
        }
        h.regen_carry += h.regeneration * dt.as_secs_f32();
        let whole = h.regen_carry.floor();
        if whole >= 1.0 {
            h.current = (h.current + whole).min(h.max);
            h.regen_carry -= whole;
        }
    }
}

/// Apply regeneration via the registered health driver (or the default). Returns true if alive.
pub fn health_update_system(
    registry: &DriverRegistry,
    ctx: &DriverContext,
    h: &mut Health,
    dt: Duration,
) -> bool {
    registry.run_or(ctx, h, dt, |h, dt| DefaultHealthDriver.update(&DriverContext::new(), h, dt));
    !h.is_dead()
}

/// Apply a damage event. `resistance` scales the amount, e.g. `0.5` halves it.
/// Returns a [`Death`] when this hit takes health to zero.
pub fn damage_apply_system(h: &mut Health, damage: Damage, resistance: f32) -> Option<Death> {
    if h.is_dead() {
        return None;
    }
    let taken = (damage.amount * resistance.max(0.0)).max(0.0);
    h.current = (h.current - taken).max(0.0);
    if h.is_dead() {
        Some(Death { killer: damage.source })
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// Inventory
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
/// A stack of one item kind.
pub struct InventoryItem {
    /// Item identifier.
    pub id: String,
    /// How many are in the stack.
    pub count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// A bag with a fixed number of slots.
pub struct Inventory {
    /// Stacks in slot order.
    pub items: Vec<InventoryItem>,
    /// Number of slots.
    pub max_slots: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// Why an inventory operation failed.
pub enum InventoryError {
    /// No free slot for a new item kind.
    Full,
    /// The slot index is out of range.
    NoSuchSlot,
}

impl Inventory {
    /// An empty inventory with `max_slots` slots.
    pub fn new(max_slots: u32) -> Self {
        Self { items: Vec::new(), max_slots }
    }

    /// Pick up `count` of `id`, stacking onto an existing slot first.
    pub fn pickup(&mut self, id: &str, count: u32) -> Result<(), InventoryError> {
        if let Some(slot) = self.items.iter_mut().find(|i| i.id == id) {
            slot.count += count;
            return Ok(());
        }
        if self.items.len() as u32 >= self.max_slots {
            return Err(InventoryError::Full);
        }
        self.items.push(InventoryItem { id: id.to_string(), count });
        Ok(())
    }

    /// Drop the whole stack at `slot`.
    pub fn drop_slot(&mut self, slot: usize) -> Result<InventoryItem, InventoryError> {
        if slot >= self.items.len() {
            return Err(InventoryError::NoSuchSlot);
        }
        Ok(self.items.remove(slot))
    }
}

// ---------------------------------------------------------------------------
// Triggers
// ---------------------------------------------------------------------------

/// Volume that reports entities entering and leaving. Physics-free: the caller supplies positions.
#[derive(Clone, Debug, Default)]
pub struct Trigger {
    /// Volume, or `None` for a trigger that never fires.
    pub bounds: Option<Aabb>,
    occupants: BTreeSet<EntityId>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
/// Entities that entered or left a trigger in one update.
pub struct TriggerEvents {
    /// Entities that entered during this update.
    pub entered: Vec<EntityId>,
    /// Entities that left during this update.
    pub exited: Vec<EntityId>,
}

impl Trigger {
    /// A trigger covering `bounds`.
    pub fn new(bounds: Aabb) -> Self {
        Self { bounds: Some(bounds), occupants: BTreeSet::new() }
    }

    /// Update occupancy from `(entity, position)` pairs and report transitions.
    pub fn update<'a>(&mut self, positions: impl IntoIterator<Item = (EntityId, &'a Vec3)>) -> TriggerEvents {
        let mut now = BTreeSet::new();
        if let Some(b) = self.bounds {
            for (e, p) in positions {
                if b.contains(*p) {
                    now.insert(e);
                }
            }
        }
        let entered = now.difference(&self.occupants).copied().collect();
        let exited = self.occupants.difference(&now).copied().collect();
        self.occupants = now;
        TriggerEvents { entered, exited }
    }

    /// Entities currently inside the trigger.
    pub fn occupants(&self) -> impl Iterator<Item = EntityId> + '_ {
        self.occupants.iter().copied()
    }
}

// ---------------------------------------------------------------------------
// Quest state
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Progress through a quest.
pub enum QuestStage {
    /// Underway, at this step number.
    Active(u32),
    /// Finished.
    Completed,
}

/// Per-character quest progress.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QuestState {
    quests: BTreeMap<String, QuestStage>,
}

impl QuestState {
    /// Begin `quest` at step 0, unless it is already known.
    pub fn start(&mut self, quest: &str) {
        self.quests.entry(quest.to_string()).or_insert(QuestStage::Active(0));
    }

    /// Advance an active quest by one stage. Returns the new stage, or `None` if not active.
    pub fn advance(&mut self, quest: &str) -> Option<QuestStage> {
        match self.quests.get_mut(quest)? {
            QuestStage::Active(n) => {
                *n += 1;
                Some(QuestStage::Active(*n))
            }
            QuestStage::Completed => None,
        }
    }

    /// Mark `quest` as completed.
    pub fn complete(&mut self, quest: &str) {
        self.quests.insert(quest.to_string(), QuestStage::Completed);
    }

    /// The current stage of `quest`, if it is known.
    pub fn stage(&self, quest: &str) -> Option<QuestStage> {
        self.quests.get(quest).copied()
    }
}

/// Surface properties read from the context by [`SurfaceCollisionDriver`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceMaterial {
    /// Fraction of the bounce kept, in [0, 1].
    pub restitution: f32,
    /// Whether the character keeps moving along the surface.
    pub slide: bool,
}

/// Collision response that follows the surface hit: a [`SurfaceMaterial`] in the context overrides
/// the configured restitution and slide flag.
pub struct SurfaceCollisionDriver;

impl Driver<CollisionResponse> for SurfaceCollisionDriver {
    fn name(&self) -> &'static str {
        "surface"
    }
    fn update(&self, ctx: &DriverContext, response: &mut CollisionResponse, _dt: Duration) {
        if let Some(m) = ctx.read::<SurfaceMaterial>() {
            response.restitution = m.restitution.clamp(0.0, 1.0);
            response.slide = m.slide;
        }
    }
}

/// Resolve a collision through the registered collision driver, then apply the response.
pub fn character_collide_system(
    registry: &DriverRegistry,
    ctx: &DriverContext,
    ctrl: &mut CharacterController,
    response: &mut CollisionResponse,
    normal: Vec3,
) {
    registry.run(ctx, response, Duration::ZERO);
    character_collision_response(ctrl, normal, *response);
}

/// Installs the character's default drivers: platformer movement, health and surface collision.
pub struct CharacterPlugin;

impl tpt_nova_games_drivers::Plugin for CharacterPlugin {
    fn name(&self) -> &'static str {
        "character"
    }
    fn build(&self, registry: &mut DriverRegistry) -> Result<(), tpt_nova_games_drivers::DriverError> {
        registry.register::<CharacterController>(PlatformerDriver)?;
        registry.register::<Health>(DefaultHealthDriver)?;
        registry.register::<CollisionResponse>(SurfaceCollisionDriver)
    }
}

#[cfg(test)]
mod plugin_tests {
    use super::*;
    use tpt_nova_games_drivers::Plugin;

    fn capsule() -> CharacterController {
        CharacterController::new(CharacterShape::Capsule { radius: 0.5, height: 1.8 })
    }

    #[test]
    fn surface_material_overrides_bounce() {
        let mut reg = DriverRegistry::new();
        CharacterPlugin.build(&mut reg).unwrap();
        let mut ctx = DriverContext::new();
        ctx.insert(SurfaceMaterial { restitution: 1.0, slide: false });
        let mut c = capsule();
        c.velocity = Vec3::new(0.0, -4.0, 0.0);
        let mut resp = CollisionResponse::default();
        character_collide_system(&reg, &ctx, &mut c, &mut resp, Vec3::Y);
        assert!((c.velocity.y - 4.0).abs() < 1e-5);
    }

    #[test]
    fn slope_glide_keeps_motion_along_surface() {
        struct Ramp;
        impl GroundProbe for Ramp {
            fn probe(&self, _p: Vec3) -> Option<GroundHit> {
                Some(GroundHit { height: 0.0, normal: Vec3::new(0.5, 0.866_025, 0.0) })
            }
        }
        let mut c = capsule();
        c.velocity = Vec3::new(1.0, -1.0, 0.0);
        character_ground_check_system(&mut c, &Ramp, 0.1);
        assert!(c.grounded);
        let n = Vec3::new(0.5, 0.866_025, 0.0);
        assert!(c.velocity.dot(n).abs() < 1e-4, "no motion into the surface");
        assert!(c.velocity.x > 1.0, "gliding keeps horizontal speed");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Flat(f32);
    impl GroundProbe for Flat {
        fn probe(&self, _p: Vec3) -> Option<GroundHit> {
            Some(GroundHit { height: self.0, normal: Vec3::Y })
        }
    }

    #[test]
    fn falls_lands_and_resets_jumps() {
        let mut c = CharacterController::new(CharacterShape::Capsule { radius: 0.5, height: 1.8 });
        c.position = Vec3::new(0.0, 3.0, 0.0);
        c.max_jumps = 2;
        let ctx = DriverContext::new();
        let reg = DriverRegistry::new();
        let _ = (&ctx, &reg);
        for _ in 0..300 {
            character_ground_check_system(&mut c, &Flat(0.0), 0.05);
            if c.grounded {
                break;
            }
            character_integrate(&mut c, Gravity::default(), Duration::from_millis(16));
        }
        assert!(c.grounded);
        assert!(c.position.y.abs() < 1e-4);
        assert_eq!(c.jump_count, 0);
    }

    #[test]
    fn multi_jump_counts_and_stops_at_max() {
        let mut c = CharacterController::new(CharacterShape::Box { half_extents: Vec3::new(0.5, 0.5, 0.5) });
        c.max_jumps = 2;
        assert!(character_jump_system(&mut c, true));
        assert!(character_jump_system(&mut c, true));
        assert!(!character_jump_system(&mut c, true));
        assert_eq!(c.jump_count, 2);
    }

    #[test]
    fn steep_slope_is_not_grounded() {
        struct Steep;
        impl GroundProbe for Steep {
            fn probe(&self, _p: Vec3) -> Option<GroundHit> {
                Some(GroundHit { height: 0.0, normal: Vec3::new(1.0, 0.1, 0.0).normalize_or_zero() })
            }
        }
        let mut c = CharacterController::new(CharacterShape::Capsule { radius: 0.5, height: 1.8 });
        character_ground_check_system(&mut c, &Steep, 0.1);
        assert!(!c.grounded);
    }

    #[test]
    fn collision_slides_and_bounces() {
        let mut c = CharacterController::new(CharacterShape::Capsule { radius: 0.5, height: 1.8 });
        c.velocity = Vec3::new(3.0, -4.0, 0.0);
        character_collision_response(&mut c, Vec3::Y, CollisionResponse { restitution: 0.5, slide: true });
        assert!((c.velocity.x - 3.0).abs() < 1e-5);
        assert!((c.velocity.y - 2.0).abs() < 1e-5);
    }

    #[test]
    fn platformer_driver_is_hot_swapped_for_fps() {
        let mut reg = DriverRegistry::new();
        reg.register::<CharacterController>(PlatformerDriver).unwrap();
        let mut ctx = DriverContext::new();
        ctx.insert(MoveInput { horizontal: 1.0, vertical: 0.0, jump_pressed: false });
        let mut c = CharacterController::new(CharacterShape::Capsule { radius: 0.5, height: 1.8 });
        character_controller_system(&reg, &ctx, &mut c, Duration::from_millis(100));
        assert!((c.velocity.x - c.move_speed).abs() < 1e-5);

        assert_eq!(reg.swap::<CharacterController>(FpsFlightDriver).unwrap(), "platformer");
        ctx.insert(FlightBasis { forward: -Vec3::Z, right: Vec3::X });
        ctx.insert(MoveInput { horizontal: 0.0, vertical: 1.0, jump_pressed: false });
        character_controller_system(&reg, &ctx, &mut c, Duration::from_millis(100));
        assert!((c.velocity.z + c.move_speed).abs() < 1e-5);
        assert!(c.velocity.y.abs() < 1e-6, "flight has no gravity");
    }

    #[test]
    fn damage_death_and_regen_stop_at_zero() {
        let mut h = Health::new(10.0);
        assert!(damage_apply_system(
            &mut h,
            Damage { amount: 4.0, kind: DamageKind::Physical, source: None },
            1.0
        )
        .is_none());
        assert_eq!(h.current, 6.0);
        let death = damage_apply_system(
            &mut h,
            Damage { amount: 50.0, kind: DamageKind::Fire, source: Some(9) },
            1.0,
        );
        assert_eq!(death, Some(Death { killer: Some(9) }));
        assert!(h.is_dead());
        let reg = DriverRegistry::new();
        h.regeneration = 5.0;
        assert!(!health_update_system(&reg, &DriverContext::new(), &mut h, Duration::from_secs(10)));
    }

    #[test]
    fn regen_accumulates_fractions_and_caps_at_max() {
        let mut h = Health { current: 9.0, max: 10.0, regeneration: 2.0, regen_carry: 0.0 };
        let reg = DriverRegistry::new();
        for _ in 0..10 {
            health_update_system(&reg, &DriverContext::new(), &mut h, Duration::from_millis(100));
        }
        assert_eq!(h.current, 10.0);
    }

    #[test]
    fn inventory_stacks_then_fills() {
        let mut inv = Inventory::new(2);
        inv.pickup("potion", 1).unwrap();
        inv.pickup("potion", 2).unwrap();
        inv.pickup("key", 1).unwrap();
        assert_eq!(inv.pickup("gem", 1), Err(InventoryError::Full));
        assert_eq!(inv.items[0].count, 3);
        assert_eq!(inv.drop_slot(0).unwrap().id, "potion");
        assert_eq!(inv.drop_slot(5), Err(InventoryError::NoSuchSlot));
    }

    #[test]
    fn trigger_reports_enter_and_exit() {
        let mut t = Trigger::new(Aabb::from_center_half_extents(Vec3::ZERO, Vec3::new(1.0, 1.0, 1.0)));
        let inside = Vec3::ZERO;
        let outside = Vec3::new(5.0, 0.0, 0.0);
        let ev = t.update([(1, &inside), (2, &outside)]);
        assert_eq!(ev.entered, vec![1]);
        let ev = t.update([(1, &outside)]);
        assert_eq!(ev.exited, vec![1]);
    }

    #[test]
    fn quest_lifecycle() {
        let mut q = QuestState::default();
        q.start("rescue");
        assert_eq!(q.advance("rescue"), Some(QuestStage::Active(1)));
        q.complete("rescue");
        assert_eq!(q.advance("rescue"), None);
        assert_eq!(q.stage("rescue"), Some(QuestStage::Completed));
    }
}
