use bevy::prelude::*;
use bevy_replicon::prelude::*;
use sotd_shared::{
    combat::{raycast_player, raycast_world},
    map::{Biome, ObstacleKind, WorldMap},
    power::{
        DROPPED_DESPAWN, POWER_PADS, PowerPadState, PowerPadTransition, PowerWeaponKind, spec,
        tick_pad,
    },
    protocol::*,
    weapons::WeaponKind,
};

use crate::{DamageLedger, DamageRecord, Sim, TICK_DT, handle_death};

const ROCKET_SPEED: f32 = 38.0;
const ROCKET_RANGE: f32 = 150.0;
const ROCKET_RADIUS: f32 = 5.0;

#[derive(Component, Clone, Copy)]
pub struct PowerWeaponDrop {
    pub pad_id: u8,
    pub despawn_at: f32,
}

#[derive(Component, Clone, Copy)]
pub struct PowerPickup {
    pub pad_id: u8,
}

#[derive(Component, Clone, Copy)]
struct RocketState {
    shooter: Entity,
    shooter_client_id: u64,
    shooter_squad: Option<u8>,
    traveled: f32,
}

#[derive(Clone, Copy)]
struct PlayerSnapshot {
    entity: Entity,
    squad: Option<u8>,
    state: PlayerState,
    pos: Vec3,
}

pub fn spawn_pads(world: &mut World) {
    for entity in {
        let mut q: QueryState<Entity, Or<(With<PowerPad>, With<PowerProjectile>)>> =
            world.query_filtered();
        q.iter(world).collect::<Vec<_>>()
    } {
        let _ = world.get_entity_mut(entity).map(|entity| entity.despawn());
    }

    let positions = {
        let map = world.resource::<WorldMap>();
        POWER_PADS.map(|pad| pad_position(map, pad.kind))
    };
    for (spec, pos) in POWER_PADS.into_iter().zip(positions) {
        let pos = Vec3::new(pos.x, 0.0, pos.y);
        world.spawn(PowerPad {
            id: spec.kind.pad_id(),
            kind: spec.kind,
            state: PowerPadState::Waiting,
            pos,
            next_spawn_at: spec.first_spawn,
            time_remaining: spec.first_spawn,
        });
        info!(
            "power pad ready: {} at ({:.1}, {:.1})",
            spec.kind.name(),
            pos.x,
            pos.z
        );
    }
}

pub fn tick(world: &mut World, now: f32) {
    update_pads(world, now);
    update_drops(world, now);
    update_rockets(world, now);
}

pub fn begin_cooldown(pad: &mut PowerPad, now: f32) {
    if let Some(respawn) = spec(pad.kind).respawn {
        pad.state = PowerPadState::Cooldown;
        pad.next_spawn_at = now + respawn;
        pad.time_remaining = respawn;
        info!(
            "power pad cooldown started: {} respawns in {respawn:.0}s",
            pad.kind.name()
        );
    } else {
        pad.state = PowerPadState::Exhausted;
        pad.time_remaining = 0.0;
        info!("power pad exhausted for match: {}", pad.kind.name());
    }
}

pub fn mark_drop(commands: &mut Commands, kind: LootKind, pos: Vec3, now: f32) {
    let power_kind = match kind {
        LootKind::Weapon(weapon, _) => weapon.power_kind(),
        _ => None,
    };
    if let Some(power_kind) = power_kind {
        info!(
            "power weapon dropped: {} despawns in {DROPPED_DESPAWN:.0}s",
            power_kind.name()
        );
        commands.spawn((
            LootItem { kind, pos },
            PowerWeaponDrop {
                pad_id: power_kind.pad_id(),
                despawn_at: now + DROPPED_DESPAWN,
            },
        ));
    } else {
        commands.spawn(LootItem { kind, pos });
    }
}

pub fn spawn_drop(world: &mut World, kind: LootKind, pos: Vec3, now: f32) {
    let power_kind = match kind {
        LootKind::Weapon(weapon, _) => weapon.power_kind(),
        _ => None,
    };
    if let Some(power_kind) = power_kind {
        info!(
            "power weapon dropped: {} despawns in {DROPPED_DESPAWN:.0}s",
            power_kind.name()
        );
        world.spawn((
            LootItem { kind, pos },
            PowerWeaponDrop {
                pad_id: power_kind.pad_id(),
                despawn_at: now + DROPPED_DESPAWN,
            },
        ));
    } else {
        world.spawn(LootItem { kind, pos });
    }
}

