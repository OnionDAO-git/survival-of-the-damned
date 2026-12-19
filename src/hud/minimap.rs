//! Minimap (top-left): whole 600x600 map with biome tint, Loop + river rings, current/next
//! zone circles and the viewed player's position + heading, plus a biome label.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use sotd_shared::consts::{LOOP_RADIUS, MAP_HALF, MAX_CLIENTS, RIVER_INNER, RIVER_OUTER};
use sotd_shared::esports::RELAY_COUNT;
use sotd_shared::map::{Biome, biome_at, in_river};
use sotd_shared::power::PowerPadState;
use sotd_shared::protocol::{EsportsInfo, PlayerState, PowerPad, RelayCore, RelayCoreState, RelayPort};

use super::{
    ACCENT, AMBER, BroadcastRoster, DIM, HudCtx, HudSet, PANEL_EDGE, RED, WHITE, ZONE, broadcast_alive, label, layer, player_color,
    set_text, set_visible,
};
use crate::common::{ClientConfig, SpectateTarget};

/// Minimap side in logical pixels.
pub(super) const SIZE: f32 = 200.0;
/// Generated background texture resolution.
const TEX: u32 = 128;

pub(super) fn build(app: &mut App) {
    app.add_systems(Startup, spawn)
        .add_systems(Update, (update, update_power_markers).in_set(HudSet::Update));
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
struct PowerMarker(u8);
#[derive(Component)]
struct BiomeLabel;

pub(super) fn world_to_map(p: Vec2) -> Vec2 {
    (p + Vec2::splat(MAP_HALF)) / (2.0 * MAP_HALF) * SIZE
}

fn update_power_markers(
    ctx: Res<HudCtx>,
    roster: Option<Res<BroadcastRoster>>,
    pads: Query<&PowerPad>,
    mut markers: Query<(&PowerMarker, &mut Node, &mut BackgroundColor, &mut Visibility)>,
) {
    let visible = ctx.esports && ctx.in_progress() && roster.is_some();
    for (marker, mut node, mut background, mut visibility) in &mut markers {
        let pad = visible.then(|| pads.iter().find(|pad| pad.id == marker.0)).flatten();
        set_visible(&mut visibility, pad.is_some());
        let Some(pad) = pad else { continue };
        let center = world_to_map(Vec2::new(pad.pos.x, pad.pos.z));
        node.left = px(center.x - 4.5);
        node.top = px(center.y - 4.5);
        background.0 = match pad.state {
            PowerPadState::Announced => AMBER,
            PowerPadState::Available => ACCENT,
            PowerPadState::Waiting | PowerPadState::Cooldown => DIM,
            PowerPadState::Exhausted => RED.with_alpha(0.55),
        };
    }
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
                for id in 0..3 {
                    map.spawn((
                        PowerMarker(id),
                        Node {
                            position_type: PositionType::Absolute,
                            width: px(9),
                            height: px(9),
                            border: UiRect::all(px(1)),
                            border_radius: BorderRadius::all(px(2)),
                            ..default()
                        },
                        BackgroundColor(Color::NONE),
                        Visibility::Hidden,
                    ));
                }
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
        let (l, t, d) = (px(c.x - r), px(c.y - r), px(r * 2.0));
        if node.left != l || node.top != t || node.width != d {
            node.left = l;
            node.top = t;
            node.width = d;
            node.height = d;
        }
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
    for (mut node, mut tf, mut vis) in &mut marker {
        set_visible(&mut vis, ctx.view_pos.is_some() && !broadcast);
        if let Some((pos, yaw)) = ctx.view_pos {
            let c = world_to_map(Vec2::new(pos.x, pos.z));
            node.left = px(c.x - 8.0);
            node.top = px(c.y - 8.0);
            // yaw rotates -Z (map up) toward -X (map left): counter-clockwise on screen.
            tf.rotation = Rot2::radians(-yaw);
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
            let (left, top) = (px(c.x - diameter * 0.5), px(c.y - diameter * 0.5));
            if node.left != left || node.top != top {
                node.left = left;
                node.top = top;
            }
            let size = px(diameter);
            if node.width != size {
                node.width = size;
                node.height = size;
            }
            let color = if p.state == PlayerState::Downed { RED } else { player_color(p.client_id) };
            if bg.0 != color {
                bg.0 = color;
            }
            let edge = BorderColor::all(if focused { WHITE } else { Color::BLACK.with_alpha(0.65) });
            if *border != edge {
                *border = edge;
            }
        }
    }
    let esports_active = ctx.in_progress() && esports_info.iter().next().is_some();
    let relays_unlocked = esports_info.iter().next().is_some_and(|info| info.relays_unlocked);
    let mut core_states: Vec<RelayCore> = cores.iter().copied().collect();
    core_states.sort_by_key(|core| core.id);
    for (marker, mut node, mut bg, mut vis) in &mut core_markers {
        let core = esports_active.then(|| core_states.get(marker.0)).flatten().copied();
        set_visible(&mut vis, core.is_some());
        let Some(core) = core else { continue };
        let c = world_to_map(Vec2::new(core.pos.x, core.pos.z));
        let diameter = if core.state == RelayCoreState::Carried { 10.0 } else { 8.0 };
        node.left = px(c.x - diameter * 0.5);
        node.top = px(c.y - diameter * 0.5);
        let size = px(diameter);
        if node.width != size {
            node.width = size;
            node.height = size;
        }
        bg.0 = match core.state {
            RelayCoreState::Vault if !relays_unlocked => DIM.with_alpha(0.45),
            RelayCoreState::Vault => ACCENT,
            RelayCoreState::Carried => AMBER,
            RelayCoreState::Dropped => RED,
            RelayCoreState::Deposited => ZONE,
        };
    }
    let mut port_positions: Vec<Vec3> = ports.iter().map(|port| port.pos).collect();
    port_positions.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.z.partial_cmp(&b.z).unwrap_or(std::cmp::Ordering::Equal)));
    for (marker, mut node, mut bg, mut vis) in &mut port_markers {
        let pos = esports_active.then(|| port_positions.get(marker.0)).flatten().copied();
        set_visible(&mut vis, pos.is_some());
        let Some(pos) = pos else { continue };
        let c = world_to_map(Vec2::new(pos.x, pos.z));
        node.left = px(c.x - 3.0);
        node.top = px(c.y - 3.0);
        bg.0 = if relays_unlocked { AMBER } else { DIM.with_alpha(0.45) };
    }
    let beacon = esports_info.iter().next().filter(|info| esports_active && (info.beacon_active || info.beacon_claimed_by.is_some()));
    for (mut node, mut border, mut vis) in &mut beacon_markers {
        set_visible(&mut vis, beacon.is_some());
        let Some(info) = beacon else { continue };
        let c = world_to_map(Vec2::new(info.beacon_pos.x, info.beacon_pos.z));
        node.left = px(c.x - 5.5);
        node.top = px(c.y - 5.5);
        let color = if info.beacon_claimed_by.is_some() { ZONE } else { AMBER };
        let edge = BorderColor::all(color);
        if *border != edge {
            *border = edge;
        }
    }
    let biome = ctx.view_pos.map(|(p, _)| biome_name(biome_at(Vec2::new(p.x, p.z)))).unwrap_or("");
    for mut t in &mut biome_label {
        set_text(&mut t, biome);
    }
}
