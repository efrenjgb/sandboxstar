//! Orbit camera: left-drag to rotate, scroll to zoom, Tab to cycle focus.

use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::math::DVec3;
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::view::Hdr;

use crate::physics::{BodyName, Position, RenderOrigin};
use crate::picker::PointerOverUi;

/// How far back to sit from a focused body, as a multiple of its rendered
/// radius. Close enough to read the surface texture, far enough to see the
/// whole disc.
pub const INSPECT_DISTANCE_FACTOR: f32 = 4.5;

const MIN_DISTANCE: f32 = 0.5;
const MAX_DISTANCE: f32 = 60_000.0;
const ORBIT_SENSITIVITY: f32 = 0.005;
const ZOOM_SENSITIVITY: f32 = 0.18;

#[derive(Component)]
pub struct OrbitCamera {
    /// Point the camera orbits around, in world units.
    pub focus: Vec3,
    pub distance: f32,
    pub yaw: f32,
    pub pitch: f32,
    /// When set, `focus` tracks this body every frame.
    pub focused_body: Option<Entity>,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self {
            focus: Vec3::ZERO,
            // Far enough out to frame the inner system plus Jupiter (~780
            // units). Neptune sits at ~4500; scroll out to reach it.
            distance: 1000.0,
            yaw: 0.0,
            pitch: -0.9,
            focused_body: None,
        }
    }
}

pub struct OrbitCameraPlugin;

impl Plugin for OrbitCameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_camera).add_systems(
            Update,
            (
                cycle_focus,
                orbit_input,
                track_focus,
                apply_camera_transform,
            )
                .chain(),
        );
    }
}

fn spawn_camera(mut commands: Commands) {
    let orbit = OrbitCamera::default();
    commands.spawn((
        Camera3d::default(),
        Camera {
            clear_color: ClearColorConfig::Custom(Color::srgb(0.01, 0.01, 0.03)),
            ..default()
        },
        // Bloom needs an HDR target to have anything above 1.0 to bloom from.
        Hdr,
        // The scene spans from sub-unit planet radii out to Neptune at ~4500
        // units, so the default 1000-unit far plane would clip most of it.
        Projection::from(PerspectiveProjection {
            near: 0.05,
            far: 200_000.0,
            ..default()
        }),
        Tonemapping::TonyMcMapface,
        Bloom::NATURAL,
        Transform::default(),
        orbit,
    ));
}

fn orbit_input(
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    pointer_over_ui: Res<PointerOverUi>,
    mut camera: Single<&mut OrbitCamera>,
) {
    // Dragging or scrolling over the catalog panel must not also move the camera.
    if pointer_over_ui.0 {
        return;
    }

    if buttons.pressed(MouseButton::Left) && motion.delta != Vec2::ZERO {
        camera.yaw -= motion.delta.x * ORBIT_SENSITIVITY;
        camera.pitch = (camera.pitch - motion.delta.y * ORBIT_SENSITIVITY).clamp(
            -std::f32::consts::FRAC_PI_2 + 0.01,
            std::f32::consts::FRAC_PI_2 - 0.01,
        );
    }

    if scroll.delta.y != 0.0 {
        // Exponential zoom keeps the felt speed constant across five orders of
        // magnitude of scene scale.
        camera.distance = (camera.distance * (-scroll.delta.y * ZOOM_SENSITIVITY).exp())
            .clamp(MIN_DISTANCE, MAX_DISTANCE);
    }
}

/// Tab steps focus through the bodies (ordered by orbital radius), Escape
/// releases focus back to the system origin.
fn cycle_focus(
    keys: Res<ButtonInput<KeyCode>>,
    bodies: Query<(Entity, &Position, &Transform), With<BodyName>>,
    mut camera: Single<&mut OrbitCamera>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        camera.focused_body = None;
        camera.focus = Vec3::ZERO;
        camera.distance = OrbitCamera::default().distance;
        return;
    }
    if !keys.just_pressed(KeyCode::Tab) {
        return;
    }

    // Ordered by orbital radius, so Tab walks outward from the star.
    let mut ordered: Vec<(Entity, f64, f32)> = bodies
        .iter()
        .map(|(entity, pos, transform)| (entity, pos.0.length(), transform.scale.x))
        .collect();
    ordered.sort_by(|a, b| a.1.total_cmp(&b.1));

    if ordered.is_empty() {
        return;
    }

    let next = match camera.focused_body {
        None => 0,
        Some(current) => match ordered.iter().position(|(e, _, _)| *e == current) {
            Some(index) => (index + 1) % ordered.len(),
            None => 0,
        },
    };

    let (entity, _, render_radius) = ordered[next];
    camera.focused_body = Some(entity);
    camera.distance = (render_radius * INSPECT_DISTANCE_FACTOR).max(0.6);
}

/// Re-centre render space on whatever is focused, then place the camera's focus
/// point relative to that. Keeping the origin glued to the subject is what makes
/// interstellar distances renderable at all: `f32` never sees a large number.
fn track_focus(
    bodies: Query<&Position>,
    mut origin: ResMut<RenderOrigin>,
    mut camera: Single<&mut OrbitCamera>,
) {
    if let Some(entity) = camera.focused_body {
        match bodies.get(entity) {
            Ok(pos) => {
                origin.0 = pos.0;
                camera.focus = Vec3::ZERO;
            }
            // The focused body was deleted; fall back to the home system.
            Err(_) => {
                camera.focused_body = None;
                camera.focus = Vec3::ZERO;
                origin.0 = DVec3::ZERO;
            }
        }
    } else {
        origin.0 = DVec3::ZERO;
        camera.focus = Vec3::ZERO;
    }
}

fn apply_camera_transform(mut camera: Single<(&OrbitCamera, &mut Transform)>) {
    let (orbit, ref mut transform) = *camera;
    let rotation = Quat::from_euler(EulerRot::YXZ, orbit.yaw, orbit.pitch, 0.0);
    transform.rotation = rotation;
    transform.translation = orbit.focus + rotation * Vec3::new(0.0, 0.0, orbit.distance);
}
