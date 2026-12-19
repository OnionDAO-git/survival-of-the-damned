//! Minimap (top-left): whole 600x600 map with biome tint, Loop + river rings, current/next
//! zone circles and the viewed player's position + heading, plus a biome label.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use sotd_shared::consts::{LOOP_RADIUS, MAP_HALF, MAX_CLIENTS, RIVER_INNER, RIVER_OUTER};
use sotd_shared::esports::RELAY_COUNT;
use sotd_shared::map::{Biome, biome_at, in_river};
use sotd_shared::protocol::{EsportsInfo, NetTransform, Player, PlayerState, RelayCore, RelayCoreState, RelayPort};

use super::{
    ACCENT, AMBER, BroadcastRoster, DIM, HudCtx, HudSet, PANEL_EDGE, RED, WHITE, ZONE, broadcast_alive, label, layer, player_color,
    set_text, set_visible,
};
use crate::common::{ClientConfig, SpectateTarget, relay_visual_pos};

/// Minimap side in logical pixels.
pub(super) const SIZE: f32 = 200.0;
/// Generated background texture resolution.
const TEX: u32 = 128;

pub(super) fn build(app: &mut App) {
    app.add_systems(Startup, spawn).add_systems(Update, update.in_set(HudSet::Update));
}

#[derive(Component)]
struct MinimapRoot;
#[derive(Component)]
struct ZoneRing;
#[derive(Component)]
struct NextZoneRing;
#[derive(Component)]
struct PlayerMarker;
#[derive(Component)]
struct BroadcastDot(usize);
#[derive(Component)]
struct CoreMarker(usize);
#[derive(Component)]
struct PortMarker(usize);
#[derive(Component)]
struct BeaconMarker;
#[derive(Component)]
struct BiomeLabel;

pub(super) fn world_to_map(p: Vec2) -> Vec2 {
    (p + Vec2::splat(MAP_HALF)) / (2.0 * MAP_HALF) * SIZE
}

fn biome_rgb(b: Biome) -> [u8; 3] {
    match b {
        Biome::Loop => [34, 36, 52],
        Biome::Snow => [52, 62, 76],
        Biome::Desert => [72, 58, 36],
        Biome::Forest => [26, 52, 36],
        Biome::Wasteland => [56, 52, 30],
    }
}

pub(crate) fn biome_name(b: Biome) -> &'static str {
    match b {
        Biome::Loop => "THE LOOP",
        Biome::Forest => "WILDLANDS",
        Biome::Snow => "WHITEOUT",
        Biome::Desert => "SUNSCORCH",
        Biome::Wasteland => "FALLOUT",
    }
}

