//! Offline sandbox (`ClientConfig.offline`): a local match with dummies and loot, no networking.
//! Client events sent with `client_trigger` are triggered locally as `FromClient<E>` by replicon
//! (the client is Disconnected), so the same input path drives both modes; this module plays
//! server for them and triggers `ShotFired` / `HitMarker` / `KillFeed` locally.

use bevy::prelude::*;
use bevy_replicon::prelude::*;
use sotd_shared::{
    combat,
    consts::*,
    map::WorldMap,
    movement::yaw_right,
    protocol::*,
    rng::SplitMix64,
    weapons::WeaponKind,
    zone::ZoneState,
};

use super::sim;
use crate::common::{ClientConfig, LocalPlayer};

const SEED: u64 = 1;
const LOOT_SPAWN_COUNT: usize = 40;
const LOOT_RADIUS: f32 = 60.0;
const DUMMY_RESPAWN_SECS: f32 = 5.0;

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<OfflineState>()
        .add_systems(Startup, spawn_sandbox)
        .add_systems(Update, spawn_loot.run_if(|s: Res<OfflineState>| !s.loot_spawned))
        .add_systems(FixedUpdate, (tick_zone, tick_reload, respawn_dummies, tick_medkit))
        .add_observer(on_fire)
        .add_observer(on_reload)
        .add_observer(on_pickup)
        .add_observer(on_switch)
        .add_observer(on_medkit);
}

#[derive(Resource, Default)]
struct OfflineState {
    zone: Option<ZoneState>,
    loot_spawned: bool,
    /// Seconds left on the local reload.
    reload: Option<f32>,
    medkit_cooldown: f32,
    rng: Option<SplitMix64>,
}

#[derive(Component)]
struct Dummy {
    home: Vec3,
    dead_for: f32,
}

fn entropy_seed() -> u64 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(SEED)
    }
    #[cfg(target_arch = "wasm32")]
    {
        (js_sys::Date::now().to_bits()) ^ SEED
    }
}

fn spawn_sandbox(mut commands: Commands, config: Res<ClientConfig>, mut state: ResMut<OfflineState>) {
    info!("offline sandbox: spawning local match");
    let run_seed = entropy_seed() ^ config.client_id.rotate_left(19);
    let mut rng = SplitMix64::new(run_seed);
    let arenas = sotd_shared::esports::FinalArena::ALL;
    let chosen_arena = arenas[(rng.next_u64() as usize) % arenas.len()];

    commands.spawn(MatchInfo { phase: MatchPhase::InProgress, alive: 4, total: 4, seed: SEED });
    let zone = ZoneState::new_with_target(run_seed, chosen_arena.center());
    let zinfo = zone.info();
    commands.spawn(zone.info());
    state.zone = Some(zone);

    // Adaptive randomized spawn: varied open spot near the chosen safe zone (clear of the river).
    let spawn_candidates = [
        Vec3::new(0.0, 0.0, 30.0),
        Vec3::new(-32.0, 0.0, -18.0),
        Vec3::new(28.0, 0.0, -24.0),
        Vec3::new(-145.0, 0.0, 28.0),
        Vec3::new(32.0, 0.0, -155.0),
        Vec3::new(-35.0, 0.0, 155.0),
        Vec3::new(155.0, 0.0, -35.0),
    ];
    let nearby: Vec<Vec3> = spawn_candidates
        .iter()
        .copied()
        .filter(|p| Vec2::new(p.x, p.z).distance(zinfo.next_center) <= zinfo.next_radius * 0.95)
        .collect();
    let pool = if nearby.is_empty() { &spawn_candidates[..] } else { &nearby[..] };
    let start = pool[(rng.next_u64() as usize) % pool.len()];
    state.rng = Some(rng);
    commands.spawn((
        Player { client_id: config.client_id, name: config.name.clone(), is_bot: false },
        NetTransform { pos: start, grounded: true, ..default() },
        Health(MAX_HP),
        PlayerState::Alive,
        Loadout {
            slots: [Some(WeaponKind::Rifle), Some(WeaponKind::Pistol)],
            mags: [WeaponKind::Rifle.stats().mag, WeaponKind::Pistol.stats().mag],
            active: 0,
            reserve: 90,
            medkits: 2,
            reloading: false,
        },
        Kills(0),
    ));

    let dummies = [
        (start + Vec3::new(4.0, 0.0, -8.0), WeaponKind::Smg),
        (start + Vec3::new(-5.0, 0.0, -9.0), WeaponKind::Shotgun),
        (start + Vec3::new(1.0, 0.0, -15.0), WeaponKind::Sniper),
    ];
    for (i, (pos, weapon)) in dummies.into_iter().enumerate() {
        // Face the local player.
        let to = start - pos;
        let yaw = (-to.x).atan2(-to.z);
        commands.spawn((
            Player { client_id: i as u64 + 1, name: format!("Dummy-{}", i + 1), is_bot: true },
            NetTransform { pos, yaw, grounded: true, ..default() },
            Health(MAX_HP),
            PlayerState::Alive,
            Loadout { slots: [Some(weapon), None], mags: [weapon.stats().mag, 0], reserve: 30, ..default() },
            Kills(0),
            Dummy { home: pos, dead_for: 0.0 },
        ));
    }
}

