//! Where a thing was seen last. Beside the place an object has in the simulation X4 keeps two more, one for each of two steps
//! in turn (its view banks), with what it hangs on, and the radars read those: they work off the frame thread. X4 writes
//! them anew for what is near a player. What is far away gets them when it changes its zone, and keeps them until the next
//! one. In a sector with an owner that is at other times on each PC, and the owner's turns set a ship's place, not these. So
//! behind a hand-over a ship was in the same place on every PC and was seen in another one. MEASURED (v3-scripts' trap,
//! t82-third, step 2,293): two of 32 ships 8 and 10 km apart in the first look of the radars, three radars saw others, and
//! 40 steps later a pilot heard of it on one PC alone. The late join had the same fault (`join_world.md`, 24 December).
//! So in the hand-over's step every PC asks X4 for what a player's map asks it for: in the next two steps X4 writes both
//! anew, of all that lies in the sector's zones, each from where it is in that step. The first look of a radar is ten
//! steps away (`radars`). A ship X4 sees to by itself, for it changed its zone in the owner's last turn, gets the same.
//! A ship that lies in a dock is seen by radars, too (MEASURED: 60 of 4,685 things they look at, 6 of them up to 520 m
//! apart), but the request ends at the station: so its dock has one of its own, as when a player's map shows a docked ship.
//! And the dock lists anew what hangs on it. READING: X4 goes from thing to thing by the lists it wrote last. A ship whose
//! docking one PC missed is not in its dock's list there, so what was asked for the dock never came to it. MEASURED
//! (test-asks-0516, -0515, -0514): one PC alone had missed one, in the first of them 67 steps before the hand-over.
//! `sown_vb_moored`: ships in docks whose copy hung on something else at the hand-over; each PC has its own. Whether the asking
//! did it says the row PATH_PARALLEL some steps later: `vc_asked` ships looked at, `vc_left` still behind: must be 0.
//! Not covered: what crosses a border: every PC lets it cross in one step, and X4 sees to it in the next two (READING).
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{class_id, component};
use x4::{Address, Cell, Row, gate, lockstep, registry};

use super::events::count;
use super::{attention, craft, just_put, leave, pilot, told};
use crate::determinism::random::wake_spot;
use crate::presentation::ui::map_fresh;

/// In a bank's word, and in what is asked for: what it hangs on, and how fast it is.
const PARENT: u32 = 1;
/// What hangs on it. X4 has marked it where something has come or gone; so it is only asked for, but for a dock.
const CHILDREN: u32 = 2;
/// Its place, and how fast it flies.
const PLACE: u32 = 8;
/// See `PLACE`.
const SPEED: u32 = 0x10;
/// In a bank: its place, behind a pointer.
const POSE: usize = component::VIEW0_POSE - component::VIEW_CACHE;
/// Elsewhere is more than a metre away.
const NEAR: f32 = 1.0;

/// Sectors X4 was asked for,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// and those it could not be asked for: the radars see there what they saw.
static REFUSED: AtomicU64 = AtomicU64::new(0);
/// Ships that were seen elsewhere than they are, at the hand-over: each PC has its own.
static ELSEWHERE: AtomicU64 = AtomicU64::new(0);
/// The ships looked at,
static LOOKED: AtomicU64 = AtomicU64::new(0);
/// and one number made of them all: both the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// The ships in docks, the same on every PC: their docks were asked for.
static DOCKED: AtomicU64 = AtomicU64::new(0);
/// Those that hung on something else in a bank: each PC has its own.
static MOORED: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&ASKED, &REFUSED, &ELSEWHERE, &LOOKED, &SUM, &DOCKED, &MOORED]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// A bank's word with all marked that is to be written anew. X4 does not see where a turn wrote.
pub(super) const fn marked(word: u32) -> u32 {
    word | PARENT | PLACE | SPEED
}

/// The places `a` and `b` are more than a metre apart, or one of them is none.
pub(super) fn is_elsewhere(a: [f32; 3], b: [f32; 3]) -> bool {
    let apart: f32 = a.into_iter().zip(b).map(|(a, b)| (a - b) * (a - b)).sum();
    !(apart <= NEAR * NEAR)
}

/// The two banks of the live thing at `own`.
fn banks_of(own: Address) -> [Address; 2] {
    [0, 1].map(|bank| own.offset(component::VIEW_CACHE + bank * component::VIEW_CACHE_STRIDE))
}

