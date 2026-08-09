//! Body spawning and the real solar-system preset.

use std::collections::VecDeque;

use bevy::math::{DQuat, DVec3};
use bevy::prelude::*;

use crate::physics::*;

/// Display colour for a body, shared by its trail and its orbit line.
#[derive(Component, Clone, Copy)]
pub struct BodyTint(pub Color);

/// Rendered orbit history for a body.
#[derive(Component)]
pub struct Trail {
    /// Samples in **physics** space (meters). Render space is re-centred as the
    /// camera moves, so storing render positions here would smear the trail
    /// every time the origin shifts.
    pub points: VecDeque<DVec3>,
    pub max_points: usize,
}

impl Default for Trail {
    fn default() -> Self {
        Self {
            points: VecDeque::new(),
            max_points: 512,
        }
    }
}

/// Axial spin. Independent of the orbital simulation — purely visual, so that
/// the surface textures read as rotating planets rather than decals.
#[derive(Component)]
pub struct Spin {
    /// Sidereal rotation period, seconds.
    pub period: f64,
    /// Obliquity relative to the ecliptic, radians. Values past 90° (Venus,
    /// Uranus) are what make those two appear to rotate retrograde.
    pub tilt: f32,
}

/// A ring system, described relative to the planet it belongs to.
#[derive(Clone, Copy)]
pub struct RingSpec {
    pub texture: &'static str,
    /// Inner edge, in planet radii.
    pub inner: f32,
    /// Outer edge, in planet radii.
    pub outer: f32,
}

/// The same thing with its texture already resolved, ready to spawn.
pub struct RingSpawn {
    pub texture: Handle<Image>,
    pub inner: f32,
    pub outer: f32,
}

/// Shared handles so every spawn path reuses one sphere mesh.
#[derive(Resource)]
pub struct BodyAssets {
    pub sphere: Handle<Mesh>,
}

/// Whether orbit trails are drawn (toggled with `T`).
#[derive(Resource)]
pub struct ShowTrails(pub bool);

impl Default for ShowTrails {
    fn default() -> Self {
        Self(true)
    }
}

/// Keplerian description of a planet, used only at spawn time to derive an
/// initial state vector. After that the simulation is pure Newtonian n-body and
/// these elements are never consulted again — orbits are free to evolve.
pub struct PlanetSpec {
    pub name: &'static str,
    pub mass: f64,
    /// True radius, meters.
    pub radius: f64,
    /// Semi-major axis, meters.
    pub semi_major: f64,
    pub eccentricity: f64,
    /// Inclination to the ecliptic, degrees.
    pub inclination_deg: f64,
    /// Where along its orbit to start, degrees. Purely to spread bodies out.
    pub phase_deg: f64,
    /// Tint for this body's trail (orbit lines are uniformly grey).
    pub color: Color,
    /// Surface texture, relative to `assets/`.
    pub texture: &'static str,
    /// One-line description, shown in the picker.
    pub note: &'static str,
    /// Sidereal rotation period, hours.
    pub rotation_hours: f64,
    /// Obliquity, degrees.
    pub tilt_deg: f32,
    /// Ring system, if the planet has one.
    pub rings: Option<RingSpec>,
}

pub const SUN_MASS: f64 = 1.988_92e30;
pub const SUN_RADIUS: f64 = 6.963_4e8;

