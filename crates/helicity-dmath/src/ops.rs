//! Operation accounting.

// The counter exists to keep the cost ceilings in the tests honest. It is compiled out of release
// builds, and out of wasm entirely, because `AtomicU64` requires the `atomics` target feature that
// `wasm32-unknown-unknown` does not enable by default.
#[cfg(all(
    debug_assertions,
    not(target_arch = "wasm32"),
    target_has_atomic = "64"
))]
mod counting {
    use core::sync::atomic::{AtomicU64, Ordering};

    static OPS: AtomicU64 = AtomicU64::new(0);

    #[inline(always)]
    pub(super) fn note() {
        OPS.fetch_add(1, Ordering::Relaxed);
    }

    pub(super) fn reset() {
        OPS.store(0, Ordering::Relaxed);
    }

    pub(super) fn read() -> u64 {
        OPS.load(Ordering::Relaxed)
    }
}

#[inline(always)]
pub(crate) fn note_op() {
    #[cfg(all(
        debug_assertions,
        not(target_arch = "wasm32"),
        target_has_atomic = "64"
    ))]
    counting::note();
}

/// Reset the operation counter. Available only in native debug builds.
#[cfg(all(
    debug_assertions,
    not(target_arch = "wasm32"),
    target_has_atomic = "64"
))]
pub fn ops_reset() {
    counting::reset();
}

/// Operations performed since [`ops_reset`]. Available only in native debug builds.
#[cfg(all(
    debug_assertions,
    not(target_arch = "wasm32"),
    target_has_atomic = "64"
))]
pub fn ops_since_reset() -> u64 {
    counting::read()
}
