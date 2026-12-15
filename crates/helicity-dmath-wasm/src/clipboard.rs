//! The clipboard: the checklist and the static fire
//!
//! `helicity_astro::clipboard` is a pure function of the checklist and the pad's cryo state, so these
//! exports are stateless accessors over it -- the same shape as the room and pad exports above. The
//! checklist's four items cross the ABI as scalars (the C ABI cannot return a struct), and a refusal
//! (a checklist that does not validate, a fire that refuses) crosses as `NaN` in every float field
//! and a negative verdict in the integer fields, the same convention the pad uses. Strings cross as
//! packed `u64` (pointer in the high 32 bits, byte length in the low 32 bits), because Rust string
//! literals are not null-terminated and a bare pointer would run past the end into the next literal
//! in rodata.
//!
//! The clipboard is Block 2's gate: the checklist is the input log, and the same checklist produces
//! the same pad outcome and the same static fire readings every run. That is what makes the failure
//! reproducible rather than a story about when it happened.

/// The number of items in the reference checklist.
#[unsafe(no_mangle)]
pub extern "C" fn clipboard_item_count() -> u32 {
    helicity_astro::clipboard::Checklist::reference().count as u32
}

/// The label of the item at `index` in the reference checklist.
///
/// Returns a packed `u64`: the high 32 bits are the byte pointer into wasm memory, the low 32 bits
/// are the byte length. The page reads the bytes from the wasm memory buffer with the length, so
/// it stops at the exact end of the string -- Rust string literals are not null-terminated, so a
/// pointer-only return would run into the next literal in rodata. Returns `0` if `index` is out of
/// range.
#[unsafe(no_mangle)]
pub extern "C" fn clipboard_item_label(index: u32) -> u64 {
    let cl = helicity_astro::clipboard::Checklist::reference();
    match cl.item(index as usize) {
        Some(item) => {
            let ptr = item.label.as_ptr() as u64;
            let len = item.label.len() as u64;
            (ptr << 32) | len
        }
        None => 0,
    }
}

/// The quantity the item at `index` measures. Returns a packed `u64` (pointer in the high 32 bits,
/// length in the low 32 bits), or `0` if `index` is out of range.
#[unsafe(no_mangle)]
pub extern "C" fn clipboard_item_quantity(index: u32) -> u64 {
    let cl = helicity_astro::clipboard::Checklist::reference();
    match cl.item(index as usize) {
        Some(item) => {
            let ptr = item.quantity.as_ptr() as u64;
            let len = item.quantity.len() as u64;
            (ptr << 32) | len
        }
        None => 0,
    }
}

/// The expected value of the item at `index`, or `NaN` if `index` is out of range.
#[unsafe(no_mangle)]
pub extern "C" fn clipboard_item_expected(index: u32) -> f64 {
    let cl = helicity_astro::clipboard::Checklist::reference();
    let i = index as usize;
    match cl.item(i) {
        Some(item) => item.expected,
        None => f64::NAN,
    }
}

/// The tolerance of the item at `index`, or `NaN` if `index` is out of range.
#[unsafe(no_mangle)]
pub extern "C" fn clipboard_item_tolerance(index: u32) -> f64 {
    let cl = helicity_astro::clipboard::Checklist::reference();
    let i = index as usize;
    match cl.item(i) {
        Some(item) => item.tolerance,
        None => f64::NAN,
    }
}

/// Validate the reference checklist. Returns the wrong item's index (0-based), or -1 if the
/// checklist has no wrong item, -2 if it is empty, -3 if multiple items are wrong.
///
/// The reference checklist always has exactly one wrong item, so this returns 0 on every platform.
/// The check exists so the page can verify the kernel agrees with the bible's design before it
/// renders the clipboard.
#[unsafe(no_mangle)]
pub extern "C" fn clipboard_validate() -> i32 {
    let mut cl = helicity_astro::clipboard::Checklist::reference();
    match cl.validate() {
        Ok(wrong) => wrong as i32,
        Err(helicity_astro::clipboard::ChecklistError::Empty) => -1,
        Err(helicity_astro::clipboard::ChecklistError::NoWrongItem) => -2,
        Err(helicity_astro::clipboard::ChecklistError::MultipleWrong) => -3,
    }
}

