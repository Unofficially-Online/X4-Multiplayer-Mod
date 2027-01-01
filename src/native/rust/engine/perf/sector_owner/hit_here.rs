//! WHAT WAS HIT ON ONE PC'S COPY ALONE IS TAKEN BACK WHEN ITS SECTOR OPENS (row 462 of sharing).
//! In a sector with an owner hits are worked out at the owner, but X4 also notes one where a copy runs into something, on that PC
//! alone: who, with what and when (0x51fd80), and what it hung on a ship to keep it from travelling. A sector nobody is in stands
//! still while it is handed over, and the owner's last turn says of all that was attacked there when that was (`own_snap/hits_of.h`).
//! It cannot name what never was attacked there, so what a copy noted stayed. MEASURED (seated-0593, both logs): behind the
//! opening of 4bece in 14,244 the last attacks, by whom, and what keeps ships from travelling were otherwise, all else alike,
//! and still so at the end; in the saves of 13,599 a small ship there had run into another in 5,060 s on PC 2, and never on PC 1.
//! READING, what that can do: see `fought`, which does this for a sector that flew while it was handed over.
//!
//! SO IN THAT STEP EVERY PC HOLDS WHAT IT HAS AGAINST WHAT ALL OF THEM WERE TOLD. For ships and stations that is `struck`, the same
//! on every PC in every step, ships that came in meanwhile and all: another time here goes back to the one told, with nobody
//! named. The owner's PC has that time already, and keeps who it was. The time of the last attack from a ship is that of the last
//! one at all from now on, on every PC, for nobody was told the other. Any other thing counts as never attacked, on every PC: no
//! script of X4's asks that, and a sector that flew opens so, too (`fought`). A time less than a second ago becomes one a second
//! ago everywhere, so that X4 tells of the next hit on every PC.
//! WHAT KEEPS A SHIP FROM TRAVELLING began with a hit. X4 writes the time of one anew when the last is a second old, so a halt of the
//! owner's begins a second behind the time told at the latest. One that began later is of this PC alone, and it is over. No
//! other ends early. When X4 looks next at what keeps a ship is the same on every PC: when it is asked next, not up to 5 s later.
//!
//! `sown_zw_opens`: sectors so opened, `sown_zw_told`: their ships and stations that were ever attacked, `sown_zw_sum`: which, and
//! when: the same on every PC. Each PC's own: `sown_zw_back`: ships and stations with another time here, above 0 says that this
//! was needed, `sown_zw_halts`: halts of this PC alone, `sown_zw_last`: `step:key` of the last ones with either, `sown_zw_parts`:
//! other things that lost their time, `sown_zw_us`: the longest time one sector took. Must stay 0: `sown_zw_owner`, how many of
//! `_back` were on the owner's PC: what was told was not all. In the rows of a test (`sums`) `hits` and `halts` are the same behind
//! such an opening, or this does not do it; `foes`, who it was, need not be. `X4MP_SECTOR_HIT_HERE=0` leaves all as it is and
//! counts all the same.
//! `X4MP_TEST_HIT_GAP=1` (test only): just before a sector opens so, each PC but its owner's notes such a hit on every ship there
//! that never was attacked and is no player's: attacked now, by nobody named, and kept from travelling for `KEPT_S`. So the case
//! comes at every such opening, and not by chance. `sown_zw_gap`: how many ships that were.
//! A SHIP THAT CROSSES, TOO (row 528): who was hit for the first time between the step its owner wrote it in and the crossing goes
//! back to `never`, on every PC; what was written has no record that says so (own_snap/drives_of.h). `sown_zx_unsaid` in the row
//! `PERF_NEXT`: such ships, the owner's PC's own number; above 0 somewhere says that it was needed. The same switch.
//! Not covered: a halt a script laid on a ship that nobody hit: it ends at the opening, on every PC (`sown_zw_early`, on the owner's
//! PC, counts those); a halt of this PC alone that began before the owner's ship was hit last, for some seconds.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{class_id, destructible, thread_state};
use x4::{Address, Cell, Row, gate, net, os, registry, tls};

use super::attention::runtime_of;
use super::events::count;
use super::fought::{TELLS_AGAIN, halt_began, halt_keeps, halt_opens, sum_of, time_of};
use super::lasts::Lasts;
use super::pieces::us_since;
use super::{equal, launch_over, leave, pilot, struck};
use crate::determinism::attention::view_points::PLAYERS_MAX;

/// `0`: what each PC has stays.
const SWITCH: &CStr = c"X4MP_SECTOR_HIT_HERE";
/// `1`: see the head.
const TEST: &CStr = c"X4MP_TEST_HIT_GAP";
/// So long a hit of the test keeps a ship from travelling, in seconds.
const KEPT_S: f64 = 10.0;

/// See the head.
static OPENS: AtomicU64 = AtomicU64::new(0);
static TOLD: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static BACK: AtomicU64 = AtomicU64::new(0);
static HALTS: AtomicU64 = AtomicU64::new(0);
static LAST: Lasts<2, 6> = Lasts::new();
static PARTS: AtomicU64 = AtomicU64::new(0);
static OWNER: AtomicU64 = AtomicU64::new(0);
static EARLY: AtomicU64 = AtomicU64::new(0);
static MAX_US: AtomicU64 = AtomicU64::new(0);
static GAP: AtomicU64 = AtomicU64::new(0);
static UNSAID: AtomicU64 = AtomicU64::new(0);
/// See `SWITCH`,
static IS_ON: AtomicBool = AtomicBool::new(true);
/// and `TEST`.
static TESTS: AtomicBool = AtomicBool::new(false);

