//! 30 Hz input send + local prediction/reconciliation, and Transform driving for every player and
//! loot entity (see the Transform contract in `common.rs`).

use std::collections::VecDeque;

use bevy::prelude::*;
use bevy_replicon::prelude::*;
use sotd_shared::{
    consts::{PICKUP_RANGE, TICK_DT},
    map::WorldMap,
    movement::{MoveState, MovementModifiers, PlayerInput},
    protocol::{LootItem, NetTransform, Player, PlayerChannel, PlayerChannelKind, PlayerState, RelayCore, RelayCoreState},
    utility::Snared,
};

use super::{NetSystems, input::LocalControls, sim};
use crate::common::{ClientConfig, ConnStatus, LocalPlayer, LocalView, NearbyLoot};

/// Corrections bigger than this snap instead of being smoothed.
const LOCAL_SNAP_DIST: f32 = 4.0;
/// Visual correction offset decay rate (1/s).
const LOCAL_OFFSET_DECAY: f32 = 10.0;
const REMOTE_SMOOTH: f32 = 15.0;
const REMOTE_SNAP_DIST: f32 = 10.0;
const HISTORY_CAP: usize = 256;

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Prediction>()
        .init_resource::<ReconcileStats>()
        .add_systems(FixedUpdate, send_and_predict)
        .add_systems(Update, (reconcile, log_reconcile_stats).chain().after(NetSystems::Input))
        .add_systems(PostUpdate, (drive_players, drive_loot, nearby_loot).chain().in_set(NetSystems::Transforms));
}

/// Client-side predicted movement of the local player.
#[derive(Resource, Default)]
pub(super) struct Prediction {
    entity: Option<Entity>,
    pub(super) state: MoveState,
    /// Predicted position before the latest fixed tick (render interpolation).
    prev_pos: Vec3,
    history: VecDeque<PlayerInput>,
    visual_offset: Vec3,
    seq: u32,
}

#[derive(Resource, Default)]
struct ReconcileStats {
    count: u32,
    sum: f32,
    max: f32,
    snaps: u32,
    timer: f32,
}

fn send_and_predict(
    mut commands: Commands,
    config: Res<ClientConfig>,
    status: Res<ConnStatus>,
    controls: Res<LocalControls>,
    view: Res<LocalView>,
    map: Option<Res<WorldMap>>,
    mut pred: ResMut<Prediction>,
    mut local: Query<(Entity, &PlayerState, &mut NetTransform, Option<&PlayerChannel>, &Player, Has<Snared>), With<LocalPlayer>>,
    cores: Query<&RelayCore>,
) {
    let online = !config.offline;
    if online && *status != ConnStatus::Connected {
        return;
    }
    pred.seq = pred.seq.wrapping_add(1);
    let input = PlayerInput {
        seq: pred.seq,
        move_dir: controls.move_dir,
        yaw: view.yaw,
        pitch: view.pitch,
        sprint: controls.sprint,
        jump: controls.jump,
        interact: controls.interact,
        slide: controls.slide,
    };
    if online {
        commands.client_trigger(input);
    }

    let Ok((entity, &state, mut net, channel, player, snared)) = local.single_mut() else {
        pred.entity = None;
        return;
    };
    let carrying = cores.iter().any(|core| core.state == RelayCoreState::Carried && core.carrier_client_id == Some(player.client_id));
    let server_state = MoveState {
        pos: net.pos,
        vel_y: net.vel_y,
        grounded: net.grounded,
        vel_xz: net.vel_xz,
        slide_left: net.slide_left,
        slide_cd: net.slide_cd,
    };
    if pred.entity != Some(entity) {
        pred.entity = Some(entity);
        pred.state = server_state;
        pred.prev_pos = server_state.pos;
        pred.history.clear();
        pred.visual_offset = Vec3::ZERO;
    }
    match state {
        PlayerState::Alive | PlayerState::Lobby | PlayerState::Dropping | PlayerState::Downed => {
            pred.prev_pos = pred.state.pos;
            let Some(map) = map.as_deref() else {
                // No map yet: can't predict, follow the server.
                pred.state = server_state;
                pred.prev_pos = server_state.pos;
                pred.history.clear();
                return;
            };
            let modifiers = MovementModifiers {
                carrying,
                snared,
                downed: state == PlayerState::Downed,
                healing: channel.is_some_and(|c| c.kind == PlayerChannelKind::Medkit),
            };
            sim::step(&mut pred.state, &input, state, modifiers, TICK_DT, map);
            if online {
                if pred.history.len() >= HISTORY_CAP {
                    pred.history.pop_front();
                }
                pred.history.push_back(input);
            } else {
                // Offline the local NetTransform mirrors the prediction (HUD/minimap read it).
                *net = NetTransform {
                    pos: pred.state.pos,
                    yaw: input.yaw,
                    pitch: input.pitch,
                    vel_y: pred.state.vel_y,
                    grounded: pred.state.grounded,
                    vel_xz: pred.state.vel_xz,
                    slide_left: pred.state.slide_left,
                    slide_cd: pred.state.slide_cd,
                    ack_seq: input.seq,
                };
            }
        }
        PlayerState::Dead | PlayerState::Spectating => {
            pred.state = server_state;
            pred.prev_pos = server_state.pos;
            pred.history.clear();
            pred.visual_offset = Vec3::ZERO;
        }
    }
}

