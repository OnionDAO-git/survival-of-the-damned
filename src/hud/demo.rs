//! Dev tooling: `SOTD_HUD_DEMO=1` spawns fake replicated state (MatchInfo, ZoneInfo, a local
//! Player) and fires sample KillFeed/HitMarker events so every HUD element can be inspected
//! without a server. `SOTD_HUD_DEMO_STATE=lobby|waiting|match|dead|win|ended` picks the scene
//! (default `match`). Native only (env vars); a no-op unless enabled.

use bevy::prelude::*;
use sotd_shared::consts::MAX_HP;
use sotd_shared::protocol::{
    Health, HitMarker, KillCause, KillFeed, KillFeedKind, Kills, Loadout, LootKind, MatchInfo, MatchPhase, MatchResult, Player,
    PlayerState, ZoneInfo,
};
use sotd_shared::weapons::WeaponKind;

use super::HudSet;
use crate::common::{ClientConfig, ConnStatus, LocalPlayer, LocalView, NearbyLoot, SpectateTarget};

pub(super) fn build(app: &mut App) {
    let enabled = std::env::var("SOTD_HUD_DEMO").is_ok_and(|v| !v.is_empty() && v != "0");
    if !enabled {
        return;
    }
    let scene = match std::env::var("SOTD_HUD_DEMO_STATE").unwrap_or_default().as_str() {
        "lobby" => Scene::Lobby,
        "waiting" => Scene::Waiting,
        "dead" => Scene::Dead,
        "win" => Scene::Win,
        "ended" => Scene::Ended,
        _ => Scene::Match,
    };
    info!("HUD demo enabled: {scene:?}");
    app.insert_resource(Demo { scene, next_feed: 0.3, next_hit: 0.5, next_dmg: 1.0, feed_i: 0, camera_checked: false })
        .add_systems(Startup, setup)
        .add_systems(Update, tick.before(HudSet::Gather));
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scene {
    Lobby,
    Waiting,
    Match,
    Dead,
    Win,
    Ended,
}

#[derive(Resource)]
struct Demo {
    scene: Scene,
    next_feed: f32,
    next_hit: f32,
    next_dmg: f32,
    feed_i: usize,
    camera_checked: bool,
}

/// While the demo runs, the click-to-play hint uses this instead of `LocalView::cursor_locked`
/// (the input plugin owns the real cursor state).
#[derive(Resource)]
pub(super) struct DemoCursorLocked(pub bool);

#[derive(Component)]
struct DemoEntity;

/// The fake opponent (spectate target in the dead/ended scenes).
#[derive(Component)]
struct DemoOther;

fn setup(mut commands: Commands, demo: Res<Demo>, config: Res<ClientConfig>) {
    let scene = demo.scene;
    commands.insert_resource(ConnStatus::Offline);
    commands.insert_resource(DemoCursorLocked(!matches!(scene, Scene::Lobby | Scene::Waiting)));
    let phase = match scene {
        Scene::Lobby => MatchPhase::Lobby { countdown: Some(12.0), min_players: 2 },
        Scene::Waiting => MatchPhase::Lobby { countdown: None, min_players: 2 },
        Scene::Ended => MatchPhase::Ended { winner: Some("Ravager".into()), restart_in: 9.0 },
        _ => MatchPhase::InProgress,
    };
    let (alive, total) = match scene {
        Scene::Lobby | Scene::Waiting => (0, 0),
        Scene::Win | Scene::Ended => (1, 24),
        _ => (23, 24),
    };
    commands.spawn((DemoEntity, MatchInfo { phase, alive, total, seed: 1 }));
    commands.spawn((
        DemoEntity,
        ZoneInfo {
            center: Vec2::new(40.0, 25.0),
            radius: 160.0,
            next_center: Vec2::new(20.0, 10.0),
            next_radius: 90.0,
            phase: 1,
            timer: 17.0,
            shrinking: true,
            dps: 2.0,
        },
    ));
    let state = match scene {
        Scene::Lobby | Scene::Waiting => PlayerState::Lobby,
        Scene::Dead | Scene::Ended => PlayerState::Dead,
        _ => PlayerState::Alive,
    };
    // Match scene: outside the zone (west, in the Wildlands) so the zone warning shows.
    let pos = if scene == Scene::Match { Vec3::new(-150.0, 0.0, 30.0) } else { Vec3::new(10.0, 0.0, 30.0) };
    let local = commands
        .spawn((
            DemoEntity,
            Player { client_id: config.client_id, name: config.name.clone(), is_bot: false },
            LocalPlayer,
            Health(if scene == Scene::Match { 64.0 } else { MAX_HP }),
            state,
            Loadout {
                slots: [Some(WeaponKind::Rifle), Some(WeaponKind::Shotgun)],
                mags: [6, 0],
                active: 0,
                reserve: 42,
                medkits: 2,
                reloading: false,
            },
            Kills(if scene == Scene::Win { 7 } else { 2 }),
            Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(0.6)),
        ))
        .id();
    let other = commands
        .spawn((
            DemoEntity,
            DemoOther,
            Player { client_id: 7, name: "Ravager".into(), is_bot: true },
            Transform::from_xyz(30.0, 0.0, -20.0).with_rotation(Quat::from_rotation_y(-2.0)),
        ))
        .id();
    let _ = (local, other);
    match scene {
        Scene::Dead => commands.trigger(MatchResult { placement: 7, kills: 2, total: 24 }),
        Scene::Win => commands.trigger(MatchResult { placement: 1, kills: 7, total: 24 }),
        Scene::Ended => commands.trigger(MatchResult { placement: 4, kills: 2, total: 24 }),
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn tick(
    mut commands: Commands,
    mut demo: ResMut<Demo>,
    time: Res<Time>,
    config: Res<ClientConfig>,
    mut view: ResMut<LocalView>,
    cameras: Query<(), With<Camera>>,
    mut conn: ResMut<ConnStatus>,
    mut loot: ResMut<NearbyLoot>,
    mut spectate: ResMut<SpectateTarget>,
    local: Query<Entity, (With<LocalPlayer>, With<DemoEntity>)>,
    other: Query<Entity, With<DemoOther>>,
    mut info: Query<&mut MatchInfo, With<DemoEntity>>,
    mut zone: Query<&mut ZoneInfo, With<DemoEntity>>,
    mut health: Query<&mut Health, (With<LocalPlayer>, With<DemoEntity>)>,
) {
    let dt = time.delta_secs();
    let t = time.elapsed_secs();
    // UI needs a camera; spawn a plain 2D one if nothing else did.
    if !demo.camera_checked && t > 0.2 {
        demo.camera_checked = true;
        if cameras.is_empty() {
            commands.spawn((DemoEntity, Camera2d, Camera { clear_color: ClearColorConfig::Custom(Color::srgb(0.16, 0.2, 0.26)), ..default() }));
        }
    }
    let scene = demo.scene;
    // Other plugins (net) may write these every frame; the demo wins while enabled.
    if *conn != ConnStatus::Offline {
        *conn = ConnStatus::Offline;
    }
    loot.0 = match (scene, local.iter().next()) {
        (Scene::Match, Some(e)) => Some((e, LootKind::Weapon(WeaponKind::Rifle, WeaponKind::Rifle.stats().mag))),
        _ => None,
    };
    spectate.0 = if matches!(scene, Scene::Dead | Scene::Ended) { other.iter().next() } else { None };
    view.aiming = scene == Scene::Match && (t % 4.0) > 3.0;

    for mut info in &mut info {
        match &mut info.phase {
            MatchPhase::Lobby { countdown: Some(c), .. } => *c = (*c - dt).max(0.0),
            MatchPhase::Ended { restart_in, .. } => *restart_in = (*restart_in - dt).max(0.0),
            _ => {}
        }
    }
    for mut z in &mut zone {
        z.timer = (z.timer - dt).max(0.0);
    }
    if scene != Scene::Match {
        return;
    }
    if t >= demo.next_dmg {
        demo.next_dmg = t + 2.5;
        for mut h in &mut health {
            h.0 = if h.0 < 20.0 { MAX_HP } else { h.0 - 9.0 };
        }
    }
    if t >= demo.next_hit {
        demo.next_hit = t + 0.7;
        let i = (t / 0.7) as u32;
        commands.trigger(HitMarker { headshot: i % 3 == 1, killed: i % 5 == 4 });
    }
    if t >= demo.next_feed {
        demo.next_feed = t + 0.9;
        let me = config.name.clone();
        let samples = [
            (KillFeedKind::Downed, Some("Ravager"), "Bonecrow", KillCause::Weapon(WeaponKind::Sniper)),
            (KillFeedKind::Elimination, None, "Mira", KillCause::Zone),
            (KillFeedKind::Elimination, Some(me.as_str()), "Hollow-07", KillCause::Weapon(WeaponKind::Rifle)),
            (KillFeedKind::Elimination, None, "Survivor-1123", KillCause::Left),
            (KillFeedKind::Elimination, Some("Vex"), "Ash", KillCause::Weapon(WeaponKind::Shotgun)),
            (KillFeedKind::Elimination, Some("Bonecrow"), "Tally", KillCause::Weapon(WeaponKind::Smg)),
        ];
        let (kind, killer, victim, cause) = samples[demo.feed_i % samples.len()];
        demo.feed_i += 1;
        commands.trigger(KillFeed { kind, killer: killer.map(String::from), victim: victim.into(), cause });
    }
}
