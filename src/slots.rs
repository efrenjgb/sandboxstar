//! Stable-orbit slots: where a new body can be dropped and stay put.
//!
//! Two independent limits decide this, and they fail for different reasons:
//!
//! 1. **Timestep.** Physics runs at a fixed tick, so each orbit gets
//!    `period / (time_scale / FIXED_HZ)` steps. Below roughly 150 steps per
//!    orbit, velocity-Verlet precesses visibly however empty the space is. This
//!    sets an inner limit that *moves with the time scale*.
//! 2. **The other bodies.** Anything within a few Hill radii of an existing
//!    orbit gets scattered by it. This sets exclusion zones that do not move
//!    with the time scale, because they are physics rather than numerics.
//!
//! Slots are recomputed every frame from the live state, so they respond to
//! bodies being added or removed and to the time scale being changed.

use std::f64::consts::TAU;

use bevy::math::DVec3;
use bevy::prelude::*;

use crate::orbits::osculating_elements;
use crate::physics::*;
use crate::picker::PickerState;

/// Fewest physics steps per orbit before the integrator visibly precesses.
const MIN_STEPS_PER_ORBIT: f64 = 150.0;

/// Clearance required either side of an existing orbit, in Hill radii. 3.5 is
/// about the edge of a planet's feeding zone (2·sqrt(3) ≈ 3.46).
const HILL_MARGIN: f64 = 3.5;

/// How many rings to offer.
const SLOT_COUNT: usize = 8;

/// Ignore safe gaps narrower than this, measured in decades of radius. Stops
/// the finder from offering a slot wedged between two exclusion zones.
const MIN_WINDOW_DEX: f64 = 0.05;

const RING_COLOR: Color = Color::srgba(0.60, 0.72, 0.95, 0.14);
const RING_TARGETED: Color = Color::srgba(0.72, 0.86, 1.0, 0.60);

/// The orbital state of an existing body, used to derive its keep-out zone.
type OrbitingBody<'w> = (&'w Mass, &'w Position, &'w Velocity);

/// Candidate orbital radii, in meters, ordered inward to outward.
#[derive(Resource, Default)]
pub struct StableSlots {
    pub radii: Vec<f64>,
    /// Index of the ring nearest the cursor, while a catalog entry is armed.
    pub targeted: Option<usize>,
    /// The star these slots orbit, and the one a placed body is launched around.
    pub star: Option<Entity>,
}

impl StableSlots {
    pub fn targeted_radius(&self) -> Option<f64> {
        self.targeted.and_then(|i| self.radii.get(i)).copied()
    }
}

pub struct SlotsPlugin;

impl Plugin for SlotsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<StableSlots>()
            .add_systems(Update, (compute_slots, target_slot, draw_slots).chain());
    }
}

/// Smallest orbit the current timestep can still integrate cleanly.
fn timestep_floor(mu: f64, time_scale: f64) -> f64 {
    let dt = time_scale / FIXED_HZ;
    ((MIN_STEPS_PER_ORBIT * dt / TAU).powi(2) * mu).cbrt()
}

fn compute_slots(
    settings: Res<SimSettings>,
    origin: Res<RenderOrigin>,
    stars: StarQuery,
    bodies: Query<OrbitingBody, (With<CelestialBody>, Without<Star>)>,
    mut slots: ResMut<StableSlots>,
) {
    // Slots belong to whichever system the camera is currently in, so the
    // governing star is the one dominating the render origin.
    let Some((star_mass, star_pos, star_vel, star_entity)) = dominant_star(&stars, origin.0) else {
        slots.radii.clear();
        slots.targeted = None;
        return;
    };
    slots.star = Some(star_entity);
    let floor = timestep_floor(G * star_mass.0, settings.time_scale);

    // One keep-out zone per existing body, from its live orbit.
    let mut zones: Vec<(f64, f64)> = Vec::new();
    let mut outermost = floor * 4.0;

    for (mass, pos, vel) in &bodies {
        // Only bodies belonging to *this* star constrain its slots; the other
        // system is 4 light-years away and irrelevant here.
        if dominant_star(&stars, pos.0).map(|s| s.3) != Some(star_entity) {
            continue;
        }
        let mu = G * (star_mass.0 + mass.0);
        let Some(orbit) = osculating_elements(mu, pos.0 - star_pos.0, vel.0 - star_vel.0) else {
            continue; // unbound; it is leaving and cannot own a zone
        };
        let hill = orbit.semi_major * (mass.0 / (3.0 * star_mass.0)).cbrt();
        let lo = (orbit.periapsis() - HILL_MARGIN * hill).max(0.0);
        let hi = orbit.apoapsis() + HILL_MARGIN * hill;
        outermost = outermost.max(hi);
        zones.push((lo, hi));
    }

    slots.radii = distribute_slots(floor, zones, outermost * 1.5, SLOT_COUNT);
    if slots.radii.is_empty() {
        slots.targeted = None;
    }
}

