//! Keyboard and mouse control over the simulation.

use bevy::ecs::system::SystemParam;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::math::DVec3;
use bevy::prelude::*;

use crate::bodies::{
    spawn_planet, spawn_solar_system, BodyAssets, BodySpawn, RingSpawn, ShowTrails, Spin,
};
use crate::camera::{OrbitCamera, INSPECT_DISTANCE_FACTOR};
use crate::catalog::{BodyTemplate, Catalog, Group};
use crate::orbits::ShowOrbits;
use crate::physics::*;
use crate::picker::{PickerState, PointerOverUi};
use crate::slots::StableSlots;

/// Fallback body for `P` when the catalog has nothing armed: Earth-like.
const DEFAULT_TEMPLATE: BodyTemplate = BodyTemplate {
    name: "Body",
    mass: 5.972e24,
    radius: 6.371e6,
    texture: "textures/2k_earth_daymap.jpg",
    tint: Color::srgb(0.55, 0.70, 0.95),
    note: "",
    rotation_hours: 24.0,
    tilt_deg: 23.0,
    rings: None,
    group: Group::SolarSystem,
};

#[derive(Resource, Default)]
struct SpawnCounter(usize);

/// Distinguishes a click from a camera drag. Both use the left button, so a
/// press only counts as a click if the cursor barely moved before release.
#[derive(Resource, Default)]
struct DragTracker {
    travel: f32,
}

/// Pixels of cursor travel allowed before a press is treated as a drag.
const CLICK_TRAVEL_TOLERANCE: f32 = 6.0;

/// Everything needed to bring a body into the world, bundled because Bevy caps
/// a system at 16 parameters and `pointer_actions` would otherwise exceed it.
#[derive(SystemParam)]
struct SpawnResources<'w> {
    assets: Res<'w, BodyAssets>,
    asset_server: Res<'w, AssetServer>,
    materials: ResMut<'w, Assets<StandardMaterial>>,
    meshes: ResMut<'w, Assets<Mesh>>,
    counter: ResMut<'w, SpawnCounter>,
}

pub struct InteractionPlugin;

impl Plugin for InteractionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SpawnCounter>()
            .init_resource::<DragTracker>()
            .add_systems(Update, (pointer_actions, time_controls, scene_controls));
    }
}

/// Nearest ray-sphere hit along the ray, or `None`.
fn ray_sphere_hit(ray: &Ray3d, center: Vec3, radius: f32) -> Option<f32> {
    let offset = ray.origin - center;
    let projection = offset.dot(*ray.direction);
    let discriminant = projection * projection - (offset.length_squared() - radius * radius);
    if discriminant < 0.0 {
        return None;
    }
    let distance = -projection - discriminant.sqrt();
    (distance >= 0.0).then_some(distance)
}

/// The left button drives three different actions, so they are resolved in one
/// system to keep the precedence explicit:
///
/// 1. dragging orbits the camera (handled in `camera.rs`) and never selects,
/// 2. a click with a catalog entry armed *places* that body,
/// 3. an unarmed click *selects* whatever body is under the cursor.
///
/// `P` places without needing the picker open, using the armed entry if there
/// is one.
#[allow(clippy::type_complexity)]
fn pointer_actions(
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    motion: Res<AccumulatedMouseMotion>,
    pointer_over_ui: Res<PointerOverUi>,
    mut drag: ResMut<DragTracker>,
    window: Single<&Window>,
    camera_query: Single<(&Camera, &GlobalTransform)>,
    stars: StarQuery,
    origin: Res<RenderOrigin>,
    bodies: Query<(Entity, &Transform), With<CelestialBody>>,
    catalog: Res<Catalog>,
    slots: Res<StableSlots>,
    mut picker: ResMut<PickerState>,
    mut spawn: SpawnResources,
    mut orbit_camera: Single<&mut OrbitCamera>,
    mut commands: Commands,
) {
    if buttons.just_pressed(MouseButton::Left) {
        drag.travel = 0.0;
    }
    if buttons.pressed(MouseButton::Left) {
        drag.travel += motion.delta.length();
    }

    let clicked = buttons.just_released(MouseButton::Left)
        && drag.travel <= CLICK_TRAVEL_TOLERANCE
        && !pointer_over_ui.0;
    let quick_place = keys.just_pressed(KeyCode::KeyP);

    if !clicked && !quick_place {
        return;
    }

    let (camera, camera_transform) = *camera_query;
    let Some(cursor) = window.cursor_position() else {
        return;
    };
    let Ok(ray) = camera.viewport_to_world(camera_transform, cursor) else {
        return;
    };

    let armed = picker.armed.and_then(|index| catalog.0.get(index));

    if quick_place || (clicked && armed.is_some()) {
        let template = armed.cloned().unwrap_or(DEFAULT_TEMPLATE);
        if place_template(
            &template,
            &ray,
            &stars,
            &origin,
            &slots,
            &mut spawn,
            &mut commands,
        ) {
            // One placement per selection, matching the pick-then-place flow.
            picker.armed = None;
        }
        return;
    }

    if clicked {
        select_under_cursor(&ray, camera_transform, &bodies, &mut orbit_camera);
    }
}

