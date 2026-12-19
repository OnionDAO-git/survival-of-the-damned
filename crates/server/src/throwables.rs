//! Server-authoritative throwables: Frag, Flashbang, and directional Molotov fire-wall
//! ballistics, distance-scaled radial AoE / fire DPS, and match-long grenade resupply
//! for both human players and bots.

use super::*;
use sotd_shared::{movement::yaw_forward, throwables::*};

/// Downward gravitational acceleration (m/s^2) for flying grenades.
const GRENADE_GRAVITY: f32 = -18.0;
/// Base linear throw speed (m/s) along the player's aim ray.
const THROW_SPEED: f32 = 20.0;
/// Additional upward arc boost (m/s) so level throws carry cleanly over cover.
const THROW_UP_BOOST: f32 = 4.2;
/// Forward clearance from eye height when spawning a thrown grenade.
const THROW_HAND_OFFSET: f32 = 0.55;
/// Small collision clearance radius used for surface bounce sweeps.
const GRENADE_RADIUS: f32 = 0.14;
/// Minimum seconds between consecutive throws per player.
const THROW_COOLDOWN: f32 = 0.5;

/// Vertical restitution and tangential friction for floor bounces.
const FLOOR_RESTITUTION: f32 = 0.42;
const FLOOR_FRICTION: f32 = 0.72;
const GROUND_SLIDE_FRICTION: f32 = 0.88;
const MIN_BOUNCE_SPEED: f32 = 0.8;

/// Restitution and tangential retention for obstacle / wall bounces.
const WALL_RESTITUTION: f32 = 0.52;
const WALL_TANGENT_FRICTION: f32 = 0.85;

/// Directional Molotov fire-wall layout along `throw_dir`.
const MOLOTOV_PATCH_SPACING: f32 = 2.4;
const MOLOTOV_PATCH_RADIUS: f32 = 2.6;
const FIRE_MAX_HEIGHT: f32 = 2.2;

/// Gentle periodic resupply cadence (seconds) and low-stock refill targets.
const GRENADE_RESUPPLY_INTERVAL: f32 = 35.0;
const FRAG_RESUPPLY_TARGET: u8 = 3;
const FLASHBANG_RESUPPLY_TARGET: u8 = 2;
const MOLOTOV_RESUPPLY_TARGET: u8 = 2;

/// Server-only per-player throw anti-spam deadline (`SimClock::now`).
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct ThrowCooldown(f32);

/// Server-only per-player periodic resupply deadline (`SimClock::now`).
#[derive(Component, Clone, Copy, Debug)]
struct GrenadeResupply {
    next_at: f32,
}

/// Server-only snapshot of `Kills::0` used to award grenade scavenge resupplies on kills.
#[derive(Component, Clone, Copy, Debug)]
struct SeenKills(u16);

/// Server-only thrower metadata preserved on `ActiveGrenade` and spawned `FirePatch`
/// entities so friendly-fire protection and attribution remain valid even if the thrower
/// dies or disconnects before detonation or fire expiry.
#[derive(Component, Clone, Debug)]
struct ThrowableOwner {
    entity: Entity,
    client_id: u64,
    client_entity: Entity,
    squad: Option<u8>,
    name: String,
}

#[derive(Clone)]
struct ResolvedOwner {
    entity: Option<Entity>,
    client_id: u64,
    client_entity: Option<Entity>,
    squad: Option<u8>,
    name: Option<String>,
}

#[derive(Clone, Copy)]
struct AliveTarget {
    entity: Entity,
    client_id: u64,
    squad: Option<u8>,
    pos: Vec3,
}

/// Observer handling client-initiated grenade throws (`FromClient<ThrowGrenade>`) for both
/// human players and bots.
pub(crate) fn on_throw_grenade(
    trigger: On<FromClient<ThrowGrenade>>,
    mut commands: Commands,
    clock: Res<SimClock>,
    map: Option<Res<WorldMap>>,
    match_info: Query<&MatchInfo>,
    mut players: Query<(
        Entity,
        &Sim,
        &Player,
        &NetTransform,
        &PlayerState,
        Option<&Squad>,
        Option<&mut GrenadeStock>,
        Option<&mut ThrowCooldown>,
    )>,
) {
    let ClientId::Client(client_entity) = trigger.client_id else {
        return;
    };
    if match_info
        .iter()
        .next()
        .is_some_and(|info| !matches!(info.phase, MatchPhase::InProgress))
    {
        return;
    }

    let msg = trigger.message;
    if !msg.origin.is_finite() || !msg.dir.is_finite() || msg.dir.length_squared() < 0.01 {
        return;
    }
    let Some(dir_n) = msg.dir.try_normalize() else {
        return;
    };

    for (entity, sim, player, net, state, squad, stock, cooldown) in &mut players {
        if sim.client_entity != client_entity {
            continue;
        }
        if *state != PlayerState::Alive {
            return;
        }
        if cooldown.as_ref().is_some_and(|cd| clock.now < cd.0) {
            return;
        }
        if msg.origin.distance(net.pos) > MAX_FIRE_ORIGIN_DIST {
            return;
        }

        match stock {
            Some(mut stock) => {
                if !stock.consume(msg.kind) {
                    return;
                }
                stock.selected = msg.kind;
                if stock.count(msg.kind) == 0 {
                    if let Some(next) = ThrowableKind::ALL.into_iter().find(|&k| stock.count(k) > 0) {
                        stock.selected = next;
                    }
                }
            }
            None => {
                let mut default_stock = GrenadeStock::default();
                if !default_stock.consume(msg.kind) {
                    return;
                }
                default_stock.selected = msg.kind;
                if default_stock.count(msg.kind) == 0 {
                    if let Some(next) = ThrowableKind::ALL.into_iter().find(|&k| default_stock.count(k) > 0) {
                        default_stock.selected = next;
                    }
                }
                commands.entity(entity).insert(default_stock);
            }
        }

        let stats = msg.kind.stats();
        let eye = net.pos + Vec3::Y * EYE_HEIGHT;
        let spawn_offset = map
            .as_deref()
            .and_then(|m| raycast_world(m, eye, dir_n, THROW_HAND_OFFSET + GRENADE_RADIUS))
            .map_or(THROW_HAND_OFFSET, |hit| {
                (hit.dist - GRENADE_RADIUS).clamp(0.0, THROW_HAND_OFFSET)
            });
        let raw_pos = eye + dir_n * spawn_offset;
        let bound = MAP_HALF - 0.5;
        let spawn_pos = Vec3::new(
            raw_pos.x.clamp(-bound, bound),
            raw_pos.y.max(GRENADE_RADIUS),
            raw_pos.z.clamp(-bound, bound),
        );

        let vel = dir_n * THROW_SPEED + Vec3::Y * THROW_UP_BOOST;
        let throw_dir = Vec2::new(dir_n.x, dir_n.z)
            .try_normalize()
            .unwrap_or_else(|| {
                let fwd = yaw_forward(net.yaw);
                Vec2::new(fwd.x, fwd.z).try_normalize().unwrap_or(Vec2::NEG_Y)
            });

        commands.spawn((
            ActiveGrenade {
                kind: msg.kind,
                pos: spawn_pos,
                vel,
                throw_dir,
                fuse: stats.fuse,
            },
            ThrowableOwner {
                entity,
                client_id: player.client_id,
                client_entity: sim.client_entity,
                squad: squad.map(|s| s.0),
                name: player.name.clone(),
            },
        ));

        let next_throw_at = clock.now + THROW_COOLDOWN;
        if let Some(mut cd) = cooldown {
            cd.0 = next_throw_at;
        } else {
            commands.entity(entity).insert(ThrowCooldown(next_throw_at));
        }
        commands.entity(entity).remove::<utility::Cloaked>();
        return;
    }
}