/// X4 writes a bank anew in what `with` says of its word.
fn mark(banks: [Address; 2], with: impl Fn(u32) -> u32) {
    for word in banks.map(|bank| bank.offset(component::VIEW_BANK_FLAGS - component::VIEW_CACHE)) {
        word.store_plain(with(word.load_plain::<u32>()));
    }
}

/// Whether the ship at `own` is seen elsewhere than it is, in one of its two banks.
fn is_seen_elsewhere(own: Address, banks: [Address; 2]) -> bool {
    let Some(flight) = told::flight_of(own) else { return false };
    let hangs_on = own.offset(component::PARENT.offset).load_plain::<usize>();
    banks.into_iter().any(|bank| {
        let pose = bank.offset(POSE).load_plain::<Address>();
        let place = [flight.pose[0], flight.pose[1], flight.pose[2]];
        bank.load_plain::<usize>() != hangs_on
            || !pose.is_null() && is_elsewhere(pose.load_plain::<[f32; 3]>(), place)
    })
}

/// X4 did not write anew what it copies of the ship at `own` when that came to the live thing at `parent`: it is asked for both
/// again, as it asks itself there (READING). On the frame's thread, between two steps. False: it could not be asked.
pub(super) fn again(own: Address, parent: Address) -> bool {
    let runtime_of = |own: Address| own.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    mark(banks_of(parent), |word| word | CHILDREN);
    mark(banks_of(own), marked);
    map_fresh::list_anew(runtime_of(parent)) && map_fresh::write_anew(runtime_of(own), PARENT | PLACE | SPEED)
}

/// Every PC, in the step the sector `here` with the `objects` is nobody's again.
pub(super) fn handed(here: Address, objects: &[Cell<u64>]) {
    just_put::puts(attention::runtime_of(here));
    let runtime_of = |own: Address| own.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let is_of =
        |own: Address, class: u32| registry::find(runtime_of(own)).and_then(|own| own.is_class(class as i32));
    for runtime in objects.iter().map(Cell::get) {
        let Some(own) = registry::find(runtime).map(Address::of) else { continue };
        let parent = own.offset(component::PARENT.offset).load_plain::<Address>();
        if parent.is_null() {
            continue;
        }
        // What hangs on a station or a ship is not written anew with the sector. A docked ship hangs on the docking bay, a
        // part of one, and that is no object for X4 (MEASURED, v3-scripts: all of 17,000 ships).
        let is_docked =
            pilot::is_ship(own) && is_of(parent, component::proposed::CLASS_DOCKING_BAY) == Some(true);
        let is_in_space = !is_docked && is_of(parent, class_id::proposed::OBJECT) == Some(false);
        if !is_in_space && !is_docked {
            continue;
        }
        let banks = banks_of(own);
        if is_docked {
            if banks.iter().any(|bank| bank.load_plain::<Address>() != parent) {
                count(&MOORED);
            }
            mark(banks_of(parent), |word| word | CHILDREN);
            let dock = runtime_of(parent);
            let is_asked =
                map_fresh::list_anew(dock) && map_fresh::publish_below(dock, PARENT | PLACE | SPEED);
            count(if is_asked { &DOCKED } else { &REFUSED });
        } else if pilot::is_ship(own) && !craft::ends_here(own) {
            count(&LOOKED);
            SUM.fetch_add(lockstep::mix(leave::key_by_all(runtime).unwrap_or(0) ^ gate::tick()), Relaxed);
            if is_seen_elsewhere(own, banks) {
                count(&ELSEWHERE);
            }
        }
        mark(banks, marked);
        if pilot::is_ship(own) {
            wake_spot::watch(runtime, parent.value());
        }
    }
    let is_asked = map_fresh::publish(runtime_of(here), PARENT | CHILDREN | PLACE | SPEED);
    count(if is_asked { &ASKED } else { &REFUSED });
}

/// The part of the `PERF_LAST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_vb_asked", ASKED.load(Relaxed));
    row.u64("sown_vb_refused", REFUSED.load(Relaxed));
    row.u64("sown_vb_put", ELSEWHERE.load(Relaxed));
    row.u64("sown_vb_looked", LOOKED.load(Relaxed));
    row.hex_u64("sown_vb_sum", SUM.load(Relaxed));
    row.u64("sown_vb_docked", DOCKED.load(Relaxed));
}

/// The part of the `PERF_HANDS` row: `PERF_LAST` is full.
pub(super) fn hands_fields(row: &mut Row<'_>) {
    row.u64("sown_vb_moored", MOORED.load(Relaxed));
}