pub fn heavy_pellet_dir(direction: Vec3, spread: f32, index: usize) -> Vec3 {
    const PATTERN: [(f32, f32); 9] = [
        (0.0, 0.0),
        (1.0, 0.0),
        (-1.0, 0.0),
        (0.0, 1.0),
        (0.0, -1.0),
        (0.707, 0.707),
        (0.707, -0.707),
        (-0.707, 0.707),
        (-0.707, -0.707),
    ];
    let up = if direction.y.abs() < 0.99 {
        Vec3::Y
    } else {
        Vec3::X
    };
    let right = direction.cross(up).normalize_or_zero();
    let vertical = right.cross(direction).normalize_or_zero();
    let (x, y) = PATTERN[index % PATTERN.len()];
    (direction + right * (x * spread) + vertical * (y * spread)).normalize_or_zero()
}

pub fn heavy_damage_scale(distance: f32) -> f32 {
    if distance <= 12.0 {
        1.0
    } else {
        (1.0 - (distance - 12.0) / 18.0 * 0.75).max(0.25)
    }
}

pub fn launch_rocket(
    world: &mut World,
    shooter: Entity,
    shooter_client_id: u64,
    shooter_squad: Option<u8>,
    muzzle: Vec3,
    direction: Vec3,
) {
    let direction = direction.normalize_or_zero();
    if direction == Vec3::ZERO {
        return;
    }
    let velocity = direction * ROCKET_SPEED;
    world.spawn((
        PowerProjectile {
            pos: muzzle,
            velocity,
        },
        RocketState {
            shooter,
            shooter_client_id,
            shooter_squad,
            traveled: 0.0,
        },
    ));
    world.commands().server_trigger(ToClients {
        targets: SendTargets::All,
        message: ShotFired {
            shooter_client_id,
            weapon: WeaponKind::RocketLauncher,
            from: muzzle,
            to: muzzle + direction * 8.0,
            hit: false,
        },
    });
}

fn update_pads(world: &mut World, now: f32) {
    let mut transitions = Vec::new();
    {
        let mut q: QueryState<(Entity, &mut PowerPad)> = world.query();
        for (entity, mut pad) in q.iter_mut(world) {
            let tick = tick_pad(pad.state, pad.next_spawn_at, now);
            pad.state = tick.state;
            pad.time_remaining = tick.time_remaining;
            if tick.transition != PowerPadTransition::None {
                transitions.push((entity, pad.id, pad.kind, tick.transition));
            }
        }
    }
    transitions.sort_by_key(|(_, id, _, _)| *id);
    for (pad_entity, id, kind, transition) in transitions {
        let event = match transition {
            PowerPadTransition::Announced => {
                info!("power spawn announced: {} in 15s", kind.name());
                EsportsEventKind::PowerWeaponAnnounced
            }
            PowerPadTransition::Available => {
                info!("power weapon available: {}", kind.name());
                if let Some(pad) = world.get::<PowerPad>(pad_entity).copied() {
                    world.spawn((
                        LootItem {
                            kind: pad_loot(kind),
                            pos: pad.pos,
                        },
                        PowerPickup { pad_id: id },
                    ));
                }
                EsportsEventKind::PowerWeaponAvailable
            }
            PowerPadTransition::None => continue,
        };
        world.commands().server_trigger(ToClients {
            targets: SendTargets::All,
            message: EsportsEvent {
                kind: event,
                squad: None,
                relay: Some(id),
            },
        });
    }
}

