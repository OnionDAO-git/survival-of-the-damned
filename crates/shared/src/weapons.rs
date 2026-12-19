use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WeaponKind {
    Pistol,
    Smg,
    Rifle,
    Shotgun,
    Sniper,
}

#[derive(Clone, Copy, Debug)]
pub struct WeaponStats {
    pub damage: f32,
    /// Minimum seconds between shots.
    pub fire_interval: f32,
    pub mag: u16,
    pub reload: f32,
    /// Max cone half-angle in radians applied per pellet.
    pub spread: f32,
    pub pellets: u8,
    pub range: f32,
    /// Full-auto (hold to fire) vs click per shot or burst.
    pub auto: bool,
}

impl WeaponKind {
    pub const ALL: [WeaponKind; 5] = [Self::Pistol, Self::Smg, Self::Rifle, Self::Shotgun, Self::Sniper];
    /// Loot rarity weights, parallel to `ALL`.
    pub const LOOT_WEIGHTS: [u32; 5] = [30, 25, 18, 20, 7];

    pub const fn stats(self) -> WeaponStats {
        match self {
            Self::Pistol => WeaponStats { damage: 20.0, fire_interval: 0.25, mag: 6, reload: 1.2, spread: 0.010, pellets: 1, range: 80.0, auto: false },
            Self::Smg => WeaponStats { damage: 14.0, fire_interval: 0.08, mag: 30, reload: 1.8, spread: 0.035, pellets: 1, range: 60.0, auto: true },
            Self::Rifle => WeaponStats { damage: 22.0, fire_interval: 0.12, mag: 30, reload: 2.2, spread: 0.015, pellets: 1, range: 150.0, auto: false },
            Self::Shotgun => WeaponStats { damage: 10.0, fire_interval: 0.9, mag: 6, reload: 2.6, spread: 0.09, pellets: 8, range: 30.0, auto: false },
            Self::Sniper => WeaponStats { damage: 90.0, fire_interval: 1.4, mag: 5, reload: 3.0, spread: 0.0, pellets: 1, range: 300.0, auto: false },
        }
    }

    /// Competitive-ruleset tuning. Standard mode intentionally keeps the faster arcade TTK above.
    pub const fn esports_stats(self) -> WeaponStats {
        match self {
            Self::Pistol => WeaponStats { damage: 18.0, fire_interval: 0.22, mag: 12, reload: 1.2, spread: 0.010, pellets: 1, range: 80.0, auto: false },
            Self::Smg => WeaponStats { damage: 12.0, fire_interval: 0.085, mag: 32, reload: 1.8, spread: 0.032, pellets: 1, range: 60.0, auto: true },
            Self::Rifle => WeaponStats { damage: 16.0, fire_interval: 0.13, mag: 30, reload: 2.1, spread: 0.014, pellets: 1, range: 150.0, auto: false },
            Self::Shotgun => WeaponStats { damage: 8.0, fire_interval: 0.95, mag: 6, reload: 2.6, spread: 0.085, pellets: 8, range: 30.0, auto: false },
            Self::Sniper => WeaponStats { damage: 95.0, fire_interval: 1.5, mag: 5, reload: 3.0, spread: 0.0, pellets: 1, range: 300.0, auto: false },
        }
    }

    pub const fn stats_for_mode(self, esports: bool) -> WeaponStats {
        if esports { self.esports_stats() } else { self.stats() }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Pistol => "Conductor's Snub",
            Self::Smg => "SMG",
            Self::Rifle => "Geiger Carbine",
            Self::Shotgun => "Bridgehead Trench Gun",
            Self::Sniper => "Slugger '703' Pipe Rifle",
        }
    }
}
