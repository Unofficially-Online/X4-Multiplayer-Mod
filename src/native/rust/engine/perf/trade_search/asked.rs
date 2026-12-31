//! One search: the filter X4 is handed in place of its own, and the counters. X4 reads of a station filter only its
//! virtual table, and of that only the place that answers for one container; ours is one such object.
//!
//! Under 1 X4's filter is asked about every container, as ever. For each that ours would have passed over the next
//! question looks back: it must have added no offer (`tsr_differ`) and drawn no number (`tsr_dice`), or it could not
//! be left out. A search as a whole does draw: X4 asks last whether an offer can be traded, and for that brings the
//! production of its container up to date. But it asks this only of an offer on the right side and of a ware that is
//! wanted, and of such an offer's container ours lets X4 ask too.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::order_registry;
use x4::hook::Code;
use x4::{Address, Row, image, os, tls};

use super::wanted::{Kinds, Wanted};
use super::{COUNTED, CUT, add, both, half, now};
use crate::perf::sector_owner::safe::on_one_side;

/// X4's collection: the sector, the vector of offers' numbers it fills, the offer filter, the station filter.
pub(super) type Collect = extern "C" fn(usize, usize, usize, usize);
/// A station filter's answer for one container.
type Asks = extern "C" fn(usize, usize) -> u8;
/// X4's look into the registry of orders and trades: the registry, the number, the kind.
type Find = extern "C" fn(Address, u64, u32) -> Address;

/// The number under which the registry knows a trade.
const TRADE: u32 = 2;
/// Places of a station filter's virtual table.
const PLACES: usize = 6;
/// The one that answers for a container.
const ANSWERS: usize = 3;
/// Nanoseconds of a microsecond.
const MICRO: u64 = 1000;

/// Our virtual table.
static TABLE: [AtomicUsize; PLACES] = [const { AtomicUsize::new(0) }; PLACES];
/// Our filter: its table.
static FILTER: AtomicUsize = AtomicUsize::new(0);
/// What this search wants.
static WANTED: Wanted = Wanted::new();
/// X4's own filter, and where it answers.
static OWN: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];
/// X4's registry of trades, and its function that looks a number up.
static OFFERS: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];
/// The vector the search fills; 0: no search runs.
static ANSWER: AtomicUsize = AtomicUsize::new(0);
/// The answer's length, plus one, when X4 was asked about a container that ours would have passed over; 0: it was not.
static DOUBTED: AtomicU64 = AtomicU64::new(0);
/// The thread's random word then.
static WORD: AtomicU64 = AtomicU64::new(0);

/// Searches, their time in ns, the dearest one, offers found: with ours off, on.
static SEARCHES: [[AtomicU64; 2]; 4] = [const { [const { AtomicU64::new(0) }; 2] }; 4];
/// Containers X4 asked about, of them without an offer that meets the search, offers looked at for that.
static ASKED: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// Searches whose wants could not be read, containers X4 took offers of and ours would not have, containers ours
/// would have passed over and X4 drew a number for, places of our table that X4 must not ask.
static WRONG: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

/// Searches left to X4, for the script and the sector are on two sides of an owned sector's border.
static BORDER: AtomicU64 = AtomicU64::new(0);

/// Our table and filter made ready (once, before X4 can see them).
pub(super) fn prepare() {
    for (i, place) in TABLE.iter().enumerate() {
        let code = if i == ANSWERS { asks as Asks } else { strange as Asks };
        place.store(Code::of(code).address().value(), Relaxed);
    }
    FILTER.store(TABLE.as_ptr() as usize, Relaxed);
}

/// A place X4 does not ask during a search: "no", and counted.
extern "C" fn strange(_filter: usize, _container: usize) -> u8 {
    add(&WRONG[3], 1);
    0
}

/// How many numbers the vector at `answer` holds.
fn length(answer: usize) -> u64 {
    let [first, end] = Address::new(answer).load_plain::<[usize; 2]>();
    (end.wrapping_sub(first) / size_of::<u64>()) as u64
}

/// How many offers this search has found so far.
fn found() -> u64 {
    length(ANSWER.load(Relaxed))
}

/// The thread's random word: every number drawn changes it.
fn word() -> u64 {
    tls::random_word().unwrap_or(0)
}

