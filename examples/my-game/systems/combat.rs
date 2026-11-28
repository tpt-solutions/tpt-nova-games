//! Combat: contact damage from an enemy.

use tpt_nova_games::character::{damage_apply_system, Damage, DamageKind, Death, Health};

/// Apply contact damage for one new contact. Returns [`Death`] if this hit kills.
pub fn combat_system(player: &mut Health, new_contact: bool, enemy_id: u64) -> Option<Death> {
    if !new_contact {
        return None;
    }
    damage_apply_system(
        player,
        Damage { amount: 5.0, kind: DamageKind::Physical, source: Some(enemy_id) },
        1.0,
    )
}
