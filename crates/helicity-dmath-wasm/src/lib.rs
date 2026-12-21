//! The C-ABI surface of the engine: one `extern "C"` function per number a page can read.
//!
//! The page cannot call Rust, so every value it draws or explains crosses this boundary as a scalar, or as a
//! write into a shared buffer. Each export is thin on purpose: it builds a kernel type from the arguments,
//! calls one `helicity-astro` function, and returns the answer. No arithmetic that is not already in the kernel
//! lives here, so a page cannot disagree with the native tests about a number.
//!
//! One module per subject, named after the `helicity-astro` module it exposes — [`thermal`] is the room,
//! [`street`] is the outside of it, [`ghost`] is the counterfactual. [`scene`] holds the fixtures several of
//! them are drawn against (the reference orbit, its states, the launch parameters), [`math`] holds the
//! transcendentals a browser build is smoke-tested with, and this file holds the panic handler and the
//! determinism hash that the crate was created for.
//!
//! `cdylib` with `no_mangle` exports and no imports is deliberate: a truly standalone module needs no bindings
//! generator, so Node can instantiate it with `{}` as the import object and the check has no build-tool
//! dependencies. Keeping it separate from `helicity-dmath` means the kernel crate stays a clean `no_std`
//! library with no ABI surface, and the kernel/presenter boundary lint stays meaningful.

#![no_std]

// `no_mangle` is an unsafe attribute: it hands a symbol to the linker. This is the *only* crate in the
// workspace that is allowed to do so, it does so at the ABI boundary and nowhere else, and every export
// below is a thin wrapper over a safe kernel function. `forbid(unsafe_code)` is therefore lifted here
// deliberately, and only for this reason — the kernel crates keep it.

// A `no_std` cdylib must provide its own panic handler. In wasm a panic is unrecoverable anyway, and
// this one is deliberately tiny: it aborts, which wasm lowers to `unreachable` and the host traps on.
// Size matters more than message formatting here — the whole engine is a 2.5 MB download target.
#[cfg(target_arch = "wasm32")]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

/// The determinism hash computed inside wasm.
///
/// `u64` crosses the C ABI as a single wasm `i64`, which JS sees as a `BigInt`. That is the one
/// awkwardness of comparing 64-bit values across the boundary, and it is handled once in the checker.
#[unsafe(no_mangle)]
pub extern "C" fn golden() -> u64 {
    helicity_dmath::golden_hash()
}

/// Number of probes folded into [`golden`]. Lets the checker confirm it is looking at the probe set it
/// expects rather than a stale build's.
#[unsafe(no_mangle)]
pub extern "C" fn probe_count() -> u32 {
    helicity_dmath::probe_count()
}

/// The Anomaly Drawer and the logic rack (P5 Block 5: the failure-design and session layer)
pub mod anomaly;
/// Awe budgeting (Block 19: §10)
pub mod awe;
/// The city is the quest board (Block 18: §11.1)
pub mod city;
/// The clipboard: the checklist and the static fire
pub mod clipboard;
/// The company balance sheet and the bankruptcy ending (Block 16: §12.2)
pub mod company;
/// The Competence Mirror (Block 9: the felt-learning-paradox fix, bible §2.2a)
pub mod competence;
/// The pad: a cryogenic fluid network and its reproducible failure
pub mod cryo;
/// The mission cost and margin model (Block 15: the other half of §12.1's economy)
pub mod economy;
/// Eidos — the lens (Block 12: the analytic sensitivity, §4.5)
pub mod eidos;
/// The Ending Ritual (GAME-DESIGN-BIBLE.md §9.2)
pub mod ending;
/// The Epistemic Peak and the Golden Hour (GAME-DESIGN-BIBLE.md §9.5)
pub mod epistemic;
/// The Esse career ledger (P5: the career core, bible §4.3)
pub mod essence;
/// The atmosphere, propulsion and combined Earth-vehicle force laws
pub mod flight;
/// The Ghost Run: one counterfactual, played back against the real flight
pub mod ghost;
/// Deeper light-cone comms (Block N4: the causal structure beyond light-time)
pub mod lightcone;
/// The orbit mission: light-time comms
pub mod lighttime;
/// Causal mail — other ships in the sky, messages at the speed of light (bible §11.2)
pub mod mail;
/// `sin`, `cos`, `ln`, `atan2` and `sqrt`, so a browser build can be smoke-tested without the kernel.
pub mod math;
/// The mission economy and Esse (P5: the career core, bible §3.2 / §4.3 / §12.1)
pub mod mission;
/// The museum gallery (Block 7: the archive as a place, bible §11.4)
pub mod museum;
/// E_par — the Pareto rating (Block 13: the hypervolume improvement, §4.3)
pub mod pareto;
/// The orbit mission: ground-station pass prediction
pub mod passes;
/// The Proof-of-Flight verifier (Block 14: the replay bundle, CREDIBILITY.md §5, §4.3 rule 4)
pub mod proof;
/// The propagation boundary
pub mod propagation;
/// The protégé's teaching arc (Block N2: learning by teaching, bible §5.6, §6)
pub mod protege;
/// Orbital rendezvous (Block N1: the Hohmann transfer, the phase angle, the window)
pub mod rendezvous;
/// The sounding rocket: a suborbital flight from a surface launch
pub mod rocket;
/// The fixtures several modules are drawn against: the reference orbit, its states, the launch parameters.
mod scene;
/// The playable session (Block 20: §3.2, §3.3, §8)
pub mod session;
/// The street: the world outside the window, as the kernel's own dimensions
pub mod street;
/// The Survey seam (bible §3.3, DATA-LICENSING.md §3.3)
pub mod survey;
/// The room, from the thermal network
pub mod thermal;
/// The two visors and the adaptive help (Block 17: §13.1, §13.2)
pub mod visor;

#[cfg(test)]
mod tests;
