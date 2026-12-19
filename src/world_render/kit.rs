//! Shared meshes, materials and procedural textures (created once, reused by every visual).

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use sotd_shared::weapons::WeaponKind;

use super::geo::Geo;
use super::palette::{PLAYER_HUES, hash_u32, srgb};

#[derive(Resource)]
pub struct RenderKit {
    pub cube: Handle<Mesh>,
    pub sphere: Handle<Mesh>,
    pub capsule: Handle<Mesh>,
    /// Unit-radius cylinder, base at y = 0, height 1 (capped).
    pub cylinder: Handle<Mesh>,
    /// Unit-radius open tube, base at y = 0, height 1, UV u wraps 48x around.
    pub tube: Handle<Mesh>,
    /// Unit dome (upper hemisphere), base at y = 0.
    pub dome: Handle<Mesh>,
    /// 2x2 m flat quad facing up, UVs 0..1 (used with the radial glow texture).
    pub glow_quad: Handle<Mesh>,

    pub player_local: Handle<StandardMaterial>,
    pub player_hues: Vec<Handle<StandardMaterial>>,
    pub player_dark: Handle<StandardMaterial>,
    pub player_skin: Handle<StandardMaterial>,
    pub player_visor: Handle<StandardMaterial>,
    pub backpack: Handle<StandardMaterial>,
    pub parachute: Handle<StandardMaterial>,
    pub rope: Handle<StandardMaterial>,

    pub weapon: [Handle<StandardMaterial>; 5],
    pub ammo: Handle<StandardMaterial>,
    pub medkit: Handle<StandardMaterial>,
    pub medkit_cross: Handle<StandardMaterial>,
    pub glow_weapon: [Handle<StandardMaterial>; 5],
    pub glow_ammo: Handle<StandardMaterial>,
    pub glow_medkit: Handle<StandardMaterial>,

    pub tracer: Handle<StandardMaterial>,
    pub muzzle: Handle<StandardMaterial>,
    pub spark: Handle<StandardMaterial>,
    pub spark_hit: Handle<StandardMaterial>,

    pub zone_wall: Handle<StandardMaterial>,
    pub zone_next: Handle<StandardMaterial>,
}

pub fn weapon_index(w: WeaponKind) -> usize {
    match w {
        WeaponKind::Pistol => 0,
        WeaponKind::Smg => 1,
        WeaponKind::Shotgun => 2,
        WeaponKind::Rifle => 3,
        WeaponKind::Sniper => 4,
    }
}

/// Rarity colors (sRGB), indexed by `weapon_index`: Pistol white, SMG green, Shotgun blue,
/// Rifle purple, Sniper gold.
const RARITY: [(f32, f32, f32); 5] = [(0.92, 0.92, 0.95), (0.25, 0.9, 0.35), (0.25, 0.55, 1.0), (0.72, 0.35, 1.0), (1.0, 0.78, 0.2)];

fn unlit(color: Color, alpha: AlphaMode) -> StandardMaterial {
    StandardMaterial { base_color: color, unlit: true, alpha_mode: alpha, ..default() }
}

fn lit(color: Color, rough: f32, emissive: f32) -> StandardMaterial {
    let e = color.to_linear() * emissive;
    StandardMaterial { base_color: color, perceptual_roughness: rough, emissive: e, ..default() }
}

