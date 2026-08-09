//! Newtonian n-body gravity in true SI units.
//!
//! The simulation state lives in `f64` (`Position`, `Velocity`, `Acceleration`)
//! because at solar-system scale `f32` gives roughly 10 km of position
//! resolution — enough to visibly wreck an orbit. Bevy's `Transform` is `f32`,
//! so it is treated as render-only output, written once per frame by
//! `sync_transforms` from the `f64` truth.

use bevy::math::DVec3;
use bevy::prelude::*;

/// Gravitational constant, m^3 kg^-1 s^-2.
pub const G: f64 = 6.674_30e-11;

/// Astronomical unit, meters.
pub const AU: f64 = 1.495_978_707e11;

/// Light-year, meters.
pub const LIGHT_YEAR: f64 = 9.460_730_472_580_8e15;

/// Meters -> Bevy world units. Earth's orbit lands at ~150 units.
pub const RENDER_SCALE: f64 = 1e-9;

// Bodies drawn at true scale would be sub-pixel dots next to their orbits, so
// radii get their own display scale. It has to be *sub-linear*: true radii span
// four orders of magnitude (Mercury to the Sun) while orbital distances span
// only two, so any single linear exaggeration either leaves the planets
// invisible or inflates the star until it swallows the inner system.
//
// Rendered radius = REFERENCE_RENDER_RADIUS * (r / REFERENCE_RADIUS) ^ EXPONENT
//
/// Reference body for the display scale (Earth), meters.
const REFERENCE_RADIUS: f64 = 6.371e6;
/// World units given to a body the size of the reference.
const REFERENCE_RENDER_RADIUS: f64 = 0.9;
/// Compresses the radius range. At 0.4 the Sun lands ~6.5x Earth's rendered
/// size rather than its true 109x.
const RADIUS_EXPONENT: f64 = 0.4;

/// Plummer softening, in meters. Keeps the 1/r^2 term finite if two bodies pass
/// implausibly close, which would otherwise fling one to infinity in one step.
const SOFTENING_SQ: f64 = 1.0e14;

/// Physics ticks per real second. Sim time advanced per tick is
/// `time_scale / FIXED_HZ`, so this also sets integration accuracy.
pub const FIXED_HZ: f64 = 120.0;

// ---------------------------------------------------------------------------
// Components
// ---------------------------------------------------------------------------

/// Mass in kilograms.
#[derive(Component, Debug, Clone, Copy)]
pub struct Mass(pub f64);

/// Position in meters, relative to the system origin.
#[derive(Component, Debug, Clone, Copy)]
pub struct Position(pub DVec3);

/// Velocity in meters per second.
#[derive(Component, Debug, Clone, Copy)]
pub struct Velocity(pub DVec3);

/// Acceleration for the current step, m/s^2.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Acceleration(pub DVec3);

/// Acceleration carried over from the previous step. Velocity-Verlet needs both
/// endpoints to average.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct PrevAcceleration(pub DVec3);

/// True body radius in meters (not the rendered radius).
#[derive(Component, Debug, Clone, Copy)]
pub struct BodyRadius(pub f64);

/// Human-readable name, shown in the HUD.
#[derive(Component, Debug, Clone)]
pub struct BodyName(pub String);

/// Marks the central star.
#[derive(Component)]
pub struct Star;

/// Everything that participates in gravity and gets a synced transform.
#[derive(Component)]
pub struct CelestialBody;

// ---------------------------------------------------------------------------
// Resources
// ---------------------------------------------------------------------------

#[derive(Resource, Debug)]
pub struct SimSettings {
    /// Simulated seconds per real second.
    pub time_scale: f64,
    pub paused: bool,
    /// Total elapsed simulated time, in seconds.
    pub elapsed: f64,
}

impl Default for SimSettings {
    fn default() -> Self {
        Self {
            // 10 days per real second — Earth completes a lap in ~36s.
            time_scale: 86_400.0 * 10.0,
            paused: false,
            elapsed: 0.0,
        }
    }
}

// ---------------------------------------------------------------------------
// Plugin
// ---------------------------------------------------------------------------

pub struct PhysicsPlugin;

impl Plugin for PhysicsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SimSettings>()
            .init_resource::<RenderOrigin>()
            .insert_resource(Time::<Fixed>::from_hz(FIXED_HZ))
            .add_systems(
                FixedUpdate,
                (
                    integrate_positions,
                    accumulate_gravity,
                    integrate_velocities,
                )
                    .chain()
                    .run_if(not_paused),
            )
            .add_systems(PostUpdate, sync_transforms);
    }
}

fn not_paused(settings: Res<SimSettings>) -> bool {
    !settings.paused
}

/// Simulated seconds elapsed in one fixed tick.
fn step_dt(time: &Time, settings: &SimSettings) -> f64 {
    time.delta_secs_f64() * settings.time_scale
}

// ---------------------------------------------------------------------------
// Velocity-Verlet integration
//
//   x(t+dt) = x(t) + v(t)dt + 1/2 a(t) dt^2
//   a(t+dt) = f(x(t+dt)) / m
//   v(t+dt) = v(t) + 1/2 (a(t) + a(t+dt)) dt
//
// Split across three systems so the middle one can be the idiomatic pairwise
// ECS pass. Verlet is symplectic: orbital energy oscillates but does not drift,
// so closed orbits stay closed over long runs.
// ---------------------------------------------------------------------------

