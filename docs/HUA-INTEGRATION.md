# Consuming Helicity physics in Hua

Hua (`crates/hua-core`) is the first real consumer of this kernel, and its `physics.rs` already
carries the right contract: strict `Quantity` with provenance, SI heat, Neumaier sums, a named
time-scale assumption. What it does not yet have — by its own ENGINE.md §7/REALISM ledger — is
*conserving* thermal physics: phase change is an instantaneous threshold flip with no latent
heat, flames are held at a forced temperature by an infinite source, and the exchange time-scale
is a declared fudge (`HEAT_TIME_SCALE = 1e5`). Those three debts are exactly what landed here on
2026-12-26. This document is the hand-off: for each debt, the primitive that replaces it, the
call-site shape, and what deliberately stays on Hua's side.

The rule that makes the hand-off cheap: **odderon owns the physics of one cell and one pair;
Hua owns the grid, the dispatch and the presentation.** Nothing here asks Hua to adopt a world
representation, a scheduler or a ledger of its own — `PhaseCell` is a value a block can carry,
and `exchange_between` is a function a worklist step can call.

## 1. Phase change with latent heat (replaces instant threshold flips)

Hua today: `step_heat` flips water↔steam / ice↔water at threshold temperatures with no latent
heat, so the energy to melt a kilogram of ice appears from nowhere and the energy it releases
on freezing vanishes.

Odderon: `helicity_laws::thermo::PhaseCell`. The cell state is specific enthalpy; temperature
and phase fractions are readings of it. Adding heat to a mushy cell grows `melt_fraction` at
fixed temperature because the enthalpy curve says so.

Call-site shape (per block, beside Hua's existing temperature/residual):

```rust
use helicity_laws::thermo::{exchange_between, MaterialProps, PhaseCell};

// Built once per material from the PhysicalMat table (density, cp per phase, melt/boil
// temperatures and latents, conductivity, emissivity) — the migration D24 deferred.
let props = MaterialProps { /* ... */ };
let mut cell = PhaseCell::new(props, mass_kg, temp_k)?;

// In the heat step, per face:
let dq = exchange_between(&mut a, &mut b, conductance_w_per_k, dt_s);
// Book it if auditing; the transfer itself already conserves.
cell.add_heat_j(dq_from_neighbours - dq_to_neighbours_sum);

// Phase presentation reads the fraction, it does not decide it:
match cell.reading() {
    r if r.vapour_fraction > 0.0 => steam_rules(r),
    r if r.melt_fraction < 1.0 => ice_rules(r),
    _ => liquid_rules(),
}
```

What Hua keeps: which block id to display for a given reading, and all the fluid/steam motion
rules (rise rates, spread periods) — those are world rules, not thermodynamics. What odderon
absorbs: the latent-heat bookkeeping and the impossibility of a cell being "at 300 K and half
melted" by accident.

## 2. Finite fires (replaces forced flame temperature)

Hua today: `process_fire` pins flame cells to `source_k` every tick (`(t+250).min(fk)` to
neighbours — an unbounded source that also heats neighbours for free), igniting and quenching
instantly.

Odderon: `thermo::FiniteSource` — a store of joules with a maximum release rate.
`release_j(dt, demand_w)` returns `min(remaining, max_power·dt, demand·dt)`: the flame burns
exactly as hard as its surroundings are taking heat, up to its fuel's power limit, and cools
when the store is empty.

```rust
let mut fuel = FiniteSource::new(fuel_joules, max_power_w)?;
// Demand = conduction+radiation+convection out of the flame cell this tick:
let released = fuel.release_j(dt, demand_w);
flame_cell.add_heat_j(released);
if fuel.exhausted() { /* flame dies: ash/air per Hua's rules, when the energy says so */ }
```

The flame *temperature* then comes from the energy balance — or, where Hua wants the physical
ceiling, from `helicity_laws::combustion::adiabatic_flame_temperature(feed, 298.15, pressure)`
(methane–air ≈ 2241 K, hydrogen–air ≈ 2431 K in the seven-species set), used as the demand
model's target rather than a pin. Ignition stops being instantaneous-by-fiat: a neighbour heats
through its own enthalpy curve (and pays latent heat if it is wet) before anything catches.

## 3. The honest time-scale (replaces `HEAT_TIME_SCALE = 1e5`)

Hua's fudge existed because stability-limited explicit exchange at real conductivities is slow
relative to a 12 Hz tick. Two things changed. First, `exchange_between` limits each transfer to
the sensible-equalisation energy, so a stiff face degrades to "equilibrates this step" instead
of oscillating — stability no longer needs the fudge, only accuracy does, and accuracy is a
declared substep count. Second, the remaining slowness is real physics (copper really does
out-conduct wood by ~10³), so: substep the heat pass `n` times with `dt/n` and say so, or keep
a time-scale but carry it as a named `Quantity` with provenance on Hua's side (its current
`Assumed{5e4}` sigma already does this honestly — keep the honesty, shrink the number as
substeps grow).

