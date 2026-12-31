//! A shared number is taken in the order of the walk (X4MP_NUMBER_TURN, the host's; unset: on, 0: as before 0.29.8).
//!
//! Whoever makes something in a batch waits until every item before its own has finished (`sites`): so X4's numbers go
//! to the same things on every PC, whichever thread took which item. X4 makes most things in ComponentFactory::Create,
//! which waits. The listener of a dock's door does not come from there: a station's Move makes it itself when the door
//! begins to open or to shut, and asks for its number at once. Two doors in one step, or a door and something new on an
//! item before it, took their numbers in the order in which the threads got there.
//!
//! So a door's listener waits its turn too; its maker (called from Container::Move alone) holds no lock then. Whoever
//! else comes for a number before its turn is counted and named, and does not wait: it might hold a lock an item before
//! it needs. `fm_n_early` has to be 0.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::Row;

use super::batch;
use crate::perf::switches;

/// The switch.
const KEY: &core::ffi::CStr = c"X4MP_NUMBER_TURN";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// DockDoorStateListener's constructor (9.00 RVA): the number is asked for inside it.
const DOOR_LISTENER: u32 = 0x116e9d0;
/// Its bytes.
const DOOR_LISTENER_BYTES: u32 = 0x7b;

/// 0: a door's listener takes its number at once; 1: in its turn.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// Numbers taken inside batches.
static TAKEN: AtomicU64 = AtomicU64::new(0);
/// Those of door listeners.
static DOORS: AtomicU64 = AtomicU64::new(0);
/// Door listeners that came before their turn: they waited, or with the switch at 0 took it early.
static DOORS_EARLY: AtomicU64 = AtomicU64::new(0);
/// Others that took theirs before their turn.
static EARLY: AtomicU64 = AtomicU64::new(0);
/// The last of those: where X4 asked for it (9.00 RVA).
static WHO: AtomicU32 = AtomicU32::new(0);

/// A door waits its turn: the switch, read once.
fn is_on() -> bool {
    let known = MODE.load(Relaxed);
    if known != UNREAD {
        return known != 0;
    }
    let mut text = [0u8; 4];
    let length = switches::setting(KEY, &mut text) as usize;
    let mode = super::digit(text.get(..length).unwrap_or(&[]), b'0', b'1', 1);
    MODE.store(mode, Relaxed);
    mode != 0
}

/// X4 asked from inside the listener's constructor.
fn is_door(caller: u32) -> bool {
    (DOOR_LISTENER..DOOR_LISTENER + DOOR_LISTENER_BYTES).contains(&caller)
}

/// `take` gives a thing its shared number; X4 asked for it at `caller` (9.00 RVA). Any thread.
pub(crate) fn in_turn(caller: u32, take: impl FnOnce() -> u64) -> u64 {
    if !batch::participating() {
        return take();
    }
    TAKEN.fetch_add(1, Relaxed);
    let early = u64::from(!batch::is_turn());
    if is_door(caller) {
        DOORS.fetch_add(1, Relaxed);
        DOORS_EARLY.fetch_add(early, Relaxed);
        return if is_on() { batch::in_order(take) } else { take() };
    }
    if early != 0 {
        EARLY.fetch_add(1, Relaxed);
        WHO.store(caller, Relaxed);
    }
    take()
}

/// `fm_n`, `fm_n_doors`: the same on every PC. `fm_n_waits` hangs on the threads; `fm_n_early` has to be 0.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("fm_n_turn", is_on().into()).u64("fm_n", TAKEN.load(Relaxed));
    row.u64("fm_n_doors", DOORS.load(Relaxed)).u64("fm_n_waits", DOORS_EARLY.load(Relaxed));
    row.u64("fm_n_early", EARLY.load(Relaxed));
    if EARLY.load(Relaxed) != 0 {
        row.append_text(" fm_n_who=").append_hex(WHO.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The caller is the place behind the call inside the constructor, not its neighbours.
    #[test]
    fn a_door_is_known_by_its_maker() {
        assert!(is_door(0x116ea00));
        assert!(![0x116e9cf, 0x116ea4b, 0x8e09ad, 0].into_iter().any(is_door));
    }

    /// Outside a batch nobody waits and nothing is counted.
    #[test]
    fn outside_a_batch_it_is_taken_at_once() {
        let before = TAKEN.load(Relaxed);
        assert_eq!(in_turn(0x116ea00, || 7), 7);
        assert_eq!(TAKEN.load(Relaxed), before);
    }
}