/// The chill time the reference checklist's wrong item says (the value the player is told to use), or
/// `NaN` if `wrong_index` is out of range.
#[unsafe(no_mangle)]
pub extern "C" fn clipboard_debrief(wrong_index: u32) -> f64 {
    let cl = helicity_astro::clipboard::Checklist::reference();
    match cl.item(wrong_index as usize) {
        Some(_) => cl.debrief(wrong_index as usize).remedy_value,
        None => f64::NAN,
    }
}

/// The chill time the kernel says is correct for the reference checklist's wrong item (the remedy), or
/// `NaN` if `wrong_index` is out of range.
///
/// The page renders the debrief's "the checklist says X, the kernel says Y" from these two exports
/// without holding either constant.
#[unsafe(no_mangle)]
pub extern "C" fn clipboard_debrief_wrong(wrong_index: u32) -> f64 {
    let cl = helicity_astro::clipboard::Checklist::reference();
    match cl.item(wrong_index as usize) {
        Some(_) => cl.debrief(wrong_index as usize).wrong_expected,
        None => f64::NAN,
    }
}

/// The deterministic design hash of the clipboard module's constants.
#[unsafe(no_mangle)]
pub extern "C" fn clipboard_design_hash() -> u64 {
    helicity_astro::clipboard::design_hash()
}

/// Run a static fire from a checklist's chill time and bleed count. Returns `1` if the fire lit,
/// `0` if it did not (the pad cavitated first), `-1` if the inputs were refused (non-finite or
/// non-positive).
///
/// `chill_s` and `bleeds` come from the checklist; `fill_rate` and `window_s` are the pad's fill
/// parameters. The function is pure: the same inputs produce the same verdict every time.
#[unsafe(no_mangle)]
pub extern "C" fn clipboard_fire(chill_s: f64, bleeds: u32, fill_rate: f64, window_s: f64) -> i32 {
    match helicity_astro::clipboard::StaticFire::run(chill_s, bleeds, fill_rate, window_s) {
        Some(fire) => {
            if fire.fired {
                1
            } else {
                0
            }
        }
        None => -1,
    }
}

/// The fire's inlet vapour fraction reading, or `NaN` if the fire was refused. The same scalar-export
/// shape as [`crate::clipboard::clipboard_fire`]: the page calls it with the same inputs and reads the gauge.
#[unsafe(no_mangle)]
pub extern "C" fn clipboard_fire_vapour(
    chill_s: f64,
    bleeds: u32,
    fill_rate: f64,
    window_s: f64,
) -> f64 {
    match helicity_astro::clipboard::StaticFire::run(chill_s, bleeds, fill_rate, window_s) {
        Some(fire) => fire.inlet_vapour_fraction,
        None => f64::NAN,
    }
}

/// The fire's tank pressure reading in kPa, or `NaN` if the fire was refused.
#[unsafe(no_mangle)]
pub extern "C" fn clipboard_fire_pressure(
    chill_s: f64,
    bleeds: u32,
    fill_rate: f64,
    window_s: f64,
) -> f64 {
    match helicity_astro::clipboard::StaticFire::run(chill_s, bleeds, fill_rate, window_s) {
        Some(fire) => fire.pressure_kpa,
        None => f64::NAN,
    }
}

/// The divergence between the player's mark and the fire's actual reading. Returns `NaN` if either
/// value is non-finite.
#[unsafe(no_mangle)]
pub extern "C" fn clipboard_divergence(mark: f64, actual: f64) -> f64 {
    helicity_astro::clipboard::StaticFire::divergence(mark, actual).unwrap_or(f64::NAN)
}