## 4. The environment readings (replaces authored approximations)

Available now in `helicity_astro::surface_env`, all range-declared with `None` refusals:

| Hua need | Odderon reading | Notes |
| --- | --- | --- |
| Player gravity by place | `surface_gravity_ms2(lat_deg, height_m)` | Somigliana + free-air; 9.80665 is the 45° sea-level value, nowhere else exact. |
| Boiling vs altitude | `boiling_point_k(pressure_pa)` | Integrated Clapeyron; ≲0.5 K vs steam tables in range. |
| Humidity ceilings | `humidity_saturation_pressure_pa(t_k)`, `dew_point_k(t, rh)`, `relative_humidity(p, t)` | Magnus over water, −20…50 °C to ≲0.3% of steam tables; the Clapeyron reading covers 80–120 °C. Condensation/fog decisions read the dew point, not a guessed threshold. |
| Ice under pressure | `ice_melting_k(p)` | Exact Clapeyron slope sign (colder under pressure). |
| Sun direction/colour input | `sun_longitude_declination_deg(d)`, `gmst_deg(d)`, `sun_altitude_deg(lat, dec, H)` | Meeus low-precision (±0.01°); the authored palettes stay Hua's presentation layer. |
| Clear-sky irradiance | `solar_irradiance_1au_w_m2()`, `air_mass(z)`, `rayleigh_optical_depth(λ)`, `clear_sky_direct_irradiance_w_m2(...)` | Aerosol optical depth is a named caller assumption, never silence. |

## 5. Ledger wiring (when Hua wants the audit)

`helicity_state::Ledger` is already a dependency-shaped fit for Hua's minimal `Ledger/Books/
Refusal` (same names, deliberately). The wiring pattern is proven in
`crates/helicity-laws/tests/thermal_ledger.rs`: initial booking of total enthalpy; each
conduction transfer as `move_energy(∓ΔQ, ENERGY)` legs; entropy production
`ΔQ·(1/T_cold − 1/T_hot)` via `move_entropy`; boundary crossings (fuel in, radiation out)
through `book_open(q, "cause", OPEN)` with a searchable static cause string. `audit(measured)`
then fails loudly if any step invented or dropped a joule. Hua does not need this on day one —
energy conservation by construction (§1) already closes the audit — but when it wants the
*proof*, the pattern is thirty lines.

## 6. What deliberately does not move

Block ids and dispatch by `kind` (D19), flow/steam motion rules, the renderer, the palettes,
the session structure: Hua's. Odderon supplies `MaterialProps` validation, the enthalpy curve,
the exchange limit, the finite store, the equilibrium flame temperature and the environment
readings. If a future Hua need is "the physics of one more thing", it belongs here as a reading
or a primitive — that is the point of the split.