fn integrate_positions(
    time: Res<Time>,
    mut settings: ResMut<SimSettings>,
    mut bodies: Query<(&mut Position, &Velocity, &Acceleration)>,
) {
    let dt = step_dt(&time, &settings);
    settings.elapsed += dt;

    for (mut pos, vel, acc) in &mut bodies {
        pos.0 += vel.0 * dt + acc.0 * (0.5 * dt * dt);
    }
}

/// Pairwise gravity. `iter_combinations_mut` yields each unordered pair exactly
/// once with disjoint mutable access, so Newton's third law is applied by
/// writing both sides from a single force evaluation — half the work of an
/// all-pairs double loop.
fn accumulate_gravity(
    mut bodies: Query<(&Mass, &Position, &mut Acceleration, &mut PrevAcceleration)>,
) {
    for (_, _, mut acc, mut prev) in &mut bodies {
        prev.0 = acc.0;
        acc.0 = DVec3::ZERO;
    }

    let mut pairs = bodies.iter_combinations_mut();
    while let Some([(m1, p1, mut a1, _), (m2, p2, mut a2, _)]) = pairs.fetch_next() {
        let delta = p2.0 - p1.0;
        let dist_sq = delta.length_squared() + SOFTENING_SQ;
        let inv_dist = dist_sq.sqrt().recip();
        // G / r^3, so multiplying by the (unnormalized) delta gives G/r^2 along
        // the unit separation vector.
        let scale = G * inv_dist * inv_dist * inv_dist;

        a1.0 += delta * (scale * m2.0);
        a2.0 -= delta * (scale * m1.0);
    }
}

fn integrate_velocities(
    time: Res<Time>,
    settings: Res<SimSettings>,
    mut bodies: Query<(&mut Velocity, &Acceleration, &PrevAcceleration)>,
) {
    let dt = step_dt(&time, &settings);
    for (mut vel, acc, prev) in &mut bodies {
        vel.0 += (prev.0 + acc.0) * (0.5 * dt);
    }
}

// ---------------------------------------------------------------------------
// f64 physics -> f32 render
// ---------------------------------------------------------------------------

/// Where render space is currently centred, in meters.
///
/// Interstellar distances make absolute rendering impossible: Alpha Centauri
/// sits 4.1e7 world units out, where `f32` quantises position to ~2.5 units —
/// wider than a whole rendered planet. So render space is *relative*, re-centred
/// on whatever the camera is looking at. Precision is then always best exactly
/// where it is being looked at, and the numbers `f32` sees stay small no matter
/// how far apart the systems are.
#[derive(Resource, Default)]
pub struct RenderOrigin(pub DVec3);

impl RenderOrigin {
    /// Physics position (meters) -> render position (world units).
    pub fn to_render(&self, meters: DVec3) -> Vec3 {
        ((meters - self.0) * RENDER_SCALE).as_vec3()
    }

    /// Render position (world units) -> physics position (meters).
    pub fn to_physics(&self, units: Vec3) -> DVec3 {
        units.as_dvec3() / RENDER_SCALE + self.0
    }

    /// A physics *offset* (not a position) in render units. Origin-independent.
    pub fn scale(meters: f64) -> f32 {
        (meters * RENDER_SCALE) as f32
    }
}

fn sync_transforms(
    origin: Res<RenderOrigin>,
    mut bodies: Query<(&Position, &mut Transform), With<CelestialBody>>,
) {
    for (pos, mut transform) in &mut bodies {
        transform.translation = origin.to_render(pos.0);
    }
}

/// Read-only view of every star, for working out which one governs a location.
pub type StarQuery<'w, 's> =
    Query<'w, 's, (&'static Mass, &'static Position, &'static Velocity, Entity), With<Star>>;

/// The star with the strongest pull at `point`.
///
/// Once there is more than one system, "the star" is no longer a single answer:
/// orbital elements, the inspector and the stable-slot finder are only
/// meaningful against whichever star actually dominates a given place. Ranking
/// by `GM / r^2` is the same criterion that decides whose orbit a body is
/// really on.
pub fn dominant_star<'a>(
    stars: &'a StarQuery,
    point: DVec3,
) -> Option<(&'a Mass, &'a Position, &'a Velocity, Entity)> {
    stars.iter().max_by(|a, b| {
        let pull = |mass: &Mass, pos: &Position| {
            mass.0 / pos.0.distance_squared(point).max(f64::MIN_POSITIVE)
        };
        pull(a.0, a.1).total_cmp(&pull(b.0, b.1))
    })
}

/// Rendered sphere radius for a body of the given true radius. Deliberately not
/// proportional to `RENDER_SCALE` — see the constants above.
pub fn render_radius(true_radius_m: f64) -> f32 {
    let relative = (true_radius_m / REFERENCE_RADIUS).max(0.0);
    (REFERENCE_RENDER_RADIUS * relative.powf(RADIUS_EXPONENT)) as f32
}

/// Speed of a circular orbit at radius `r` around a body of mass `central_mass`.
pub fn circular_speed(central_mass: f64, r: f64) -> f64 {
    (G * central_mass / r).sqrt()
}

/// Vis-viva: speed at radius `r` on an ellipse of semi-major axis `a`.
pub fn vis_viva(central_mass: f64, r: f64, a: f64) -> f64 {
    (G * central_mass * (2.0 / r - 1.0 / a)).sqrt()
}