/// Place `count` radii in the gaps between keep-out zones.
///
/// Split out from the ECS so the geometry can be tested directly. Spacing is
/// even in *log* radius across the available room, not in raw radius: gaps get
/// a share proportional to how much orbital space they actually offer, which
/// stops all eight rings from bunching into the outer system where the raw
/// distances are largest.
fn distribute_slots(
    floor: f64,
    mut zones: Vec<(f64, f64)>,
    outer_edge: f64,
    count: usize,
) -> Vec<f64> {
    zones.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut windows: Vec<(f64, f64)> = Vec::new();
    let mut cursor = floor;
    for (lo, hi) in zones {
        if lo > cursor {
            windows.push((cursor, lo));
        }
        cursor = cursor.max(hi);
    }
    if outer_edge > cursor {
        windows.push((cursor, outer_edge));
    }
    windows.retain(|(lo, hi)| *lo > 0.0 && hi.log10() - lo.log10() > MIN_WINDOW_DEX);

    let total: f64 = windows.iter().map(|(lo, hi)| hi.log10() - lo.log10()).sum();
    if total <= 0.0 {
        return Vec::new();
    }

    let mut radii = Vec::with_capacity(count);
    for i in 0..count {
        // The half-step offset keeps rings off the very edge of a window, where
        // they would sit right against a planet's keep-out boundary.
        let target = total * (i as f64 + 0.5) / count as f64;
        let mut walked = 0.0;
        for (lo, hi) in &windows {
            let width = hi.log10() - lo.log10();
            if walked + width >= target {
                radii.push(10f64.powf(lo.log10() + (target - walked)));
                break;
            }
            walked += width;
        }
    }
    radii
}

/// Highlight whichever ring the cursor is nearest, in log-radius terms so the
/// tightly packed inner rings are no harder to single out than the outer ones.
fn target_slot(
    picker: Res<PickerState>,
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform)>,
    origin: Res<RenderOrigin>,
    positions: Query<&Position>,
    mut slots: ResMut<StableSlots>,
) {
    slots.targeted = None;
    if picker.armed.is_none() || slots.radii.is_empty() {
        return;
    }

    let Some(star_pos) = slots.star.and_then(|e| positions.get(e).ok()) else {
        return;
    };
    let Some(aim) = cursor_radius(&window, &camera, &origin, star_pos.0) else {
        return;
    };

    slots.targeted = slots
        .radii
        .iter()
        .enumerate()
        .min_by(|a, b| {
            let da = (a.1.log10() - aim.log10()).abs();
            let db = (b.1.log10() - aim.log10()).abs();
            da.total_cmp(&db)
        })
        .map(|(index, _)| index);
}

/// Distance from the star to the cursor's point on the ecliptic, in meters.
fn cursor_radius(
    window: &Window,
    camera: &(&Camera, &GlobalTransform),
    origin: &RenderOrigin,
    star_pos: DVec3,
) -> Option<f64> {
    let (camera, camera_transform) = *camera;
    let cursor = window.cursor_position()?;
    let ray = camera.viewport_to_world(camera_transform, cursor).ok()?;
    let hit = ray.plane_intersection_point(Vec3::ZERO, InfinitePlane3d::new(Vec3::Y))?;
    let offset = origin.to_physics(hit) - star_pos;
    Some(DVec3::new(offset.x, 0.0, offset.z).length()).filter(|r| *r > 0.0)
}