/// Drop a body onto the targeted stable ring, at the cursor's angle.
///
/// The cursor chooses *where along* the orbit the body appears; the ring fixes
/// the radius. Snapping rather than honouring the exact click is deliberate —
/// an arbitrary radius can land inside a planet's keep-out zone or below the
/// timestep floor, and then the orbit visibly degrades.
///
/// Returns whether anything was placed.
fn place_template(
    template: &BodyTemplate,
    ray: &Ray3d,
    stars: &StarQuery,
    origin: &RenderOrigin,
    slots: &StableSlots,
    spawn: &mut SpawnResources,
    commands: &mut Commands,
) -> bool {
    let Some(hit) = ray.plane_intersection_point(Vec3::ZERO, InfinitePlane3d::new(Vec3::Y)) else {
        return false;
    };

    // No ring targeted means there is nowhere stable to put it.
    let Some(radius) = slots.targeted_radius() else {
        return false;
    };

    // Launch around the star the rings were computed for, which may not be the
    // Sun once there is more than one system.
    let Some((star_mass, star_pos, star_vel, _)) = dominant_star(stars, origin.0) else {
        return false;
    };

    let aim = origin.to_physics(hit) - star_pos.0;
    let flat = DVec3::new(aim.x, 0.0, aim.z);
    let direction = if flat.length_squared() > 0.0 {
        flat.normalize()
    } else {
        DVec3::X
    };
    let position = star_pos.0 + direction * radius;

    // Prograde, matching the preset planets. The two-body value uses the
    // combined mass, so a heavy body still starts on a closed circle rather
    // than slightly slow.
    let tangent = DVec3::Y.cross(direction);
    let velocity = star_vel.0 + tangent * circular_speed(star_mass.0 + template.mass, radius);

    spawn.counter.0 += 1;

    spawn_planet(
        commands,
        &spawn.assets,
        &mut spawn.materials,
        &mut spawn.meshes,
        BodySpawn {
            name: template.name.to_string(),
            mass: template.mass,
            radius: template.radius,
            position,
            velocity,
            tint: template.tint,
            texture: spawn.asset_server.load(template.texture),
            spin: Spin {
                period: template.rotation_hours * 3_600.0,
                tilt: template.tilt_deg,
            },
            rings: template.rings.map(|ring| RingSpawn {
                texture: spawn.asset_server.load(ring.texture),
                inner: ring.inner,
                outer: ring.outer,
            }),
        },
    );
    true
}

/// Focus whichever body the ray hits, framed close enough to read its surface.
fn select_under_cursor(
    ray: &Ray3d,
    camera_transform: &GlobalTransform,
    bodies: &Query<(Entity, &Transform), With<CelestialBody>>,
    orbit_camera: &mut OrbitCamera,
) {
    let mut best: Option<(Entity, f32, f32)> = None;

    for (entity, transform) in bodies {
        let center = transform.translation;
        // Distant planets are only a few pixels across, so grow the pick sphere
        // with distance to keep them clickable without hurting near-field aim.
        let radius = transform
            .scale
            .x
            .max(camera_transform.translation().distance(center) * 0.012);

        if let Some(distance) = ray_sphere_hit(ray, center, radius) {
            if best.is_none_or(|(_, nearest, _)| distance < nearest) {
                best = Some((entity, distance, transform.scale.x));
            }
        }
    }

    if let Some((entity, _, render_radius)) = best {
        orbit_camera.focused_body = Some(entity);
        orbit_camera.distance = (render_radius * INSPECT_DISTANCE_FACTOR).max(0.6);
    }
}

fn time_controls(keys: Res<ButtonInput<KeyCode>>, mut settings: ResMut<SimSettings>) {
    if keys.just_pressed(KeyCode::Space) {
        settings.paused = !settings.paused;
    }
    if keys.just_pressed(KeyCode::BracketRight) {
        settings.time_scale = (settings.time_scale * 1.5).min(3.0e8);
    }
    if keys.just_pressed(KeyCode::BracketLeft) {
        settings.time_scale = (settings.time_scale / 1.5).max(1.0);
    }
}

fn scene_controls(
    keys: Res<ButtonInput<KeyCode>>,
    bodies: Query<Entity, With<CelestialBody>>,
    planets: Query<Entity, (With<CelestialBody>, Without<Star>)>,
    mut show_trails: ResMut<ShowTrails>,
    mut show_orbits: ResMut<ShowOrbits>,
    mut settings: ResMut<SimSettings>,
    mut counter: ResMut<SpawnCounter>,
    mut commands: Commands,
) {
    if keys.just_pressed(KeyCode::KeyT) {
        show_trails.0 = !show_trails.0;
    }

    if keys.just_pressed(KeyCode::KeyO) {
        show_orbits.0 = !show_orbits.0;
    }

    // Clear every body except the star.
    if keys.just_pressed(KeyCode::KeyC) {
        for entity in &planets {
            commands.entity(entity).despawn();
        }
        counter.0 = 0;
    }

    // Full reset back to the real solar system.
    if keys.just_pressed(KeyCode::KeyR) {
        for entity in &bodies {
            commands.entity(entity).despawn();
        }
        counter.0 = 0;
        settings.elapsed = 0.0;
        commands.run_system_cached(spawn_solar_system);
    }
}