impl FromWorld for RenderKit {
    fn from_world(world: &mut World) -> Self {
        let storm = world.resource_mut::<Assets<Image>>().add(storm_texture());
        let radial = world.resource_mut::<Assets<Image>>().add(radial_texture());
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
        let sphere = meshes.add(Sphere::new(1.0).mesh().uv(16, 10));
        let capsule = meshes.add(Capsule3d::new(0.3, 0.75));
        let mut g = Geo::new();
        g.add_cylinder(Vec3::ZERO, 1.0, 1.0, 20, true, false);
        let cylinder = meshes.add(g.into_mesh());
        let tube = meshes.add(tube_mesh(96, 48.0));
        let mut g = Geo::new();
        g.add_ellipsoid(Vec3::ZERO, Vec3::ONE, 16, 6, true);
        let dome = meshes.add(g.into_mesh());
        let glow_quad = meshes.add(Plane3d::new(Vec3::Y, Vec2::ONE).mesh());

        let mut mats = world.resource_mut::<Assets<StandardMaterial>>();
        let player_local = mats.add(lit(Color::srgb(0.1, 0.85, 0.78), 0.5, 0.25));
        let player_hues = (0..PLAYER_HUES)
            .map(|i| {
                let hue = i as f32 / PLAYER_HUES as f32 * 360.0;
                mats.add(lit(Color::hsl(hue, 0.75, 0.55), 0.55, 0.12))
            })
            .collect();
        let player_dark = mats.add(lit(Color::srgb(0.08, 0.08, 0.1), 0.4, 0.0));
        let player_skin = mats.add(lit(Color::srgb(0.85, 0.68, 0.55), 0.7, 0.05));
        let player_visor = mats.add(StandardMaterial {
            base_color: Color::srgb(0.02, 0.02, 0.03),
            emissive: LinearRgba::rgb(0.2, 1.4, 1.6),
            perceptual_roughness: 0.2,
            ..default()
        });
        let backpack = mats.add(lit(Color::srgb(0.25, 0.27, 0.18), 0.8, 0.0));
        let parachute = mats.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.42, 0.12),
            emissive: LinearRgba::rgb(0.25, 0.08, 0.02),
            double_sided: true,
            cull_mode: None,
            perceptual_roughness: 0.8,
            ..default()
        });
        let rope = mats.add(lit(Color::srgb(0.85, 0.85, 0.8), 0.9, 0.0));

        let weapon = RARITY.map(|(r, g, b)| mats.add(lit(Color::srgb(r, g, b), 0.35, 0.35)));
        let glow = |mats: &mut Assets<StandardMaterial>, c: Vec3| {
            mats.add(StandardMaterial { base_color_texture: Some(radial.clone()), ..unlit(Color::linear_rgba(c.x, c.y, c.z, 1.0), AlphaMode::Add) })
        };
        let glow_weapon = RARITY.map(|(r, g, b)| glow(&mut mats, srgb(r, g, b) * 0.7));
        let ammo = mats.add(lit(Color::srgb(1.0, 0.82, 0.15), 0.45, 0.3));
        let glow_ammo = glow(&mut mats, srgb(1.0, 0.8, 0.2) * 0.6);
        let medkit = mats.add(lit(Color::srgb(0.95, 0.95, 0.95), 0.5, 0.25));
        let medkit_cross = mats.add(lit(Color::srgb(0.9, 0.06, 0.06), 0.5, 0.6));
        let glow_medkit = glow(&mut mats, srgb(1.0, 0.3, 0.3) * 0.65);

        let tracer = mats.add(StandardMaterial { fog_enabled: false, ..unlit(Color::linear_rgb(9.0, 7.5, 3.5), AlphaMode::Opaque) });
        let muzzle = mats.add(unlit(Color::linear_rgb(12.0, 8.0, 3.0), AlphaMode::Opaque));
        let spark = mats.add(unlit(Color::linear_rgb(6.0, 4.5, 2.5), AlphaMode::Opaque));
        let spark_hit = mats.add(unlit(Color::linear_rgb(10.0, 0.6, 0.4), AlphaMode::Opaque));

        let zone_wall = mats.add(StandardMaterial {
            base_color: Color::linear_rgba(1.4, 0.22, 1.7, 0.4),
            base_color_texture: Some(storm),
            unlit: true,
            double_sided: true,
            cull_mode: None,
            alpha_mode: AlphaMode::Blend,
            fog_enabled: false,
            ..default()
        });
        let zone_next = mats.add(StandardMaterial {
            base_color: Color::linear_rgba(1.0, 1.0, 1.0, 0.35),
            unlit: true,
            double_sided: true,
            cull_mode: None,
            alpha_mode: AlphaMode::Blend,
            ..default()
        });

        Self {
            cube,
            sphere,
            capsule,
            cylinder,
            tube,
            dome,
            glow_quad,
            player_local,
            player_hues,
            player_dark,
            player_skin,
            player_visor,
            backpack,
            parachute,
            rope,
            weapon,
            ammo,
            medkit,
            medkit_cross,
            glow_weapon,
            glow_ammo,
            glow_medkit,
            tracer,
            muzzle,
            spark,
            spark_hit,
            zone_wall,
            zone_next,
        }
    }
}