fn update_drops(world: &mut World, now: f32) {
    let expired: Vec<(Entity, PowerWeaponDrop)> = {
        let mut q: QueryState<(Entity, &PowerWeaponDrop)> = world.query();
        q.iter(world)
            .filter(|(_, drop)| drop.despawn_at <= now)
            .map(|(e, drop)| (e, *drop))
            .collect()
    };
    for (entity, drop) in expired {
        let _ = world.get_entity_mut(entity).map(|entity| entity.despawn());
        let pad_kind = {
            let mut q: QueryState<&mut PowerPad> = world.query();
            q.iter_mut(world)
                .find(|pad| pad.id == drop.pad_id)
                .map(|mut pad| {
                    if pad.state == PowerPadState::Available {
                        begin_cooldown(&mut pad, now);
                    }
                    (
                        pad.kind,
                        matches!(
                            pad.state,
                            PowerPadState::Cooldown | PowerPadState::Exhausted
                        ),
                    )
                })
        };
        if let Some((kind, cooling)) = pad_kind {
            if cooling {
                clear_pad_pickups(world, drop.pad_id);
            }
            info!("power weapon drop despawned: {}", kind.name());
        }
    }
}

fn update_rockets(world: &mut World, now: f32) {
    let rockets: Vec<(Entity, PowerProjectile, RocketState)> = {
        let mut q: QueryState<(Entity, &PowerProjectile, &RocketState)> = world.query();
        q.iter(world)
            .map(|(e, projectile, rocket)| (e, *projectile, *rocket))
            .collect()
    };
    if rockets.is_empty() {
        return;
    }
    let players = player_snapshots(world);
    let impacts = {
        let map = world.resource::<WorldMap>();
        let mut updates = Vec::new();
        for (entity, projectile, mut rocket) in rockets {
            let dir = projectile.velocity.normalize_or_zero();
            let step = projectile.velocity.length() * TICK_DT;
            let world_hit = raycast_world(map, projectile.pos, dir, step)
                .map(|hit| hit.dist)
                .unwrap_or(step);
            let mut direct_hit: Option<(Entity, f32)> = None;
            for player in players
                .iter()
                .filter(|player| player.state == PlayerState::Alive)
            {
                if player.entity != rocket.shooter
                    && player.squad.is_some()
                    && player.squad == rocket.shooter_squad
                {
                    continue;
                }
                if let Some((distance, _)) =
                    raycast_player(projectile.pos, dir, world_hit, player.pos)
                    && direct_hit.is_none_or(|(_, nearest)| distance < nearest)
                {
                    direct_hit = Some((player.entity, distance));
                }
            }
            let hit_dist = direct_hit
                .map(|(_, distance)| distance)
                .unwrap_or(world_hit);
            let pos = projectile.pos + dir * hit_dist;
            rocket.traveled += hit_dist;
            let impact =
                direct_hit.is_some() || world_hit < step || rocket.traveled >= ROCKET_RANGE;
            updates.push((
                entity,
                projectile,
                rocket,
                pos,
                impact,
                direct_hit.map(|(entity, _)| entity),
            ));
        }
        updates
    };
    for (entity, projectile, rocket, pos, impact, direct_hit) in impacts {
        if impact {
            explode_rocket(world, entity, rocket, pos, direct_hit, &players, now);
        } else if let Ok(mut entity) = world.get_entity_mut(entity)
            && let Some(mut projectile) = entity.get_mut::<PowerProjectile>()
        {
            projectile.pos = pos;
            if let Some(mut state) = entity.get_mut::<RocketState>() {
                state.traveled = rocket.traveled;
            }
        }
        let _ = projectile;
    }
}

