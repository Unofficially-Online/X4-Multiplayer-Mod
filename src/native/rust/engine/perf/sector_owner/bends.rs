//! THE WAY A SHIP'S FLIGHT MODEL KEEPS BY ITSELF GOES WITH THE SHIP. X4's model that flies a spline works its way out once
//! and keeps it alone, and no record of a turn or a crossing had it: a ship that was put the same on every PC flew on by what
//! each PC had from before. The work is done in session/own_snap/bends_of.h, which has the measurements; here is what it
//! says of it.
//! THE LOOKS BEFORE A SECTOR OPENS COMPARE IT, TOO (row 408; the fault is told there). A ship whose way is otherwise is put again as
//! the others are, and its record has the way. `sown_bd_looked`, each PC's own: ways that were others here when a look had their ship
//! put. `X4MP_LOOK_WAYS=0`: no look compares them, as before; the same on every PC, for a counter-proof.
//! SO HAS THE SHIP OF A PLAYER ON AUTOPILOT (row 605; the fault is told there): its way goes with it when it crosses or is put once
//! more, on every PC, its player's too, and the looks compare it. In `PERF_NEXT`, the same on every PC: `sown_bd_pilots`, such
//! ways taken in, above 0 this stands; `sown_bd_pilots_sum`, whose and when. Each PC's own: `sown_bd_pilots_other`, those that were
//! others here: above 0 on one PC THIS WAS NEEDED; `_last`, the key of the last of these. `X4MP_PILOT_WAYS=0`: they are left out,
//! the red.
//! `X4MP_TEST_WAYS_GAP=1` (test only, on one PC): in the step a sector is handed over, before the first look, the way of every ship in
//! it that flies a spline and is no player's lies 3 cm aside here from its second piece on, as if that had been asked for with other
//! numbers, which was the fault. `sown_bd_gap`: how many ships that were; one that has a single piece is none.
//! Until 0585 such a ship forgot its whole way, and that DID NOT MAKE THE CASE (MEASURED, lays76-ways-old, 0584sr, `X4MP_LOOK_WAYS=0`:
//! 100 ships forgot theirs, 102 were put by the looks, and the game stayed in step).
//! NOR DOES THE SECOND PIECE ALONE (MEASURED, lays79-aside-old, 0586, `X4MP_LOOK_WAYS=0`: 32 ways were laid aside at three hand-overs,
//! from 3,740 on, and the game stayed in step to its end, 8,229). `X4MP_TEST_WAYS_GAP=2`, on one PC: in the second look at a
//! sector, just before a ship is read, its whole way lies aside, the piece it flies on with it. All else that look reads is alike
//! then, and the ship flies elsewhere from the next step on.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering::Relaxed};

use x4::{Address, Cell, Row, gate, lockstep, net, registry};

use super::events::count;
use super::{leave, pilot};

/// Ways that were taken in with a ship that crossed or was put once more, on every PC the same;
static TAKEN: AtomicU64 = AtomicU64::new(0);
/// of these, those that were others here: this PC's own number, and what the fault was made of.
static OTHER: AtomicU64 = AtomicU64::new(0);
/// Ways whose ship had asked for a better one, which is asked no more, on every PC the same.
static ASKED: AtomicU64 = AtomicU64::new(0);
/// Ways that were told and could not be taken in: 0.
static REFUSED: AtomicU64 = AtomicU64::new(0);
/// A number for the ways told and the steps, on every PC the same.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Ways taken in with a sector's turn: each PC's own number, for its owner has none,
static TURNS: AtomicU64 = AtomicU64::new(0);
/// and those that could not be: 0.
static TURNS_REFUSED: AtomicU64 = AtomicU64::new(0);

/// `sown_bd_looked`.
static LOOKED: AtomicU64 = AtomicU64::new(0);

/// See the head.
const SWITCH: &CStr = c"X4MP_LOOK_WAYS";
/// See `SWITCH`.
static LOOKS: AtomicBool = AtomicBool::new(true);

/// See the head.
const PILOT_SWITCH: &CStr = c"X4MP_PILOT_WAYS";
/// See `PILOT_SWITCH`.
static HAS_PILOTS: AtomicBool = AtomicBool::new(true);
/// See the head: `sown_bd_pilots`, `_sum`, `_other` and `_last`.
static PILOTS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

/// See the head.
const TEST: &CStr = c"X4MP_TEST_WAYS_GAP";
/// See `TEST`: `AT_HAND_OVER`, `IN_A_LOOK` or neither,
static TESTS: AtomicU8 = AtomicU8::new(b'0');
/// and `sown_bd_gap`.
static GAP: AtomicU64 = AtomicU64::new(0);

/// What `TEST` says.
const AT_HAND_OVER: u8 = b'1';
/// The same.
const IN_A_LOOK: u8 = b'2';
/// The look `IN_A_LOOK` means: the first one has other ships put, and behind the last one nobody would see it.
const ROUND: u32 = 2;

/// What C gives (session/own_snap/bends_of.h).
#[repr(C)]
#[derive(Clone, Copy)]
struct Doors {
    /// The way of the ship with this key lies aside here from this piece on, 0 is the one it flies on; 0: it has none.
    shifts: extern "C" fn(u64, u32) -> i32,
}

/// See `Doors`; None: no way is touched.
static DOORS: Cell<Option<Doors>> = Cell::new(None);

