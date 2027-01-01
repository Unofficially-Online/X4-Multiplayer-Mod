//! Leaving a scope: the caller's word restored, the scope tallied (C's md/script_rng/scope.h, leave).
use core::sync::atomic::Ordering;

use x4::c::Opaque;
use x4::data::exec_state;
use x4::{Address, os};

use super::c_api;
use super::memory_read::read_word;
use super::self_time_count::{count_spent, tsc};
use super::state::STATE;
use super::tallies_count::{count_keyed, count_row, count_unkeyed, draws_of, ring_draws};
use super::types::*;
use crate::perf::sector_owner;

/// Leave frame `f` (at `at`) entered with `entered`; always restores the caller's word of a seeded frame, also when
/// X4 unwinds (`abnormal`, counted as a failure).
pub fn restore_scope(f: &Frame, at: Opaque, entered: bool, rng: Address, abnormal: bool) {
    if !entered {
        return;
    }
    if f.mpp_slot.get() != 0 {
        let error = os::last_error();
        c_api::mpp_frame_leave(f.mpp_slot.get());
        f.mpp_slot.set(0);
        os::set_last_error(error);
    }
    let start = tsc();
    let exit = rng.load_plain::<u64>();
    if c_api::current_frame() != at {
        STATE.failures.fetch_add(1, Ordering::SeqCst);
    }
    if f.seeded.get() != 0 {
        rng.store_plain::<u64>(f.saved.get());
        STATE.restores.bump();
    }
    c_api::set_current_frame(f.parent.get());
    sector_owner::script_ends(at.value(), exit);
    if abnormal {
        STATE.failures.fetch_add(1, Ordering::SeqCst);
    }
    if f.exec.get() != 0 {
        f.pc_end.set(
            read_word(Address::new(f.exec.get()).offset(exec_state::PROGRAM_COUNTER)).unwrap_or(u64::MAX),
        );
    }
    let options = STATE.options.get();
    if f.owner.get() == at {
        count_keyed(f, exit);
    } else if f.state.get() == STATE_UNKEYED && f.why.get() != WHY_MASKED && options & OPTION_NATURAL != 0 {
        count_unkeyed(f, exit);
    } else if f.state.get() == STATE_SAME {
        // Evidence only, outside every tally; its draws are counted out only where a row may be kept.
        let trace = STATE.rows.get() != 0 && options & OPTION_TRACE != 0;
        if trace || (STATE.draw_ring.get() != 0 && f.source.get() == SOURCE_RANGE) {
            let draws = draws_of(f, exit);
            let kept = ring_draws(f, draws);
            if trace || kept.is_some() {
                count_row(f, exit, kept.unwrap_or(draws));
            }
        }
    }
    count_spent(start);
}