/// Real masses, radii and orbital elements (J2000-ish, rounded).
pub const PLANETS: &[PlanetSpec] = &[
    PlanetSpec {
        name: "Mercury",
        mass: 3.301e23,
        radius: 2.439_7e6,
        semi_major: 5.791e10,
        eccentricity: 0.2056,
        inclination_deg: 7.00,
        phase_deg: 0.0,
        color: Color::srgb(0.62, 0.58, 0.54),
        texture: "textures/2k_mercury.jpg",
        note: "Smallest planet, no atmosphere",
        rotation_hours: 1407.6,
        tilt_deg: 0.03,
        rings: None,
    },
    PlanetSpec {
        name: "Venus",
        mass: 4.867e24,
        radius: 6.051_8e6,
        semi_major: 1.082_1e11,
        eccentricity: 0.0068,
        inclination_deg: 3.39,
        phase_deg: 55.0,
        color: Color::srgb(0.90, 0.78, 0.55),
        texture: "textures/2k_venus_surface.jpg",
        note: "Runaway greenhouse, 464 C surface",
        rotation_hours: 5832.5,
        tilt_deg: 177.4,
        rings: None,
    },
    PlanetSpec {
        name: "Earth",
        mass: 5.972e24,
        radius: 6.371e6,
        semi_major: 1.496e11,
        eccentricity: 0.0167,
        inclination_deg: 0.00,
        phase_deg: 120.0,
        color: Color::srgb(0.25, 0.45, 0.85),
        texture: "textures/2k_earth_daymap.jpg",
        note: "The only known inhabited world",
        rotation_hours: 23.93,
        tilt_deg: 23.44,
        rings: None,
    },
    PlanetSpec {
        name: "Mars",
        mass: 6.417e23,
        radius: 3.389_5e6,
        semi_major: 2.279_4e11,
        eccentricity: 0.0934,
        inclination_deg: 1.85,
        phase_deg: 200.0,
        color: Color::srgb(0.80, 0.36, 0.22),
        texture: "textures/2k_mars.jpg",
        note: "Thin CO2 atmosphere, polar ice",
        rotation_hours: 24.62,
        tilt_deg: 25.19,
        rings: None,
    },
    PlanetSpec {
        name: "Jupiter",
        mass: 1.898e27,
        radius: 6.991_1e7,
        semi_major: 7.785_7e11,
        eccentricity: 0.0489,
        inclination_deg: 1.30,
        phase_deg: 290.0,
        color: Color::srgb(0.78, 0.66, 0.52),
        texture: "textures/2k_jupiter.jpg",
        note: "Most massive planet, 318x Earth",
        rotation_hours: 9.93,
        tilt_deg: 3.13,
        rings: None,
    },
    PlanetSpec {
        name: "Saturn",
        mass: 5.683e26,
        radius: 5.823_2e7,
        semi_major: 1.433_5e12,
        eccentricity: 0.0565,
        inclination_deg: 2.49,
        phase_deg: 30.0,
        color: Color::srgb(0.87, 0.80, 0.61),
        texture: "textures/2k_saturn.jpg",
        note: "Least dense planet, would float",
        rotation_hours: 10.66,
        tilt_deg: 26.73,
        rings: Some(RingSpec {
            texture: "textures/2k_saturn_ring_alpha.png",
            // C ring inner edge to A ring outer edge, over Saturn's mean radius.
            inner: 1.24,
            outer: 2.35,
        }),
    },
    PlanetSpec {
        name: "Uranus",
        mass: 8.681e25,
        radius: 2.536_2e7,
        semi_major: 2.872_5e12,
        eccentricity: 0.0457,
        inclination_deg: 0.77,
        phase_deg: 160.0,
        color: Color::srgb(0.56, 0.79, 0.83),
        texture: "textures/2k_uranus.jpg",
        note: "Tipped on its side, 98 deg tilt",
        rotation_hours: 17.24,
        tilt_deg: 97.77,
        rings: None,
    },
    PlanetSpec {
        name: "Neptune",
        mass: 1.024e26,
        radius: 2.462_2e7,
        semi_major: 4.495_1e12,
        eccentricity: 0.0113,
        inclination_deg: 1.77,
        phase_deg: 250.0,
        color: Color::srgb(0.30, 0.45, 0.85),
        texture: "textures/2k_neptune.jpg",
        note: "Windiest planet, 2100 km/h storms",
        rotation_hours: 16.11,
        tilt_deg: 28.32,
        rings: None,
    },
];