/// Another session begins.
pub(super) fn forget() {
    let all = [&OPENS, &TOLD, &SUM, &BACK, &HALTS, &PARTS, &OWNER, &EARLY, &MAX_US, &GAP, &UNSAID];
    all.into_iter().for_each(|own| own.store(0, Relaxed));
    LAST.clear();
    let says = |switch, own: &[u8]| {
        let mut text = [0u8; 2];
        let length = net::environment_variable(switch, &mut text) as usize;
        text.get(..length) == Some(own)
    };
    IS_ON.store(!says(SWITCH, b"0"), Relaxed);
    TESTS.store(says(TEST, b"1"), Relaxed);
}

/// Every PC in the same step: the sector `sector` with these `objects` (their runtime IDs) opens, and stood still while it was
/// handed over. `is_own`: it was this PC's.
pub(super) fn opens(sector: u64, objects: &[Cell<u64>], is_own: bool) {
    let Some(now) = tls::block_load(thread_state::GAME_TIME) else { return };
    let (from, is_on) = (os::performance_counter(), IS_ON.load(Relaxed));
    count(&OPENS);
    let mut theirs = [Address::NULL; PLAYERS_MAX];
    theirs.iter_mut().zip(equal::with_players()).for_each(|(to, own)| *to = own);
    let live = objects.iter().filter_map(|own| registry::find(own.get()));
    for own in live.filter(|own| own.is_class(class_id::proposed::DESTRUCTIBLE as i32) == Some(true)) {
        let own = Address::of(own);
        let is_thing = struck::is_thing(own);
        let told = if is_thing { struck::for_all(own, sector) } else { struck::NEVER };
        let key = || leave::key_by_all(runtime_of(own)).unwrap_or(0);
        if told > struck::NEVER {
            count(&TOLD);
            SUM.fetch_add(sum_of(key(), told), Relaxed);
        }
        let is_theirs = theirs.contains(&own);
        if !is_own && told == struck::NEVER && !is_theirs && TESTS.load(Relaxed) && pilot::is_ship(own) {
            goes_back(own, now);
            halt_keeps(own, now, KEPT_S);
            count(&GAP);
        }
        let is_other = is_otherwise(own, told);
        if is_other && is_thing {
            count(&BACK);
            LAST.add([gate::tick(), key()]);
            OWNER.fetch_add(is_own.into(), Relaxed);
        } else if is_other {
            count(&PARTS);
        }
        if is_on {
            goes_back(own, time_of(told, now));
        }
        if !is_theirs && pilot::is_ship(own) {
            launch_over::stood(own);
        }
        if !is_thing || is_theirs {
            continue;
        }
        let began = halt_began(own);
        let stays = is_of_a_hit(began, told);
        if !stays {
            count(if is_own { &EARLY } else { &HALTS });
            LAST.add([gate::tick(), key()]);
        }
        if is_on {
            halt_opens(own, stays);
        }
    }
    MAX_US.fetch_max(us_since(from), Relaxed);
}

/// The thing at `own` was attacked last at another time here than everybody was `told`.
pub(super) fn is_otherwise(own: Address, told: f64) -> bool {
    own.offset(destructible::ATTACK_TIMES).load_plain::<f64>() != told
}

/// The thing at `own` was attacked last, and last from a ship, at `time`: every PC writes both, for the owner's two may differ and a
/// copy knows only one. Where the last one is another one here nobody is named for it any longer.
pub(super) fn goes_back(own: Address, time: f64) {
    if is_otherwise(own, time) {
        // The attacker, and the ship it came from.
        own.offset(destructible::ATTACKER).store_plain::<[u64; 2]>([0; 2]);
        own.offset(destructible::ATTACK_METHOD).store_plain::<u32>(0);
    }
    own.offset(destructible::ATTACK_TIMES).store_plain::<[f64; 2]>([time; 2]);
}

/// A halt that `began` then, `struck::NEVER` for none, can be of a hit on a ship that was attacked last when everybody was `told`.
pub(super) fn is_of_a_hit(began: f64, told: f64) -> bool {
    began == struck::NEVER || told != struck::NEVER && began <= told + TELLS_AGAIN
}

/// A ship that crosses was hit here and had never been when it was written: whether it goes back.
fn unsaid() -> bool {
    count(&UNSAID);
    IS_ON.load(Relaxed)
}

/// What C asks (own_snap/drives_of.h).
mod to_c {
    x4::c_api_function! { [] x4sown hit_unsaid() -> i32 = super::unsaid().into() }
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_zx_unsaid", UNSAID.load(Relaxed));
}

/// The part of the `PERF_NOW` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_zw_opens", OPENS.load(Relaxed)).u64("sown_zw_told", TOLD.load(Relaxed));
    row.hex_u64("sown_zw_sum", SUM.load(Relaxed)).u64("sown_zw_back", BACK.load(Relaxed));
    row.u64("sown_zw_halts", HALTS.load(Relaxed));
    LAST.field(row, "sown_zw_last");
    row.u64("sown_zw_parts", PARTS.load(Relaxed)).u64("sown_zw_owner", OWNER.load(Relaxed));
    row.u64("sown_zw_early", EARLY.load(Relaxed)).u64("sown_zw_us", MAX_US.load(Relaxed));
    row.u64("sown_zw_gap", GAP.load(Relaxed));
}
