//! Live osculating-orbit visualization.
//!
//! Trails record where a body *has been*. This draws where it is *going*: the
//! complete ellipse it would follow if the star were the only other mass in the
//! system.
//!
//! That two-body assumption is exactly what "osculating" means — the ellipse
//! kisses the true path at the current instant and is recomputed from the live
//! state vector every frame. It is therefore a genuine readout of the
//! simulation rather than a stored path: perturb a planet and its ellipse
//! visibly stretches, tilts and precesses in response.

use std::f64::consts::TAU;

use bevy::math::DVec3;
use bevy::prelude::*;

use crate::physics::{dominant_star, Mass, Position, RenderOrigin, Star, StarQuery, Velocity, G};

/// Line segments per ellipse. 160 is smooth even when zoomed to a single orbit.
const SEGMENTS: usize = 160;

/// Orbit lines are deliberately a neutral, low-contrast grey: there are up to
/// nine on screen at once and they are reference geometry, not data. Trails
/// carry the per-body colour instead.
const ORBIT_LINE_COLOR: Color = Color::srgba(0.62, 0.65, 0.70, 0.28);

/// Below this eccentricity the eccentricity vector is numerically meaningless
/// (it is the zero vector for a perfect circle), so periapsis direction is
/// chosen arbitrarily instead.
const CIRCULAR_EPSILON: f64 = 1e-9;

/// Whether full orbit ellipses are drawn (toggled with `O`).
#[derive(Resource)]
pub struct ShowOrbits(pub bool);

impl Default for ShowOrbits {
    fn default() -> Self {
        Self(true)
    }
}

pub struct OrbitsPlugin;

impl Plugin for OrbitsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ShowOrbits>()
            .add_systems(Update, draw_orbits);
    }
}

/// The orbit's shape and orientation, in the perifocal frame.
///
/// Public because the inspector panel reports these values; they are recomputed
/// per frame from the live state vector, so what the panel shows is always the
/// body's *current* orbit rather than the elements it was spawned with.
pub struct Osculating {
    /// Semi-major axis, meters.
    pub semi_major: f64,
    pub eccentricity: f64,
    /// Angle between the orbital plane and the ecliptic, radians.
    pub inclination: f64,
    /// Unit vector from the focus toward periapsis.
    pub periapsis_dir: DVec3,
    /// Unit vector 90° ahead of periapsis, in the direction of motion.
    pub lateral_dir: DVec3,
}

impl Osculating {
    /// Kepler's third law. Seconds.
    pub fn period(&self, mu: f64) -> f64 {
        TAU * (self.semi_major.powi(3) / mu).sqrt()
    }

    /// Closest approach to the focus, meters.
    pub fn periapsis(&self) -> f64 {
        self.semi_major * (1.0 - self.eccentricity)
    }

    /// Furthest recession from the focus, meters.
    pub fn apoapsis(&self) -> f64 {
        self.semi_major * (1.0 + self.eccentricity)
    }
}

/// Recover orbital elements from a state vector.
///
/// Returns `None` for orbits that are not closed ellipses — radial plunges,
/// parabolic and hyperbolic escapes — since there is no finite curve to draw.
pub fn osculating_elements(mu: f64, r_vec: DVec3, v_vec: DVec3) -> Option<Osculating> {
    let r = r_vec.length();
    if r < f64::EPSILON {
        return None;
    }

    // Specific angular momentum. Zero means a purely radial trajectory, which
    // has no orbital plane to draw in.
    let h_vec = r_vec.cross(v_vec);
    if h_vec.length_squared() < f64::EPSILON {
        return None;
    }

    // Eccentricity vector: points at periapsis, with magnitude e.
    let e_vec = v_vec.cross(h_vec) / mu - r_vec / r;
    let eccentricity = e_vec.length();
    if eccentricity >= 1.0 {
        return None; // escaping — not a closed orbit
    }

    // Vis-viva rearranged for the semi-major axis. A non-positive term means
    // the body has enough energy to escape.
    let inv_semi_major = 2.0 / r - v_vec.length_squared() / mu;
    if inv_semi_major <= 0.0 {
        return None;
    }

    let normal = h_vec.normalize();
    let periapsis_dir = if eccentricity > CIRCULAR_EPSILON {
        e_vec / eccentricity
    } else {
        // Perfectly circular: every direction is periapsis, so start the sweep
        // at the body's current position.
        r_vec / r
    };

    Some(Osculating {
        semi_major: 1.0 / inv_semi_major,
        eccentricity,
        // Tilt of the orbital plane, measured from the ecliptic normal (+Y).
        inclination: normal.dot(DVec3::Y).clamp(-1.0, 1.0).acos(),
        periapsis_dir,
        lateral_dir: normal.cross(periapsis_dir),
    })
}

/// Sample the ellipse into world-space render points, closing the loop.
///
/// `focus` is the star's position — the occupied focus of the ellipse, not its
/// center. Because it is read live, the ellipses track the star's own wobble
/// around the barycenter.
fn ellipse_points<'a>(
    orbit: &'a Osculating,
    focus: DVec3,
    origin: &'a RenderOrigin,
) -> impl Iterator<Item = Vec3> + 'a {
    let semi_latus = orbit.semi_major * (1.0 - orbit.eccentricity * orbit.eccentricity);

    (0..=SEGMENTS).map(move |i| {
        let true_anomaly = TAU * i as f64 / SEGMENTS as f64;
        // Conic section in polar form, measured from the focus.
        let radius = semi_latus / (1.0 + orbit.eccentricity * true_anomaly.cos());
        let offset = orbit.periapsis_dir * true_anomaly.cos() * radius
            + orbit.lateral_dir * true_anomaly.sin() * radius;
        origin.to_render(focus + offset)
    })
}

