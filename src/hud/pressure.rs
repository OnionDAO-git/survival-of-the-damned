//! The minimap renders only reports actually addressed to this connection; it never
//! constructs an enemy ping from replicated player transforms.
use super::{
    minimap::{SIZE, world_to_map},
    *,
};
use sotd_shared::{consts::MAP_HALF, pressure::*, protocol::EndgameStarted};
use std::collections::{BTreeMap, VecDeque};

pub(super) fn build(app: &mut App) {
    app.init_resource::<Feed>()
        .add_observer(on_status)
        .add_observer(on_ping)
        .add_observer(on_noise)
        .add_observer(on_endgame)
        .add_systems(Startup, setup)
        .add_systems(Update, (allocate, display).chain().in_set(HudSet::Update));
}
#[derive(Component)]
pub(super) struct MapLayer;
#[derive(Component)]
struct Banner;
#[derive(Component)]
struct CasterPingLabel(usize);
#[derive(Component)]
enum Mark {
    Noise(usize),
    Ping(usize),
}
#[derive(Resource, Default)]
struct Feed {
    statuses: BTreeMap<Team, Stage>,
    pings: BTreeMap<Team, ExposurePing>,
    noise: VecDeque<Noise>,
    notice: Option<(String, f32)>,
    endgame_until: f32,
    previous: Eclipse,
}
fn team_name(t: Team) -> String {
    match t {
        Team::Squad(id) => format!("SQ {:02}", id + 1),
        Team::Solo(_) => "SOLO".into(),
    }
}
fn on_status(event: On<ScentStatus>, mut feed: ResMut<Feed>, time: Res<Time>) {
    if event.stage == Stage::Clear {
        feed.statuses.remove(&event.team);
        feed.pings.remove(&event.team);
        feed.notice = Some((
            format!("{} · SCENT CLEARED", team_name(event.team)),
            time.elapsed_secs() + 3.,
        ));
    } else {
        feed.statuses.insert(event.team, event.stage);
    }
}
fn on_ping(event: On<ExposurePing>, mut feed: ResMut<Feed>) {
    feed.pings.insert(event.team, *event.event());
}
fn on_endgame(_: On<EndgameStarted>, mut feed: ResMut<Feed>, time: Res<Time>) {
    feed.endgame_until = time.elapsed_secs() + 8.;
}
const NOISE_MARKS: usize = 32;
fn on_noise(event: On<NoiseBatch>, mut feed: ResMut<Feed>) {
    for noise in &event.0 {
        if feed.noise.len() == NOISE_MARKS {
            feed.noise.pop_front();
        }
        feed.noise.push_back(*noise);
    }
}
fn setup(mut commands: Commands) {
    commands.spawn(layer("Crownfall pressure", 14)).with_children(|l| {
        l.spawn(Node {
            position_type: PositionType::Absolute,
            top: px(111),
            width: percent(100),
            justify_content: JustifyContent::Center,
            ..default()
        })
        .with_children(|row| {
            row.spawn((Banner, label("", 15., AMBER), Visibility::Hidden));
        });
    });
}
fn allocate(
    mut commands: Commands,
    cfg: Res<ClientConfig>,
    layers: Query<Entity, With<MapLayer>>,
    clock: Query<&ContactClock>,
    mut built: Local<bool>,
) {
    if *built || clock.is_empty() {
        return;
    }
    let Ok(layer) = layers.single() else { return };
    for mark in (0..NOISE_MARKS)
        .map(Mark::Noise)
        .chain((0..sotd_shared::consts::MAX_CLIENTS).map(Mark::Ping))
    {
        let (diameter, color) = match mark {
            Mark::Ping(_) => (FUZZ_RADIUS * SIZE / MAP_HALF, RED),
            Mark::Noise(_) => (5., AMBER),
        };
        let caption = match mark {
            Mark::Ping(i) if cfg.broadcast => Some(i),
            _ => None,
        };
        let mut marker = commands.spawn((
            mark,
            ChildOf(layer),
            Node {
                position_type: PositionType::Absolute,
                width: px(diameter),
                height: px(diameter),
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BorderColor::all(color),
            Visibility::Hidden,
        ));
        if let Some(i) = caption {
            marker.with_children(|m| {
                m.spawn((
                    CasterPingLabel(i),
                    label("", 10., WHITE),
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(diameter),
                        top: px(-6),
                        ..default()
                    },
                ));
            });
        }
    }
    *built = true;
}
fn display(
    ctx: Res<HudCtx>,
    cfg: Res<ClientConfig>,
    time: Res<Time>,
    phase: Query<(&Eclipse, &ContactClock)>,
    mut feed: ResMut<Feed>,
    mut banners: Query<(&mut Text, &mut Visibility), With<Banner>>,
    mut captions: Query<(&CasterPingLabel, &mut Text), Without<Banner>>,
    mut marks: Query<(&Mark, &mut Node, &mut Visibility), Without<Banner>>,
) {
    let current = phase.single().ok().filter(|_| ctx.in_progress());
    let mut lines = Vec::new();
    if let Some((&eclipse, &ContactClock(t))) = current {
        feed.previous = eclipse;
        feed.pings.retain(|_, p| (-SAMPLE..PING_INTERVAL).contains(&(t - p.at)));
        feed.noise.retain(|n| n.live(t));
        match eclipse {
            Eclipse::Warning => lines.push("ECLIPSE WARNING · NIGHT AT 9:00".into()),
            Eclipse::Night => lines.push("ECLIPSE NIGHT · DOUBLE SCENT PRESSURE".into()),
            Eclipse::Day => {}
        }
        if cfg.broadcast {
            for (stage, label) in [
                (Stage::Hunted, "EXPOSED"),
                (Stage::Exposed, "GLOBAL EXPOSURE"),
            ] {
                let names: Vec<_> = feed
                    .statuses
                    .iter()
                    .filter(|(_, s)| **s == stage)
                    .map(|(&t, _)| team_name(t))
                    .collect();
                if !names.is_empty() {
                    lines.push(format!("{label} · {}", names.join(" / ")));
                }
            }
        } else {
            for &stage in feed.statuses.values() {
                let line = match stage {
                    Stage::Clear => continue,
                    Stage::Scent => "SCENT BUILDING — the arena is closing in",
                    Stage::Hunted => "EXPOSED — enemies can sense you",
                    Stage::Exposed => "EXPOSED — enemies can sense you",
                };
                lines.push(line.into());
            }
        }
    } else {
        if feed.previous != Eclipse::Day {
            feed.notice = Some(("ECLIPSE LIFTED · PRESSURE RESET".into(), time.elapsed_secs() + 4.));
        }
        feed.previous = Eclipse::Day;
        feed.pings.clear();
        feed.noise.clear();
        feed.statuses.clear();
    }
    if let Some((s, _)) = feed
        .notice
        .as_ref()
        .filter(|(_, until)| time.elapsed_secs() < *until && ctx.esports)
    {
        lines.push(s.clone());
    }
    if time.elapsed_secs() < feed.endgame_until && ctx.esports && ctx.in_progress() {
        lines.push("FINAL ZONE — THE CROWN IS IN PLAY".into());
    }
    for (mut text, mut vis) in &mut banners {
        set_visible(&mut vis, !lines.is_empty());
        set_text(&mut text, lines.join("\n"));
    }
    let pings: Vec<_> = feed.pings.values().collect();
    for (i, mut text) in &mut captions {
        if let Some(p) = pings.get(i.0) {
            set_text(&mut text, team_name(p.team));
        }
    }
    for (mark, mut node, mut vis) in &mut marks {
        let icon = match *mark {
            Mark::Ping(i) => pings
                .get(i)
                .map(|p| (
                    world_to_map(p.center),
                    p.uncertainty_radius * SIZE / (2. * MAP_HALF),
                )),
            Mark::Noise(i) => feed.noise.get(i).and_then(|n| {
                if cfg.broadcast {
                    return Some((world_to_map(n.pos), 2.5));
                }
                let from = ctx.view_pos?.0.xz();
                let d = (n.pos - from).normalize_or_zero();
                let extent = d.abs().max_element().max(0.001);
                Some((Vec2::splat(SIZE / 2.) + d / extent * (SIZE / 2. - 4.), 2.5))
            }),
        };
        set_visible(&mut vis, icon.is_some());
        if let Some((center, r)) = icon {
            node.left = px(center.x - r);
            node.top = px(center.y - r);
            node.width = px(r * 2.);
            node.height = px(r * 2.);
        }
    }
}