pub struct BodiesPlugin;

impl Plugin for BodiesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ShowTrails>()
            .add_systems(
                Startup,
                (
                    init_assets,
                    (spawn_solar_system, spawn_alpha_centauri, spawn_starfield),
                )
                    .chain(),
            )
            .add_systems(
                Update,
                (
                    record_trails,
                    draw_trails,
                    draw_body_markers,
                    draw_distant_stars,
                    follow_camera,
                    spin_bodies,
                ),
            );
    }
}

fn init_assets(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.insert_resource(BodyAssets {
        // A UV sphere, not an icosphere: equirectangular surface maps need
        // longitude/latitude UVs, which `ico` does not provide.
        //
        // Bevy generates that sphere Z-up (`z = r * sin(stack_angle)`), so its
        // poles land on ±Z while the world is Y-up — the planet ends up lying on
        // its side with a pole aimed at the star. Rotating -90° about X carries
        // +Z to +Y, standing the mesh upright. Baking it into the mesh once
        // keeps every downstream rotation (axial tilt, spin) natural.
        sphere: meshes.add(
            Sphere::new(1.0)
                .mesh()
                .uv(48, 32)
                .rotated_by(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
        ),
    });
}

/// Marks the backdrop sphere, which is kept centred on the camera.
#[derive(Component)]
struct Starfield;

/// Beyond this render distance a body is too far to draw as geometry, and is
/// shown as a sky point instead.
const SKY_THRESHOLD: f32 = 80_000.0;

/// Where sky points are drawn: well inside the backdrop sphere so they occlude
/// it, and far beyond any real geometry so they never occlude that.
const SKY_DISTANCE: f32 = 60_000.0;

/// A large inverted sphere carrying a Milky Way panorama, so the scene sits in
/// a starfield rather than flat black.
fn spawn_starfield(
    mut commands: Commands,
    assets: Res<BodyAssets>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    asset_server: Res<AssetServer>,
) {
    commands.spawn((
        Starfield,
        Mesh3d(assets.sphere.clone()),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color_texture: Some(asset_server.load("textures/2k_stars_milky_way.jpg")),
            // Unlit and back-face-visible so it reads as a backdrop seen from
            // the inside, unaffected by the star's lighting.
            unlit: true,
            cull_mode: None,
            ..default()
        })),
        // Comfortably outside Neptune (~4500 units) but inside the far plane.
        Transform::from_scale(Vec3::splat(120_000.0)),
    ));
}

/// Rotate bodies on their axes. Driven by simulated time, so it honours pause
/// and the time scale.
fn spin_bodies(settings: Res<SimSettings>, mut bodies: Query<(&Spin, &mut Transform)>) {
    for (spin, mut transform) in &mut bodies {
        let turns = settings.elapsed / spin.period;
        let obliquity = Quat::from_rotation_z(spin.tilt.to_radians());
        transform.rotation =
            obliquity * Quat::from_rotation_y((turns * std::f64::consts::TAU) as f32);
    }
}

/// Derive a state vector from orbital elements, starting the body at aphelion.
///
/// At an orbit's apsides the velocity is exactly perpendicular to the radius,
/// which makes this the one place the state vector falls out of vis-viva with
/// no extra angle solving.
fn state_from_elements(spec: &PlanetSpec, central_mass: f64) -> (DVec3, DVec3) {
    let r_aphelion = spec.semi_major * (1.0 + spec.eccentricity);
    let speed = vis_viva(central_mass, r_aphelion, spec.semi_major);

    // Orbit built in the XZ plane, then tilted and rotated into place.
    //
    // Velocity is along -Z so that angular momentum (r x v) points along +Y.
    // With +Z the whole preset orbits retrograde, which both disagrees with
    // interactively placed bodies and makes every reported inclination come out
    // as (180 - i).
    let pos_local = DVec3::X * r_aphelion;
    let vel_local = DVec3::NEG_Z * speed;

    let tilt = DQuat::from_rotation_x(spec.inclination_deg.to_radians());
    let phase = DQuat::from_rotation_y(spec.phase_deg.to_radians());
    let rotation = phase * tilt;

    (rotation * pos_local, rotation * vel_local)
}