fn background_image() -> Image {
    let mut data = Vec::with_capacity((TEX * TEX * 4) as usize);
    for y in 0..TEX {
        for x in 0..TEX {
            let p = (Vec2::new(x as f32, y as f32) + 0.5) / TEX as f32 * 2.0 * MAP_HALF - Vec2::splat(MAP_HALF);
            let r = p.length();
            let rgb = if in_river(p) {
                [30, 70, 110]
            } else if (RIVER_INNER..=RIVER_OUTER).contains(&r) {
                // Bridges.
                [70, 72, 80]
            } else {
                biome_rgb(biome_at(p))
            };
            data.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 235]);
        }
    }
    Image::new(
        Extent3d { width: TEX, height: TEX, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Absolutely positioned circle outline centered on `center` (map px).
fn ring_node(center: Vec2, radius: f32, width: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(center.x - radius),
        top: px(center.y - radius),
        width: px(radius * 2.0),
        height: px(radius * 2.0),
        border: UiRect::all(px(width)),
        border_radius: BorderRadius::MAX,
        ..default()
    }
}

fn spawn(mut commands: Commands, mut images: ResMut<Assets<Image>>, config: Res<ClientConfig>) {
    let image = images.add(background_image());
    let mid = Vec2::splat(SIZE * 0.5);
    let scale = SIZE / (2.0 * MAP_HALF);
    commands.spawn(layer("HUD minimap", 10)).with_children(|l| {
        l.spawn((
            MinimapRoot,
            Node {
                position_type: PositionType::Absolute,
                left: px(16),
                top: px(16),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(6),
                ..default()
            },
            Visibility::Hidden,
        ))
        .with_children(|col| {
            col.spawn((
                Node {
                    width: px(SIZE + 2.0),
                    height: px(SIZE + 2.0),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(6)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BorderColor::all(PANEL_EDGE.with_alpha(0.25)),
                BackgroundColor(Color::srgba(0.02, 0.03, 0.05, 0.8)),
            ))
            .with_children(|map| {
                map.spawn((
                    ImageNode::new(image),
                    Node { position_type: PositionType::Absolute, width: px(SIZE), height: px(SIZE), ..default() },
                ));
                // The Loop's edge (inner river bank) and the outer bank.
                map.spawn((ring_node(mid, LOOP_RADIUS * scale, 1.0), BorderColor::all(Color::srgba(0.55, 0.75, 1.0, 0.35))));
                map.spawn((ring_node(mid, RIVER_OUTER * scale, 1.0), BorderColor::all(Color::srgba(0.55, 0.75, 1.0, 0.2))));
                map.spawn((NextZoneRing, ring_node(mid, 0.0, 1.0), BorderColor::all(WHITE.with_alpha(0.85)), Visibility::Hidden));
                map.spawn((ZoneRing, ring_node(mid, 0.0, 2.0), BorderColor::all(ZONE), Visibility::Hidden));
                map.spawn((super::pressure::MapLayer, Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() }, ZIndex(1), Pickable::IGNORE));
                // Crownfall objective markers: diamonds for stealable cores, small squares for
                // deposit ports, and a ring for the final beacon. They stay hidden unless the
                // server has replicated esports entities.
                for i in 0..RELAY_COUNT {
                    map.spawn((
                        CoreMarker(i),
                        Node {
                            position_type: PositionType::Absolute,
                            width: px(8),
                            height: px(8),
                            border: UiRect::all(px(1)),
                            ..default()
                        },
                        UiTransform::from_rotation(Rot2::degrees(45.0)),
                        BackgroundColor(Color::NONE),
                        BorderColor::all(Color::BLACK.with_alpha(0.7)),
                        Visibility::Hidden,
                    ));
                    map.spawn((
                        PortMarker(i),
                        Node {
                            position_type: PositionType::Absolute,
                            width: px(6),
                            height: px(6),
                            border: UiRect::all(px(1)),
                            border_radius: BorderRadius::all(px(1)),
                            ..default()
                        },
                        BackgroundColor(Color::NONE),
                        BorderColor::all(Color::BLACK.with_alpha(0.7)),
                        Visibility::Hidden,
                    ));
                }
                map.spawn((
                    BeaconMarker,
                    Node {
                        position_type: PositionType::Absolute,
                        width: px(11),
                        height: px(11),
                        border: UiRect::all(px(2)),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BorderColor::all(AMBER),
                    Visibility::Hidden,
                ));
                // Player marker: rotating container with a heading tick and a dot.
                map.spawn((
                    PlayerMarker,
                    Node { position_type: PositionType::Absolute, width: px(16), height: px(16), ..default() },
                    Visibility::Hidden,
                ))
                .with_children(|m| {
                    m.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(7),
                            top: px(-3),
                            width: px(2),
                            height: px(7),
                            border_radius: BorderRadius::all(px(1)),
                            ..default()
                        },
                        BackgroundColor(ACCENT),
                    ));
                    m.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(4),
                            top: px(4),
                            width: px(8),
                            height: px(8),
                            border: UiRect::all(px(1)),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor(ACCENT),
                        BorderColor::all(Color::BLACK.with_alpha(0.7)),
                    ));
                });
                if config.broadcast {
                    // Fixed pool: broadcast mode only, so the normal player minimap pays no cost.
                    for i in 0..MAX_CLIENTS {
                        map.spawn((
                            BroadcastDot(i),
                            Node {
                                position_type: PositionType::Absolute,
                                width: px(5),
                                height: px(5),
                                border: UiRect::all(px(1)),
                                border_radius: BorderRadius::MAX,
                                ..default()
                            },
                            BackgroundColor(Color::NONE),
                            BorderColor::all(Color::NONE),
                            Visibility::Hidden,
                        ));
                    }
                }
            });
            col.spawn((BiomeLabel, label("", 15.0, WHITE.with_alpha(0.9))));
        });
    });
}

