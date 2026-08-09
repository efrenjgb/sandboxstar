//! unisb — a Newtonian solar-system sandbox.
//!
//! Gravity is simulated in true SI units with velocity-Verlet integration over
//! all body pairs. See `physics.rs` for the f64/f32 split that keeps orbits
//! stable at interplanetary distances.

// Bevy system parameters are dependency injection, not a conventional argument
// list, so the usual arity limit does not carry useful signal here.
#![allow(clippy::too_many_arguments)]

mod bodies;
mod camera;
mod catalog;
mod interaction;
mod orbits;
mod physics;
mod picker;
mod slots;
mod ui;

use bevy::prelude::*;

fn main() {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "unisb — solar system".into(),
                        resolution: (1440u32, 900u32).into(),
                        ..default()
                    }),
                    ..default()
                })
                // Nearest sampling would alias the star badly at distance.
                .set(ImagePlugin::default_linear()),
        )
        // A point light alone leaves the outer planets essentially black, since
        // illumination at Neptune is ~1/900th of Earth's. A little ambient fill
        // keeps them readable.
        .insert_resource(GlobalAmbientLight {
            color: Color::srgb(0.6, 0.7, 1.0),
            brightness: 180.0,
            ..default()
        })
        .add_plugins((
            physics::PhysicsPlugin,
            bodies::BodiesPlugin,
            orbits::OrbitsPlugin,
            camera::OrbitCameraPlugin,
            interaction::InteractionPlugin,
            picker::PickerPlugin,
            slots::SlotsPlugin,
            ui::UiPlugin,
        ))
        .run();
}