pub fn spawn_solar_system(
    mut commands: Commands,
    assets: Res<BodyAssets>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    asset_server: Res<AssetServer>,
) {
    spawn_star(
        &mut commands,
        &assets,
        &mut materials,
        StarSpawn {
            name: "Sun".into(),
            mass: SUN_MASS,
            radius: SUN_RADIUS,
            position: DVec3::ZERO,
            velocity: DVec3::ZERO,
            texture: asset_server.load("textures/2k_sun.jpg"),
            tint: Color::srgb(1.0, 0.85, 0.45),
            emissive: LinearRgba::rgb(3.0, 2.2, 0.9),
            light: Color::srgb(1.0, 0.96, 0.9),
            spin: Spin {
                period: 25.38 * 86_400.0,
                tilt: 7.25,
            },
        },
    );

    for spec in PLANETS {
        let (position, velocity) = state_from_elements(spec, SUN_MASS);
        spawn_planet(
            &mut commands,
            &assets,
            &mut materials,
            &mut meshes,
            BodySpawn {
                name: spec.name.to_string(),
                mass: spec.mass,
                radius: spec.radius,
                position,
                velocity,
                tint: spec.color,
                texture: asset_server.load(spec.texture),
                spin: Spin {
                    period: spec.rotation_hours * 3_600.0,
                    tilt: spec.tilt_deg,
                },
                rings: spec.rings.map(|ring| RingSpawn {
                    texture: asset_server.load(ring.texture),
                    inner: ring.inner,
                    outer: ring.outer,
                }),
            },
        );
    }
}

/// Everything needed to bring a body into the world.
pub struct BodySpawn {
    pub name: String,
    pub mass: f64,
    /// True radius, meters.
    pub radius: f64,
    pub position: DVec3,
    pub velocity: DVec3,
    /// Trail colour. Orbit lines are drawn uniformly grey, not tinted.
    pub tint: Color,
    pub texture: Handle<Image>,
    pub spin: Spin,
    pub rings: Option<RingSpawn>,
}

/// Spawn a body. Shared by the preset loader and interactive placement.
pub fn spawn_planet(
    commands: &mut Commands,
    assets: &BodyAssets,
    materials: &mut Assets<StandardMaterial>,
    meshes: &mut Assets<Mesh>,
    body: BodySpawn,
) -> Entity {
    let rings = body.rings.map(|ring| {
        // Radii are in planet radii and the ring is a child, so it inherits the
        // planet's render scale and its axial tilt for free — which is what
        // gives Saturn's rings their correct 26.7 degree lean.
        let mesh = meshes.add(
            Annulus::new(ring.inner, ring.outer)
                .mesh()
                .resolution(128)
                .build(),
        );
        let material = materials.add(StandardMaterial {
            base_color_texture: Some(ring.texture),
            // The texture carries the gaps (the Cassini Division included) in
            // its alpha channel, so it has to blend rather than mask.
            alpha_mode: AlphaMode::Blend,
            // Rings are a flat sheet seen from both sides; without this the
            // underside renders black.
            double_sided: true,
            cull_mode: None,
            perceptual_roughness: 0.9,
            ..default()
        });
        (Mesh3d(mesh), MeshMaterial3d(material))
    });

    let planet = commands
        .spawn((
            CelestialBody,
            BodyName(body.name),
            Mass(body.mass),
            BodyRadius(body.radius),
            Position(body.position),
            Velocity(body.velocity),
            Acceleration::default(),
            PrevAcceleration::default(),
            Trail::default(),
            BodyTint(body.tint),
            body.spin,
            Mesh3d(assets.sphere.clone()),
            MeshMaterial3d(materials.add(StandardMaterial {
                // White base, so the surface texture shows its own colours
                // instead of being multiplied by the trail tint.
                base_color: Color::WHITE,
                base_color_texture: Some(body.texture),
                perceptual_roughness: 0.85,
                ..default()
            })),
            // Placed at the origin-relative position; `sync_transforms`
            // corrects it every frame regardless.
            Transform::from_translation(Vec3::ZERO)
                .with_scale(Vec3::splat(render_radius(body.radius))),
        ))
        .id();

    if let Some((mesh, material)) = rings {
        commands.entity(planet).with_child((
            mesh,
            material,
            // The annulus is built in the XY plane; stand it into the planet's
            // equatorial (XZ) plane, the same correction the sphere needs.
            Transform::from_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
        ));
    }

    planet
}

