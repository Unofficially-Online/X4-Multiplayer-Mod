//! THE LAST SAVE OF A SESSION, AND WHO HAS NO SCRIPT YET (row 482). While a sector is handed over its pilots and crews have
//! none on any PC, and behind its opening they begin some a step (`travel`). X4's save does not say who is to begin, and X4 starts
//! nobody when it loads one: whoever has no script in a save lies idle in every game that goes on from it. A save the session
//! goes on behind waits until all have begun. These do not wait:
//! - the one the friends make when their host leaves: the host's sectors change hands in those very steps, with all their
//!   people;
//! - the one a PC makes by itself behind the end of its session: its line was lost, its relay is silent or stopped it, its
//!   player asks for a save on the page of the end. A server that lost its line goes on from that one by itself;
//! - a Resync's, when its sectors were not through in time (WARN SECTOR_SAVES not_whole).
//! Nobody plays on in this PC's world behind any of them: it is loaded again, or left. So right before it everybody who waits
//! begins, whoever has their sector and however many they are. Their orders and what they keep in mind were made when their
//! scripts ended (`travel::people`); nothing is told, and no sector gets another owner. Before a save that is made in a step
//! every PC does it, in that step (`comes`); at a session's end the PC whose session ends, while X4's world still stands and
//! all of ours is in it (`ends`): the save itself comes some frames later, and until then no script runs (`stopped`).
//! What it takes: 256 people 10 to 14 milliseconds (MEASURED in s76-new), once, in a save's own stop.
//! Not covered: the orders of ships in another PC's sectors are as old as the last time they were told, the last autosave's
//! at most, and nobody can tell them any more: such a ship may do once more what it had done. Nor the save X4 makes when its
//! window is closed while the game stands.
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::{Row, gate, os};

use super::{pieces, requested, travel, world_stands};

/// The next save made in a step ends the session on every PC.
static IS_LAST: AtomicBool = AtomicBool::new(false);
/// So many began right before a last save,
static BEGAN: AtomicU64 = AtomicU64::new(0);
/// and the microseconds that took.
static TOOK_US: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    IS_LAST.store(false, Relaxed);
    BEGAN.store(0, Relaxed);
    TOOK_US.store(0, Relaxed);
}

/// Every PC, while it prepares a save behind which nobody plays on.
fn is_next() {
    IS_LAST.store(true, Relaxed);
}

/// X4 is about to write a save of ours. A last one that X4 refuses is prepared, and said, once more before it is tried again.
fn comes() {
    if IS_LAST.swap(false, Relaxed) {
        ends();
    }
}

/// Nobody plays on in this PC's world: whoever waits begins now.
pub(super) fn ends() {
    if !requested() || !gate::on_frame_thread() || gate::boot_phase() != 3 || !world_stands() {
        return;
    }
    let from = os::performance_counter();
    let began = travel::all_begin();
    if began > 0 {
        BEGAN.fetch_add(began as u64, Relaxed);
        TOOK_US.fetch_add(pieces::us_since(from), Relaxed);
    }
}

/// `people=N us=T` for the row of the save.
fn write(out: &mut [u8]) -> usize {
    let mut row = Row::begin(out);
    row.append_text("people=").append_u64(BEGAN.load(Relaxed));
    row.append_text(" us=").append_u64(TOOK_US.load(Relaxed));
    row.len()
}

/// For session/own_snap/own_snap.h and session/join/join/engine_save.h.
mod to_c {
    x4::c_api_function! { [] x4sown last_save_next() = super::is_next() }
    x4::c_api_function! { [] x4sown last_save_comes() = super::comes() }
    x4::c_api_function! { [] x4sown last_save_text(out: *mut u8, room: usize) -> usize =
    super::write(x4::c::slice_mut(out, room)) }
}
