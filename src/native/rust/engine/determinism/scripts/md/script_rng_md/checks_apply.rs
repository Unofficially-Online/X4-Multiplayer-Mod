//! One check of a cue through a rewritten call: X4's check inside the script RNG's cue scope of the call's source.
use x4::c::Opaque;
use x4::{Address, Ordering};

use super::c_api;
use super::sites_find::site_find;
use super::state::STATE;
use super::types::{EventFn, SITES, SOURCE_RAISE, SOURCE_TIMED, SOURCES};
use crate::perf::sector_owner::looks;

/// Run X4's check `original` of `cue` for the call returning to `back`, scoped on the thread's RNG word `rng`; an
/// unknown return address runs it unscoped and counts a failure (C's md_timed_run).
pub fn check_apply(back: usize, original: EventFn, rng: Address, cue: Opaque) {
    let i = site_find(back);
    if i == SITES {
        STATE.foreign.fetch_add(1, Ordering::SeqCst);
        STATE.failures.fetch_add(1, Ordering::SeqCst);
        original(cue, Opaque::NULL, Opaque::NULL, Opaque::NULL);
        return;
    }
    STATE.calls[i].fetch_add(1, Ordering::SeqCst);
    if SOURCES[i] == SOURCE_TIMED && c_api::held(cue) {
        return; // behind a load, its player does not sit yet: the next step
    }
    if SOURCES[i] == SOURCE_RAISE && c_api::silent(cue) {
        return; // one client's own course: the missions' scripts do not hear of it
    }
    looks::watch(cue.value(), || c_api::event_run(SOURCES[i], original, rng, cue));
}
