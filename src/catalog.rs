//! Placeable body catalog: the solar system's planets plus a selection of real
//! exoplanets.
//!
//! Masses and radii are measured values where measurements exist. Where a body
//! does not transit, radius is a model estimate and mass is a *minimum* (`m
//! sin i`) from radial velocity — the `note` field says so. Nothing here has
//! ever been imaged at surface resolution, so exoplanet textures are visual
//! stand-ins borrowed from solar-system bodies of comparable type.

use bevy::prelude::*;

use crate::bodies::{RingSpec, PLANETS};

/// Reference masses and radii, SI.
pub const M_EARTH: f64 = 5.972e24;
pub const R_EARTH: f64 = 6.371e6;
pub const M_JUPITER: f64 = 1.898e27;
pub const R_JUPITER: f64 = 6.9911e7;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Group {
    SolarSystem,
    Exoplanet,
}

impl Group {
    pub fn label(self) -> &'static str {
        match self {
            Group::SolarSystem => "SOLAR SYSTEM",
            Group::Exoplanet => "EXOPLANETS",
        }
    }
}

/// A body that can be placed into the simulation.
#[derive(Clone)]
pub struct BodyTemplate {
    pub name: &'static str,
    /// Kilograms.
    pub mass: f64,
    /// Meters.
    pub radius: f64,
    pub texture: &'static str,
    pub tint: Color,
    /// One-line description shown under the name in the picker.
    pub note: &'static str,
    pub rotation_hours: f64,
    pub tilt_deg: f32,
    /// Ring system, if the body has one.
    pub rings: Option<RingSpec>,
    pub group: Group,
}

/// Real exoplanets. Rotation periods are the orbital period for bodies close
/// enough to be tidally locked, which is most of them.
pub const EXOPLANETS: &[BodyTemplate] = &[
    BodyTemplate {
        name: "Proxima Centauri b",
        mass: 1.07 * M_EARTH,   // minimum mass; does not transit
        radius: 1.03 * R_EARTH, // estimated
        texture: "textures/2k_mars.jpg",
        tint: Color::srgb(0.78, 0.45, 0.34),
        note: "Nearest exoplanet, 4.2 ly. Min mass",
        rotation_hours: 267.4,
        tilt_deg: 0.0,
        rings: None,
        group: Group::Exoplanet,
    },
    BodyTemplate {
        name: "TRAPPIST-1e",
        mass: 0.692 * M_EARTH,
        radius: 0.920 * R_EARTH,
        texture: "textures/2k_earth_daymap.jpg",
        tint: Color::srgb(0.42, 0.62, 0.72),
        note: "Rocky, in the habitable zone, 40 ly",
        rotation_hours: 146.4,
        tilt_deg: 0.0,
        rings: None,
        group: Group::Exoplanet,
    },
    BodyTemplate {
        name: "Kepler-452b",
        mass: 5.0 * M_EARTH, // model estimate from radius
        radius: 1.63 * R_EARTH,
        texture: "textures/2k_earth_daymap.jpg",
        tint: Color::srgb(0.48, 0.66, 0.55),
        note: "Super-Earth, 385-day year. Est. mass",
        rotation_hours: 24.0,
        tilt_deg: 23.0,
        rings: None,
        group: Group::Exoplanet,
    },
    BodyTemplate {
        name: "55 Cancri e",
        mass: 7.99 * M_EARTH,
        radius: 1.875 * R_EARTH,
        texture: "textures/2k_venus_surface.jpg",
        tint: Color::srgb(0.95, 0.55, 0.25),
        note: "Lava world, 18-hour year, 41 ly",
        rotation_hours: 17.7,
        tilt_deg: 0.0,
        rings: None,
        group: Group::Exoplanet,
    },
    BodyTemplate {
        name: "GJ 1214 b",
        mass: 6.55 * M_EARTH,
        radius: 2.68 * R_EARTH,
        texture: "textures/2k_neptune.jpg",
        tint: Color::srgb(0.40, 0.70, 0.68),
        note: "Mini-Neptune, thick hazy atmosphere",
        rotation_hours: 37.9,
        tilt_deg: 0.0,
        rings: None,
        group: Group::Exoplanet,
    },
    BodyTemplate {
        name: "K2-18 b",
        mass: 8.63 * M_EARTH,
        radius: 2.61 * R_EARTH,
        texture: "textures/2k_uranus.jpg",
        tint: Color::srgb(0.55, 0.75, 0.82),
        note: "Sub-Neptune, water vapour detected",
        rotation_hours: 790.6,
        tilt_deg: 0.0,
        rings: None,
        group: Group::Exoplanet,
    },
    BodyTemplate {
        name: "51 Pegasi b",
        mass: 0.46 * M_JUPITER,  // minimum mass
        radius: 1.9 * R_JUPITER, // estimated
        texture: "textures/2k_jupiter.jpg",
        tint: Color::srgb(0.85, 0.72, 0.50),
        note: "First exoplanet at a Sun-like star, 1995",
        rotation_hours: 101.5,
        tilt_deg: 0.0,
        rings: None,
        group: Group::Exoplanet,
    },
    BodyTemplate {
        name: "HD 209458 b",
        mass: 0.69 * M_JUPITER,
        radius: 1.38 * R_JUPITER,
        texture: "textures/2k_jupiter.jpg",
        tint: Color::srgb(0.90, 0.66, 0.42),
        note: "First transiting exoplanet, evaporating",
        rotation_hours: 84.5,
        tilt_deg: 0.0,
        rings: None,
        group: Group::Exoplanet,
    },
    BodyTemplate {
        name: "HD 189733 b",
        mass: 1.13 * M_JUPITER,
        radius: 1.13 * R_JUPITER,
        texture: "textures/2k_neptune.jpg",
        tint: Color::srgb(0.24, 0.38, 0.80),
        note: "Deep blue, 2 km/s winds, 64 ly",
        rotation_hours: 53.3,
        tilt_deg: 0.0,
        rings: None,
        group: Group::Exoplanet,
    },
    BodyTemplate {
        name: "WASP-12b",
        mass: 1.47 * M_JUPITER,
        radius: 1.90 * R_JUPITER,
        texture: "textures/2k_jupiter.jpg",
        tint: Color::srgb(0.85, 0.35, 0.28),
        note: "Being consumed by its star",
        rotation_hours: 26.2,
        tilt_deg: 0.0,
        rings: None,
        group: Group::Exoplanet,
    },
];

/// The full picker list: solar-system planets, then exoplanets.
///
/// Solar entries are derived from `PLANETS` rather than duplicated, so the two
/// cannot drift apart.
pub fn all_templates() -> Vec<BodyTemplate> {
    PLANETS
        .iter()
        .map(|spec| BodyTemplate {
            name: spec.name,
            mass: spec.mass,
            radius: spec.radius,
            texture: spec.texture,
            tint: spec.color,
            note: spec.note,
            rotation_hours: spec.rotation_hours,
            tilt_deg: spec.tilt_deg,
            rings: spec.rings,
            group: Group::SolarSystem,
        })
        .chain(EXOPLANETS.iter().cloned())
        .collect()
}

/// Catalog rows, resolved once at startup.
#[derive(Resource)]
pub struct Catalog(pub Vec<BodyTemplate>);

impl Default for Catalog {
    fn default() -> Self {
        Self(all_templates())
    }
}
