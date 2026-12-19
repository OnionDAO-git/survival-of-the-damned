use bevy::prelude::*;
use sotd_shared::power::PowerPadState;
use sotd_shared::protocol::PowerPad;

use super::{
    ACCENT, AMBER, DIM, HudCtx, HudSet, PANEL_EDGE, WHITE, label, layer, mmss, panel, set_color,
    set_text, set_visible,
};

const ROWS: usize = 3;

#[derive(Component)]
struct PowerRoot;

#[derive(Component)]
struct PowerRow(usize);

pub(super) fn build(app: &mut App) {
    app.add_systems(Startup, spawn)
        .add_systems(Update, update.in_set(HudSet::Update));
}

fn spawn(mut commands: Commands) {
    commands
        .spawn(layer("HUD power objectives", 11))
        .with_children(|layer| {
            layer
                .spawn((
                    PowerRoot,
                    panel(Node {
                        position_type: PositionType::Absolute,
                        left: px(16),
                        top: px(286),
                        width: px(220),
                        padding: UiRect::axes(px(9), px(7)),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(4),
                        ..default()
                    }),
                    BorderColor::all(PANEL_EDGE),
                    Visibility::Hidden,
                ))
                .with_children(|root| {
                    root.spawn(label("POWER OBJECTIVES", 11.0, ACCENT));
                    for index in 0..ROWS {
                        root.spawn((
                            PowerRow(index),
                            label("", 12.0, WHITE),
                            TextLayout::no_wrap(),
                        ));
                    }
                });
        });
}

fn update(
    ctx: Res<HudCtx>,
    pads: Query<&PowerPad>,
    mut root: Query<&mut Visibility, With<PowerRoot>>,
    mut rows: Query<(&PowerRow, &mut Text, &mut TextColor)>,
) {
    let visible = ctx.esports && ctx.in_progress();
    for mut visibility in &mut root {
        set_visible(&mut visibility, visible);
    }
    if !visible {
        return;
    }

    let mut entries = pads.iter().copied().collect::<Vec<_>>();
    entries.sort_by_key(|pad| {
        let priority = match pad.state {
            PowerPadState::Available => 0,
            PowerPadState::Announced => 1,
            PowerPadState::Waiting | PowerPadState::Cooldown => 2,
            PowerPadState::Exhausted => 3,
        };
        (priority, pad.time_remaining as i32, pad.id)
    });
    for (row, mut text, mut color) in &mut rows {
        let Some(pad) = entries.get(row.0) else {
            set_text(&mut text, "");
            continue;
        };
        let remaining = mmss(pad.time_remaining);
        let (status, tint) = match pad.state {
            PowerPadState::Waiting => (remaining, DIM),
            PowerPadState::Announced => (format!("IN {remaining}"), AMBER),
            PowerPadState::Available => ("AVAILABLE".to_string(), ACCENT),
            PowerPadState::Cooldown => (format!("RESPAWN {remaining}"), DIM),
            PowerPadState::Exhausted => ("SPENT".to_string(), DIM),
        };
        set_text(
            &mut text,
            format!("{}  ·  {status}", pad.kind.name().to_uppercase()),
        );
        set_color(&mut color, tint);
    }
}