fn draw_orbits(
    show: Res<ShowOrbits>,
    origin: Res<RenderOrigin>,
    stars: StarQuery,
    bodies: Query<(&Mass, &Position, &Velocity), Without<Star>>,
    mut gizmos: Gizmos,
) {
    if !show.0 {
        return;
    }

    for (mass, pos, vel) in &bodies {
        // With more than one star, elements are only meaningful against the one
        // actually dominating this body.
        let Some((star_mass, star_pos, star_vel, _)) = dominant_star(&stars, pos.0) else {
            continue;
        };
        // Standard gravitational parameter for the two-body pair. Including the
        // orbiting body's own mass matters for anything Jupiter-sized.
        let mu = G * (star_mass.0 + mass.0);

        // Both vectors must be relative to the star, which is itself moving
        // around the barycenter — using absolute velocity here would skew every
        // ellipse by the star's drift.
        let Some(orbit) = osculating_elements(mu, pos.0 - star_pos.0, vel.0 - star_vel.0) else {
            continue;
        };

        gizmos.linestrip(
            ellipse_points(&orbit, star_pos.0, &origin),
            ORBIT_LINE_COLOR,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bodies::SUN_MASS;
    use crate::physics::{circular_speed, vis_viva};

    fn sun_mu() -> f64 {
        G * SUN_MASS
    }

    /// Prograde motion (angular momentum along +Y) must read as inclination 0,
    /// not 180. Flipping the velocity sign is an easy mistake that leaves every
    /// other element correct, so it is pinned here.
    #[test]
    fn prograde_orbit_has_zero_inclination() {
        let radius = 1.496e11;
        let orbit = osculating_elements(
            sun_mu(),
            DVec3::X * radius,
            DVec3::NEG_Z * circular_speed(SUN_MASS, radius),
        )
        .expect("closed orbit");

        assert!(
            orbit.inclination.to_degrees() < 1e-6,
            "inclination = {} deg",
            orbit.inclination.to_degrees()
        );

        // The opposite sign is retrograde and must report ~180 deg.
        let retrograde = osculating_elements(
            sun_mu(),
            DVec3::X * radius,
            DVec3::Z * circular_speed(SUN_MASS, radius),
        )
        .expect("closed orbit");
        assert!(
            (retrograde.inclination.to_degrees() - 180.0).abs() < 1e-6,
            "inclination = {} deg",
            retrograde.inclination.to_degrees()
        );
    }

    /// A circular orbit should come back with e ≈ 0 and a ≈ its radius.
    #[test]
    fn recovers_circular_orbit() {
        let radius = 1.496e11;
        let r_vec = DVec3::X * radius;
        let v_vec = DVec3::NEG_Z * circular_speed(SUN_MASS, radius);

        let orbit = osculating_elements(sun_mu(), r_vec, v_vec).expect("closed orbit");

        assert!(orbit.eccentricity < 1e-6, "e = {}", orbit.eccentricity);
        assert!(
            (orbit.semi_major - radius).abs() / radius < 1e-9,
            "a = {}",
            orbit.semi_major
        );
    }

    /// Round-trip: build a state vector from Earth's elements the same way
    /// `bodies::state_from_elements` does, then recover the elements from it.
    #[test]
    fn round_trips_eccentric_orbit() {
        let semi_major = 1.496e11;
        let eccentricity = 0.0167;

        let r_aphelion = semi_major * (1.0 + eccentricity);
        let speed = vis_viva(SUN_MASS, r_aphelion, semi_major);
        let r_vec = DVec3::X * r_aphelion;
        let v_vec = DVec3::NEG_Z * speed;

        let orbit = osculating_elements(sun_mu(), r_vec, v_vec).expect("closed orbit");

        assert!(
            (orbit.semi_major - semi_major).abs() / semi_major < 1e-9,
            "a = {}",
            orbit.semi_major
        );
        assert!(
            (orbit.eccentricity - eccentricity).abs() < 1e-9,
            "e = {}",
            orbit.eccentricity
        );
        // Started at aphelion, so periapsis lies in the opposite direction.
        assert!(
            orbit.periapsis_dir.dot(DVec3::X) < -0.999,
            "periapsis_dir = {:?}",
            orbit.periapsis_dir
        );
    }

    /// Anything at or above escape velocity has no closed ellipse to draw.
    #[test]
    fn rejects_escape_trajectory() {
        let radius = 1.496e11;
        let escape = (2.0 * sun_mu() / radius).sqrt();
        let r_vec = DVec3::X * radius;

        assert!(osculating_elements(sun_mu(), r_vec, DVec3::Z * escape * 1.01).is_none());
        // Just below escape is still bound and must still produce an ellipse.
        assert!(osculating_elements(sun_mu(), r_vec, DVec3::Z * escape * 0.99).is_some());
    }

    /// A purely radial fall has no orbital plane and must be rejected rather
    /// than producing a degenerate line.
    #[test]
    fn rejects_radial_trajectory() {
        let r_vec = DVec3::X * 1.496e11;
        let v_vec = DVec3::X * 1000.0;

        assert!(osculating_elements(sun_mu(), r_vec, v_vec).is_none());
    }
}