/// Sub-pixel dirty-check threshold (logical px) to avoid Taffy UI layout thrash on float jitter.
const PX_EPS: f32 = 0.05;
/// Heading rotation dirty-check threshold (cos/sin delta, ~0.11 deg) for `UiTransform`.
const ROT_EPS: f32 = 0.002;

fn px_changed(current: Val, target: f32) -> bool {
    match current {
        Val::Px(v) => (v - target).abs() > PX_EPS,
        _ => true,
    }
}

fn set_node_pos(node: &mut Mut<Node>, left: f32, top: f32) {
    if px_changed(node.left, left) || px_changed(node.top, top) {
        node.left = px(left);
        node.top = px(top);
    }
}

fn set_node_rect(node: &mut Mut<Node>, left: f32, top: f32, size: f32) {
    let pos_dirty = px_changed(node.left, left) || px_changed(node.top, top);
    let size_dirty = px_changed(node.width, size) || px_changed(node.height, size);
    if pos_dirty || size_dirty {
        if pos_dirty {
            node.left = px(left);
            node.top = px(top);
        }
        if size_dirty {
            node.width = px(size);
            node.height = px(size);
        }
    }
}

fn set_bg(bg: &mut Mut<BackgroundColor>, color: Color) {
    if bg.0 != color {
        bg.0 = color;
    }
}

fn set_border(border: &mut Mut<BorderColor>, edge: BorderColor) {
    if **border != edge {
        **border = edge;
    }
}

fn set_rotation(tf: &mut Mut<UiTransform>, rot: Rot2) {
    if (tf.rotation.cos - rot.cos).abs() > ROT_EPS || (tf.rotation.sin - rot.sin).abs() > ROT_EPS {
        tf.rotation = rot;
    }
}

fn port_pos_lt(a: Vec3, b: Vec3) -> bool {
    a.x.partial_cmp(&b.x)
        .unwrap_or(std::cmp::Ordering::Equal)
        .then_with(|| a.z.partial_cmp(&b.z).unwrap_or(std::cmp::Ordering::Equal))
        == std::cmp::Ordering::Less
}

