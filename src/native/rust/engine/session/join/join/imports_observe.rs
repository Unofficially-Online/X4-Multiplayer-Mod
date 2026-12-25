//! The import observer: during the joiner's load world_identity_observe hands each object's saved ID (a saver's
//! runtime ID) here, and the ID map names the session's portable key. Objects without one go into an insert-only
//! set of runtime IDs; the admission's created_extra tells by it which of the joiner's own created identities its
//! load made from the save. Every boot frame before the admission may hold the job engine (off).
use x4::c::c_int;
use x4::lockstep::mix;

use super::c_api::{
    KEY_SAVED, created_add, created_failed_bump, created_generation_bump, created_ready, imported_bump,
    jobe_hold, map_klass, map_portable, mapped_created_bump, mapped_saved_bump, named_at, named_claim,
    named_found_bump, named_saved_at, named_saved_set, rx_admitted, rx_game_bits, rx_loaded, rx_njobe,
    rx_version, set_full_bump, unmapped_at, unmapped_bump, unmapped_claim,
};
use super::dues_find;
use super::ids_map;
use super::state::STATE;

/// The insert-only set's slots (C's JOIN_UNMAPPED_SET, a power of two). A busy save has 5,000 to 7,000 such objects.
pub const UNMAPPED_SET: u32 = 65536;

/// The package version whose JOBE records the hold reads (13).
const JOBS_VERSION: u32 = 13;

/// The created identity's tick in a portable key: 23 bits from bit 40.
const CREATED_TICK_SHIFT: u32 = 40;
/// Its mask.
const CREATED_TICK_MASK: u64 = 0x7f_ffff;

/// C's join_import_active: the package loaded and not yet admitted.
pub fn import_active() -> bool {
    rx_loaded() != 0 && rx_admitted() == 0
}

/// The first slot of `runtime` in the set (C's join_unmapped_slot).
fn unmapped_slot(runtime: u64) -> u32 {
    (mix(runtime) & u64::from(UNMAPPED_SET - 1)) as u32
}

/// C's join_unmapped_note: `runtime` entered (Interlocked) within half the set's probes, else the full count
/// raised; 0 is not entered.
pub fn unmapped_note(runtime: u64) {
    if runtime == 0 {
        return;
    }
    let mut s = unmapped_slot(runtime);
    for _ in 0..UNMAPPED_SET / 2 {
        let prior = unmapped_claim(s, runtime);
        if prior == 0 || prior as u64 == runtime {
            return;
        }
        s = (s + 1) & (UNMAPPED_SET - 1);
    }
    set_full_bump();
}

/// C's join_unmapped_has: whether the set holds `runtime` (0: never).
pub fn unmapped_has(runtime: u64) -> bool {
    let mut s = unmapped_slot(runtime);
    let mut probes: u32 = 0;
    while runtime != 0 && probes < UNMAPPED_SET / 2 {
        let held = unmapped_at(s);
        if held == 0 {
            return false;
        }
        if held == runtime {
            return true;
        }
        s = (s + 1) & (UNMAPPED_SET - 1);
        probes += 1;
    }
    false
}

/// C's join_named_note: a source without a portable ID (a shot, an effect) that the package names by the session's
/// runtime ID (`saved`, its ID in the join save) in an event due at T: both IDs kept for the repost's question.
pub fn named_note(runtime: u64, saved: u64) {
    if runtime == 0 || !dues_find::runtime_named(saved, f64::from_bits(rx_game_bits())) {
        return;
    }
    let mut s = unmapped_slot(runtime);
    for _ in 0..UNMAPPED_SET / 2 {
        let prior = named_claim(s, runtime);
        if prior == 0 || prior as u64 == runtime {
            named_saved_set(s, saved);
            if prior == 0 {
                named_found_bump();
            }
            return;
        }
        s = (s + 1) & (UNMAPPED_SET - 1);
    }
    set_full_bump();
}

/// C's join_named_saved: the session's runtime ID of a noted source, 0 for any other.
pub fn named_saved(runtime: u64) -> u64 {
    if runtime == 0 {
        return 0;
    }
    let mut s = unmapped_slot(runtime);
    for _ in 0..UNMAPPED_SET / 2 {
        let held = named_at(s);
        if held == 0 {
            return 0;
        }
        if held == runtime {
            return named_saved_at(s);
        }
        s = (s + 1) & (UNMAPPED_SET - 1);
    }
    0
}

/// Whether the job hold applies (C's join_boot_job_hold with a version-13 package that has JOBE records).
fn jobs_held() -> bool {
    STATE.boot_job_hold.get() != 0 && rx_version() >= JOBS_VERSION && rx_njobe() != 0
}

/// C's join_boot_frame (every boot frame before the admission, main thread): the job hold, when on.
pub fn boot_frame() {
    if STATE.boot_job_hold.get() != 0
        && rx_loaded() != 0
        && rx_admitted() == 0
        && rx_version() >= JOBS_VERSION
        && rx_njobe() != 0
    {
        jobe_hold();
    }
}

/// C's join_import (the loader's thread): 0 with `portable` = the session's key of a saved identity; 1 a created
/// identity, entered into the created table here (or counted as failed); 2 unmapped (noted in the set).
pub fn import(saved: u64, runtime: u64, portable: &mut u64) -> c_int {
    imported_bump();
    if jobs_held() {
        jobe_hold(); // off: see boot_frame
    }
    let Some(s) = ids_map::find(saved) else {
        unmapped_bump();
        unmapped_note(runtime);
        named_note(runtime, saved);
        return 2;
    };
    if map_klass(s) == KEY_SAVED {
        *portable = map_portable(s);
        mapped_saved_bump();
        return 0;
    }
    let mut ok = false;
    if created_ready() {
        // C reads the key under the lock: the map does not change after the load's build
        let key = map_portable(s);
        ok = created_add(runtime, key, ((key >> CREATED_TICK_SHIFT) & CREATED_TICK_MASK) as u32);
        if ok {
            created_generation_bump();
        }
    }
    if ok {
        mapped_created_bump();
    } else {
        created_failed_bump();
    }
    1
}
