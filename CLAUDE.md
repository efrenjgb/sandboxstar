# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project

`unisb` is a 3D solar system sandbox: real Newtonian n-body gravity in SI units, rendered
with Bevy 0.18. Nothing is animated along a path — planets stay in orbit because their
initial state vectors are correct, and they perturb each other freely.

## Commands

```sh
cargo run                  # debug build (deps are opt-level 3, so it is playable)
cargo run --release        # noticeably smoother once body count grows
cargo check                # fastest feedback loop while editing
cargo clippy --all-targets
cargo fmt
```

```sh
cargo test                          # all tests
cargo test round_trips              # a single test by name substring
cargo test -- --nocapture           # show stdout from tests
```

Tests live in `src/orbits.rs` (element recovery), `src/slots.rs` (slot geometry and the
timestep floor) and `src/bodies.rs` (the Alpha Centauri binary). Anything with closed-form
math is worth testing directly — it is easy to get subtly wrong and hard to spot on screen.
Note that tolerances at interstellar range must be **relative**: one f64 ULP at 4.1e16 m is
already ~9 m.

Toolchain note: the pinned Bevy is **0.18.1** because Bevy 0.19 requires rustc 1.95 and
this machine has 1.93. Do not bump Bevy without checking `rustc --version` first.
Homebrew `node`/`npm` are broken on this machine (missing `libllhttp`); irrelevant to
this project but do not attempt JS tooling here.

## Architecture

Each module is a Bevy plugin, all registered in `main.rs`:

| Module | Owns |
|---|---|
| `physics.rs` | Components, the integrator, unit conversion, `SimSettings` |
| `bodies.rs` | Preset systems (Sol, Alpha Centauri), spawning, trails, sky points |
| `orbits.rs` | Live osculating-ellipse prediction, plus its tests |
| `catalog.rs` | Placeable body templates: solar planets + real exoplanets |
| `picker.rs` | Catalog panel UI, arm/disarm state, `PointerOverUi` |
| `slots.rs` | Stable-orbit ring finder, snap target, ring rendering (+ tests) |
| `camera.rs` | Orbit camera and focus tracking |
| `interaction.rs` | Keyboard/mouse control |
| `ui.rs` | HUD text |

### Render space is relative (floating origin)

`RenderOrigin` (a `Resource` in `physics.rs`) holds a position in **meters**; every
physics->render conversion goes through `origin.to_render()` / `origin.to_physics()`. There
are no origin-free conversion helpers any more — reintroducing one will silently break the
second star system.

`camera.rs::track_focus` re-centres the origin on the focused body each frame. That is what
keeps `f32` fed with small numbers: Alpha Centauri sits 4.1e7 render units out, where `f32`
quantises to ~2.5 units, so absolute rendering is impossible.

Knock-on rules:
- **`Trail` stores physics-space `DVec3`**, not render `Vec3`. Render coordinates move under
  stored points whenever the origin shifts.
- The starfield backdrop follows the camera (`follow_camera`), since it can no longer sit at
  a fixed render position.
- Stars beyond `SKY_THRESHOLD` are drawn by `draw_distant_stars` as sky points rather than
  geometry; `draw_body_markers` skips them so the two do not both draw.

### There is more than one star

`Single<..., With<Star>>` is wrong now — `Single` matches *exactly one*, so a second star
silently disables whatever system uses it. Use `physics::StarQuery` plus
`physics::dominant_star(&stars, point)`, which ranks by `GM / r^2`. Orbit ellipses, the
inspector, the slot finder and placement all resolve "which star?" that way.

Anything reporting a stellar property must read it from the focused star, not from
`SUN_MASS`. That bug shipped once already: the inspector reported the Sun's mass ratio for
Alpha Centauri A.

### The two coordinate systems (most important thing to understand)

There are **two** representations of every body's position, and conflating them is the
easiest way to break this codebase.

- **Physics truth** — `Position`/`Velocity`/`Acceleration` components, `DVec3` in **f64
  meters**. All simulation reads and writes these.
- **Render output** — Bevy's `Transform`, `Vec3` in **f32 world units**.

`f64` is not optional here: Earth orbits at `1.496e11` m, where `f32` gives ~10 km of
resolution — enough to visibly corrupt an orbit. `Transform` is f32 and cannot hold the
simulation state.

`sync_transforms` (PostUpdate, in `physics.rs`) projects f64 → f32 every frame.
**Consequence: never write `Transform.translation` on a body — it is overwritten each
frame.** To move a body, write its `Position`. `Transform.scale` and `rotation` are
untouched by the sync and are safe to set (scale is used for body radius at spawn).