fn explode_rocket(
    world: &mut World,
    rocket_entity: Entity,
    rocket: RocketState,
    pos: Vec3,
    direct_hit: Option<Entity>,
    players: &[PlayerSnapshot],
    now: f32,
) {
    let shooter_name = world
        .get_entity(rocket.shooter)
        .ok()
        .and_then(|entity| entity.get::<Player>().map(|p| p.name.clone()));
    let mut hit_any = false;
    let mut killed = Vec::new();
    let mut affected = players
        .iter()
        .filter(|player| player.state == PlayerState::Alive)
        .filter(|player| {
            player.entity == rocket.shooter
                || rocket.shooter_squad.is_none()
                || player.squad != rocket.shooter_squad
        })
        .filter_map(|player| {
            let distance = player.pos.distance(pos);
            (distance <= ROCKET_RADIUS).then_some((player.entity, distance))
        })
        .collect::<Vec<_>>();
    affected.sort_by_key(|(entity, _)| *entity);

    for (victim, distance) in affected {
        let splash = rocket_splash_damage(distance);
        let damage = splash
            + if direct_hit == Some(victim) {
                130.0
            } else {
                0.0
            };
        if damage <= 0.0 {
            continue;
        }
        hit_any = true;
        let mut effective = 0.0;
        let mut died = false;
        if let Ok(mut entity) = world.get_entity_mut(victim) {
            if let Some(mut shield) = entity.get_mut::<Shield>() {
                let absorbed = shield.0.max(0.0).min(damage);
                shield.0 -= absorbed;
                effective += absorbed;
            }
            let remaining = damage - effective;
            if let Some(mut health) = entity.get_mut::<Health>() {
                let hp_loss = remaining.min(health.0.max(0.0));
                health.0 -= remaining;
                effective += hp_loss;
                died = health.0 <= 0.0;
            }
            if let Some(mut sim) = entity.get_mut::<Sim>() {
                sim.last_damage_at = now;
            }
        }
        if effective > 0.0 && victim != rocket.shooter {
            let attacker_squad = rocket.shooter_squad.unwrap_or(0);
            world.resource_mut::<DamageLedger>().record(
                victim,
                DamageRecord {
                    attacker: rocket.shooter,
                    attacker_client_id: rocket.shooter_client_id,
                    attacker_squad,
                    amount: effective,
                    at: now,
                },
                sotd_shared::esports::DAMAGE_CREDIT_WINDOW,
            );
            if let Ok(mut entity) = world.get_entity_mut(rocket.shooter)
                && let Some(mut score) = entity.get_mut::<PlayerScore>()
            {
                score.damage_dealt += effective;
            }
        }
        if died {
            killed.push(victim);
        }
    }

    let killed_any = !killed.is_empty();
    for victim in killed {
        if victim != rocket.shooter
            && let Ok(mut entity) = world.get_entity_mut(rocket.shooter)
            && let Some(mut kills) = entity.get_mut::<Kills>()
        {
            kills.0 += 1;
        }
        let killer = (victim != rocket.shooter)
            .then(|| {
                shooter_name.clone().map(|name| {
                    (
                        name,
                        WeaponKind::RocketLauncher,
                        rocket.shooter,
                        rocket.shooter_client_id,
                    )
                })
            })
            .flatten();
        handle_death(
            world,
            victim,
            KillCause::Weapon(WeaponKind::RocketLauncher),
            killer,
        );
    }

    if hit_any {
        if let Some(client_entity) = world
            .get_entity(rocket.shooter)
            .ok()
            .and_then(|entity| entity.get::<Sim>().map(|s| s.client_entity))
        {
            world.commands().server_trigger(ToClients {
                targets: SendTargets::Single(ClientId::Client(client_entity)),
                message: HitMarker {
                    headshot: false,
                    killed: killed_any,
                },
            });
        }
    }
    let _ = world
        .get_entity_mut(rocket_entity)
        .map(|entity| entity.despawn());
}

fn rocket_splash_damage(distance: f32) -> f32 {
    70.0 * (1.0 - distance / ROCKET_RADIUS).clamp(0.0, 1.0)
}

fn player_snapshots(world: &mut World) -> Vec<PlayerSnapshot> {
    let mut q: QueryState<(Entity, &PlayerState, &NetTransform, Option<&Squad>)> = world.query();
    let mut players = q
        .iter(world)
        .map(|(entity, state, net, squad)| PlayerSnapshot {
            entity,
            squad: squad.map(|squad| squad.0),
            state: *state,
            pos: net.pos,
        })
        .collect::<Vec<_>>();
    players.sort_by_key(|player| player.entity);
    players
}

fn pad_position(map: &WorldMap, kind: PowerWeaponKind) -> Vec2 {
    let (anchor, radius) = match kind {
        PowerWeaponKind::HeavyShotgun => (
            landmark(map, "Sunken Doric Temple", Vec2::new(-180.0, 40.0)),
            36.0,
        ),
        PowerWeaponKind::RailSniper => (
            landmark(map, "Arctic Radome Array", Vec2::new(40.0, -200.0)),
            45.0,
        ),
        PowerWeaponKind::RocketLauncher => (crater_anchor(map), 32.0),
    };
    open_spot_near(map, anchor, radius)
}

