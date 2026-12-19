/// Server simulation rate (FixedUpdate) and client input send rate.
pub const TICK_HZ: f64 = 30.0;
pub const TICK_DT: f32 = 1.0 / TICK_HZ as f32;

pub const MAP_HALF: f32 = 300.0;
pub const LOOP_RADIUS: f32 = 70.0;
pub const RIVER_INNER: f32 = 70.0;
pub const RIVER_OUTER: f32 = 82.0;
pub const BRIDGE_HALF_WIDTH: f32 = 5.0;
pub const PLAZA_RADIUS: f32 = 20.0;

pub const PLAYER_RADIUS: f32 = 0.4;
pub const PLAYER_HEIGHT: f32 = 1.8;
/// Hit cylinder radius used by `combat::raycast_player`.
pub const PLAYER_HIT_RADIUS: f32 = 0.45;
/// Hits above `pos.y + HEADSHOT_HEIGHT` are headshots (2x damage).
pub const HEADSHOT_HEIGHT: f32 = 1.5;
pub const HEADSHOT_MULT: f32 = 2.0;
pub const EYE_HEIGHT: f32 = 1.6;
pub const MUZZLE_HEIGHT: f32 = 1.5;

pub const WALK_SPEED: f32 = 5.0;
pub const SPRINT_SPEED: f32 = 8.0;
pub const JUMP_VELOCITY: f32 = 6.0;
pub const GRAVITY: f32 = 20.0;
pub const DROP_HEIGHT: f32 = 60.0;
pub const DROP_FALL_SPEED: f32 = 12.0;
pub const DROP_STEER_SPEED: f32 = 10.0;
pub const DROP_MIN_R: f32 = 110.0;
pub const DROP_MAX_R: f32 = 280.0;

pub const MAX_HP: f32 = 100.0;
pub const ESPORTS_START_SHIELD: f32 = 25.0;
pub const ESPORTS_MAX_SHIELD: f32 = 50.0;
pub const ESPORTS_SHIELD_DELAY: f32 = 7.0;
pub const ESPORTS_SHIELD_RATE: f32 = 15.0;
pub const START_RESERVE: u16 = 36;
pub const AMMO_PICKUP: u16 = 30;
pub const MEDKIT_HEAL: f32 = 50.0;
pub const MEDKIT_COOLDOWN: f32 = 4.0;
pub const PICKUP_RANGE: f32 = 2.5;
/// Max distance between the reported camera ray origin and the shooter.
pub const MAX_FIRE_ORIGIN_DIST: f32 = 5.0;
pub const LOOT_COUNT: usize = 250;

pub const MAX_CLIENTS: usize = 48;
pub const END_RESTART_DELAY: f32 = 10.0;
