# unisb

[![CI](https://github.com/efrenjgb/sandboxstar/actions/workflows/ci.yml/badge.svg)](https://github.com/efrenjgb/sandboxstar/actions/workflows/ci.yml)

A 3D solar system sandbox with real Newtonian gravity, built on [Bevy](https://bevyengine.org) 0.18.

Builds on Linux, Windows and macOS (Apple silicon).
**[Download the latest release](https://github.com/efrenjgb/sandboxstar/releases/latest)** —
each archive holds the executable plus the `assets/` directory it loads textures from. Keep
them together, or the app starts to a black screen.

Every body attracts every other body. Nothing is on rails — the planets stay in orbit
because their initial state vectors are correct, not because anything is animating them
along a path. Perturb one and the whole system responds.

## Running

```sh
cargo run
```

Release builds are dramatically smoother once you start adding bodies:

```sh
cargo run --release
```

## Controls

| Input | Action |
|---|---|
| **Click a body** | Focus it, zoom in to read its surface, open the inspector |
| **Click a catalog entry, then click in space** | Place that body there |
| Left-drag | Orbit the camera |
| Scroll | Zoom (exponential, so it feels the same at every scale) |
| `B` | Show/hide the catalog panel |
| `P` | Place the armed body (or an Earth-like default) at the cursor |
| `Tab` | Cycle camera focus outward through the bodies |
| `Esc` | Release focus, back to the system view |
| `Space` | Pause / resume |
| `[` `]` | Slow down / speed up time |
| `T` | Toggle orbit trails (where a body has been) |
| `O` | Toggle full orbit ellipses (where it's going) |
| `C` | Remove every planet, keep the star |
| `R` | Reset to the real solar system |

## Two star systems

The Sun and **Alpha Centauri A/B** are both simulated, at their true separation of
**4.344 light-years**. Tab out past Neptune and you reach them; the HUD reports the
distance from Sol.

Alpha Centauri A and B are a real eccentric binary — 23.52 AU semi-major axis, e = 0.518,
on a mutual orbit you can actually watch complete. Some honest caveats:

- Kepler's third law on the published semi-major axis and component masses gives a
  **80.9-year** period; the commonly quoted figure is 79.91 years, which implies a slightly
  smaller axis. Internal consistency is preferred over forcing the catalogue number.
- The quoted 79.32 deg inclination is measured against the plane of the sky as seen from
  Earth, so applying it as a tilt from our ecliptic is an interpretation. The orbit's shape
  and period are right; its absolute orientation in this coordinate frame is arbitrary — as
  is the direction to the system, since the frame's orientation always was.
- Both stars use the Sun's surface texture, tinted by spectral class. There is no real
  imagery of either.
- The two systems are gravitationally independent in any practical sense: their mutual
  orbital period is ~100 million years, and the Sun's displacement from Alpha Centauri's
  pull over a century is about 420 km.

Proxima Centauri is not included. It is a real member of the system, but at 8,700 AU with a
547,000-year period it would sit visually motionless. It is data, so it is easy to add.

## How it works

### Real units

The simulation runs in SI throughout — kilograms, meters, seconds, and the true
gravitational constant `G = 6.6743e-11`. Orbital periods come out correct because the
inputs are correct: Earth really does take a year.

### Rendering across 4 light-years

Alpha Centauri is 4.1e16 m away — **41,100,000 render units**, against Neptune's 4,495.
That is ~9,100x further out than the entire solar system, and `f32` quantises position to
about 2.5 units out there: wider than a whole rendered planet.

So render space is **relative**. `RenderOrigin` holds a position in meters, and everything
is drawn as an offset from it. The origin is re-centred every frame on whatever the camera
is focused on, so `f32` only ever sees small local numbers and precision is always best
exactly where you are looking. This is why you can focus Alpha Centauri A and see a crisp,
stable star rather than a jittering smear — and it is what would let a probe in
interstellar transit be followed later.

Two consequences worth knowing:

- **Trails are stored in physics space**, not render space. Render coordinates shift under
  them whenever the origin moves, which would smear every trail on each camera jump.
- **Distant stars are drawn as sky points.** Past a threshold a star stops being geometry
  and becomes a direction plus a brightness, projected onto the sky at a fixed distance.
  Drawing something 41 million units away as real geometry would destroy depth precision
  for everything else, and direction-and-brightness is genuinely all you get at that range.

What this does *not* buy you is seeing both systems at once. At a zoom where Alpha Centauri
is on screen, the whole solar system out to Neptune spans about **1/6 of a pixel**. That is
not a limitation of the renderer — it is what 4.3 light-years looks like next to 30 AU.

### The precision problem

Earth orbits at `1.496e11` meters. `f32` carries about 7 significant digits, which at
that magnitude leaves roughly **10 km** of position resolution — enough to visibly
corrupt an orbit within a few laps.

So the simulation state (`Position`, `Velocity`, `Acceleration`) is `f64`, and Bevy's
`f32` `Transform` is treated as render output only. One system per frame projects the
`f64` truth down to render space:

```
physics (f64, meters)  ──sync_transforms──>  Transform (f32, world units)
```

`RENDER_SCALE` is `1e-9`, so one world unit is a million kilometers and Earth's orbit
lands at ~150 units. Body radii get a separate exaggeration factor, because planets
drawn at true scale relative to their orbits would be well under a pixel.

### Integration

Velocity-Verlet, split across three systems in `FixedUpdate`:

```
x(t+dt) = x(t) + v(t)·dt + ½·a(t)·dt²
a(t+dt) = F(x(t+dt)) / m
v(t+dt) = v(t) + ½·(a(t) + a(t+dt))·dt
```

Verlet is symplectic — energy oscillates within a bound rather than drifting — so closed
orbits stay closed over long runs. A naive Euler integrator visibly spirals planets into
the star within a few orbits at these timesteps.

The middle step uses Bevy's `Query::iter_combinations_mut`, which yields each unordered
pair exactly once with disjoint mutable access. That lets Newton's third law be applied
from a single force evaluation per pair — half the work of an all-pairs double loop.

Physics runs at a fixed 120 Hz regardless of framerate. Each tick advances
`time_scale / 120` simulated seconds, so raising the time scale trades accuracy for
speed: at very high rates the timestep grows large relative to an orbit and you will see
perihelion precession that isn't physical.

### Orbital elements

The preset planets are specified as Keplerian elements (semi-major axis, eccentricity,
inclination) and converted to state vectors once at spawn, starting each body at
aphelion — the one point besides perihelion where velocity is exactly perpendicular to
the radius, so the state vector falls straight out of the vis-viva equation:

```
v = sqrt( G·M · (2/r − 1/a) )
```

After that the elements are never consulted again. The orbits are whatever the n-body
integration makes them, which means they genuinely perturb each other.

### Inspecting a body

Clicking a body picks it by ray-sphere intersection, frames it at a fixed
multiple of its rendered radius so the surface texture fills the view, and opens
an inspector reporting mass, radius, current distance and speed, plus the
elements that shape the orbit: semi-major axis, eccentricity, inclination,
period, periapsis and apoapsis.

Those orbital figures are recovered from the live state vector every frame, not
read back from the spawn constants — so they track perturbation as it happens.
They also serve as a correctness check on the simulation: focus Venus and you
should read 0.723 AU, e = 0.0069, 3.39 deg, 224.7 days.

Left-drag orbits the camera and left-click selects, so a press only counts as a
selection if the cursor moved less than a few pixels before release.

Because a planet at system scale is well under a pixel across, each body also
draws a small billboarded ring sized as a fixed fraction of camera distance.
That keeps bodies visible and clickable when zoomed out, and disappears once the
body is large enough on screen to stand on its own.

### The catalog

`B` toggles a bottom-right panel listing the eight solar-system planets and ten real
exoplanets. Click an entry to arm it, and eight faint rings appear marking the orbits
that are actually stable. Click near one to drop the body onto it — the ring fixes the
radius, the cursor's angle chooses where along the orbit it starts.

Placement **snaps** to a ring rather than honouring the exact click. An arbitrary radius
can land inside a planet's keep-out zone or below the timestep floor, and the orbit then
visibly degrades within a few laps.

Arming is deliberately two-step. The left button already does three things — drag orbits
the camera, click selects a body — so placement has to be an explicit mode rather than
something a stray click can trigger. Clicking an armed entry again disarms it, and the
panel clears its selection when hidden so it can't place something you've forgotten about.

Exoplanet masses and radii are measured values where measurements exist. Where a planet
does not transit there is no measured radius, and radial-velocity mass is a *minimum*
(`m sin i`) — those entries say so in their note. Solar-system rows are derived from the
same `PLANETS` table the simulation spawns from, so the picker and the preset cannot drift
apart.

No exoplanet has ever been imaged at surface resolution, so their textures are visual
stand-ins borrowed from solar-system bodies of comparable type. The panel says this too.

### How the stable rings are chosen

Two independent limits bracket where a body can sit, and they fail for different reasons.

**The timestep sets an inner limit.** Physics runs at a fixed 120 Hz tick, so each orbit
gets `period / (time_scale / 120)` steps. Below roughly 150 steps per orbit, velocity-Verlet
precesses visibly however empty that space is. At the default 10 days/sec this floor lands
at about **0.105 AU**, and it *moves*: slowing time with `[` pulls it inward.

**The other bodies set the rest.** Anything within ~3.5 Hill radii of an existing orbit
gets scattered by it — that is roughly the edge of a planet's feeding zone. Jupiter's zone
alone spans about **3.7–6.7 AU**.

The remaining gaps are the safe windows, and the eight rings are spread evenly across them
in *log* radius, so each gap gets a share proportional to the orbital room it actually
offers. Without the log weighting all eight would bunch into the outer system, where raw
distances are largest.

Everything is recomputed each frame from the live simulation state, so the rings respond to
bodies being added or removed, to orbits being perturbed, and to the time scale changing.
Placement also uses `sqrt(G(M★ + m) / r)` rather than the star's mass alone, so a
Jupiter-mass body still starts on a closed circle instead of slightly slow.

This is a stability heuristic, not a proof. It catches timestep error and Hill-zone
encounters — the two things that actually ruin orbits on the timescale you watch. It does
not model mean-motion resonances, so a ring that lands near a strong commensurability with
a massive planet (a 2:1 with Jupiter, say) can still drift over long runs.

### Textures

Planets use real surface maps (see `assets/textures/CREDITS.md`). Two details
matter for them to work at all:

- Bevy's `jpeg` feature is **not** on by default. Without it the textures fail
  to load silently and everything renders untextured.
- Bodies are `.uv()` spheres, not icospheres. Equirectangular maps need
  longitude/latitude UVs, which `ico()` does not provide.
- Bevy generates that UV sphere **Z-up**, so its poles sit on ±Z while the world is
  Y-up. Untouched, every planet lies on its side with a pole pointed at the Sun. The
  mesh gets a -90° rotation about X baked in at load, which stands it upright and
  leaves axial tilt and spin to compose naturally on top.

### Rings

Saturn's rings are a **textured annulus**, not particles. Bevy's `Annulus` mesh happens to
generate exactly the right UVs — `u` runs radially from the inner edge to the outer, `v`
runs around — which matches the 2048×125 ring strip texture directly. The Cassini Division
and the C/B/A banding all come from the texture's alpha channel, so there is no procedural
gap logic to get wrong.

Particles were the obvious alternative and are the wrong tool here. Saturn's rings are
optically thick and finely banded; it takes an enormous particle count before they stop
reading as sparse dust, they shimmer as the camera moves, and at this render scale the
whole system spans only a few world units, so the particles would be sub-pixel anyway. The
annulus is one mesh and one draw call.

The ring is a **child** of the planet, with its radii expressed in planet radii, so it
inherits the planet's render scale and axial tilt for free — that inherited 26.73°
obliquity is what gives the rings their correct lean. The mesh needs the same −90° X
rotation as the sphere, since `Annulus` is built in the XY plane.

`RingSpec` lives on `PlanetSpec`, so adding rings elsewhere is a data change rather than a
code change. Only Saturn has them here: the texture set has no ring maps for Jupiter,
Uranus or Neptune, and inventing one would be making up data.

Bodies also spin on their axes at their real sidereal rates and obliquities.
The spin is cosmetic — it is not coupled to the orbital simulation — but the
obliquity values are real, which is why Venus and Uranus (both tilted past 90°)
appear to rotate retrograde.

### Live orbit ellipses

`O` overlays each body's **osculating orbit** — the full ellipse it would follow if the
star were the only other mass present, drawn in a deliberately low-contrast grey since it
is reference geometry rather than data. It is not a stored path. Every frame, the elements
are recovered back out of the body's live state vector:

```
h = r × v                        specific angular momentum
e = (v × h)/μ − r̂                eccentricity vector (points at periapsis)
a = 1 / (2/r − v²/μ)             vis-viva, rearranged
```

and the ellipse is swept from the focus in polar form, `r(ν) = a(1−e²) / (1 + e·cos ν)`.

Because it is derived rather than stored, the ellipse is a live readout of the
simulation: perturb a planet and you watch its predicted orbit stretch, tilt and precess
in real time. Bodies on escape trajectories (`e ≥ 1`) simply have no ellipse drawn, since
there is no closed curve to show.

The elements are computed relative to the star's *current* position and velocity, so the
ellipses correctly follow the star's own wobble around the barycenter. The math is
covered by unit tests in `src/orbits.rs`.

## Layout

```
src/
  main.rs          app wiring, lighting
  physics.rs       components, gravity, Verlet integrator, unit conversion
  bodies.rs        solar system preset, spawning, orbit trails
  orbits.rs        live osculating-ellipse prediction (+ tests)
  camera.rs        orbit camera with focus tracking
  interaction.rs   placement and simulation controls
  ui.rs            HUD
```

## Tests

```sh
cargo test
```

Covers the orbital-element recovery in `orbits.rs`: circular and eccentric orbits
round-trip to within 1e-9, escape and radial trajectories are correctly rejected, and
prograde motion reports inclination 0 rather than 180.

## Credits

Planet and starfield textures by [Solar System Scope](https://www.solarsystemscope.com/textures/),
licensed [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) and redistributed
unmodified. Full attribution in `assets/textures/CREDITS.md`. Note that the contents of
`assets/` carry their own licence, separate from whatever licence covers this repository's
code.

## Things worth trying

- Pause, place a ring of planets at the same radius with `P`, then resume and watch them
  perturb each other out of formation.
- Focus Jupiter with `Tab` and crank the time scale — the Sun visibly wobbles around the
  barycenter, because the star is a full participant in the simulation rather than a
  fixed anchor.
- Place a body very close to the star with a high time scale to see the integrator's
  accuracy limit: short-period orbits need small timesteps.
