use bevy::prelude::*;

fn main() {
    App::new()
        .insert_resource(ClearColor(Color::srgb(0.06, 0.1, 0.24)))
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Survival of the Damned".to_string(),
                fit_canvas_to_parent: true,
                ..default()
            }),
            ..default()
        }))
        .add_systems(Startup, setup)
        .run();
}

fn setup(mut commands: Commands) {
    commands.spawn(Camera2d);

    commands.spawn((
        Sprite::from_color(Color::srgb(0.95, 0.4, 0.2), Vec2::splat(1.0)),
        Transform::from_xyz(0.0, 60.0, 0.0).with_scale(Vec3::new(140.0, 140.0, 1.0)),
    ));

    commands.spawn((
        Text2d::new("Survival of the Damned"),
        TextFont::from_font_size(42.0),
        TextColor(Color::WHITE),
        Transform::from_xyz(0.0, -70.0, 0.0),
    ));
}