/// Despawns all active throwables and fire patches and resets server-only timers.
/// Also restores stale `GrenadeStock` components back to default when returning to Lobby/Drafting.
pub(crate) fn clear_throwables(world: &mut World) {
    let transient: Vec<Entity> = {
        let mut q: QueryState<Entity, Or<(With<ActiveGrenade>, With<FirePatch>)>> =
            world.query_filtered();
        q.iter(world).collect()
    };
    for entity in transient {
        if let Ok(ent) = world.get_entity_mut(entity) {
            ent.despawn();
        }
    }

    let markers: Vec<Entity> = {
        let mut q: QueryState<
            Entity,
            Or<(With<ThrowCooldown>, With<GrenadeResupply>, With<SeenKills>)>,
        > = world.query_filtered();
        q.iter(world).collect()
    };
    for entity in markers {
        if let Ok(mut ent) = world.get_entity_mut(entity) {
            ent.remove::<(ThrowCooldown, GrenadeResupply, SeenKills)>();
        }
    }

    let in_reset_phase = world
        .query::<&MatchInfo>()
        .iter(world)
        .next()
        .is_some_and(|info| matches!(info.phase, MatchPhase::Lobby { .. } | MatchPhase::Drafting));
    if in_reset_phase {
        let stale: Vec<Entity> = {
            let mut q: QueryState<(Entity, &GrenadeStock)> = world.query();
            q.iter(world)
                .filter(|(_, stock)| **stock != GrenadeStock::default())
                .map(|(e, _)| e)
                .collect()
        };
        for entity in stale {
            if let Some(mut stock) = world.get_mut::<GrenadeStock>(entity) {
                *stock = GrenadeStock::default();
            }
        }
    }
}

/// Fixed-tick simulation for active grenades, directional Molotov fire patches,
/// radial AoE damage, and periodic/combat grenade resupply.
pub(crate) fn tick_throwables(world: &mut World) {
    if world
        .query::<&MatchInfo>()
        .iter(world)
        .next()
        .is_some_and(|info| !matches!(info.phase, MatchPhase::InProgress))
    {
        clear_throwables(world);
        return;
    }

    ensure_grenade_stocks(world);
    tick_fire_patches(world);
    tick_active_grenades(world);
    tick_resupply(world);
}

fn ensure_grenade_stocks(world: &mut World) {
    let missing: Vec<Entity> = {
        let mut q: QueryState<(Entity, &PlayerState), (With<Player>, Without<GrenadeStock>)> =
            world.query_filtered();
        q.iter(world)
            .filter(|(_, state)| matches!(**state, PlayerState::Dropping | PlayerState::Alive))
            .map(|(e, _)| e)
            .collect()
    };
    for entity in missing {
        if let Ok(mut ent) = world.get_entity_mut(entity) {
            ent.insert(GrenadeStock::default());
        }
    }
}

fn alive_targets(world: &mut World) -> Vec<AliveTarget> {
    let mut q: QueryState<(Entity, &Player, &NetTransform, &PlayerState, Option<&Squad>)> =
        world.query();
    let mut out: Vec<AliveTarget> = q
        .iter(world)
        .filter(|(_, _, _, state, _)| **state == PlayerState::Alive)
        .map(|(entity, player, net, _, squad)| AliveTarget {
            entity,
            client_id: player.client_id,
            squad: squad.map(|s| s.0),
            pos: net.pos,
        })
        .collect();
    out.sort_by_key(|t| t.client_id);
    out
}