#[allow(clippy::type_complexity)]
fn update(
    ctx: Res<HudCtx>,
    roster: Option<Res<BroadcastRoster>>,
    spectate: Res<SpectateTarget>,
    mut root: Query<&mut Visibility, With<MinimapRoot>>,
    mut zone: Query<(&mut Node, &mut Visibility), (With<ZoneRing>, Without<NextZoneRing>, Without<PlayerMarker>, Without<MinimapRoot>)>,
    mut next: Query<(&mut Node, &mut Visibility), (With<NextZoneRing>, Without<ZoneRing>, Without<PlayerMarker>, Without<MinimapRoot>)>,
    mut marker: Query<(&mut Node, &mut UiTransform, &mut Visibility), (With<PlayerMarker>, Without<ZoneRing>, Without<NextZoneRing>, Without<MinimapRoot>)>,
    mut dots: Query<
        (&BroadcastDot, &mut Node, &mut BackgroundColor, &mut BorderColor, &mut Visibility),
        (Without<ZoneRing>, Without<NextZoneRing>, Without<PlayerMarker>, Without<MinimapRoot>),
    >,
    cores: Query<&RelayCore>,
    players: Query<(&Player, &NetTransform)>,
    ports: Query<&RelayPort>,
    esports_info: Query<&EsportsInfo>,
    mut core_markers: Query<
        (&CoreMarker, &mut Node, &mut BackgroundColor, &mut Visibility),
        (
            Without<ZoneRing>,
            Without<NextZoneRing>,
            Without<PlayerMarker>,
            Without<MinimapRoot>,
            Without<BroadcastDot>,
            Without<PortMarker>,
            Without<BeaconMarker>,
        ),
    >,
    mut port_markers: Query<
        (&PortMarker, &mut Node, &mut BackgroundColor, &mut Visibility),
        (
            Without<ZoneRing>,
            Without<NextZoneRing>,
            Without<PlayerMarker>,
            Without<MinimapRoot>,
            Without<BroadcastDot>,
            Without<CoreMarker>,
            Without<BeaconMarker>,
        ),
    >,
    mut beacon_markers: Query<
        (&mut Node, &mut BorderColor, &mut Visibility),
        (
            With<BeaconMarker>,
            Without<ZoneRing>,
            Without<NextZoneRing>,
            Without<PlayerMarker>,
            Without<MinimapRoot>,
            Without<BroadcastDot>,
            Without<CoreMarker>,
            Without<PortMarker>,
        ),
    >,
    mut biome_label: Query<&mut Text, With<BiomeLabel>>,
) {
    let visible = ctx.phase.is_some();
    for mut vis in &mut root {
        set_visible(&mut vis, visible);
    }
    if !visible {
        return;
    }
    let scale = SIZE / (2.0 * MAP_HALF);
    let show_zone = ctx.in_progress() && ctx.zone.is_some();
    let z = ctx.zone.unwrap_or_default();
    let place = |node: &mut Mut<Node>, center: Vec2, radius: f32| {
        let c = world_to_map(center);
        let r = (radius * scale).max(1.0);
        set_node_rect(node, c.x - r, c.y - r, r * 2.0);
    };
    for (mut node, mut vis) in &mut zone {
        set_visible(&mut vis, show_zone);
        if show_zone {
            place(&mut node, z.center, z.radius);
        }
    }
    let show_next = show_zone && z.next_radius < z.radius - 0.5;
    for (mut node, mut vis) in &mut next {
        set_visible(&mut vis, show_next);
        if show_next {
            place(&mut node, z.next_center, z.next_radius);
        }
    }
    let broadcast = roster.is_some();
    let show_marker = ctx.view_pos.is_some() && !broadcast;
    for (mut node, mut tf, mut vis) in &mut marker {
        set_visible(&mut vis, show_marker);
        if !show_marker {
            continue;
        }
        if let Some((pos, yaw)) = ctx.view_pos {
            let c = world_to_map(Vec2::new(pos.x, pos.z));
            set_node_pos(&mut node, c.x - 8.0, c.y - 8.0);
            // yaw rotates -Z (map up) toward -X (map left): counter-clockwise on screen.
            set_rotation(&mut tf, Rot2::radians(-yaw));
        }
    }
    if let Some(roster) = roster.as_deref() {
        for (dot, mut node, mut bg, mut border, mut vis) in &mut dots {
            let entry = roster.players.get(dot.0).filter(|p| broadcast_alive(p.state) && p.pos.is_some());
            set_visible(&mut vis, entry.is_some());
            let Some(p) = entry else { continue };
            let Some(pos) = p.pos else { continue };
            let focused = Some(p.entity) == spectate.0;
            let diameter = if focused { 9.0 } else if p.state == PlayerState::Downed { 7.0 } else { 5.0 };
            let c = world_to_map(Vec2::new(pos.x, pos.z));
            set_node_rect(&mut node, c.x - diameter * 0.5, c.y - diameter * 0.5, diameter);
            let color = if p.state == PlayerState::Downed { RED } else { player_color(p.client_id) };
            set_bg(&mut bg, color);
            let edge = BorderColor::all(if focused { WHITE } else { Color::BLACK.with_alpha(0.65) });
            set_border(&mut border, edge);
        }
    }
    let esports = ctx.in_progress().then(|| esports_info.iter().next()).flatten();
    let relays_unlocked = esports.is_some_and(|info| info.relays_unlocked);
    let mut core_states: [Option<RelayCore>; RELAY_COUNT] = [None; RELAY_COUNT];
    if esports.is_some() {
        let mut count = 0usize;
        for &core in &cores {
            let mut idx = count.min(RELAY_COUNT);
            while idx > 0 && core_states[idx - 1].is_some_and(|prev| core.id < prev.id) {
                if idx < RELAY_COUNT {
                    core_states[idx] = core_states[idx - 1];
                }
                idx -= 1;
            }
            if idx < RELAY_COUNT {
                core_states[idx] = Some(core);
            }
            if count < RELAY_COUNT {
                count += 1;
            }
        }
    }
    for (marker, mut node, mut bg, mut vis) in &mut core_markers {
        let core = core_states.get(marker.0).copied().flatten();
        set_visible(&mut vis, core.is_some());
        let Some(core) = core else { continue };
        let c = world_to_map(relay_visual_pos(&core, &players).xz());
        let diameter = if core.state == RelayCoreState::Carried { 10.0 } else { 8.0 };
        set_node_rect(&mut node, c.x - diameter * 0.5, c.y - diameter * 0.5, diameter);
        let color = match core.state {
            RelayCoreState::Vault if !relays_unlocked => DIM.with_alpha(0.45),
            RelayCoreState::Vault => ACCENT,
            RelayCoreState::Carried => AMBER,
            RelayCoreState::Dropped => RED,
            RelayCoreState::Deposited => ZONE,
        };
        set_bg(&mut bg, color);
    }
    let mut port_positions: [Option<Vec3>; RELAY_COUNT] = [None; RELAY_COUNT];
    if esports.is_some() {
        let mut count = 0usize;
        for port in &ports {
            let pos = port.pos;
            let mut idx = count.min(RELAY_COUNT);
            while idx > 0 && port_positions[idx - 1].is_some_and(|prev| port_pos_lt(pos, prev)) {
                if idx < RELAY_COUNT {
                    port_positions[idx] = port_positions[idx - 1];
                }
                idx -= 1;
            }
            if idx < RELAY_COUNT {
                port_positions[idx] = Some(pos);
            }
            if count < RELAY_COUNT {
                count += 1;
            }
        }
    }
    let port_color = if relays_unlocked { AMBER } else { DIM.with_alpha(0.45) };
    for (marker, mut node, mut bg, mut vis) in &mut port_markers {
        let pos = port_positions.get(marker.0).copied().flatten();
        set_visible(&mut vis, pos.is_some());
        let Some(pos) = pos else { continue };
        let c = world_to_map(Vec2::new(pos.x, pos.z));
        set_node_pos(&mut node, c.x - 3.0, c.y - 3.0);
        set_bg(&mut bg, port_color);
    }
    let beacon = esports.filter(|info| info.beacon_active || info.beacon_claimed_by.is_some());
    for (mut node, mut border, mut vis) in &mut beacon_markers {
        set_visible(&mut vis, beacon.is_some());
        let Some(info) = beacon else { continue };
        let c = world_to_map(Vec2::new(info.beacon_pos.x, info.beacon_pos.z));
        set_node_pos(&mut node, c.x - 5.5, c.y - 5.5);
        let color = if info.beacon_claimed_by.is_some() { ZONE } else { AMBER };
        set_border(&mut border, BorderColor::all(color));
    }
    let biome = ctx.view_pos.map(|(p, _)| biome_name(biome_at(Vec2::new(p.x, p.z)))).unwrap_or("");
    for mut t in &mut biome_label {
        set_text(&mut t, biome);
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::BroadcastPlayer;
    use sotd_shared::protocol::{Loadout, MatchPhase, ZoneInfo};

    fn test_config(broadcast: bool) -> ClientConfig {
        ClientConfig {
            server_url: String::new(),
            menu: false,
            private_match: false,
            room_claim: None,
            name: "Tester".into(),
            client_id: 1,
            offline: false,
            spectate: false,
            broadcast,
        }
    }

    fn test_app(broadcast: bool) -> App {
        let mut app = App::new();
        app.insert_resource(Assets::<Image>::default())
            .insert_resource(test_config(broadcast))
            .init_resource::<HudCtx>()
            .init_resource::<SpectateTarget>();
        if broadcast {
            app.init_resource::<BroadcastRoster>();
        }
        app.add_systems(Startup, spawn).add_systems(Update, update);
        app
    }

    fn assert_unchanged<T: Component>(world: &World, entity: Entity, before: bevy::ecs::change_detection::Tick) {
        let er = world.entity(entity);
        let ticks = er.get_change_ticks::<T>().expect("component missing");
        assert!(
            !ticks.is_changed(before, world.read_change_tick()),
            "component {} unexpectedly marked changed",
            std::any::type_name::<T>(),
        );
    }

    fn assert_changed<T: Component>(world: &World, entity: Entity, before: bevy::ecs::change_detection::Tick) {
        let er = world.entity(entity);
        let ticks = er.get_change_ticks::<T>().expect("component missing");
        assert!(
            ticks.is_changed(before, world.read_change_tick()),
            "component {} expected to be marked changed",
            std::any::type_name::<T>(),
        );
    }

    #[test]
    fn steady_state_and_sub_epsilon_jitter_suppress_all_minimap_mutations() {
        let mut app = test_app(false);
        app.world_mut().insert_resource(HudCtx {
            phase: Some(MatchPhase::InProgress),
            view_pos: Some((Vec3::new(30.0, 0.0, -45.0), 0.5)),
            zone: Some(ZoneInfo {
                center: Vec2::new(10.0, -20.0),
                radius: 150.0,
                next_center: Vec2::new(15.0, -15.0),
                next_radius: 80.0,
                ..default()
            }),
            ..default()
        });
        app.world_mut().spawn(EsportsInfo {
            final_arena: 0,
            final_arena_name: "Crown".into(),
            final_center: Vec2::ZERO,
            match_time: 10.0,
            relays_unlocked: true,
            beacon_active: true,
            beacon_pos: Vec3::new(5.0, 0.0, 5.0),
            beacon_progress: 0.0,
            beacon_progress_squad: None,
            beacon_claimed_by: None,
            squad_scores: vec![],
            squad_alive: vec![],
            squad_placements: vec![],
        });
        // Spawn cores & ports out of order to verify fixed-array sorting too.
        for id in [2u8, 0, 3, 1] {
            app.world_mut().spawn(RelayCore {
                id,
                state: RelayCoreState::Vault,
                home_pos: Vec3::new(id as f32 * 20.0, 0.0, 0.0),
                pos: Vec3::new(id as f32 * 20.0, 0.0, 0.0),
                carrier_client_id: None,
                extractor_squad: None,
                channel: 0.0,
                channel_total: 0.0,
                channel_squad: None,
            });
            app.world_mut().spawn(RelayPort { id, pos: Vec3::new((3 - id) as f32 * 10.0, 0.0, id as f32 * 5.0) });
        }

        // Frame 1: initial placement.
        app.update();

        let zone_e = app.world_mut().query_filtered::<Entity, With<ZoneRing>>().single(app.world()).unwrap();
        let next_e = app.world_mut().query_filtered::<Entity, With<NextZoneRing>>().single(app.world()).unwrap();
        let player_e = app.world_mut().query_filtered::<Entity, With<PlayerMarker>>().single(app.world()).unwrap();
        let beacon_e = app.world_mut().query_filtered::<Entity, With<BeaconMarker>>().single(app.world()).unwrap();
        let biome_e = app.world_mut().query_filtered::<Entity, With<BiomeLabel>>().single(app.world()).unwrap();
        let core_entities: Vec<(usize, Entity)> =
            app.world_mut().query::<(&CoreMarker, Entity)>().iter(app.world()).map(|(m, e)| (m.0, e)).collect();
        let port_entities: Vec<(usize, Entity)> =
            app.world_mut().query::<(&PortMarker, Entity)>().iter(app.world()).map(|(m, e)| (m.0, e)).collect();

        // Verify sorted placement of CoreMarker(0) -> core id 0 (x=0) and PortMarker(0) -> x=0.
        let core0 = core_entities.iter().find(|(i, _)| *i == 0).unwrap().1;
        let expected_c0 = world_to_map(Vec2::ZERO);
        assert_eq!(app.world().entity(core0).get::<Node>().unwrap().left, px(expected_c0.x - 4.0));
        let port0 = port_entities.iter().find(|(i, _)| *i == 0).unwrap().1;
        let expected_p0 = world_to_map(Vec2::new(0.0, 15.0));
        assert_eq!(app.world().entity(port0).get::<Node>().unwrap().left, px(expected_p0.x - 3.0));

        // Frame 2: identical state + sub-epsilon jitter (0.01 world units = 0.003 px << PX_EPS; 0.0005 rad << ROT_EPS).
        let before = app.world().read_change_tick();
        {
            let mut ctx = app.world_mut().resource_mut::<HudCtx>();
            ctx.view_pos = Some((Vec3::new(30.01, 0.0, -45.01), 0.5005));
            ctx.zone.as_mut().unwrap().radius = 150.01;
        }
        app.update();

        assert_unchanged::<Node>(app.world(), zone_e, before);
        assert_unchanged::<Visibility>(app.world(), zone_e, before);
        assert_unchanged::<Node>(app.world(), next_e, before);
        assert_unchanged::<Node>(app.world(), player_e, before);
        assert_unchanged::<UiTransform>(app.world(), player_e, before);
        assert_unchanged::<Visibility>(app.world(), player_e, before);
        assert_unchanged::<Node>(app.world(), beacon_e, before);
        assert_unchanged::<BorderColor>(app.world(), beacon_e, before);
        assert_unchanged::<Text>(app.world(), biome_e, before);
        for &(_, e) in &core_entities {
            assert_unchanged::<Node>(app.world(), e, before);
            assert_unchanged::<BackgroundColor>(app.world(), e, before);
            assert_unchanged::<Visibility>(app.world(), e, before);
        }
        for &(_, e) in &port_entities {
            assert_unchanged::<Node>(app.world(), e, before);
            assert_unchanged::<BackgroundColor>(app.world(), e, before);
            assert_unchanged::<Visibility>(app.world(), e, before);
        }

        // Frame 3: movement exceeding PX_EPS and ROT_EPS MUST update.
        let before_move = app.world().read_change_tick();
        app.world_mut().resource_mut::<HudCtx>().view_pos = Some((Vec3::new(45.0, 0.0, -45.0), 1.0));
        app.update();
        assert_changed::<Node>(app.world(), player_e, before_move);
        assert_changed::<UiTransform>(app.world(), player_e, before_move);
    }

    #[test]
    fn broadcast_mode_skips_hidden_player_marker_and_dirty_checks_dots() {
        let mut app = test_app(true);
        let p_entity = app.world_mut().spawn_empty().id();
        app.world_mut().insert_resource(HudCtx {
            phase: Some(MatchPhase::InProgress),
            view_pos: Some((Vec3::new(10.0, 0.0, 10.0), 0.2)),
            ..default()
        });
        app.world_mut().resource_mut::<BroadcastRoster>().players.push(BroadcastPlayer {
            entity: p_entity,
            client_id: 7,
            name: "Alpha".into(),
            state: PlayerState::Alive,
            hp: 100.0,
            loadout: Loadout::default(),
            kills: 0,
            pos: Some(Vec3::new(12.0, 0.0, -8.0)),
            seen: 1,
        });
        app.update();

        let player_e = app.world_mut().query_filtered::<Entity, With<PlayerMarker>>().single(app.world()).unwrap();
        let dot0 = app
            .world_mut()
            .query::<(&BroadcastDot, Entity)>()
            .iter(app.world())
            .find(|(d, _)| d.0 == 0)
            .unwrap()
            .1;

        let before = app.world().read_change_tick();
        // Move view_pos dramatically: PlayerMarker is hidden in broadcast mode so must NOT mutate!
        app.world_mut().resource_mut::<HudCtx>().view_pos = Some((Vec3::new(200.0, 0.0, -150.0), 2.5));
        // Sub-epsilon jitter on broadcast dot 0: must NOT mutate!
        app.world_mut().resource_mut::<BroadcastRoster>().players[0].pos = Some(Vec3::new(12.01, 0.0, -8.01));
        app.update();

        assert_unchanged::<Node>(app.world(), player_e, before);
        assert_unchanged::<UiTransform>(app.world(), player_e, before);
        assert_unchanged::<Visibility>(app.world(), player_e, before);
        assert_unchanged::<Node>(app.world(), dot0, before);
        assert_unchanged::<BackgroundColor>(app.world(), dot0, before);
        assert_unchanged::<BorderColor>(app.world(), dot0, before);
    }
}