/// Sample each body's render position into its trail buffer.
/// Minimum spacing between trail samples, in meters (0.05 render units), so
/// slow outer planets do not burn their whole buffer standing still.
const TRAIL_MIN_SPACING: f64 = 0.05 / RENDER_SCALE;

fn record_trails(settings: Res<SimSettings>, mut trails: Query<(&Position, &mut Trail)>) {
    if settings.paused {
        return;
    }
    for (pos, mut trail) in &mut trails {
        let point = pos.0;
        if trail
            .points
            .back()
            .is_some_and(|last| last.distance(point) < TRAIL_MIN_SPACING)
        {
            continue;
        }
        trail.points.push_back(point);
        while trail.points.len() > trail.max_points {
            trail.points.pop_front();
        }
    }
}

/// Draw a billboarded ring around any body too small to see.
///
/// At system scale a planet's true rendered radius is well under a pixel, which
/// makes bodies both invisible and unclickable. The marker is sized as a fixed
/// fraction of camera distance, so it holds a constant apparent size, and is
/// suppressed once the body itself is large enough on screen to not need it.
fn draw_body_markers(
    camera: Single<&GlobalTransform, With<Camera>>,
    bodies: Query<(&Transform, &BodyTint)>,
    mut gizmos: Gizmos,
) {
    let eye = camera.translation();

    for (transform, tint) in &bodies {
        let to_camera = eye - transform.translation;
        let distance = to_camera.length();
        if distance < f32::EPSILON {
            continue;
        }

        // Anything past the sky threshold is drawn by `draw_distant_stars`.
        if distance > SKY_THRESHOLD {
            continue;
        }

        let marker_radius = distance * 0.004;
        if marker_radius <= transform.scale.x * 1.2 {
            continue;
        }

        let facing = Quat::from_rotation_arc(Vec3::Z, to_camera / distance);
        gizmos.circle(
            Isometry3d::new(transform.translation, facing),
            marker_radius,
            tint.0.with_alpha(0.9),
        );
    }
}

/// Draw trails as gizmo line strips, fading out toward the oldest sample.
fn draw_trails(
    show: Res<ShowTrails>,
    origin: Res<RenderOrigin>,
    trails: Query<(&Trail, &BodyTint)>,
    mut gizmos: Gizmos,
) {
    if !show.0 {
        return;
    }
    for (trail, tint) in &trails {
        if trail.points.len() < 2 {
            continue;
        }
        let last = (trail.points.len() - 1) as f32;
        gizmos.linestrip_gradient(trail.points.iter().enumerate().map(|(i, point)| {
            let age = i as f32 / last;
            (origin.to_render(*point), tint.0.with_alpha(age * 0.85))
        }));
    }
}

// ---------------------------------------------------------------------------
// Stars
// ---------------------------------------------------------------------------

/// Everything needed to bring a star into the world.
pub struct StarSpawn {
    pub name: String,
    pub mass: f64,
    pub radius: f64,
    pub position: DVec3,
    pub velocity: DVec3,
    pub texture: Handle<Image>,
    pub tint: Color,
    /// Multiplied by the surface texture; values above 1.0 feed bloom.
    pub emissive: LinearRgba,
    pub light: Color,
    pub spin: Spin,
}