fn spawn_loot(mut commands: Commands, map: Option<Res<WorldMap>>, mut state: ResMut<OfflineState>) {
    let Some(map) = map else { return };
    let mut rng = SplitMix64::new(SEED ^ 0x1007);
    for _ in 0..LOOT_SPAWN_COUNT {
        let p = map.find_open_spot(&mut rng, |p| p.length() < LOOT_RADIUS);
        let kind = match rng.range_u32(0, 10) {
            0..=4 => {
                let weapon = WeaponKind::ALL[rng.weighted(&WeaponKind::LOOT_WEIGHTS)];
                LootKind::Weapon(weapon, weapon.stats().mag)
            }
            5..=7 => LootKind::Ammo(AMMO_PICKUP),
            _ => LootKind::Medkit,
        };
        commands.spawn(LootItem { kind, pos: Vec3::new(p.x, 0.0, p.y) });
    }
    state.loot_spawned = true;
    info!("offline sandbox: spawned {LOOT_SPAWN_COUNT} loot items");
}

fn tick_zone(mut state: ResMut<OfflineState>, mut zone_info: Query<&mut ZoneInfo>) {
    let Some(zone) = state.zone.as_mut() else { return };
    zone.tick(TICK_DT);
    if let Ok(mut info) = zone_info.single_mut() {
        *info = zone.info();
    }
}

fn respawn_dummies(mut dummies: Query<(&mut Dummy, &mut PlayerState, &mut Health, &mut NetTransform)>, mut info: Query<&mut MatchInfo>) {
    for (mut dummy, mut state, mut health, mut net) in &mut dummies {
        if *state != PlayerState::Dead {
            continue;
        }
        dummy.dead_for += TICK_DT;
        if dummy.dead_for >= DUMMY_RESPAWN_SECS {
            dummy.dead_for = 0.0;
            *state = PlayerState::Alive;
            **health = MAX_HP;
            net.pos = dummy.home;
            if let Ok(mut info) = info.single_mut() {
                info.alive = info.alive.saturating_add(1);
            }
        }
    }
}

fn tick_reload(mut state: ResMut<OfflineState>, mut local: Query<&mut Loadout, With<LocalPlayer>>) {
    let Some(left) = state.reload.as_mut() else { return };
    *left -= TICK_DT;
    if *left > 0.0 {
        return;
    }
    state.reload = None;
    let Ok(mut loadout) = local.single_mut() else { return };
    let slot = loadout.active as usize & 1;
    if let Some(weapon) = loadout.slots[slot] {
        let need = weapon.stats().mag.saturating_sub(loadout.mags[slot]);
        let take = need.min(loadout.reserve);
        loadout.mags[slot] += take;
        loadout.reserve -= take;
    }
    loadout.reloading = false;
}

fn tick_medkit(mut state: ResMut<OfflineState>) {
    state.medkit_cooldown = (state.medkit_cooldown - TICK_DT).max(0.0);
}

fn on_fire(
    trigger: On<FromClient<Fire>>,
    mut commands: Commands,
    config: Res<ClientConfig>,
    map: Option<Res<WorldMap>>,
    mut state: ResMut<OfflineState>,
    mut local: Query<(&NetTransform, &PlayerState, &mut Loadout, &mut Kills), With<LocalPlayer>>,
    mut targets: Query<(Entity, &Player, &NetTransform, &mut PlayerState, &mut Health), Without<LocalPlayer>>,
    mut info: Query<&mut MatchInfo>,
) {
    let Fire { origin, dir } = trigger.message;
    let dir = dir.normalize_or_zero();
    let Ok((net, &shooter_state, mut loadout, mut kills)) = local.single_mut() else { return };
    let slot = loadout.active as usize & 1;
    let Some(weapon) = loadout.slots[slot] else { return };
    if shooter_state != PlayerState::Alive || loadout.reloading || loadout.mags[slot] == 0 || dir == Vec3::ZERO {
        return;
    }
    loadout.mags[slot] -= 1;
    let stats = weapon.stats();
    let map = map.as_deref();

    // Resolve the aim point along the camera ray, then fire from the muzzle toward it.
    let aim_range = stats.range + MAX_FIRE_ORIGIN_DIST;
    let mut aim_dist = sim::raycast_world(map, origin, dir, aim_range).map_or(aim_range, |(d, _)| d);
    for (_, _, t, s, _) in targets.iter() {
        if *s == PlayerState::Alive && let Some((d, _)) = combat::raycast_player(origin, dir, aim_dist, t.pos) {
            aim_dist = d;
        }
    }
    let aim_point = origin + dir * aim_dist;
    let muzzle = net.pos + Vec3::Y * MUZZLE_HEIGHT + yaw_right(net.yaw) * 0.3;
    let base_dir = (aim_point - muzzle).normalize_or(dir);
    let rng = state.rng.get_or_insert_with(|| SplitMix64::new(7));
    let mut hit_any = false;
    let mut headshot_any = false;
    let mut killed_any = false;
    for _ in 0..stats.pellets.max(1) {
        let jitter = rng.in_disk(stats.spread);
        let pellet_dir = (base_dir + yaw_right(net.yaw) * jitter.x + Vec3::Y * jitter.y).normalize_or(base_dir);
        let limit = sim::raycast_world(map, muzzle, pellet_dir, stats.range).map_or(stats.range, |(d, _)| d);
        let alive = targets.iter().filter_map(|(e, _, t, s, _)| (*s == PlayerState::Alive).then_some((e, t.pos)));
        let hits = combat::shot_hits(weapon, muzzle, pellet_dir, limit, alive);
        let end = hits[1].or(hits[0]).map_or(limit, |(_, d, _)| d);
        let point = muzzle + pellet_dir * end;
        commands.trigger(ShotFired { shooter_client_id: config.client_id, weapon, from: muzzle, to: point, hit: hits[0].is_some() });
        for (entity, _, headshot) in hits.into_iter().flatten() {
            let Ok((_, player, _, mut target_state, mut health)) = targets.get_mut(entity) else { continue };
            hit_any = true;
            headshot_any |= headshot;
            **health -= stats.damage * if headshot { HEADSHOT_MULT } else { 1.0 };
            if **health <= 0.0 && *target_state == PlayerState::Alive {
                **health = 0.0;
                *target_state = PlayerState::Dead;
                killed_any = true;
                **kills += 1;
                if let Ok(mut info) = info.single_mut() {
                    info.alive = info.alive.saturating_sub(1);
                }
                commands.trigger(KillFeed { killer: Some(config.name.clone()), victim: player.name.clone(), cause: KillCause::Weapon(weapon), kind: KillFeedKind::Elimination });
            }
        }
    }
    if hit_any {
        commands.trigger(HitMarker { headshot: headshot_any, killed: killed_any });
    }
}