/// Rings are only drawn while something is armed — they are a placement aid,
/// not permanent scene furniture.
fn draw_slots(
    picker: Res<PickerState>,
    slots: Res<StableSlots>,
    origin: Res<RenderOrigin>,
    positions: Query<&Position>,
    mut gizmos: Gizmos,
) {
    if picker.armed.is_none() {
        return;
    }

    let Some(star_pos) = slots.star.and_then(|e| positions.get(e).ok()) else {
        return;
    };
    let center = origin.to_render(star_pos.0);
    let lie_flat = Quat::from_rotation_arc(Vec3::Z, Vec3::Y);

    for (index, radius) in slots.radii.iter().enumerate() {
        let targeted = slots.targeted == Some(index);
        gizmos
            .circle(
                Isometry3d::new(center, lie_flat),
                RenderOrigin::scale(*radius),
                if targeted { RING_TARGETED } else { RING_COLOR },
            )
            .resolution(128);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FLOOR: f64 = 1.0e10;
    const OUTER: f64 = 1.0e13;

    #[test]
    fn empty_system_spaces_slots_evenly_in_log_radius() {
        let radii = distribute_slots(FLOOR, vec![], OUTER, 8);
        assert_eq!(radii.len(), 8);

        // Equal ratios between neighbours is what "evenly spaced" means here.
        let ratios: Vec<f64> = radii.windows(2).map(|w| w[1] / w[0]).collect();
        let first = ratios[0];
        for r in &ratios {
            assert!((r - first).abs() / first < 1e-9, "ratios drift: {ratios:?}");
        }
        assert!(radii[0] > FLOOR && *radii.last().unwrap() < OUTER);
    }

    #[test]
    fn no_slot_lands_inside_a_keep_out_zone() {
        let zones = vec![(5.0e10, 2.0e11), (8.0e11, 3.0e12)];
        let radii = distribute_slots(FLOOR, zones.clone(), OUTER, 8);

        assert_eq!(radii.len(), 8);
        for r in &radii {
            for (lo, hi) in &zones {
                assert!(
                    r < lo || r > hi,
                    "slot {r:e} sits inside zone {lo:e}..{hi:e}"
                );
            }
            assert!(*r >= FLOOR, "slot {r:e} is below the timestep floor");
        }
    }

    /// A gap too narrow to be worth offering should be skipped rather than
    /// producing a ring wedged against two keep-out boundaries.
    #[test]
    fn skips_windows_narrower_than_the_minimum() {
        // Leaves a sliver from 1.00e11 to 1.02e11 — under MIN_WINDOW_DEX.
        let zones = vec![(FLOOR, 1.0e11), (1.02e11, 5.0e11)];
        let radii = distribute_slots(FLOOR, zones, OUTER, 6);

        assert_eq!(radii.len(), 6);
        for r in &radii {
            assert!(
                !(1.0e11..=1.02e11).contains(r),
                "slot {r:e} landed in the sliver"
            );
            assert!(*r > 5.0e11, "slot {r:e} should be beyond the outer zone");
        }
    }

    /// Zones covering everything available must yield nothing, rather than
    /// silently offering an unstable ring.
    #[test]
    fn fully_blocked_system_offers_no_slots() {
        let radii = distribute_slots(FLOOR, vec![(0.0, OUTER * 2.0)], OUTER, 8);
        assert!(radii.is_empty());
    }

    /// The inner limit must track the time scale, since it is set by the
    /// timestep rather than by any physical obstacle.
    #[test]
    fn timestep_floor_shrinks_with_the_time_scale() {
        let mu = G * 1.98892e30;
        let fast = timestep_floor(mu, 86_400.0 * 10.0);
        let slow = timestep_floor(mu, 86_400.0);

        assert!(slow < fast, "slower time scale should allow tighter orbits");
        // Sanity-check against the offline sweep: ~0.105 AU at 10 days/sec.
        assert!(
            (fast / AU - 0.105).abs() < 0.005,
            "floor was {} AU",
            fast / AU
        );
    }
}
