//! A reading aid for a test with sharing and loading together (`X4MP_SECTOR_GO_ON=1`, the host's; unset or 0: off). No game for
//! players has it, and none that had it is green.
//! One shared number more on one PC, and all that is made from then on has another number there: the PCs part, and all that
//! is unlike afterwards comes of it. So a game named one such place and hid the next (MEASURED, near96-first: two numbers more
//! in step 1,559; in 1,560 and 1,561 the same places of X4 took the same count of numbers on both PCs again).
//! With the switch each step takes a whole `EACH` of the shared list, however many of them X4 gave out: what is left is passed
//! over. An extra number costs its own step then, and the next steps' numbers are the same again. `sown_ids_level_sum` goes
//! by how many each step gave out: unlike means there was one, and RUNTIME_IDS_ROW says in which step and at which place.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::id_registry;
use x4::{Address, Row, net};

use super::c_api::lockstep_mix;
use super::map_read;

/// See above.
const SWITCH: &CStr = c"X4MP_SECTOR_GO_ON";
/// Numbers a step takes: more than a step gives out, but for a rare one.
const EACH: u32 = 256;
/// `ON`: not looked yet,
const UNREAD: u32 = 0;
/// off,
const NO: u32 = 1;
/// and on.
const YES: u32 = 2;

/// Whether the switch is set.
static ON: AtomicU32 = AtomicU32::new(UNREAD);
/// Shared numbers given out in this step.
static TAKEN: AtomicU32 = AtomicU32::new(0);
/// Numbers passed over: each PC's own once one of them gave out more.
static PASSED: AtomicU64 = AtomicU64::new(0);
/// Steps that could not be filled up; must stay 0.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// Goes by the step and how many it gave out.
static SUM: AtomicU64 = AtomicU64::new(0);

/// X4 gave out a shared number.
pub(super) fn took() {
    TAKEN.fetch_add(1, Relaxed);
}

/// Whether the switch is set; it is looked at once, in the first step.
fn is_on() -> bool {
    if ON.load(Relaxed) == UNREAD {
        let mut text = [0u8; 4];
        let length = net::environment_variable(SWITCH, &mut text) as usize;
        let is_set = text.get(..length) == Some(b"1") && crate::perf::sector_owner::requested();
        ON.store(if is_set { YES } else { NO }, Relaxed);
    }
    ON.load(Relaxed) == YES
}

/// At the end of step `tick`, under the lock of `map`.
pub(super) fn frame(map: Address, tick: u64) {
    let taken = TAKEN.swap(0, Relaxed);
    if !is_on() {
        return;
    }
    SUM.store(lockstep_mix(SUM.load(Relaxed) ^ (tick << 32) ^ u64::from(taken)), Relaxed);
    let rest = EACH - taken % EACH;
    if pass(map, rest) {
        PASSED.fetch_add(rest.into(), Relaxed);
    } else {
        LEFT.fetch_add(1, Relaxed);
    }
}

/// The shared list of `map` begins `count` numbers further on. False: it is too short or not as it should be, and nothing
/// has changed.
pub(super) fn pass(map: Address, count: u32) -> bool {
    let free = map_read::field(map, id_registry::proposed::FREE);
    if free <= id_registry::proposed::FREE_THRESHOLD / 2 {
        return false;
    }
    let mut head = map_read::field(map, id_registry::proposed::HEAD);
    for _ in 0..count {
        let Some(word) = map_read::slot(map, head) else { return false };
        if map_read::slot_used(map, head) {
            return false;
        }
        head = map_read::next_of(word.load_plain::<u64>());
    }
    let Some(first) = map_read::slot(map, head) else { return false };
    let next = map_read::next_of(first.load_plain::<u64>());
    first.store_plain::<u64>(u64::from(next) << 32); // none in front of it
    map_read::set_field(map, id_registry::proposed::HEAD, head);
    map_read::set_field(map, id_registry::proposed::FREE, free - count);
    true
}

/// The part of the `PERF_NEWER` row.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ids_level", PASSED.load(Relaxed));
    row.hex64("sown_ids_level_sum", SUM.load(Relaxed));
    row.u64("sown_ids_level_left", LEFT.load(Relaxed));
}