/// X4 is through with the container before this one: one that ours passes over may have added and drawn nothing.
fn settle() {
    let doubted = DOUBTED.swap(0, Relaxed);
    if doubted != 0 {
        add(&WRONG[1], u64::from(doubted != found() + 1));
        add(&WRONG[2], u64::from(WORD.load(Relaxed) != word()));
    }
}

/// X4 asks whether the search takes offers of `container`.
extern "C" fn asks(_filter: usize, container: usize) -> u8 {
    settle();
    let [registry, find] = [0, 1].map(|i| Address::new(OFFERS[i].load(Relaxed)));
    let find = find.as_c_fn::<Find>().expect("X4's look for a trade");
    let (offered, looked) =
        WANTED.offered_by(Address::new(container), |number| find(registry, number, TRADE));
    add(&ASKED[0], 1);
    add(&ASKED[1], u64::from(!offered));
    add(&ASKED[2], looked);
    if !offered {
        if now() == CUT {
            return 0;
        }
        WORD.store(word(), Relaxed);
        DOUBTED.store(found() + 1, Relaxed);
    }
    let [own, answers] = [0, 1].map(|i| OWN[i].load(Relaxed));
    Address::new(answers).as_c_fn::<Asks>().expect("X4's station filter")(own, container)
}

/// X4's collection with our filter in front of `stations`; false: this search is X4's alone.
fn with_ours(native: Collect, kinds: &Kinds, [space, answer, offers, stations]: [usize; 4]) -> bool {
    let registry = image::load_global(&order_registry::global::INSTANCE);
    if stations == 0 || registry.is_null() || !WANTED.read(Address::new(offers), kinds) {
        add(&WRONG[0], 1);
        return false;
    }
    let answers = Address::new(stations).load_plain::<Address>().offset(ANSWERS * size_of::<usize>());
    OWN[0].store(stations, Relaxed);
    OWN[1].store(answers.load_plain::<usize>(), Relaxed);
    OFFERS[0].store(registry.value(), Relaxed);
    OFFERS[1].store(image::address(order_registry::proposed::function::LOOKUP.rva).value(), Relaxed);
    DOUBTED.store(0, Relaxed);
    ANSWER.store(answer, Relaxed);
    native(space, answer, offers, FILTER.as_ptr() as usize);
    settle();
    ANSWER.store(0, Relaxed);
    true
}

/// One search of X4's on the frame thread, in a step where this module does something.
pub(super) fn search(native: Collect, kinds: &Kinds, asked: [usize; 4]) {
    let [space, answer, offers, stations] = asked;
    if ANSWER.load(Relaxed) != 0 {
        return native(space, answer, offers, stations); // a search inside a search: X4's
    }
    let (before, began) = (length(answer), os::now_ns());
    let is_x4s = now() == COUNTED || {
        let is_across = !on_one_side(space);
        add(&BORDER, u64::from(is_across));
        is_across
    };
    if is_x4s || !with_ours(native, kinds, asked) {
        native(space, answer, offers, stations);
    }
    let took = os::now_ns().saturating_sub(began);
    let column = half();
    add(&SEARCHES[0][column], 1);
    add(&SEARCHES[1][column], took);
    SEARCHES[2][column].fetch_max(took, Relaxed);
    add(&SEARCHES[3][column], length(answer).wrapping_sub(before));
}

/// The row's part: searches, microseconds, the dearest one and offers found with ours off and on, then the counters.
pub(super) fn fields(row: &mut Row<'_>) {
    let micros = |numbers: &[AtomicU64; 2]| [0, 1].map(|i| AtomicU64::new(numbers[i].load(Relaxed) / MICRO));
    both(row, "tsr_runs", &SEARCHES[0]);
    both(row, "tsr_us", &micros(&SEARCHES[1]));
    both(row, "tsr_most_us", &micros(&SEARCHES[2]));
    both(row, "tsr_found", &SEARCHES[3]);
    for (name, number) in ["tsr_asked", "tsr_passed", "tsr_looked"].into_iter().zip(&ASKED) {
        row.u64(name, number.load(Relaxed));
    }
    for (name, number) in ["tsr_left", "tsr_differ", "tsr_dice", "tsr_strange"].into_iter().zip(&WRONG) {
        row.u64(name, number.load(Relaxed));
    }
    row.u64("tsr_border", BORDER.load(Relaxed));
}

const _: () = assert!(ANSWERS < PLACES);
