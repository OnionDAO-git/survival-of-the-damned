//! Authoritative shield-first pool damage shared by competitive weapons and PvE.
//! Weapon volleys defer elimination until their pellet ledger is complete.
use super::*;

pub(super) fn impact(world: &mut World, victim: Entity, amount: f32, now: f32) -> (f32, bool) {
    let Ok(mut ent) = world.get_entity_mut(victim) else {
        return (0., false);
    };
    if ent.get::<PlayerState>() != Some(&PlayerState::Alive) {
        return (0., false);
    }
    let absorbed = ent.get_mut::<Shield>().map_or(0., |mut shield| {
        let absorbed = shield.0.max(0.).min(amount);
        shield.0 -= absorbed;
        absorbed
    });
    if let Some(mut sim) = ent.get_mut::<Sim>() {
        sim.last_damage_at = now;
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
    if impact(world, victim, sotd_shared::pressure::BITE_DAMAGE, now).1 {
        handle_death(world, victim, KillCause::Predator, None);
    }
}