fn tick_fire_patches(world: &mut World) {
    let patches: Vec<(Entity, FirePatch, Option<ThrowableOwner>)> = {
        let mut q: QueryState<(Entity, &FirePatch, Option<&ThrowableOwner>)> = world.query();
        q.iter(world)
            .map(|(e, patch, owner)| (e, *patch, owner.cloned()))
            .collect()
    };
    if patches.is_empty() {
        return;
    }

    let targets = alive_targets(world);
    for (entity, mut patch, stored_owner) in patches {
        if patch.remaining > 0.0 && patch.dps > 0.0 && patch.radius > 0.0 {
            let owner = resolve_owner(world, stored_owner.as_ref());
            for target in &targets {
                if is_friendly_fire(&owner, target.entity, target.client_id, target.squad) {
                    continue;
                }
                if (target.pos.y - patch.pos.y).abs() > FIRE_MAX_HEIGHT {
                    continue;
                }
                let dist = target.pos.xz().distance(patch.pos.xz());
                if dist >= patch.radius {
                    continue;
                }
                let dmg = aoe_damage(patch.dps, dist, patch.radius) * TICK_DT;
                if dmg > 0.0 {
                    apply_aoe_hit(world, &owner, target.entity, target.client_id, dmg, false);
                }
            }
        }

        patch.remaining -= TICK_DT;
        if patch.remaining <= 0.0 {
            if let Ok(ent) = world.get_entity_mut(entity) {
                ent.despawn();
            }
        } else if let Some(mut live) = world.get_mut::<FirePatch>(entity) {
            live.remaining = patch.remaining;
        }
    }
}

fn tick_active_grenades(world: &mut World) {
    let mut grenades: Vec<(Entity, ActiveGrenade, Option<ThrowableOwner>)> = {
        let mut q: QueryState<(Entity, &ActiveGrenade, Option<&ThrowableOwner>)> = world.query();
        q.iter(world)
            .map(|(e, g, owner)| (e, *g, owner.cloned()))
            .collect()
    };
    if grenades.is_empty() {
        return;
    }

    {
        let map = world.get_resource::<WorldMap>();
        for (_, grenade, _) in &mut grenades {
            step_grenade(map, grenade, TICK_DT);
        }
    }

    let mut detonated = Vec::new();
    for (entity, grenade, owner) in grenades {
        if grenade.fuse <= 0.0 {
            if let Ok(ent) = world.get_entity_mut(entity) {
                ent.despawn();
            }
            detonated.push((grenade, owner));
        } else if let Some(mut live) = world.get_mut::<ActiveGrenade>(entity) {
            *live = grenade;
        }
    }

    for (grenade, stored_owner) in detonated {
        detonate_grenade(world, grenade, stored_owner);
    }
}

fn step_grenade(map: Option<&WorldMap>, g: &mut ActiveGrenade, dt: f32) {
    g.vel.y += GRENADE_GRAVITY * dt;

    let delta = g.vel * dt;
    let dist = delta.length();
    if dist > 1e-5 {
        let dir = delta / dist;
        if let Some(m) = map
            && let Some(hit) = raycast_world(m, g.pos, dir, dist + GRENADE_RADIUS)
        {
            let safe_dist = (hit.dist - GRENADE_RADIUS).max(0.0);
            let safe_pos = g.pos + dir * safe_dist;
            let normal = estimate_hit_normal(m, safe_pos, hit.point, dir, g.vel);

            if normal.y > 0.7 {
                g.pos = safe_pos;
                if hit.point.y <= 0.02 {
                    g.pos.y = g.pos.y.max(GRENADE_RADIUS);
                }
                let vn = g.vel.dot(normal);
                if vn < 0.0 {
                    if vn.abs() < MIN_BOUNCE_SPEED {
                        g.vel -= normal * vn;
                        g.vel.x *= GROUND_SLIDE_FRICTION;
                        g.vel.z *= GROUND_SLIDE_FRICTION;
                    } else {
                        let v_normal = normal * vn;
                        let v_tangent = g.vel - v_normal;
                        g.vel = v_tangent * FLOOR_FRICTION - v_normal * FLOOR_RESTITUTION;
                    }
                }
            } else {
                g.pos = safe_pos + normal * 0.02;
                let vn = g.vel.dot(normal);
                if vn < 0.0 {
                    let v_normal = normal * vn;
                    let v_tangent = g.vel - v_normal;
                    g.vel = v_tangent * WALL_TANGENT_FRICTION - v_normal * WALL_RESTITUTION;
                }
            }
        } else {
            g.pos += delta;
        }
    }

    // Floor safety clamp (handles ground rolling and worlds without a WorldMap resource).
    if g.pos.y <= GRENADE_RADIUS {
        g.pos.y = GRENADE_RADIUS;
        if g.vel.y < 0.0 {
            if g.vel.y.abs() < MIN_BOUNCE_SPEED {
                g.vel.y = 0.0;
                g.vel.x *= GROUND_SLIDE_FRICTION;
                g.vel.z *= GROUND_SLIDE_FRICTION;
            } else {
                g.vel.y = -g.vel.y * FLOOR_RESTITUTION;
                g.vel.x *= FLOOR_FRICTION;
                g.vel.z *= FLOOR_FRICTION;
            }
        } else if g.vel.y == 0.0 {
            g.vel.x *= GROUND_SLIDE_FRICTION;
            g.vel.z *= GROUND_SLIDE_FRICTION;
        }
    }

    // Arena horizontal boundary clamp.
    let bound = MAP_HALF - 0.5;
    if g.pos.x.abs() > bound {
        g.pos.x = g.pos.x.clamp(-bound, bound);
        g.vel.x = -g.vel.x * WALL_RESTITUTION;
    }
    if g.pos.z.abs() > bound {
        g.pos.z = g.pos.z.clamp(-bound, bound);
        g.vel.z = -g.vel.z * WALL_RESTITUTION;
    }

    g.fuse -= dt;
}

