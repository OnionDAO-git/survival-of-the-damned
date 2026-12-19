//! Colors, per-biome atmosphere presets and small deterministic noise helpers.

use bevy::prelude::*;
use sotd_shared::map::Biome;

pub const BIOMES: [Biome; 5] = [Biome::Loop, Biome::Snow, Biome::Desert, Biome::Forest, Biome::Wasteland];

pub fn srgb(r: f32, g: f32, b: f32) -> Vec3 {
    let c = Color::srgb(r, g, b).to_linear();
    Vec3::new(c.red, c.green, c.blue)
}

pub fn lin(v: Vec3) -> Color {
    Color::linear_rgb(v.x, v.y, v.z)
}

/// Atmosphere preset for the biome the camera is in. Interpolated over time.
#[derive(Clone, Copy, Debug)]
pub struct Atmos {
    /// Fog + sky horizon color (linear).
    pub fog: Vec3,
    pub fog_start: f32,
    pub fog_end: f32,
    pub ambient: Vec3,
    pub ambient_brightness: f32,
    pub sun: Vec3,
    pub sun_lux: f32,
}

impl Atmos {
    pub fn lerp(&self, o: &Atmos, t: f32) -> Atmos {
        Atmos {
            fog: self.fog.lerp(o.fog, t),
            fog_start: self.fog_start + (o.fog_start - self.fog_start) * t,
            fog_end: self.fog_end + (o.fog_end - self.fog_end) * t,
            ambient: self.ambient.lerp(o.ambient, t),
            ambient_brightness: self.ambient_brightness + (o.ambient_brightness - self.ambient_brightness) * t,
            sun: self.sun.lerp(o.sun, t),
            sun_lux: self.sun_lux + (o.sun_lux - self.sun_lux) * t,
        }
    }
}

pub fn atmos(b: Biome) -> Atmos {
    match b {
        // Dusk over the city: violet haze, warm low sun.
        Biome::Loop => Atmos {
            fog: srgb(0.34, 0.27, 0.44),
            fog_start: 70.0,
            fog_end: 360.0,
            ambient: srgb(0.62, 0.58, 0.90),
            ambient_brightness: 1400.0,
            sun: srgb(1.0, 0.62, 0.42),
            sun_lux: 9000.0,
        },
        // Emerald aurora sky over ice.
        Biome::Snow => Atmos {
            fog: srgb(0.66, 0.80, 0.82),
            fog_start: 55.0,
            fog_end: 320.0,
            ambient: srgb(0.70, 0.88, 0.92),
            ambient_brightness: 1000.0,
            sun: srgb(1.0, 0.80, 0.70),
            sun_lux: 7000.0,
        },
        // Molten amber sky.
        Biome::Desert => Atmos {
            fog: srgb(0.86, 0.58, 0.34),
            fog_start: 70.0,
            fog_end: 380.0,
            ambient: srgb(1.0, 0.80, 0.62),
            ambient_brightness: 950.0,
            sun: srgb(1.0, 0.66, 0.38),
            sun_lux: 11000.0,
        },
        // Canopy mist: dense green-grey fog.
        Biome::Forest => Atmos {
            fog: srgb(0.36, 0.46, 0.38),
            fog_start: 35.0,
            fog_end: 230.0,
            ambient: srgb(0.70, 0.90, 0.72),
            ambient_brightness: 900.0,
            sun: srgb(1.0, 0.78, 0.55),
            sun_lux: 7500.0,
        },
        // Ash haze with a toxic violet tint.
        Biome::Wasteland => Atmos {
            fog: srgb(0.36, 0.32, 0.38),
            fog_start: 50.0,
            fog_end: 300.0,
            ambient: srgb(0.78, 0.72, 0.86),
            ambient_brightness: 850.0,
            sun: srgb(0.95, 0.75, 0.62),
            sun_lux: 7000.0,
        },
    }
}

/// Landmark beam / accent color per biome (linear, HDR).
pub fn beam_color(b: Biome) -> Vec3 {
    match b {
        Biome::Loop => Vec3::new(0.3, 2.4, 3.2),
        Biome::Snow => Vec3::new(0.4, 3.2, 1.6),
        Biome::Desert => Vec3::new(3.2, 1.8, 0.4),
        Biome::Forest => Vec3::new(1.0, 3.0, 0.6),
        Biome::Wasteland => Vec3::new(2.4, 0.5, 3.2),
    }
}

// ---------- noise ----------

pub fn hash_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

pub fn hash2(ix: i32, iz: i32, seed: u32) -> f32 {
    let h = hash_u32((ix as u32).wrapping_mul(0x9E37_79B1) ^ hash_u32((iz as u32).wrapping_add(seed.wrapping_mul(0x85EB_CA77))));
    (h & 0x00FF_FFFF) as f32 / 16_777_215.0
}

/// Smooth value noise in [0, 1] at `scale` meters per cell.
pub fn value_noise(p: Vec2, scale: f32, seed: u32) -> f32 {
    let q = p / scale;
    let (fx, fz) = (q.x.floor(), q.y.floor());
    let (ix, iz) = (fx as i32, fz as i32);
    let (tx, tz) = (q.x - fx, q.y - fz);
    let (sx, sz) = (tx * tx * (3.0 - 2.0 * tx), tz * tz * (3.0 - 2.0 * tz));
    let a = hash2(ix, iz, seed);
    let b = hash2(ix + 1, iz, seed);
    let c = hash2(ix, iz + 1, seed);
    let d = hash2(ix + 1, iz + 1, seed);
    let top = a + (b - a) * sx;
    let bot = c + (d - c) * sx;
    top + (bot - top) * sz
}

/// Hashed hue for remote players' body colors (quantized to keep the material count bounded).
pub const PLAYER_HUES: u32 = 12;

pub fn player_hue_bucket(client_id: u64) -> u32 {
    hash_u32((client_id ^ (client_id >> 32)) as u32) % PLAYER_HUES
}