pub fn spawn_star(
    commands: &mut Commands,
    assets: &BodyAssets,
    materials: &mut Assets<StandardMaterial>,
    star: StarSpawn,
) -> Entity {
    commands
        .spawn((
            CelestialBody,
            Star,
            BodyName(star.name),
            Mass(star.mass),
            BodyRadius(star.radius),
            Position(star.position),
            Velocity(star.velocity),
            Acceleration::default(),
            PrevAcceleration::default(),
            // No Trail on a star, but it still needs a tint for its far-away
            // marker and its sky point.
            BodyTint(star.tint),
            star.spin,
            Mesh3d(assets.sphere.clone()),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color_texture: Some(star.texture.clone()),
                emissive: star.emissive,
                emissive_texture: Some(star.texture),
                ..default()
            })),
            Transform::from_scale(Vec3::splat(render_radius(star.radius))),
        ))
        .with_child((
            PointLight {
                color: star.light,
                // Inverse-square falloff across a 150-unit orbit needs a very
                // large source intensity to leave anything for the outer planets.
                intensity: 2.0e10,
                range: 500_000.0,
                radius: 1.0,
                shadows_enabled: false,
                ..default()
            },
            // The parent is scaled to the star's render radius; undo it so the
            // light itself is not scaled along with the mesh.
            Transform::default(),
        ))
        .id()
}

// ---------------------------------------------------------------------------
// Alpha Centauri
// ---------------------------------------------------------------------------

/// Distance to the Alpha Centauri AB barycentre, meters. Real, and the whole
/// point: 4.34 ly is 41.1 million render units, against Neptune's 4,495.
pub const ALPHA_CENTAURI_DISTANCE: f64 = 4.3441 * LIGHT_YEAR;

const SOLAR_MASS: f64 = SUN_MASS;
const SOLAR_RADIUS: f64 = SUN_RADIUS;

/// Split a two-body orbit about its barycentre, starting at apoapsis.
///
/// Returns `(position, velocity)` for each component. Apoapsis is chosen for the
/// same reason the planets use it: velocity is exactly perpendicular to the
/// separation there, so the state vector falls straight out of vis-viva.
fn binary_state(
    centre: DVec3,
    m1: f64,
    m2: f64,
    semi_major: f64,
    eccentricity: f64,
    tilt_deg: f64,
) -> ((DVec3, DVec3), (DVec3, DVec3)) {
    let total = m1 + m2;
    let r_apo = semi_major * (1.0 + eccentricity);
    let relative_speed = (G * total * (2.0 / r_apo - 1.0 / semi_major)).sqrt();

    let tilt = DQuat::from_rotation_x(tilt_deg.to_radians());
    let separation = tilt * (DVec3::X * r_apo);
    let relative_velocity = tilt * (DVec3::NEG_Z * relative_speed);

    (
        (
            centre - separation * (m2 / total),
            -relative_velocity * (m2 / total),
        ),
        (
            centre + separation * (m1 / total),
            relative_velocity * (m1 / total),
        ),
    )
}