Conversions go through `RenderOrigin` (see above) and `render_radius`; never open-code the
scale factor. `RENDER_SCALE` is `1e-9` (one world unit ≈ one million km, Earth's orbit
≈ 150 units). Body radii use a separate sub-linear power law — see "Rendered radius is not
proportional to distance" below.

### Integrator ordering

Velocity-Verlet is split across three systems `.chain()`ed in `FixedUpdate` and gated by
`not_paused`. **The order is load-bearing:**

1. `integrate_positions` — advances x using the acceleration from the *previous* tick
2. `accumulate_gravity` — moves `Acceleration` into `PrevAcceleration`, zeroes it, then
   recomputes it pairwise
3. `integrate_velocities` — advances v by the average of `PrevAcceleration` and `Acceleration`

Inserting a system between these, or reordering them, silently degrades the integrator
to something non-symplectic and planets will spiral into the star.

`accumulate_gravity` uses `Query::iter_combinations_mut`, which yields each unordered
pair once with disjoint mutable access, so both sides of Newton's third law are written
from one force evaluation.

Physics runs at fixed **120 Hz** (`FIXED_HZ`) regardless of framerate. Each tick advances
`time_scale / 120` simulated seconds, so `SimSettings::time_scale` is an accuracy knob as
well as a speed knob — at high rates the timestep grows large relative to short orbits and
you get non-physical precession. That is a known tradeoff, not a bug.

### Spawning

Keplerian elements (`PlanetSpec` in `bodies.rs`) are converted to state vectors **once**,
at spawn, in `state_from_elements`, which starts each body at aphelion — an apsis is where
velocity is exactly perpendicular to radius, so the state vector falls straight out of
vis-viva with no angle solving. After spawn the elements are never read again; orbits are
whatever the n-body integration produces.

All spawning goes through `bodies::spawn_planet` so the component set stays consistent. A
body needs the full set — `CelestialBody`, `Mass`, `Position`, `Velocity`, `Acceleration`,
`PrevAcceleration`, plus `BodyTint` and `Trail` for visualization — or it will be silently
skipped by some systems and not others.

### Two kinds of orbit visualization

Do not confuse them; they answer different questions and are toggled separately.

- **Trails** (`bodies.rs`, `T`) — a ring buffer of sampled past positions. Purely
  historical, no math.
- **Osculating ellipses** (`orbits.rs`, `O`) — the *predicted* full orbit, recovered from
  each body's live state vector every frame via the two-body element equations. Nothing is
  stored; it is a derived readout, which is why perturbations show up in it immediately.

`osculating_elements` deliberately returns `None` for unbound (`e ≥ 1`) and radial
trajectories rather than drawing a degenerate curve — preserve that behaviour when
editing. Elements are computed **relative to the star's current position and velocity**,
not in absolute coordinates; the star moves around the barycenter, and using absolute
vectors skews every ellipse. The same function feeds the inspector panel in `ui.rs`.

A third overlay, `draw_body_markers` in `bodies.rs`, draws a billboarded ring scaled to a
fixed fraction of camera distance. At system scale a planet's rendered radius is under a
pixel, so without it bodies are invisible and unclickable; it suppresses itself once the
body is big enough on screen.

### Rendered radius is not proportional to distance

`render_radius` is deliberately **not** `RENDER_SCALE`-proportional. True radii span four
orders of magnitude while orbits span two, so a single linear factor either leaves planets
sub-pixel or inflates the Sun until it swallows the inner system. It uses a sub-linear
power law instead — see the constants at the top of `physics.rs`. Positions are linear;
radii are not. Do not "fix" this into a single scale factor.

### Placement is constrained to computed slots

`slots.rs` decides where a new body may go, and `interaction.rs` **snaps** to it — the
cursor only chooses the angle. Two limits, deliberately kept separate because they behave
differently:

- **Timestep floor** (`timestep_floor`) — the smallest orbit that still gets
  `MIN_STEPS_PER_ORBIT` (150) steps per lap. Derived from `time_scale / FIXED_HZ`, so it
  **moves when the user changes the time scale**. Numerics, not physics.
- **Hill keep-out zones** — `±HILL_MARGIN` (3.5) Hill radii around every existing body's
  live periapsis/apoapsis. Physics; does not move with the time scale.

Slots are spread evenly in **log** radius across the surviving gaps. Switching that to
linear spacing collapses all eight rings into the outer system — the weighting is
load-bearing, not cosmetic.

Everything recomputes every frame from live state (9 bodies, negligible cost) so the rings
track perturbation and body count. The geometry lives in the pure `distribute_slots`
function precisely so it can be tested without a `World` — extend those tests rather than
reaching for an integration test.

