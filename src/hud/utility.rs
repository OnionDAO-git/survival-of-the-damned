use super::*;
use sotd_shared::{
    consts::PICKUP_RANGE,
    protocol::{RelayCore, RelayCoreState},
    utility::*,
};

#[derive(Component)]
struct Hint;

pub(super) fn build(app: &mut App) {
    app.add_systems(Startup, |mut commands: Commands| {
        commands.spawn((
            Hint,
            label("", 14., ACCENT),
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                left: px(24),
                bottom: px(151),
                ..default()
            },
        ));
    })
    .add_systems(Update, update.in_set(HudSet::Update));
}

fn update(
    ctx: Res<HudCtx>,
    slots: Query<(&Player, &UtilitySlot)>,
    pads: Query<&TacticalPad>,
    cores: Query<&RelayCore>,
    mut hint: Query<(&mut Text, &mut Visibility), With<Hint>>,
) {
    let Ok((mut text, mut vis)) = hint.single_mut() else { return };
    let msg = if !ctx.esports || !ctx.playing() || !ctx.in_progress() {
        None
    } else if let Some((player, slot)) = ctx.local.and_then(|e| slots.get(e).ok()) {
        let carrying = cores
            .iter()
            .any(|c| c.state == RelayCoreState::Carried && c.carrier_client_id == Some(player.client_id));
        let action = match slot.kind {
            Utility::Grapple => "aim at a surface",
            Utility::Thumper => "lure active hunter",
            Utility::Cryo => "boost shield",
            Utility::Smoke => "cloak",
            Utility::Trap => "place trap",
        };
        Some(if slot.kind.usable(carrying) {
            format!("{} ×{} · [G] {action}", slot.kind.label(), slot.charges)
        } else {
            format!("{} · unavailable while carrying a core", slot.kind.label())
        })
    } else {
        pads.iter()
            .map(|p| (ctx.pos.distance(Vec3::new(p.pos.x, 0., p.pos.y)), p))
            .filter(|(d, _)| *d < 16.)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(d, p)| {
                if !p.ready {
                    format!("{} · recharging", p.kind.label())
                } else if d <= PICKUP_RANGE {
                    format!("[G] Collect {}", p.kind.label())
                } else {
                    format!("{} · {:.0} m", p.kind.label(), d)
                }
            })
    };
    set_visible(&mut vis, msg.is_some());
    if let Some(msg) = msg {
        set_text(&mut text, msg);
    }
}
