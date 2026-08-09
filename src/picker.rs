//! Bottom-right catalog panel for choosing a body to place.
//!
//! Flow: click an entry to arm it, then click in the scene to place it there.
//! Arming is a two-step deliberately — the same left button also orbits the
//! camera and selects existing bodies, so placement has to be an explicit mode
//! rather than something a stray click can trigger.

use bevy::prelude::*;

use crate::catalog::Catalog;
use crate::physics::AU;
use crate::slots::StableSlots;

const PANEL_BG: Color = Color::srgba(0.04, 0.05, 0.09, 0.88);
const ROW_IDLE: Color = Color::srgba(1.0, 1.0, 1.0, 0.02);
const ROW_HOVER: Color = Color::srgba(1.0, 1.0, 1.0, 0.10);
const ROW_ARMED: Color = Color::srgba(0.35, 0.62, 1.0, 0.30);

/// Picker visibility and the currently armed catalog index.
#[derive(Resource, Default)]
pub struct PickerState {
    pub hidden: bool,
    /// Index into [`Catalog`], set by clicking a row, cleared once placed.
    pub armed: Option<usize>,
}

/// True while the cursor is over any interactive UI element. World-space
/// clicking and camera dragging both consult this so that using the panel does
/// not also fling the camera or drop a planet behind it.
#[derive(Resource, Default)]
pub struct PointerOverUi(pub bool);

#[derive(Component)]
struct PickerRoot;

#[derive(Component)]
struct CatalogRow(usize);

#[derive(Component)]
struct PickerHint;

pub struct PickerPlugin;

impl Plugin for PickerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Catalog>()
            .init_resource::<PickerState>()
            .init_resource::<PointerOverUi>()
            .add_systems(Startup, spawn_picker)
            .add_systems(
                Update,
                (
                    track_pointer_over_ui,
                    toggle_picker,
                    handle_row_clicks,
                    style_rows,
                    update_hint,
                ),
            );
    }
}

fn track_pointer_over_ui(
    interactions: Query<&Interaction>,
    mut pointer_over_ui: ResMut<PointerOverUi>,
) {
    pointer_over_ui.0 = interactions
        .iter()
        .any(|interaction| !matches!(interaction, Interaction::None));
}

fn spawn_picker(mut commands: Commands, catalog: Res<Catalog>) {
    commands
        .spawn((
            PickerRoot,
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(14.0),
                right: Val::Px(18.0),
                width: Val::Px(320.0),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(Val::Px(10.0)),
                row_gap: Val::Px(2.0),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(PANEL_BG),
            BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.12)),
        ))
        .with_children(|panel| {
            panel.spawn((
                Text::new("CATALOG                       B  hide"),
                TextFont {
                    font_size: 12.0,
                    ..default()
                },
                TextColor(Color::srgb(0.62, 0.68, 0.82)),
                Node {
                    margin: UiRect::bottom(Val::Px(6.0)),
                    ..default()
                },
            ));

            let mut current_group = None;
            for (index, template) in catalog.0.iter().enumerate() {
                if current_group != Some(template.group) {
                    current_group = Some(template.group);
                    panel.spawn((
                        Text::new(template.group.label()),
                        TextFont {
                            font_size: 10.0,
                            ..default()
                        },
                        TextColor(Color::srgb(0.45, 0.50, 0.62)),
                        Node {
                            margin: UiRect::new(
                                Val::Px(2.0),
                                Val::ZERO,
                                Val::Px(6.0),
                                Val::Px(3.0),
                            ),
                            ..default()
                        },
                    ));
                }

                panel
                    .spawn((
                        Button,
                        CatalogRow(index),
                        Node {
                            flex_direction: FlexDirection::Column,
                            padding: UiRect::axes(Val::Px(6.0), Val::Px(3.0)),
                            ..default()
                        },
                        BackgroundColor(ROW_IDLE),
                    ))
                    .with_children(|row| {
                        row.spawn((
                            Text::new(template.name),
                            TextFont {
                                font_size: 12.5,
                                ..default()
                            },
                            TextColor(template.tint),
                        ));
                        row.spawn((
                            Text::new(template.note),
                            TextFont {
                                font_size: 9.5,
                                ..default()
                            },
                            TextColor(Color::srgb(0.50, 0.55, 0.66)),
                        ));
                    });
            }

            panel.spawn((
                PickerHint,
                Text::new(""),
                TextFont {
                    font_size: 10.0,
                    ..default()
                },
                TextColor(Color::srgb(0.55, 0.62, 0.78)),
                Node {
                    margin: UiRect::top(Val::Px(8.0)),
                    ..default()
                },
            ));
        });
}

fn toggle_picker(
    keys: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<PickerState>,
    mut root: Single<&mut Node, With<PickerRoot>>,
) {
    if !keys.just_pressed(KeyCode::KeyB) {
        return;
    }
    state.hidden = !state.hidden;
    root.display = if state.hidden {
        Display::None
    } else {
        Display::Flex
    };
    if state.hidden {
        // Do not leave a hidden panel holding an armed selection.
        state.armed = None;
    }
}

fn handle_row_clicks(
    rows: Query<(&Interaction, &CatalogRow), Changed<Interaction>>,
    mut state: ResMut<PickerState>,
) {
    for (interaction, row) in &rows {
        if *interaction == Interaction::Pressed {
            // Clicking the armed row again disarms it.
            state.armed = if state.armed == Some(row.0) {
                None
            } else {
                Some(row.0)
            };
        }
    }
}

fn style_rows(
    state: Res<PickerState>,
    mut rows: Query<(&Interaction, &CatalogRow, &mut BackgroundColor)>,
) {
    for (interaction, row, mut background) in &mut rows {
        *background = BackgroundColor(if state.armed == Some(row.0) {
            ROW_ARMED
        } else if *interaction == Interaction::Hovered {
            ROW_HOVER
        } else {
            ROW_IDLE
        });
    }
}

fn update_hint(
    state: Res<PickerState>,
    catalog: Res<Catalog>,
    slots: Res<StableSlots>,
    mut hint: Single<(&mut Text, &mut TextColor), With<PickerHint>>,
) {
    let (ref mut text, ref mut color) = *hint;

    let Some(template) = state.armed.and_then(|index| catalog.0.get(index)) else {
        text.0 = "click an entry, then click a ring to place it\nexoplanet textures are stand-ins"
            .into();
        **color = TextColor(Color::srgb(0.45, 0.50, 0.62));
        return;
    };

    match slots.targeted_radius() {
        Some(radius) => {
            text.0 = format!("place {} at {:.3} AU", template.name, radius / AU);
            **color = TextColor(Color::srgb(0.60, 0.80, 1.0));
        }
        None => {
            text.0 = format!("{}: aim at a ring to place it", template.name);
            **color = TextColor(Color::srgb(0.72, 0.66, 0.45));
        }
    }
}