/// Open tube (no caps), radius 1, y in [0, 1]. Vertex alpha fades toward the top.
fn tube_mesh(segs: u32, u_repeats: f32) -> Mesh {
    let mut g = Geo::with_colors();
    let rows = [0.0f32, 0.15, 0.6, 1.0];
    let alphas = [1.0f32, 0.9, 0.55, 0.0];
    for i in 0..=segs {
        let t = i as f32 / segs as f32;
        let a = t * std::f32::consts::TAU;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        for (y, al) in rows.iter().zip(alphas) {
            g.color = [1.0, 1.0, 1.0, al];
            g.push(d + Vec3::Y * *y, d, Vec2::new(t * u_repeats, 1.0 - *y));
        }
    }
    let n = rows.len() as u32;
    for i in 0..segs {
        for r in 0..n - 1 {
            let a = i * n + r;
            let mid = (i as f32 + 0.5) / segs as f32 * std::f32::consts::TAU;
            g.quad(a, a + n, a + n + 1, a + 1, Vec3::new(mid.cos(), 0.0, mid.sin()));
        }
    }
    g.into_mesh()
}

pub fn repeat_sampler(filter: ImageFilterMode) -> ImageSampler {
    ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        mag_filter: filter,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    })
}

pub fn make_image(w: u32, h: u32, data: Vec<u8>, filter: ImageFilterMode) -> Image {
    let mut img = Image::new(
        Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    img.sampler = repeat_sampler(filter);
    img
}

/// Wavy vertical storm streaks (white, varying alpha/brightness); tinted by the material.
fn storm_texture() -> Image {
    let (w, h) = (64u32, 64u32);
    let mut data = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let fy = y as f32 / h as f32;
            let fx = x as f32 / w as f32;
            let wave = (fx * std::f32::consts::TAU * 3.0 + fy * 9.0).sin() * 0.5 + 0.5;
            let streak = ((fx * 23.0 + (fy * std::f32::consts::TAU).sin() * 0.6).fract() - 0.5).abs() * 2.0;
            let n = (hash_u32(x * 7919 + y * 104_729) & 255) as f32 / 255.0;
            let v = (0.45 + 0.35 * wave + 0.25 * (1.0 - streak).powi(3) + 0.1 * n).clamp(0.0, 1.0);
            let b = (v * 255.0) as u8;
            data.extend([b, b, b, (v * 0.8 * 255.0) as u8 + 40]);
        }
    }
    make_image(w, h, data, ImageFilterMode::Linear)
}

/// Soft radial falloff (white, alpha = brightness) for additive glow decals.
fn radial_texture() -> Image {
    let n = 64u32;
    let mut data = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let d = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) / n as f32 * 2.0 - Vec2::ONE;
            let r = d.length();
            let v = ((1.0 - r).max(0.0)).powf(1.6) + if (0.82..0.9).contains(&r) { 0.35 } else { 0.0 };
            let b = (v.min(1.0) * 255.0) as u8;
            data.extend([b, b, b, b]);
        }
    }
    let mut img = make_image(n, n, data, ImageFilterMode::Linear);
    img.sampler = ImageSampler::linear();
    img
}