/// Alpha Centauri A and B, at their true separation from the Sun.
///
/// The pair's real orbit: 23.52 AU semi-major, e = 0.518, 79.91-year period. The
/// 79.32 deg inclination is quoted against the plane of the sky as seen from
/// Earth, so applying it as a tilt from our ecliptic is an interpretation — the
/// orbit's *shape* and *period* are right, its absolute orientation in this
/// coordinate frame is arbitrary. So is the direction to the system, since the
/// frame's orientation was already arbitrary.
///
/// The two systems are gravitationally independent in any practical sense: their
/// mutual orbital period is ~100 million years, and the Sun's displacement from
/// Alpha Centauri's pull over a century is about 420 km.
pub fn spawn_alpha_centauri(
    mut commands: Commands,
    assets: Res<BodyAssets>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    asset_server: Res<AssetServer>,
) {
    let mass_a = 1.0788 * SOLAR_MASS;
    let mass_b = 0.9092 * SOLAR_MASS;
    let centre = DVec3::X * ALPHA_CENTAURI_DISTANCE;

    let ((pos_a, vel_a), (pos_b, vel_b)) =
        binary_state(centre, mass_a, mass_b, 23.52 * AU, 0.5179, 79.32);

    // The only star texture available is the Sun's; both components are
    // stand-ins tinted by spectral class rather than real imagery.
    let surface: Handle<Image> = asset_server.load("textures/2k_sun.jpg");

    spawn_star(
        &mut commands,
        &assets,
        &mut materials,
        StarSpawn {
            name: "Alpha Centauri A".into(),
            mass: mass_a,
            radius: 1.2175 * SOLAR_RADIUS,
            position: pos_a,
            velocity: vel_a,
            texture: surface.clone(),
            // G2V, 5790 K — near enough a twin of the Sun.
            tint: Color::srgb(1.0, 0.86, 0.48),
            emissive: LinearRgba::rgb(3.0, 2.2, 0.9),
            light: Color::srgb(1.0, 0.96, 0.9),
            spin: Spin {
                period: 22.0 * 86_400.0,
                tilt: 0.0,
            },
        },
    );

    spawn_star(
        &mut commands,
        &assets,
        &mut materials,
        StarSpawn {
            name: "Alpha Centauri B".into(),
            mass: mass_b,
            radius: 0.8591 * SOLAR_RADIUS,
            position: pos_b,
            velocity: vel_b,
            texture: surface,
            // K1V, 5260 K — cooler, so visibly oranger than A.
            tint: Color::srgb(1.0, 0.72, 0.38),
            emissive: LinearRgba::rgb(3.0, 1.6, 0.55),
            light: Color::srgb(1.0, 0.85, 0.70),
            spin: Spin {
                period: 41.0 * 86_400.0,
                tilt: 0.0,
            },
        },
    );
}

/// Keep the backdrop centred on the camera.
///
/// Render space is re-centred on whatever is focused, so a backdrop pinned to
/// the render origin would slide off as the camera moves. Following the camera
/// also guarantees sky points (drawn at a fixed distance from the eye) always
/// fall inside it.
fn follow_camera(
    camera: Single<&GlobalTransform, With<Camera>>,
    mut backdrop: Single<&mut Transform, With<Starfield>>,
) {
    backdrop.translation = camera.translation();
}

