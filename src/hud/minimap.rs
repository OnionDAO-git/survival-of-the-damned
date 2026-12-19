//! Minimap (top-left): whole 600x600 map with biome tint, Loop + river rings, current/next
//! zone circles and the viewed player's position + heading, plus a biome label.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use sotd_shared::consts::{LOOP_RADIUS, MAP_HALF, RIVER_INNER, RIVER_OUTER};
use sotd_shared::map::{Biome, biome_at, in_river};

use super::{ACCENT, HudCtx, HudSet, PANEL_EDGE, WHITE, ZONE, label, layer, set_text, set_visible};

/// Minimap side in logical pixels.
const SIZE: f32 = 200.0;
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
struct BiomeLabel;

fn world_to_map(p: Vec2) -> Vec2 {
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

fn spawn(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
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
            });
            col.spawn((BiomeLabel, label("", 15.0, WHITE.with_alpha(0.9))));
        });
    });
}

#[allow(clippy::type_complexity)]
fn update(
    ctx: Res<HudCtx>,
    mut root: Query<&mut Visibility, With<MinimapRoot>>,
    mut zone: Query<(&mut Node, &mut Visibility), (With<ZoneRing>, Without<NextZoneRing>, Without<PlayerMarker>, Without<MinimapRoot>)>,
    mut next: Query<(&mut Node, &mut Visibility), (With<NextZoneRing>, Without<ZoneRing>, Without<PlayerMarker>, Without<MinimapRoot>)>,
    mut marker: Query<(&mut Node, &mut UiTransform, &mut Visibility), (With<PlayerMarker>, Without<ZoneRing>, Without<NextZoneRing>, Without<MinimapRoot>)>,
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
    for (mut node, mut tf, mut vis) in &mut marker {
        set_visible(&mut vis, ctx.view_pos.is_some());
        if let Some((pos, yaw)) = ctx.view_pos {
            let c = world_to_map(Vec2::new(pos.x, pos.z));
            node.left = px(c.x - 8.0);
            node.top = px(c.y - 8.0);
            // yaw rotates -Z (map up) toward -X (map left): counter-clockwise on screen.
            tf.rotation = Rot2::radians(-yaw);
        }
    }
    let biome = ctx.view_pos.map(|(p, _)| biome_name(biome_at(Vec2::new(p.x, p.z)))).unwrap_or("");
    for mut t in &mut biome_label {
        set_text(&mut t, biome);
    }
}
