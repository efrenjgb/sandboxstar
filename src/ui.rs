//! On-screen status readout, body inspector, and control legend.

use bevy::prelude::*;

use crate::bodies::SUN_MASS;
use crate::camera::OrbitCamera;
use crate::orbits::osculating_elements;
use crate::physics::{
    dominant_star, BodyName, BodyRadius, CelestialBody, Mass, Position, SimSettings, Star,
    StarQuery, Velocity, AU, G, LIGHT_YEAR,
};

const CONTROLS: &str = "\
click body  inspect          drag  orbit camera
scroll      zoom             B     catalog panel
Tab         cycle focus      P     place at cursor
Esc         back to system   Space pause
[ ]         time scale       T     trails
O           orbit ellipses   C     clear planets
R           reset solar system";

#[derive(Component)]
struct StatusText;

#[derive(Component)]
struct InspectorText;

/// Everything the inspector reads off a body. `Option<&Star>` distinguishes the
/// central star, which has no orbit of its own to report.
type InspectedBody<'w> = (
    &'w BodyName,
    &'w Mass,
    &'w BodyRadius,
    &'w Position,
    &'w Velocity,
    Option<&'w Star>,
);

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_hud)
            .add_systems(Update, (update_status, update_inspector));
    }
}

fn spawn_hud(mut commands: Commands) {
    commands.spawn((
        StatusText,
        Text::new(""),
        TextFont {
            font_size: 15.0,
            ..default()
        },
        TextColor(Color::srgb(0.85, 0.89, 1.0)),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(14.0),
            left: Val::Px(16.0),
            ..default()
        },
    ));

    commands.spawn((
        InspectorText,
        Text::new(""),
        TextFont {
            font_size: 15.0,
            ..default()
        },
        TextColor(Color::srgb(0.92, 0.94, 1.0)),
        // Left column, below the status block. The catalog panel occupies the
        // whole right side, so a right-anchored inspector collides with it.
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(150.0),
            left: Val::Px(16.0),
            ..default()
        },
        BackgroundColor(Color::srgba(0.04, 0.05, 0.09, 0.72)),
    ));

    commands.spawn((
        Text::new(CONTROLS),
        TextFont {
            font_size: 13.0,
            ..default()
        },
        TextColor(Color::srgb(0.55, 0.60, 0.72)),
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(14.0),
            left: Val::Px(16.0),
            ..default()
        },
    ));
}

fn update_status(
    settings: Res<SimSettings>,
    camera: Single<&OrbitCamera>,
    bodies: Query<&BodyName, With<CelestialBody>>,
    names: Query<&BodyName>,
    mut status: Single<&mut Text, With<StatusText>>,
) {
    let focus = camera
        .focused_body
        .and_then(|entity| names.get(entity).ok())
        .map(|name| name.0.as_str())
        .unwrap_or("system barycenter");

    status.0 = format!(
        "{}\nelapsed   {}\nrate      {} / sec\nbodies    {}\nfocus     {}",
        if settings.paused { "PAUSED" } else { "RUNNING" },
        format_duration(settings.elapsed),
        format_duration(settings.time_scale),
        bodies.iter().count(),
        focus,
    );
}

/// Report the focused body's physical properties and its current orbit.
///
/// Everything here is derived from the live simulation state, not from the
/// spawn-time constants, so the orbital figures track perturbation in real time.
fn update_inspector(
    camera: Single<&OrbitCamera>,
    stars: StarQuery,
    bodies: Query<InspectedBody>,
    mut inspector: Single<(&mut Text, &mut Node), With<InspectorText>>,
) {
    let (ref mut text, ref mut node) = *inspector;

    let Some(entity) = camera.focused_body else {
        text.0.clear();
        node.padding = UiRect::ZERO;
        return;
    };
    let Ok((name, mass, radius, position, velocity, is_star)) = bodies.get(entity) else {
        text.0.clear();
        node.padding = UiRect::ZERO;
        return;
    };

    node.padding = UiRect::axes(Val::Px(14.0), Val::Px(12.0));

    let mut report = format!(
        "{}\n\nmass        {}\nradius      {}",
        name.0,
        format_mass(mass.0),
        format_distance(radius.0),
    );

    // The star has no orbit of its own to report.
    if is_star.is_none() {
        let Some((star_mass, star_pos, star_vel, _)) = dominant_star(&stars, position.0) else {
            return;
        };
        let r_vec = position.0 - star_pos.0;
        let v_vec = velocity.0 - star_vel.0;
        let mu = G * (star_mass.0 + mass.0);

        report.push_str(&format!(
            "\n\ndistance    {}\nspeed       {:.2} km/s",
            format_distance(r_vec.length()),
            v_vec.length() / 1000.0,
        ));

        match osculating_elements(mu, r_vec, v_vec) {
            Some(orbit) => report.push_str(&format!(
                // Bevy's default font has no degree glyph; spell it out.
                "\n\nsemi-major  {}\neccentricity {:.4}\ninclination {:.2} deg\nperiod      {}\nperiapsis   {}\napoapsis    {}",
                format_distance(orbit.semi_major),
                orbit.eccentricity,
                orbit.inclination.to_degrees(),
                format_duration(orbit.period(mu)),
                format_distance(orbit.periapsis()),
                format_distance(orbit.apoapsis()),
            )),
            None => report.push_str("\n\norbit       unbound (escaping)"),
        }
    } else {
        // This star's own mass, not the Sun's — there is more than one now.
        report.push_str(&format!("\n\nmass        {:.3} x Sun", mass.0 / SUN_MASS));

        // Distance from the world origin, which is where the Sun sits.
        let from_sol = position.0.length();
        if from_sol > 0.01 * LIGHT_YEAR {
            report.push_str(&format!(
                "\ndistance    {:.4} ly from Sol",
                from_sol / LIGHT_YEAR
            ));
        } else {
            report.push_str("\nour own star");
        }
    }

    text.0 = report;
}

/// Kilograms, in scientific notation with a familiar comparison.
fn format_mass(kg: f64) -> String {
    let exponent = kg.abs().log10().floor();
    let mantissa = kg / 10f64.powf(exponent);
    format!("{mantissa:.3}e{exponent:.0} kg")
}

/// Meters, as kilometres for body-sized values and AU for orbit-sized ones.
/// The crossover is one million km — comfortably above any planetary radius and
/// below every orbital distance.
fn format_distance(meters: f64) -> String {
    if meters < 1.0e9 {
        format!("{:.0} km", meters / 1_000.0)
    } else {
        format!("{:.3} AU", meters / AU)
    }
}

/// Render a span of seconds in whichever unit reads most naturally.
fn format_duration(seconds: f64) -> String {
    const MINUTE: f64 = 60.0;
    const HOUR: f64 = 3_600.0;
    const DAY: f64 = 86_400.0;
    const YEAR: f64 = 365.25 * DAY;

    match seconds {
        s if s < MINUTE => format!("{s:.1} s"),
        s if s < HOUR => format!("{:.1} min", s / MINUTE),
        s if s < DAY => format!("{:.1} hr", s / HOUR),
        s if s < YEAR => format!("{:.1} days", s / DAY),
        s => format!("{:.2} yr", s / YEAR),
    }
}
