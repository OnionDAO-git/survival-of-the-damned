//! Authoritative shield-first pool damage shared by competitive weapons and PvE.
//! Weapon volleys defer elimination until their pellet ledger is complete.
use super::*;

pub(super) fn impact(world: &mut World, victim: Entity, amount: f32, now: f32) -> (f32, bool) {
    impact_with_shield(world, victim, amount, now, false)
}

/// Burn uses the same alive/downed pools and interruption serial, but bypasses shields.
pub(super) fn impact_with_shield(world: &mut World, victim: Entity, amount: f32, now: f32, bypass_shield: bool) -> (f32, bool) {
    let Ok(mut ent) = world.get_entity_mut(victim) else {
        return (0., false);
    };
    let state = ent.get::<PlayerState>().copied();
    if state == Some(PlayerState::Downed) {
        // Downed players have no shield/health pool: damage bleeds their downed pool instead.
        let Some(mut downed) = ent.get_mut::<Downed>() else {
            return (0., false);
        };
        let result = sotd_shared::downed::damage_downed_pool(downed.hp, amount);
        downed.hp = result.remaining_hp;
        if result.applied > 0.
            && let Some(mut sim) = ent.get_mut::<Sim>()
        {
            sim.last_damage_at = now;
            sim.damage_serial = sim.damage_serial.wrapping_add(1);
        }
        return (result.applied, result.eliminated);
    }
    if state != Some(PlayerState::Alive) {
        return (0., false);
    }
    let absorbed = if bypass_shield { 0. } else { ent.get_mut::<Shield>().map_or(0., |mut shield| {
        let absorbed = shield.0.max(0.).min(amount);
        shield.0 -= absorbed;
        absorbed
    }) };
    if let Some(mut sim) = ent.get_mut::<Sim>() {
        sim.last_damage_at = now;
        sim.damage_serial = sim.damage_serial.wrapping_add(1);
    }
    let Some(mut health) = ent.get_mut::<Health>() else {
        return (absorbed, false);
    };
    let remaining = amount - absorbed;
    let effective = remaining.min(health.0.max(0.));
    health.0 -= remaining;
    (absorbed + effective, health.0 <= 0.)
}

/// Environmental hits never create a PvP ledger entry or an eliminator.
pub(super) fn predator_attack(world: &mut World, victim: Entity) {
    let now = world.resource::<SimClock>().now;
    let (amount, lethal) = impact(world, victim, sotd_shared::pressure::BITE_DAMAGE, now);
    if amount > 0. { replay::predator_hit(world, victim, amount); }
    if lethal {
        // Predator damage must not bypass the squad lifecycle: an alive victim with living
        // squadmates is downed first, exactly like weapon or zone damage.
        down_or_eliminate(world, victim, KillCause::Predator, None);
    }
}
