use super::*;
use sotd_shared::power::{PAD_WEAPONS, PadNotice, PadState, PowerPad};
use sotd_shared::weapons::WeaponKind;

#[derive(Component)]
struct Timers;
#[derive(Component)]
struct Marker(WeaponKind);
#[derive(Resource, Default)]
struct Notice(String, f32);

pub(super) fn build(app: &mut App) {
    app.init_resource::<Notice>()
        .add_observer(
            |ev: On<PadNotice>, time: Res<Time>, mut notice: ResMut<Notice>| {
                notice.0 = format!(
                    "{} · {}",
                    ev.weapon.name(),
                    if ev.available { "AVAILABLE" } else { "IN 15s" }
                );
                notice.1 = time.elapsed_secs() + 4.;
            },
        )
        .add_systems(Startup, |mut cmds: Commands| {
            cmds.spawn(layer("Crownfall power", 13)).with_children(|l| {
                l.spawn((
                    Timers,
                    label("", 13., AMBER),
                    Visibility::Hidden,
                    BackgroundColor(PANEL),
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(16),
                        top: px(260),
                        padding: UiRect::all(px(5)),
                        ..default()
                    },
                ));
            });
        })
        .add_systems(Update, (allocate, display).chain().in_set(HudSet::Update));
}
fn allocate(
    mut cmds: Commands,
    layers: Query<Entity, Added<pressure::MapLayer>>,
    config: Res<ClientConfig>,
) {
    for e in &layers {
        for w in PAD_WEAPONS {
            let mut marker = cmds.spawn((
                Marker(w),
                ChildOf(e),
                Visibility::Hidden,
                Node {
                    position_type: PositionType::Absolute,
                    width: px(7),
                    height: px(7),
                    border: UiRect::all(px(1)),
                    ..default()
                },
                BorderColor::all(WHITE),
                BackgroundColor(DIM),
            ));
            if config.broadcast {
                let code = match w {
                    WeaponKind::HeavyShotgun => "HS",
                    WeaponKind::RailSniper => "RS",
                    WeaponKind::RocketLauncher => "RL",
                    WeaponKind::TacticalDmr => "DMR",
                    WeaponKind::CompoundBow => "BOW",
                    WeaponKind::IncendiaryHeavy => "INC",
                    _ => continue,
                };
                marker.with_children(|m| {
                    m.spawn((
                        label(code, 9., WHITE),
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(7),
                            top: px(-4),
                            ..default()
                        },
                    ));
                });
            }
        }
    }
}
fn display(
    ctx: Res<HudCtx>,
    info: Query<&EsportsInfo>,
    pads: Query<&PowerPad>,
    time: Res<Time>,
    notice: Res<Notice>,
    mut panel: Query<(&mut Text, &mut Visibility), With<Timers>>,
    mut marks: Query<(&Marker, &mut Node, &mut BackgroundColor, &mut Visibility), Without<Timers>>,
) {
    let now = info
        .single()
        .ok()
        .filter(|_| ctx.in_progress())
        .map(|i| i.match_time);
    let mut lines = Vec::new();
    for (marker, mut node, mut bg, mut vis) in &mut marks {
        let pad = pads.iter().find(|p| p.weapon == marker.0);
        set_visible(&mut vis, now.is_some() && pad.is_some());
        if let (Some(p), Some(now)) = (pad, now) {
            let xy = minimap::world_to_map(p.pos.xz());
            node.left = px(xy.x - 3.5);
            node.top = px(xy.y - 3.5);
            bg.0 = match p.state {
                PadState::Available => ACCENT,
                PadState::Announced => AMBER,
                _ => PANEL,
            };
            let status = match p.state {
                PadState::Spent => "SPENT".to_owned(),
                PadState::Available => "LIVE".to_owned(),
                _ => {
                    let s = (p.due - now).ceil().max(0.) as u32;
                    format!("{}:{:02}", s / 60, s % 60)
                }
            };
            let order = match p.state {
                PadState::Available => 0,
                PadState::Spent => u32::MAX,
                _ => (p.due * 10.).round() as u32,
            };
            lines.push((
                (order, p.weapon.pad_schedule().unwrap().0 as u32),
                format!("{}  {status}", p.weapon.name()),
            ));
        }
    }
    if let Ok((mut text, mut vis)) = panel.single_mut() {
        set_visible(&mut vis, !lines.is_empty());
        if !lines.is_empty() {
            lines.sort_by_key(|l| l.0);
            let heading = if time.elapsed_secs() < notice.1 {
                notice.0.as_str()
            } else {
                "POWER WEAPONS"
            };
            set_text(
                &mut text,
                format!(
                    "{heading}\n{}",
                    lines
                        .into_iter()
                        .map(|l| l.1)
                        .collect::<Vec<_>>()
                        .join("\n")
                ),
            );
        }
    }
}