/// Draw stars that are too far away to be geometry as points on the sky.
///
/// At 4.34 light-years Alpha Centauri sits 41 million render units out — past
/// any sane far plane, and at a distance where `f32` cannot place it anyway.
/// Drawing it as real geometry would also destroy depth precision for
/// everything else. So beyond a threshold a star becomes what it actually is
/// from that range: a direction and a brightness, projected onto the sky at a
/// fixed distance. This is the same treatment a probe in interstellar transit
/// would need to see either system.
fn draw_distant_stars(
    origin: Res<RenderOrigin>,
    camera: Single<&GlobalTransform, With<Camera>>,
    stars: Query<(&Position, &BodyRadius, &BodyTint), With<Star>>,
    mut gizmos: Gizmos,
) {
    let eye = camera.translation();

    for (pos, radius, tint) in &stars {
        let offset = origin.to_render(pos.0) - eye;
        let distance = offset.length();
        if distance < SKY_THRESHOLD || !distance.is_finite() {
            continue;
        }

        let direction = offset / distance;
        let centre = eye + direction * SKY_DISTANCE;
        let facing = Quat::from_rotation_arc(Vec3::Z, -direction);

        // Bigger stars read as brighter. Square-rooted so the difference is
        // suggestive rather than literal — this is a sky point, not a disc.
        let scale = ((radius.0 / SUN_RADIUS) as f32).sqrt().clamp(0.5, 2.0);
        let size = SKY_DISTANCE * 0.006 * scale;

        // Gizmos draw lines, so a few concentric rings stand in for a glow.
        for (ring, alpha) in [(0.35, 0.95), (0.70, 0.5), (1.0, 0.22)] {
            gizmos.circle(
                Isometry3d::new(centre, facing),
                size * ring,
                tint.0.with_alpha(alpha),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orbits::osculating_elements;

    const YEAR: f64 = 365.25 * 86_400.0;

    fn alpha_centauri_pair() -> ((DVec3, DVec3), (DVec3, DVec3), f64, f64) {
        let m1 = 1.0788 * SUN_MASS;
        let m2 = 0.9092 * SUN_MASS;
        let centre = DVec3::X * ALPHA_CENTAURI_DISTANCE;
        let (a, b) = binary_state(centre, m1, m2, 23.52 * AU, 0.5179, 79.32);
        (a, b, m1, m2)
    }

    /// The pair must sit on its barycentre, or the whole system drifts.
    #[test]
    fn binary_balances_about_its_barycentre() {
        let ((p1, _), (p2, _), m1, m2) = alpha_centauri_pair();
        let centre = DVec3::X * ALPHA_CENTAURI_DISTANCE;

        let barycentre = (p1 * m1 + p2 * m2) / (m1 + m2);
        let error = (barycentre - centre).length();

        // Relative, not absolute: one f64 ULP at 4.1e16 m is already ~9 m, so an
        // absolute metre-level tolerance would be tighter than the type allows.
        let relative = error / ALPHA_CENTAURI_DISTANCE;
        assert!(relative < 1e-15, "barycentre off by {error} m ({relative})");
    }

    /// Net momentum must be zero, otherwise the binary sails away from the Sun.
    #[test]
    fn binary_has_no_net_momentum() {
        let ((_, v1), (_, v2), m1, m2) = alpha_centauri_pair();

        let momentum = (v1 * m1 + v2 * m2).length();
        let scale = v1.length() * m1;
        assert!(momentum / scale < 1e-12, "net momentum {momentum} kg m/s");
    }

    /// Round-trip: feed the generated state vector back through the element
    /// solver and confirm it describes the orbit that was asked for.
    #[test]
    fn binary_reproduces_the_requested_orbit() {
        let ((p1, v1), (p2, v2), m1, m2) = alpha_centauri_pair();
        let mu = G * (m1 + m2);

        let orbit = osculating_elements(mu, p2 - p1, v2 - v1).expect("bound orbit");

        assert!(
            (orbit.semi_major / (23.52 * AU) - 1.0).abs() < 1e-9,
            "a = {} AU",
            orbit.semi_major / AU
        );
        assert!(
            (orbit.eccentricity - 0.5179).abs() < 1e-9,
            "e = {}",
            orbit.eccentricity
        );

        // Kepler's third law on the published semi-major axis and masses gives
        // ~80.9 years. The commonly quoted 79.91 years implies a slightly
        // smaller axis; internal consistency is preferred over forcing a match.
        let period = orbit.period(mu) / YEAR;
        assert!((period - 80.9).abs() < 0.5, "period = {period} yr");
    }

    /// The separation between the two systems is the headline number, so pin it.
    #[test]
    fn alpha_centauri_sits_at_its_real_distance() {
        let light_years = ALPHA_CENTAURI_DISTANCE / LIGHT_YEAR;
        assert!((light_years - 4.3441).abs() < 1e-6, "{light_years} ly");

        // 41 million render units, against Neptune's 4,495 — the reason render
        // space has to be relative.
        let render_units = ALPHA_CENTAURI_DISTANCE * RENDER_SCALE;
        assert!(render_units > 4.0e7, "{render_units} units");
    }
}