fn estimate_hit_normal(
    map: &WorldMap,
    safe_pos: Vec3,
    hit_point: Vec3,
    ray_dir: Vec3,
    vel: Vec3,
) -> Vec3 {
    if hit_point.y <= 0.02 && vel.y < 0.0 {
        return Vec3::Y;
    }
    if hit_point.x.abs() >= MAP_HALF - 0.05 {
        return Vec3::new(-hit_point.x.signum(), 0.0, 0.0);
    }
    if hit_point.z.abs() >= MAP_HALF - 0.05 {
        return Vec3::new(0.0, 0.0, -hit_point.z.signum());
    }

    let probe = GRENADE_RADIUS * 2.5 + 0.1;
    let hx = (vel.x.abs() >= 1e-4)
        .then(|| raycast_world(map, safe_pos, Vec3::X * vel.x.signum(), probe).map(|h| h.dist))
        .flatten();
    // Ignore the ground plane when probing Y for an elevated obstacle impact.
    let hy = (vel.y.abs() >= 1e-4)
        .then(|| {
            raycast_world(map, safe_pos, Vec3::Y * vel.y.signum(), probe)
                .filter(|h| h.point.y > 0.02)
                .map(|h| h.dist)
        })
        .flatten();
    let hz = (vel.z.abs() >= 1e-4)
        .then(|| raycast_world(map, safe_pos, Vec3::Z * vel.z.signum(), probe).map(|h| h.dist))
        .flatten();

    let hits = [
        hx.map(|d| (d, Vec3::new(-vel.x.signum(), 0.0, 0.0))),
        hy.map(|d| (d, Vec3::new(0.0, -vel.y.signum(), 0.0))),
        hz.map(|d| (d, Vec3::new(0.0, 0.0, -vel.z.signum()))),
    ];
    if let Some((min_d, min_n)) = hits
        .into_iter()
        .flatten()
        .min_by(|a, b| a.0.total_cmp(&b.0))
    {
        let mut blended = Vec3::ZERO;
        for (d, n) in hits.into_iter().flatten() {
            if d <= min_d + 0.08 {
                blended += n;
            }
        }
        return blended.try_normalize().unwrap_or(min_n);
    }

    (-ray_dir).try_normalize().unwrap_or(Vec3::Y)
}

fn detonate_grenade(
    world: &mut World,
    grenade: ActiveGrenade,
    stored_owner: Option<ThrowableOwner>,
) {
    let stats = grenade.kind.stats();
    sight::send_detonation(world, GrenadeDetonated {
        kind: grenade.kind,
        pos: grenade.pos,
        radius: stats.radius,
        throw_dir: grenade.throw_dir,
    });

    let owner = resolve_owner(world, stored_owner.as_ref());
    replay::event(world, || {
        serde_json::json!({
            "type": "grenade_detonate",
            "kind": grenade.kind,
            "owner": owner.client_id.to_string(),
            "pos": [grenade.pos.x, grenade.pos.y, grenade.pos.z],
            "radius": stats.radius,
        })
    });

    let targets = alive_targets(world);
    for target in targets {
        if is_friendly_fire(&owner, target.entity, target.client_id, target.squad) {
            continue;
        }
        // Measure distance to the victim's vertical body segment so ground-level
        // detonations at a player's feet register exact 0.0m center hits while
        // still respecting vertical separation.
        let closest_y = grenade
            .pos
            .y
            .clamp(target.pos.y, target.pos.y + PLAYER_HEIGHT);
        let closest_pt = Vec3::new(target.pos.x, closest_y, target.pos.z);
        let dist = grenade.pos.distance(closest_pt);
        if dist >= stats.radius {
            continue;
        }

        if grenade.kind == ThrowableKind::Flashbang
            && aoe_falloff(dist, stats.radius) > 0.0
            && let Ok(mut ent) = world.get_entity_mut(target.entity)
        {
            ent.remove::<utility::Cloaked>();
        }

        let dmg = aoe_damage(stats.base_damage, dist, stats.radius);
        if dmg > 0.0 {
            apply_aoe_hit(world, &owner, target.entity, target.client_id, dmg, true);
        }
    }

    if grenade.kind == ThrowableKind::Molotov {
        spawn_molotov_fire_wall(world, grenade, stored_owner);
    }
}

fn spawn_molotov_fire_wall(
    world: &mut World,
    grenade: ActiveGrenade,
    owner: Option<ThrowableOwner>,
) {
    let stats = ThrowableKind::Molotov.stats();
    let dir = grenade.throw_dir.try_normalize().unwrap_or(Vec2::NEG_Y);
    let limit = MAP_HALF - 1.0;
    let center_xz = Vec2::new(
        grenade.pos.x.clamp(-limit, limit),
        grenade.pos.z.clamp(-limit, limit),
    );
    let half_span = (MOLOTOV_WALL_PATCHES as f32 - 1.0) * 0.5;

    let patch_positions: Vec<Vec3> = {
        let map = world.get_resource::<WorldMap>();
        let origin = Vec3::new(center_xz.x, 0.5, center_xz.y);
        (0..MOLOTOV_WALL_PATCHES)
            .map(|idx| {
                let offset = (idx as f32 - half_span) * MOLOTOV_PATCH_SPACING;
                let mut xz = center_xz + dir * offset;
                if offset.abs() > 1e-4
                    && let Some(map) = map
                {
                    let step_dir = Vec3::new(dir.x, 0.0, dir.y) * offset.signum();
                    if let Some(hit) = raycast_world(map, origin, step_dir, offset.abs()) {
                        let clamped = (hit.dist - 0.35).max(0.0);
                        xz = center_xz + dir * (offset.signum() * clamped);
                    }
                }
                Vec3::new(xz.x.clamp(-limit, limit), 0.0, xz.y.clamp(-limit, limit))
            })
            .collect()
    };

    for pos in patch_positions {
        let patch = FirePatch {
            pos,
            radius: MOLOTOV_PATCH_RADIUS,
            remaining: stats.fire_duration,
            dps: stats.fire_dps,
        };
        if let Some(owner) = owner.clone() {
            world.spawn((patch, owner));
        } else {
            world.spawn(patch);
        }
    }
}

fn resolve_owner(
    world: &mut World,
    stored: Option<&ThrowableOwner>,
) -> ResolvedOwner {
    if let Some(o) = stored {
        let alive_entity = world.get_entity(o.entity).ok().map(|_| o.entity);
        return ResolvedOwner {
            entity: alive_entity,
            client_id: o.client_id,
            client_entity: alive_entity.map(|_| o.client_entity),
            squad: o.squad,
            name: Some(o.name.clone()),
        };
    }

    // All authoritative spawns carry ThrowableOwner. Ownerless test/debug
    // projectiles have no attribution; never recover identity from wire data.
    ResolvedOwner {
        entity: None,
        client_id: 0,
        client_entity: None,
        squad: None,
        name: None,
    }
}

