//! Regions only when they are due (X4MP_REGIONS_DUE: 0 or unset off, 1 every region moves and what a sleeper's Move
//! changed is counted, 2 on).
//!
//! X4 moves every region of the universe in every step, asteroid fields, gas and hazards: 569 in a busy save, though
//! nearly all of them are far from every player and have nothing to do. Our own hook round that Move
//! (determinism/random/region_rng) asks here first (`asleep.rs`): a region that sleeps is left out, with its key.
//! The same results: X4's Move of a sleeper writes nothing and draws nothing, and the look asks X4's own words in every
//! step, so nobody has to be woken. Each client may do it or not.
#[cfg(test)]
mod tests;

mod asleep;
mod x4_needs;

use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::thread_state;
use x4::{Address, Cell, Row, image, pin_ok, tls};

use super::ab::{self, Change};
use super::switches;
use x4_needs as n;

/// The switch.
const SWITCH: &CStr = c"X4MP_REGIONS_DUE";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// Every region moves, the sleepers are checked.
const CHECK: u32 = 1;
/// The sleepers are left out.
const ON: u32 = 2;
/// The switch's value; 0 too where X4's code is not the one we read.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// The switch was set and X4's code is another.
static REFUSED: AtomicU32 = AtomicU32::new(0);
/// The step the table belongs to.
static STEP: Cell<u64> = Cell::new(0);

/// Regions left out, sleepers checked, those whose Move did something. The frame thread alone counts.
static COUNTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// Regions called, by the reason (`asleep::Awake`).
static AWAKE: [AtomicU64; asleep::REASONS] = [const { AtomicU64::new(0) }; asleep::REASONS];

/// What becomes of a region's Move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Look {
    /// It runs.
    Moves,
    /// It is left out.
    Sleeps,
    /// It runs, and `checked` is told: the bytes before.
    Checked(u64),
}

/// The switch's value: one digit, 1 or 2; anything else is off.
fn parse(text: &[u8]) -> u32 {
    match text {
        b"1" => CHECK,
        b"2" => ON,
        _ => 0,
    }
}

/// X4's code is the one we read.
fn known() -> bool {
    let table = image::address(n::REGION_VTABLE);
    n::PINS.iter().all(|pin| image::mapped(pin.rva) && pin_ok(pin))
        && n::REGION_SLOTS
            .iter()
            .all(|(slot, rva)| table.offset(*slot).read::<Address>() == Some(image::address(*rva)))
}

/// The switch, read once; off where X4's code is another.
fn mode() -> u32 {
    let mode = MODE.load(Relaxed);
    if mode != UNREAD {
        return mode;
    }
    let mut text = [0; 8];
    let used = switches::setting(SWITCH, &mut text) as usize;
    let mut read = parse(&text[..used.min(text.len())]);
    if read != 0 && !known() {
        REFUSED.store(1, Relaxed);
        read = 0;
    }
    MODE.store(read, Relaxed);
    read
}

/// Step `tick` begins (frame thread).
pub(crate) fn step_begin(tick: u64) {
    if mode() == 0 {
        return;
    }
    // A load, a step not seen: every region is looked at anew.
    asleep::begin(STEP.get().wrapping_add(1) != tick, n::turn_code());
    STEP.set(tick);
}

/// One more in a counter only the frame thread writes.
fn more(counter: &AtomicU64) {
    counter.store(counter.load(Relaxed) + 1, Relaxed);
}

/// X4 is about to move `region` (frame thread, inside a step, outside of any other region's Move).
#[inline]
pub(crate) fn look(region: Address) -> Look {
    let mode = MODE.load(Relaxed);
    // By turns (perf::ab) a step moves every region: a place made before is asked again by X4's own words.
    if mode == 0 || mode == UNREAD || !ab::on(Change::RegionsDue) {
        return Look::Moves;
    }
    let Some(now) = tls::block_load::<f64>(thread_state::GAME_TIME) else { return Look::Moves };
    match asleep::look(region, now) {
        Some(why) => {
            more(&AWAKE[why as usize]);
            Look::Moves
        }
        None if mode == ON => {
            more(&COUNTS[0]);
            Look::Sleeps
        }
        None => Look::Checked(asleep::sum()),
    }
}

/// The Move of a sleeper is over: `before` from its `Look::Checked`; `drew`: it left another random word.
pub(crate) fn checked(before: u64, drew: bool) {
    more(&COUNTS[1]);
    if drew || asleep::sum() != before {
        more(&COUNTS[2]);
    }
}

/// The status row's fields, only with the switch set: the mode, refused (X4's code is another), regions left out,
/// sleepers checked / whose Move did something (wanted 0), places made anew, regions moved by the reason.
pub(crate) fn fields(row: &mut Row<'_>) {
    let mode = mode();
    let refused = REFUSED.load(Relaxed);
    if mode == 0 && refused == 0 {
        return;
    }
    let [left, checked, differ] = COUNTS.each_ref().map(|n| n.load(Relaxed));
    row.uint("rdue_mode", mode).uint("rdue_refused", refused).u64("rdue_left", left);
    row.u64("rdue_checked", checked).append_text("/").append_u64(differ);
    row.u64("rdue_made", asleep::made());
    for (at, count) in AWAKE.iter().enumerate() {
        if at == 0 {
            row.u64("rdue_awake", count.load(Relaxed));
        } else {
            row.append_text("/").append_u64(count.load(Relaxed));
        }
    }
}