Known limitation, deliberately not modelled: mean-motion resonances. A ring can land near a
2:1 with a massive planet and drift over long runs. Don't claim the rings guarantee
stability; they rule out the two failure modes that actually show up on screen.

### The left mouse button does three things

Drag orbits the camera, click selects a body, and click-with-a-catalog-entry-armed places
one. All three are resolved in `interaction.rs::pointer_actions` in that precedence order,
deliberately in a single system so the ordering is explicit rather than emergent from
schedule order. Two guards make it work:

- `DragTracker` accumulates cursor travel per press; over `CLICK_TRAVEL_TOLERANCE` it is a
  drag, not a click.
- `PointerOverUi` (set in `picker.rs` from any non-`None` `Interaction`) suppresses world
  clicks *and* camera drag/zoom while the cursor is over the panel. Any new UI must carry
  `Interaction` for this to keep working.

`pointer_actions` is near Bevy's **16-parameter system limit** — spawn-related resources
are already bundled into the `SpawnResources` `SystemParam`. Adding a parameter will hit
"does not describe a valid system configuration"; extend the bundle instead.

### Orientation convention

The system is **prograde about +Y**: angular momentum `r × v` points along `+Y`, so
bodies orbit counter-clockwise viewed from above the ecliptic. Preset planets get this
from `vel_local = DVec3::NEG_Z` in `state_from_elements`; interactive placement gets it
from `DVec3::Y.cross(offset)`. Flipping either one leaves every other orbital element
correct while silently reporting inclination as `180 - i`, which is why
`prograde_orbit_has_zero_inclination` exists.

### Assets

Textures are CC BY 4.0 from Solar System Scope; `assets/textures/CREDITS.md` carries the
attribution and must survive redistribution. Two non-obvious requirements:

- Bevy's `jpeg` feature is enabled explicitly in `Cargo.toml`. It is **not** a default
  feature, and without it the textures fail to load silently — bodies just render
  untextured with no error.
- Body meshes must be `Sphere::mesh().uv(..)`, not `.ico(..)`. Icospheres have no
  longitude/latitude UVs, so equirectangular maps smear across them.
- **Flat primitives are built in the XY plane.** `Annulus` (Saturn's rings) needs the same
  −90° X rotation as the sphere to lie in a planet's equatorial plane. Rings are spawned as
  a *child* of the planet with radii in planet radii, so scale and axial tilt are inherited
  rather than recomputed — do not "simplify" that into a sibling entity with absolute radii.
  Ring materials need `alpha_mode: Blend` (the gaps live in the texture's alpha) plus
  `double_sided: true` and `cull_mode: None`, or the underside renders black.
- **Bevy's UV sphere is generated Z-up** (`z = r * sin(stack_angle)`), so its poles land
  on ±Z while the world is Y-up. Left alone, every planet lies on its side with a pole
  aimed at the star. `init_assets` bakes a -90° rotation about X into the mesh to stand it
  upright; do not remove it, and note that any *other* UV sphere added later needs the
  same treatment. The UV layout itself is correct equirectangular (`v = 0` at the north
  pole), so this is a mesh-orientation fix, never a texture or UV fix.

## Bevy 0.18 API notes

Bevy's API churns hard between releases and most training data predates 0.18. These
tripped up the initial build; verify against the version in the registry rather than
recalling older APIs:

- Buffered events use `MessageReader<T>`, not `EventReader<T>`.
- HDR is the `Hdr` marker component (`bevy::render::view::Hdr`), not `Camera { hdr: true }`.
- Ambient light is the `GlobalAmbientLight` **resource**; `AmbientLight` is a per-camera
  component and is not a `Resource`.
- `WindowResolution: From<(u32, u32)>` — float tuples do not convert.
- Meshes/materials are `Mesh3d(handle)` / `MeshMaterial3d(handle)` components.
- Prefer `Single<...>` over `Query::single().unwrap()`; the system skips when unmatched.

**Ground yourself in the real API before writing Bevy code.** The crate vendors its full
example suite locally:

```sh
ls ~/.cargo/registry/src/*/bevy-0.18.1/examples/
```

`examples/ecs/iter_combinations.rs` is upstream's own n-body example and is the reference
for the gravity pass; `examples/3d/3d_viewport_to_world.rs` covers the cursor raycast used
by planet placement.

## Conventions

- Physical constants and unit conversions belong in `physics.rs`, not inlined at call sites.
- Comments explain *why* a value or ordering is what it is (softening, exaggeration
  factors, integrator order) — the numeric choices are non-obvious and easy to "clean up"
  into something wrong.