/// Server state arrived: rewind to it and replay unacknowledged inputs.
fn reconcile(
    config: Res<ClientConfig>,
    map: Option<Res<WorldMap>>,
    mut pred: ResMut<Prediction>,
    mut stats: ResMut<ReconcileStats>,
    local: Query<(Entity, Ref<NetTransform>, &PlayerState, Option<&PlayerChannel>, &Player, Has<Snared>), With<LocalPlayer>>,
    cores: Query<&RelayCore>,
) {
    if config.offline {
        return;
    }
    let Ok((entity, net, &state, channel, player, snared)) = local.single() else { return };
    let carrying = cores.iter().any(|core| core.state == RelayCoreState::Carried && core.carrier_client_id == Some(player.client_id));
    let Some(map) = map.as_deref() else { return };
    if !net.is_changed() || pred.entity != Some(entity) || matches!(state, PlayerState::Dead | PlayerState::Spectating) {
        return;
    }
    let before = pred.state.pos;
    let mut replay = MoveState {
        pos: net.pos,
        vel_y: net.vel_y,
        grounded: net.grounded,
        vel_xz: net.vel_xz,
        slide_left: net.slide_left,
        slide_cd: net.slide_cd,
    };
    let ack = net.ack_seq;
    let last_raw = pred.history.back().copied().unwrap_or_default();
    pred.history.retain(|i| i.seq > ack);
    let modifiers = MovementModifiers {
        carrying,
        snared,
        downed: state == PlayerState::Downed,
        healing: channel.is_some_and(|c| c.kind == PlayerChannelKind::Medkit),
    };
    // Also constrain an authoritative snapshot when there is no replay history.
    // Otherwise each step uses its own raw input, not a later tick's sprint state.
    if pred.history.is_empty() {
        modifiers.constrain(&mut replay, &last_raw);
    }
    for input in &pred.history {
        sim::step(&mut replay, input, state, modifiers, TICK_DT, map);
    }
    pred.state = replay;
    let error = before - replay.pos;
    let err_len = error.length();
    if err_len > LOCAL_SNAP_DIST {
        pred.visual_offset = Vec3::ZERO;
        pred.prev_pos = replay.pos;
        stats.snaps += 1;
        debug!("reconcile snap: error {err_len:.2} m (ack {ack}, replayed {})", pred.history.len());
    } else {
        pred.visual_offset += error;
        pred.prev_pos -= error;
        if err_len > 0.01 {
            debug!("reconcile error {err_len:.3} m (ack {ack}, replayed {})", pred.history.len());
        }
    }
    stats.count += 1;
    stats.sum += err_len;
    stats.max = stats.max.max(err_len);
}

fn log_reconcile_stats(time: Res<Time>, mut stats: ResMut<ReconcileStats>) {
    stats.timer += time.delta_secs();
    if stats.timer < 10.0 {
        return;
    }
    if stats.count > 0 {
        info!(
            "reconcile: {} corrections in {:.0}s, mean error {:.3} m, max {:.3} m, snaps {}",
            stats.count,
            stats.timer,
            stats.sum / stats.count as f32,
            stats.max,
            stats.snaps
        );
    }
    *stats = ReconcileStats::default();
}

/// Marks players whose Transform has been placed at least once (first placement snaps).
#[derive(Component)]
struct Placed;

fn drive_players(
    mut commands: Commands,
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    view: Res<LocalView>,
    mut pred: ResMut<Prediction>,
    mut players: Query<
        (Entity, &NetTransform, Option<&PlayerState>, &mut Transform, &mut Visibility, Has<LocalPlayer>, Has<Placed>),
        With<Player>,
    >,
) {
    let dt = time.delta_secs();
    pred.visual_offset *= (-LOCAL_OFFSET_DECAY * dt).exp();
    let remote_t = 1.0 - (-REMOTE_SMOOTH * dt).exp();
    for (entity, net, state, mut transform, mut visibility, is_local, placed) in &mut players {
        let state = state.copied().unwrap_or_default();
        let in_world = !matches!(state, PlayerState::Dead | PlayerState::Spectating);
        let vis = if in_world { Visibility::Inherited } else { Visibility::Hidden };
        visibility.set_if_neq(vis);
        if is_local && pred.entity == Some(entity) && in_world {
            let alpha = fixed.overstep_fraction().clamp(0.0, 1.0);
            transform.translation = pred.prev_pos.lerp(pred.state.pos, alpha) + pred.visual_offset;
            transform.rotation = Quat::from_rotation_y(view.yaw);
        } else {
            let target_rot = Quat::from_rotation_y(net.yaw);
            if !placed || transform.translation.distance(net.pos) > REMOTE_SNAP_DIST {
                transform.translation = net.pos;
                transform.rotation = target_rot;
            } else {
                transform.translation = transform.translation.lerp(net.pos, remote_t);
                transform.rotation = transform.rotation.slerp(target_rot, remote_t);
            }
        }
        if !placed {
            commands.entity(entity).insert(Placed);
        }
    }
}

fn drive_loot(mut loot: Query<(&LootItem, &mut Transform), Changed<LootItem>>) {
    for (item, mut transform) in &mut loot {
        transform.translation = item.pos;
    }
}

fn nearby_loot(
    mut nearby: ResMut<NearbyLoot>,
    local: Query<(&Transform, Option<&PlayerState>), With<LocalPlayer>>,
    loot: Query<(Entity, &LootItem)>,
) {
    let found = local.single().ok().filter(|(_, s)| s.is_none_or(|s| *s == PlayerState::Alive)).and_then(|(t, _)| {
        let pos = t.translation;
        loot.iter()
            .map(|(e, l)| (e, l.kind, l.pos.distance(pos)))
            .filter(|(_, _, d)| *d <= PICKUP_RANGE)
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(e, k, _)| (e, k))
    });
    if nearby.0 != found {
        nearby.0 = found;
    }
}