fn pad_loot(kind: PowerWeaponKind) -> LootKind {
    let weapon = match kind {
        PowerWeaponKind::HeavyShotgun => WeaponKind::HeavyShotgun,
        PowerWeaponKind::RailSniper => WeaponKind::RailSniper,
        PowerWeaponKind::RocketLauncher => WeaponKind::RocketLauncher,
    };
    LootKind::Weapon(weapon, weapon.stats().mag)
}

fn clear_pad_pickups(world: &mut World, pad_id: u8) {
    let entities = {
        let mut q: QueryState<(Entity, &PowerPickup)> = world.query();
        q.iter(world)
            .filter(|(_, pickup)| pickup.pad_id == pad_id)
            .map(|(entity, _)| entity)
            .collect::<Vec<_>>()
    };
    for entity in entities {
        let _ = world.get_entity_mut(entity).map(|entity| entity.despawn());
    }
}

fn landmark(map: &WorldMap, name: &str, fallback: Vec2) -> Vec2 {
    map.landmarks
        .iter()
        .find(|landmark| landmark.name == name)
        .map_or(fallback, |landmark| landmark.pos)
}

fn crater_anchor(map: &WorldMap) -> Vec2 {
    let bunker = landmark(map, "Sector-4 Fallout Bunker", Vec2::new(200.0, -50.0));
    let rocks = map
        .obstacles
        .iter()
        .filter(|obstacle| {
            obstacle.kind == ObstacleKind::Rock && obstacle.biome == Biome::Wasteland
        })
        .map(|obstacle| {
            let (min, max) = obstacle.shape.footprint_aabb();
            (min + max) * 0.5
        })
        .collect::<Vec<_>>();
    let mut best: Option<(usize, f32, Vec2)> = None;
    for point in &rocks {
        let group = rocks
            .iter()
            .copied()
            .filter(|rock| rock.distance(*point) <= 20.0)
            .collect::<Vec<_>>();
        if group.len() < 7 {
            continue;
        }
        let center = group.iter().copied().sum::<Vec2>() / group.len() as f32;
        let candidate = (group.len(), center.distance_squared(bunker), center);
        if best.is_none_or(|current| {
            candidate.0 > current.0 || (candidate.0 == current.0 && candidate.1 < current.1)
        }) {
            best = Some(candidate);
        }
    }
    best.map_or(bunker + Vec2::new(28.0, -18.0), |(_, _, center)| center)
}

fn open_spot_near(map: &WorldMap, anchor: Vec2, max_radius: f32) -> Vec2 {
    if map.is_open_spot(anchor, 2.5) {
        return anchor;
    }
    for radius_step in 1..=((max_radius / 2.0).ceil() as usize) {
        let radius = radius_step as f32 * 2.0;
        for spoke in 0..32 {
            let angle = std::f32::consts::TAU * spoke as f32 / 32.0;
            let point = anchor + Vec2::new(angle.cos(), angle.sin()) * radius;
            if map.is_open_spot(point, 2.5) {
                return point;
            }
        }
    }
    anchor
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heavy_shotgun_pattern_is_fixed_and_falloff_has_specified_bounds() {
        let directions = (0..9)
            .map(|index| heavy_pellet_dir(Vec3::Z, 0.085, index))
            .collect::<Vec<_>>();
        assert_eq!(directions[0], Vec3::Z);
        assert_eq!(
            directions,
            (0..9)
                .map(|index| heavy_pellet_dir(Vec3::Z, 0.085, index))
                .collect::<Vec<_>>()
        );
        assert!(
            directions
                .iter()
                .all(|direction| (direction.length() - 1.0).abs() < 1e-6)
        );
        assert_eq!(heavy_damage_scale(12.0), 1.0);
        assert_eq!(heavy_damage_scale(30.0), 0.25);
        assert_eq!(heavy_damage_scale(40.0), 0.25);
    }

    #[test]
    fn rocket_splash_falls_linearly_to_zero_at_five_units() {
        assert_eq!(rocket_splash_damage(0.0), 70.0);
        assert_eq!(rocket_splash_damage(2.5), 35.0);
        assert_eq!(rocket_splash_damage(5.0), 0.0);
        assert_eq!(rocket_splash_damage(6.0), 0.0);
    }
}