/// Another session begins.
pub(super) fn forget() {
    let says = |switch| {
        let mut text = [0; 4];
        if net::environment_variable(switch, &mut text) == 1 { text[0] } else { 0 }
    };
    LOOKS.store(says(SWITCH) != b'0', Relaxed);
    HAS_PILOTS.store(says(PILOT_SWITCH) != b'0', Relaxed);
    PILOTS.iter().for_each(|own| own.store(0, Relaxed));
    TESTS.store(says(TEST), Relaxed);
    GAP.store(0, Relaxed);
    [&TAKEN, &OTHER, &ASKED, &REFUSED, &SUM, &TURNS, &TURNS_REFUSED, &LOOKED]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// `before` with one state more, whose ways have the number `told`, in step `tick`, in whatever order they come; one without
/// a way counts for nothing.
pub(super) const fn sum(before: u64, told: u64, tick: u64) -> u64 {
    if told == 0 { before } else { before.wrapping_add(lockstep::mix(lockstep::mix(told) ^ tick)) }
}

/// One state was taken in, of a ship that `crosses` or is put once more, or of a sector's turn.
fn put(crosses: bool, taken: u64, other: u64, asked: u64, refused: u64, told: u64) {
    if !crosses {
        TURNS.fetch_add(taken, Relaxed);
        TURNS_REFUSED.fetch_add(refused, Relaxed);
        return;
    }
    TAKEN.fetch_add(taken, Relaxed);
    OTHER.fetch_add(other, Relaxed);
    ASKED.fetch_add(asked, Relaxed);
    REFUSED.fetch_add(refused, Relaxed);
    SUM.store(sum(SUM.load(Relaxed), told, gate::tick()), Relaxed);
}

/// The way of the ship `key`, which a player flies, was taken in; it `was_other` here.
fn pilot_has(key: u64, was_other: bool) {
    let [ways, all, others, last] = &PILOTS;
    count(ways);
    all.store(sum(all.load(Relaxed), key, gate::tick()), Relaxed);
    if was_other {
        count(others);
        last.store(key, Relaxed);
    }
}

/// So many ways were others here so far, for `looked`.
pub(super) fn others() -> u64 {
    OTHER.load(Relaxed)
}

/// The ships of a look were put, with so many `before`.
pub(super) fn looked(before: u64) {
    LOOKED.fetch_add(others().saturating_sub(before), Relaxed);
}

/// Every PC in the step in which the sector with these `objects` (their runtime IDs) is handed over; see `TEST`.
pub(super) fn handed(objects: &[Cell<u64>]) {
    if TESTS.load(Relaxed) != AT_HAND_OVER {
        return;
    }
    let is_ship = |own: u64| registry::find(own).map(Address::of).is_some_and(pilot::is_ship);
    let ships = objects.iter().map(Cell::get).filter(|&own| is_ship(own));
    for key in ships.filter_map(leave::key_by_all) {
        shifts(key, 1);
    }
}

/// A test that `says` this means the look `round`.
pub(super) const fn is_meant(says: u8, round: u32) -> bool {
    says == IN_A_LOOK && round == ROUND
}

/// Every PC, just before the ship with this `key` is read in the look `round` at a sector that flies; see `TEST`.
pub(super) fn is_read(key: u64, round: u32) {
    if is_meant(TESTS.load(Relaxed), round) {
        shifts(key, 0);
    }
}

/// The way of the ship `key` lies aside here from the piece `first` on.
fn shifts(key: u64, first: u32) {
    if DOORS.get().is_some_and(|doors| (doors.shifts)(key, first) != 0) {
        count(&GAP);
    }
}

/// The part of the `PERF_SINCE` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_bd_looked", LOOKED.load(Relaxed)).u64("sown_bd_gap", GAP.load(Relaxed));
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    let [ways, all, others, last] = PILOTS.each_ref().map(|own| own.load(Relaxed));
    row.u64("sown_bd_pilots", ways).hex_u64("sown_bd_pilots_sum", all);
    row.u64("sown_bd_pilots_other", others).hex_u64("sown_bd_pilots_last", last);
}

/// The part of the `PERF_NEWER` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_bd_taken", TAKEN.load(Relaxed));
    row.u64("sown_bd_other", OTHER.load(Relaxed));
    row.u64("sown_bd_asked", ASKED.load(Relaxed));
    row.u64("sown_bd_refused", REFUSED.load(Relaxed));
    row.hex_u64("sown_bd_sum", SUM.load(Relaxed));
    row.u64("sown_bd_turns", TURNS.load(Relaxed));
    row.u64("sown_bd_turns_refused", TURNS_REFUSED.load(Relaxed));
}

/// Behind a state that was taken in, and in a look (session/own_snap/bends_of.h).
mod to_c {
    x4::c_api_function! { [] x4sown bends_by(doors: *const super::Doors) =
    super::DOORS.set(x4::c::slice(doors, 1).first().copied()) }
    x4::c_api_function! { [] x4sown bends_look() -> i32 = i32::from(super::LOOKS.load(super::Relaxed)) }
    x4::c_api_function! { [] x4sown bends_pilots() -> i32 = i32::from(super::HAS_PILOTS.load(super::Relaxed)) }
    x4::c_api_function! { [] x4sown bends_pilot(key: u64, other: i32) = super::pilot_has(key, other != 0) }
    x4::c_api_function! {
        [] x4sown bends_put(crosses: i32, taken: u64, other: u64, asked: u64, refused: u64, sum: u64) =
            super::put(crosses != 0, taken, other, asked, refused, sum)
    }
}