fn is_friendly_fire(
    owner: &ResolvedOwner,
    victim_entity: Entity,
    victim_client_id: u64,
    victim_squad: Option<u8>,
) -> bool {
    let is_self = owner.entity == Some(victim_entity) || owner.client_id == victim_client_id;
    if is_self {
        return false;
    }
    owner.squad.is_some() && owner.squad == victim_squad
}

fn apply_aoe_hit(
    world: &mut World,
    owner: &ResolvedOwner,
    victim: Entity,
    victim_client_id: u64,
    amount: f32,
    send_hit_marker: bool,
) -> bool {
    if !amount.is_finite() || amount <= 0.0 {
        return false;
    }
    if world.get::<PlayerState>(victim) != Some(&PlayerState::Alive) {
        return false;
    }

    let esports_mode = world
        .get_resource::<ServerCfg>()
        .is_some_and(|cfg| cfg.mode.esports());
    let now = world.get_resource::<SimClock>().map_or(0.0, |c| c.now);
    let is_self = owner.entity == Some(victim) || owner.client_id == victim_client_id;

    let (effective, lethal) = if esports_mode {
        damage::impact(world, victim, amount, now)
    } else {
        let mut effective = 0.0;
        let mut lethal = false;
        if let Ok(mut ent) = world.get_entity_mut(victim) {
            if let Some(mut sim) = ent.get_mut::<Sim>() {
                sim.last_damage_at = now;
                sim.damage_serial = sim.damage_serial.wrapping_add(1);
            }
            if let Some(mut health) = ent.get_mut::<Health>() {
                effective = amount.min(health.0.max(0.0));
                health.0 -= amount;
                if health.0 <= 0.0 {
                    lethal = true;
                }
            }
        }
        (effective, lethal)
    };

    if effective <= 0.0 && !lethal {
        return false;
    }

    if esports_mode && effective > 0.0 {
        replay::damage(world, owner.client_id, owner.squad, victim, effective);
        if !is_self {
            if let Some(owner_entity) = owner.entity
                && world.contains_resource::<pressure::Pressure>()
            {
                pressure::pvp(world, owner_entity, victim, effective);
            }
            if let Some(mut ledger) = world.get_resource_mut::<DamageLedger>() {
                ledger.record(
                    victim,
                    DamageRecord {
                        attacker_client_id: owner.client_id,
                        attacker_squad: owner.squad.unwrap_or(0),
                        amount: effective,
                        at: now,
                    },
                    esports::DAMAGE_CREDIT_WINDOW,
                );
            }
            if let Some(owner_entity) = owner.entity
                && let Ok(mut ent) = world.get_entity_mut(owner_entity)
                && let Some(mut score) = ent.get_mut::<PlayerScore>()
            {
                score.damage_dealt += effective;
            }
        }
    }

    let mut eliminated = false;
    if lethal {
        let weapon_tag = WeaponKind::RocketLauncher;
        let credit_killer = (!is_self)
            .then(|| {
                let owner_entity = owner.entity?;
                let name = owner.name.clone()?;
                Some((name, weapon_tag, owner_entity, owner.client_id))
            })
            .flatten();
        eliminated = down_or_eliminate(world, victim, KillCause::Weapon(weapon_tag), credit_killer);
        if eliminated
            && !is_self
            && let Some(owner_entity) = owner.entity
            && let Ok(mut ent) = world.get_entity_mut(owner_entity)
            && let Some(mut kills) = ent.get_mut::<Kills>()
        {
            kills.0 = kills.0.saturating_add(1);
        }
    }

    if (send_hit_marker || eliminated)
        && !is_self
        && let Some(client_entity) = owner.client_entity
    {
        world.commands().server_trigger(ToClients {
            targets: SendTargets::Single(ClientId::Client(client_entity)),
            message: HitMarker {
                headshot: false,
                killed: eliminated,
            },
        });
    }

    true
}

