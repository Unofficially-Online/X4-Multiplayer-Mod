//! The module's reset at the region camera's arming and restore (C's fsc_reset).
use core::sync::atomic::Ordering::Relaxed;

use super::state::STATE;
use super::types::mode;
use super::{c_api, geometry_compute};

/// Mode off, no fault, the contexts and their heap lists freed and zeroed, every counter zero (C's fsc_reset;
/// C's chained assignments store right to left).
pub fn arm_reset() {
    STATE.mode.set(mode::OFF);
    geometry_compute::ends_read();
    STATE.fault.store(0, Relaxed);
    for odd in &STATE.odd {
        odd.store(0, Relaxed);
    }
    c_api::shapes_free();
    for context in &STATE.contexts {
        context.clear();
    }
    for counter in
        [&STATE.fine_marked, &STATE.fine_boxed, &STATE.fines, &STATE.full_numbers, &STATE.full_whole]
    {
        counter.store(0, Relaxed);
    }
    for counter in [
        &STATE.no_full,
        &STATE.no_many,
        &STATE.no_field,
        &STATE.no_geometry,
        &STATE.no_negative,
        &STATE.no_class,
        &STATE.flats,
        &STATE.grids,
        &STATE.built,
    ] {
        counter.store(0, Relaxed);
    }
    for counter in
        [&STATE.bad_position, &STATE.bad_frame, &STATE.bad_counter, &STATE.bad_chain, &STATE.bad_verdict]
    {
        counter.store(0, Relaxed);
    }
    for counter in [&STATE.fault_count, &STATE.fault_index, &STATE.contended] {
        counter.store(0, Relaxed);
    }
}