fn on_reload(_: On<FromClient<Reload>>, mut state: ResMut<OfflineState>, mut local: Query<&mut Loadout, With<LocalPlayer>>) {
    let Ok(mut loadout) = local.single_mut() else { return };
    let slot = loadout.active as usize & 1;
    let Some(weapon) = loadout.slots[slot] else { return };
    if loadout.reloading || loadout.reserve == 0 || loadout.mags[slot] >= weapon.stats().mag {
        return;
    }
    loadout.reloading = true;
    state.reload = Some(weapon.stats().reload);
}

fn on_pickup(
    _: On<FromClient<Pickup>>,
    mut commands: Commands,
    mut state: ResMut<OfflineState>,
    mut local: Query<(&NetTransform, &mut Loadout), With<LocalPlayer>>,
    loot: Query<(Entity, &LootItem)>,
) {
    let Ok((net, mut loadout)) = local.single_mut() else { return };
    let Some((entity, item)) = loot
        .iter()
        .map(|(e, l)| (e, l, l.pos.distance(net.pos)))
        .filter(|(_, _, d)| *d <= PICKUP_RANGE)
        .min_by(|a, b| a.2.total_cmp(&b.2))
        .map(|(e, l, _)| (e, *l))
    else {
        return;
    };
    match item.kind {
        LootKind::Weapon(weapon, rounds) => {
            let slot = loadout.slots.iter().position(Option::is_none).unwrap_or(loadout.active as usize & 1);
            if let Some(old) = loadout.slots[slot] {
                commands.spawn(LootItem { kind: LootKind::Weapon(old, loadout.mags[slot]), pos: item.pos });
            }
            loadout.slots[slot] = Some(weapon);
            loadout.mags[slot] = rounds;
            loadout.active = slot as u8;
            loadout.reloading = false;
            state.reload = None;
        }
        LootKind::Ammo(n) => loadout.reserve = loadout.reserve.saturating_add(n),
        LootKind::Medkit => loadout.medkits = loadout.medkits.saturating_add(1),
    }
    commands.entity(entity).despawn();
}

fn on_switch(trigger: On<FromClient<SwitchWeapon>>, mut state: ResMut<OfflineState>, mut local: Query<&mut Loadout, With<LocalPlayer>>) {
    let Ok(mut loadout) = local.single_mut() else { return };
    let slot = trigger.message.0 as usize & 1;
    if loadout.slots[slot].is_some() && loadout.active as usize != slot {
        loadout.active = slot as u8;
        loadout.reloading = false;
        state.reload = None;
    }
}

fn on_medkit(_: On<FromClient<UseMedkit>>, mut state: ResMut<OfflineState>, mut local: Query<(&mut Health, &mut Loadout), With<LocalPlayer>>) {
    let Ok((mut health, mut loadout)) = local.single_mut() else { return };
    if loadout.medkits == 0 || **health >= MAX_HP || state.medkit_cooldown > 0.0 {
        return;
    }
    loadout.medkits -= 1;
    **health = (**health + MEDKIT_HEAL).min(MAX_HP);
    state.medkit_cooldown = MEDKIT_COOLDOWN;
}