fn tick_resupply(world: &mut World) {
    let now = world.get_resource::<SimClock>().map_or(0.0, |c| c.now);

    // Attach resupply timer to newly alive players (humans and bots alike).
    let init_timers: Vec<Entity> = {
        let mut q: QueryState<(Entity, &PlayerState), (With<Player>, Without<GrenadeResupply>)> =
            world.query_filtered();
        q.iter(world)
            .filter(|(_, state)| **state == PlayerState::Alive)
            .map(|(e, _)| e)
            .collect()
    };
    for entity in init_timers {
        if let Ok(mut ent) = world.get_entity_mut(entity) {
            ent.insert(GrenadeResupply {
                next_at: now + GRENADE_RESUPPLY_INTERVAL,
            });
        }
    }

    // Track kill counts so eliminations automatically scavenge grenade pickups.
    let init_kills: Vec<(Entity, u16)> = {
        let mut q: QueryState<(Entity, &PlayerState, &Kills), (With<Player>, Without<SeenKills>)> =
            world.query_filtered();
        q.iter(world)
            .filter(|(_, state, _)| **state == PlayerState::Alive)
            .map(|(e, _, kills)| (e, kills.0))
            .collect()
    };
    for (entity, kills) in init_kills {
        if let Ok(mut ent) = world.get_entity_mut(entity) {
            ent.insert(SeenKills(kills));
        }
    }

    let scavenge: Vec<(Entity, u16)> = {
        let mut q: QueryState<(Entity, &PlayerState, &Kills, &SeenKills)> = world.query();
        q.iter(world)
            .filter(|(_, state, kills, seen)| **state == PlayerState::Alive && kills.0 > seen.0)
            .map(|(e, _, kills, seen)| (e, kills.0 - seen.0))
            .collect()
    };
    for (entity, gained) in scavenge {
        if let Ok(mut ent) = world.get_entity_mut(entity) {
            let current = ent.get::<Kills>().map_or(0, |k| k.0);
            if let Some(mut seen) = ent.get_mut::<SeenKills>() {
                seen.0 = current;
            }
            if let Some(mut stock) = ent.get_mut::<GrenadeStock>() {
                let bonus = gained.min(u8::MAX as u16) as u8;
                stock.add(ThrowableKind::Frag, bonus);
                stock.add(ThrowableKind::Flashbang, bonus);
                stock.add(ThrowableKind::Molotov, bonus);
            }
        }
    }

    // Gentle periodic resupply (+1 of each low throwable every 35s).
    let due: Vec<(Entity, bool)> = {
        let mut q: QueryState<(Entity, &PlayerState, &GrenadeStock, &GrenadeResupply)> =
            world.query();
        q.iter(world)
            .filter(|(_, state, _, timer)| **state == PlayerState::Alive && now >= timer.next_at)
            .map(|(e, _, stock, _)| {
                let needs = stock.frag < FRAG_RESUPPLY_TARGET
                    || stock.flashbang < FLASHBANG_RESUPPLY_TARGET
                    || stock.molotov < MOLOTOV_RESUPPLY_TARGET;
                (e, needs)
            })
            .collect()
    };
    for (entity, needs) in due {
        if let Ok(mut ent) = world.get_entity_mut(entity) {
            if let Some(mut timer) = ent.get_mut::<GrenadeResupply>() {
                timer.next_at = now + GRENADE_RESUPPLY_INTERVAL;
            }
            if needs
                && let Some(mut stock) = ent.get_mut::<GrenadeStock>()
            {
                if stock.frag < FRAG_RESUPPLY_TARGET {
                    stock.add(ThrowableKind::Frag, 1);
                }
                if stock.flashbang < FLASHBANG_RESUPPLY_TARGET {
                    stock.add(ThrowableKind::Flashbang, 1);
                }
                if stock.molotov < MOLOTOV_RESUPPLY_TARGET {
                    stock.add(ThrowableKind::Molotov, 1);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sotd_shared::map::{Biome, Obstacle, ObstacleKind, Shape};

    #[derive(Resource, Default)]
    struct DetonationsSeen(Vec<GrenadeDetonated>);

    fn test_app(mode: GameMode, obstacles: Vec<Obstacle>) -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::state::app::StatesPlugin,
            RepliconPlugins,
            ProtocolPlugin,
        ))
        .init_resource::<DetonationsSeen>()
        .add_observer(
            |ev: On<GrenadeDetonated>, mut seen: ResMut<DetonationsSeen>| {
                seen.0.push(*ev.event());
            },
        )
        .add_observer(on_throw_grenade)
        .insert_resource(ServerCfg {
            port: 0,
            min_players: 2,
            lobby_countdown: 0.0,
            zone_speed: 1.0,
            relay_unlock_at: 120.0,
            seed: 9,
            mode,
            private: false,
        })
        .insert_resource(WorldMap::from_obstacles(9, obstacles, vec![]))
        .init_resource::<SimClock>()
        .init_resource::<EsportsRuntime>()
        .init_resource::<DamageLedger>()
        .init_resource::<pressure::Pressure>();
        app.finish();
        app.cleanup();
        app.world_mut().spawn(MatchInfo {
            phase: MatchPhase::InProgress,
            alive: 4,
            total: 4,
            seed: 9,
        });
        app
    }

    fn spawn_player(
        world: &mut World,
        id: u64,
        is_bot: bool,
        squad: Option<u8>,
        pos: Vec3,
    ) -> Entity {
        let client = world.spawn_empty().id();
        let mut ent = world.spawn((
            Player {
                client_id: id,
                name: format!("p-{id}"),
                is_bot,
            },
            Sim {
                joined: true,
                join_index: Some(id as usize),
                in_match: true,
                ..Sim::pending(client)
            },
            NetTransform {
                pos,
                grounded: true,
                ..default()
            },
            Health(MAX_HP),
            PlayerState::Alive,
            Loadout::default(),
            Kills(0),
            GrenadeStock::default(),
        ));
        if let Some(sq) = squad {
            ent.insert((
                Squad(sq),
                Shield(ESPORTS_MAX_SHIELD),
                PlayerScore::default(),
            ));
        }
        ent.id()
    }

    fn trigger_throw(world: &mut World, actor: Entity, kind: ThrowableKind, dir: Vec3) {
        let client = world.get::<Sim>(actor).unwrap().client_entity;
        let origin = world.get::<NetTransform>(actor).unwrap().pos + Vec3::Y * EYE_HEIGHT;
        world.trigger(FromClient {
            client_id: ClientId::Client(client),
            message: ThrowGrenade { kind, origin, dir },
        });
        world.flush();
    }

    #[test]
    fn throw_observer_supports_humans_and_bots_and_validates_state_and_stock() {
        let mut app = test_app(GameMode::Classic, vec![]);
        let w = app.world_mut();
        let human = spawn_player(w, 1, false, None, Vec3::ZERO);
        let bot = spawn_player(w, 2, true, None, Vec3::X * 10.0);
        let downed = spawn_player(w, 3, false, None, Vec3::Z * 10.0);
        w.entity_mut(downed).insert(PlayerState::Downed);

        trigger_throw(w, human, ThrowableKind::Frag, Vec3::new(1.0, 0.2, 0.0));
        trigger_throw(w, bot, ThrowableKind::Molotov, Vec3::new(0.0, 0.0, -1.0));
        trigger_throw(w, downed, ThrowableKind::Flashbang, Vec3::X);

        assert_eq!(w.get::<GrenadeStock>(human).unwrap().frag, 2);
        assert_eq!(w.get::<GrenadeStock>(bot).unwrap().molotov, 1);
        assert_eq!(w.get::<GrenadeStock>(downed).unwrap().flashbang, 2);

        let grenades: Vec<_> = w.query::<(&ActiveGrenade, &ThrowableOwner)>().iter(w)
            .map(|(g, owner)| (*g, owner.client_id)).collect();
        assert_eq!(grenades.len(), 2);
        let (frag, _) = grenades.iter().find(|(_, id)| *id == 1).unwrap();
        assert_eq!(frag.kind, ThrowableKind::Frag);
        assert!((frag.throw_dir - Vec2::X).length() < 1e-4);
        assert!(frag.vel.y > 0.0);

        let (molly, _) = grenades.iter().find(|(_, id)| *id == 2).unwrap();
        assert_eq!(molly.kind, ThrowableKind::Molotov);
        assert!((molly.throw_dir - Vec2::NEG_Y).length() < 1e-4);
    }

    #[test]
    fn active_grenade_bounces_off_obstacles_and_floor_under_gravity() {
        let wall = Obstacle {
            shape: Shape::Box {
                center: Vec3::new(5.0, 3.0, 0.0),
                half: Vec3::new(0.5, 3.0, 4.0),
            },
            kind: ObstacleKind::Wall,
            biome: Biome::Loop,
        };
        let mut app = test_app(GameMode::Classic, vec![wall]);
        let w = app.world_mut();
        let thrower = spawn_player(w, 1, false, None, Vec3::ZERO);

        trigger_throw(w, thrower, ThrowableKind::Frag, Vec3::X);
        let mut bounced_wall = false;
        let mut stayed_above_floor = true;
        for _ in 0..30 {
            w.resource_mut::<SimClock>().now += TICK_DT;
            tick_throwables(w);
            if let Some(g) = w.query::<&ActiveGrenade>().iter(w).next() {
                if g.vel.x < 0.0 {
                    bounced_wall = true;
                }
                if g.pos.y < GRENADE_RADIUS - 1e-3 {
                    stayed_above_floor = false;
                }
            }
        }
        assert!(bounced_wall, "grenade should reflect off obstacle wall");
        assert!(stayed_above_floor, "grenade should stay above floor");
    }

    #[test]
    fn detonation_applies_distance_scaled_aoe_with_friendly_fire_protection() {
        let mut app = test_app(GameMode::Esports, vec![]);
        {
            let w = app.world_mut();
            let thrower = spawn_player(w, 1, false, Some(0), Vec3::new(-30.0, 0.0, 0.0));
            let mate = spawn_player(w, 2, true, Some(0), Vec3::new(0.0, 0.0, 0.0));
            let close_enemy = spawn_player(w, 3, true, Some(1), Vec3::new(0.0, 0.0, 0.0));
            let mid_enemy = spawn_player(w, 4, true, Some(1), Vec3::new(4.25, 0.0, 0.0));
            let far_enemy = spawn_player(w, 5, true, Some(1), Vec3::new(20.0, 0.0, 0.0));

            let thrower_client = w.get::<Sim>(thrower).unwrap().client_entity;
            w.spawn((
                ActiveGrenade {
                    kind: ThrowableKind::Frag,
                    pos: Vec3::new(0.0, GRENADE_RADIUS, 0.0),
                    vel: Vec3::ZERO,
                    throw_dir: Vec2::X,
                    fuse: TICK_DT * 0.5,
                },
                ThrowableOwner {
                    entity: thrower,
                    client_id: 1,
                    client_entity: thrower_client,
                    squad: Some(0),
                    name: "p-1".into(),
                },
            ));

            tick_throwables(w);
            w.flush();

            // Friendly squadmate takes zero damage.
            assert_eq!(w.get::<Shield>(mate).unwrap().0, ESPORTS_MAX_SHIELD);
            assert_eq!(w.get::<Health>(mate).unwrap().0, MAX_HP);

            // Center enemy takes full 85 damage: 50 shield + 35 HP -> 65 HP left.
            assert_eq!(w.get::<Shield>(close_enemy).unwrap().0, 0.0);
            assert!((w.get::<Health>(close_enemy).unwrap().0 - 65.0).abs() < 1e-3);

            // Mid-radius enemy (dist = 4.25 = r/2) takes strictly less than center, > 0.
            let expected_mid = aoe_damage(FRAG_STATS.base_damage, 4.25, FRAG_STATS.radius);
            let mid_taken = (ESPORTS_MAX_SHIELD - w.get::<Shield>(mid_enemy).unwrap().0)
                + (MAX_HP - w.get::<Health>(mid_enemy).unwrap().0);
            assert!((mid_taken - expected_mid).abs() < 1e-3);
            assert!(mid_taken < 85.0 && mid_taken > 15.0);

            // Enemy outside radius takes zero damage.
            assert_eq!(w.get::<Shield>(far_enemy).unwrap().0, ESPORTS_MAX_SHIELD);
            assert_eq!(w.get::<Health>(far_enemy).unwrap().0, MAX_HP);

            // Score & damage ledger recorded for thrower.
            assert!(
                (w.get::<PlayerScore>(thrower).unwrap().damage_dealt - (85.0 + expected_mid)).abs()
                    < 1e-2
            );
        }

        app.update();
        app.update();
        let seen = &app.world().resource::<DetonationsSeen>().0;
        assert!(seen.is_empty(), "esports FX are sent to authorized clients, not broadcast locally");
    }

    #[test]
    fn flashbang_breaks_cloak_and_standard_frag_eliminates_low_hp_target() {
        let mut app = test_app(GameMode::Classic, vec![]);
        let w = app.world_mut();
        let thrower = spawn_player(w, 1, false, None, Vec3::new(-30.0, 0.0, 0.0));
        let target = spawn_player(w, 2, true, None, Vec3::ZERO);
        w.entity_mut(target).insert(utility::Cloaked(10.0));
        let owner = ThrowableOwner {
            entity: thrower,
            client_id: 1,
            client_entity: w.get::<Sim>(thrower).unwrap().client_entity,
            squad: None,
            name: "p-1".into(),
        };

        // Flashbang detonates nearby: breaks cloak and deals 10 concussion damage.
        w.spawn((ActiveGrenade {
            kind: ThrowableKind::Flashbang,
            pos: Vec3::new(0.0, GRENADE_RADIUS, 0.0),
            vel: Vec3::ZERO,
            throw_dir: Vec2::X,
            fuse: TICK_DT * 0.5,
        }, owner.clone()));
        tick_throwables(w);
        assert!(w.get::<utility::Cloaked>(target).is_none());
        assert!((w.get::<Health>(target).unwrap().0 - (MAX_HP - FLASHBANG_STATS.base_damage)).abs() < 1e-3);

        // Low-HP target eliminated by Frag in standard mode credits killer's Kills.
        w.get_mut::<Health>(target).unwrap().0 = 50.0;
        w.spawn((ActiveGrenade {
            kind: ThrowableKind::Frag,
            pos: Vec3::new(0.0, GRENADE_RADIUS, 0.0),
            vel: Vec3::ZERO,
            throw_dir: Vec2::X,
            fuse: TICK_DT * 0.5,
        }, owner));
        tick_throwables(w);
        assert_eq!(w.get::<PlayerState>(target), Some(&PlayerState::Dead));
        assert_eq!(w.get::<Kills>(thrower).unwrap().0, 1);
    }

    #[test]
    fn molotov_spawns_five_directional_fire_patches_dealing_scaled_radial_dps() {
        let mut app = test_app(GameMode::Classic, vec![]);
        let w = app.world_mut();
        let thrower = spawn_player(w, 1, false, None, Vec3::new(-40.0, 0.0, 0.0));
        let center_victim = spawn_player(w, 2, true, None, Vec3::new(4.8, 0.0, 0.0));
        let edge_victim = spawn_player(w, 3, true, None, Vec3::new(4.8, 0.0, 2.0));
        let outside_victim = spawn_player(w, 4, true, None, Vec3::new(4.8, 0.0, 10.0));

        let thrower_client = w.get::<Sim>(thrower).unwrap().client_entity;
        w.spawn((
            ActiveGrenade {
                kind: ThrowableKind::Molotov,
                pos: Vec3::new(0.0, GRENADE_RADIUS, 0.0),
                vel: Vec3::ZERO,
                throw_dir: Vec2::X,
                fuse: TICK_DT * 0.5,
            },
            ThrowableOwner {
                entity: thrower,
                client_id: 1,
                client_entity: thrower_client,
                squad: None,
                name: "p-1".into(),
            },
        ));

        // Detonation tick spawns 5 patches laid out along +X spaced 2.4m apart.
        tick_throwables(w);
        let mut patches: Vec<FirePatch> = w.query::<&FirePatch>().iter(w).copied().collect();
        assert_eq!(patches.len(), MOLOTOV_WALL_PATCHES);
        patches.sort_by(|a, b| a.pos.x.total_cmp(&b.pos.x));
        for pair in patches.windows(2) {
            assert!((pair[1].pos.x - pair[0].pos.x - MOLOTOV_PATCH_SPACING).abs() < 1e-4);
            assert!(pair[0].pos.y.abs() < 1e-4);
            assert!(pair[0].pos.z.abs() < 1e-4);
        }

        // Reset victim HPs so we cleanly measure pure radial FirePatch DPS over 1 second.
        for e in [center_victim, edge_victim, outside_victim] {
            w.get_mut::<Health>(e).unwrap().0 = MAX_HP;
        }
        for _ in 0..30 {
            w.resource_mut::<SimClock>().now += TICK_DT;
            tick_throwables(w);
        }
        let center_dmg = MAX_HP - w.get::<Health>(center_victim).unwrap().0;
        let edge_dmg = MAX_HP - w.get::<Health>(edge_victim).unwrap().0;
        let outside_dmg = MAX_HP - w.get::<Health>(outside_victim).unwrap().0;

        assert!(center_dmg > edge_dmg, "center of fire patch must deal more DPS than edge");
        assert!(edge_dmg > 0.0, "edge inside fire patch radius must still take burn DPS");
        assert_eq!(outside_dmg, 0.0, "player outside fire patches must take zero DPS");

        // Advance past fire_duration so all patches expire cleanly.
        for _ in 0..160 {
            w.resource_mut::<SimClock>().now += TICK_DT;
            tick_throwables(w);
        }
        assert_eq!(w.query::<&FirePatch>().iter(w).count(), 0);
    }

    #[test]
    fn resupply_refills_low_stock_periodically_and_scavenges_on_kills() {
        let mut app = test_app(GameMode::Classic, vec![]);
        let w = app.world_mut();
        let bot = spawn_player(w, 7, true, None, Vec3::ZERO);
        *w.get_mut::<GrenadeStock>(bot).unwrap() = GrenadeStock {
            frag: 1,
            flashbang: 0,
            molotov: 2,
            selected: ThrowableKind::Frag,
        };

        // Initialize timer at t = 0.
        tick_throwables(w);
        assert_eq!(w.get::<GrenadeStock>(bot).unwrap().frag, 1);

        // Advance 35s -> +1 Frag (1->2), +1 Flashbang (0->1), Molotov stays at target 2.
        w.resource_mut::<SimClock>().now = GRENADE_RESUPPLY_INTERVAL;
        tick_throwables(w);
        let stock = *w.get::<GrenadeStock>(bot).unwrap();
        assert_eq!((stock.frag, stock.flashbang, stock.molotov), (2, 1, 2));

        // Recording a kill scavenges +1 of each throwable (capped at MAX_GRENADE_STACK).
        w.get_mut::<Kills>(bot).unwrap().0 = 1;
        tick_throwables(w);
        let stock = *w.get::<GrenadeStock>(bot).unwrap();
        assert_eq!((stock.frag, stock.flashbang, stock.molotov), (3, 2, 3));
        assert!(stock.frag <= MAX_GRENADE_STACK);
    }
}
