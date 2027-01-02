//! Whom a radar sees, for the scripts: in one order on every PC.
//!
//! X4 keeps the contacts of a radar by their runtime IDs, and a script that asks for them gets them like that
//! (`find_gravidar_contact` and `count_gravidar_contacts`, 0x10ac650; READING). What is made while its sector has an owner has its ID
//! from each PC's own list, and keeps it for good. So behind the opening of the sector such a thing stands elsewhere among the
//! contacts on each PC, and scripts go by the place: a pilot who looks for a target takes the first of those with the highest
//! mark (`lib.target.selection`), and where only one is asked for, X4 takes the one at the place the dice say.
//! MEASURED (shipped45f-b, 0545, step 5,705): radars saw the same 314 ships on both PCs, but a fighting drone that was made in the owned
//! sector stood first on PC 1 and 127th on PC 2. 127 pilots chose a target in the zone of the first one of their PC's list,
//! so in another zone on each PC, and in the next step 102 ships flew otherwise. That their marks were equal is INFERENCE.
//!
//! Now they stand by the keys all PCs know, the highest first. As a rule what was made last has the highest key and the lowest
//! runtime ID, so this is about the order X4 has them in anyway. What has no such key stands behind the others as X4 had it.
//! What an owner told of a radar (`sights`) has one order already and is left as it is, and so is everything while no sector has an owner.
//! A SIGN BESIDE A HIGHWAY COUNTS NOWHERE HERE. Each PC's X4 puts these up for its own player (`road_signs`), without a key, and a radar
//! takes in every object. MEASURED (row 463, vm2-day0595w4-2 and vm2-day02993b-1): behind the opening of e3a, where player 1 had just
//! come in and two signs been put up, `sown_io_nameless` was above 0 on that PC alone and the sums unlike for 250 steps. That it was
//! these signs is INFERENCE. X4's route calculator goes round them, and a game parted by that (row 550, `way_around`). No script of
//! X4 asks for a class a sign has (READING, all 48 places that ask). So they stand at the end of a list and are in none of the
//! numbers; `sown_hn_signs` (`PERF_NEXT`) counts them, each PC's own.
//! Not covered: a mine takes the nearest of the contacts and a missile goes by where they are, not by their place in the list (READING).
//!
//! In `PERF_NEWEST`, of radars in sectors every PC works out: `sown_io_lists`, how many lists scripts got, and `sown_io_sum`, made of
//! whom they name: the same on every PC. THE CASE HAS COME UP when `sown_io_first` is another one on two PCs: it is made of whom
//! X4 had first in these lists; `sown_io_was` is made of all in X4's order. `sown_io_nameless`: contacts without such a key. Each PC's own:
//! `sown_io_own`, lists of radars in sectors one PC works out; `sown_io_us`, the longest all this took in one step, in microseconds
//! (red over 15,000); and what is left in X4's order, both to be 0: `sown_io_over`, lists longer than `MOST`, and `sown_io_aside`, lists
//! asked for on another thread than the frame's.
use core::cmp::Reverse;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Cell, Row, gate, lockstep, os, registry};

use super::events::count;
use super::{Decides, attention, decides, leave, local, seen_lists};
use crate::determinism::creation::runtime_ids::routes_resolve;
use crate::perf::step_breakdown::{qpc_freq, qpc_to_us};

/// Contacts of one list, at most.
const MOST: usize = 1 << 12;
/// The bytes of one in X4's list.
const THING: usize = size_of::<usize>();

/// One contact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Contact {
    /// The key all PCs know it by; 0: it has none.
    pub(super) key: u64,
    /// Its place in X4's list.
    pub(super) at: usize,
    /// The thing itself, as X4 lists it.
    pub(super) thing: usize,
}

impl Contact {
    /// None.
    const NONE: Self = Self { key: 0, at: 0, thing: 0 };
}

/// The contacts of the list a script gets now.
static ROOM: Cell<[Contact; MOST]> = Cell::new([Contact::NONE; MOST]);

/// Lists of radars in sectors every PC works out,
static LISTS: AtomicU64 = AtomicU64::new(0);
/// one number made of whom they name, as the scripts get them,
static SUM: AtomicU64 = AtomicU64::new(0);
/// one made of the same as X4 had them,
static WAS: AtomicU64 = AtomicU64::new(0);
/// one made of X4's first of each,
static FIRST: AtomicU64 = AtomicU64::new(0);
/// and how many contacts had no key.
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// Lists of radars in sectors one PC works out,
static OWN: AtomicU64 = AtomicU64::new(0);
/// lists there was no room for,
static OVER: AtomicU64 = AtomicU64::new(0);
/// and lists of another thread.
static ASIDE: AtomicU64 = AtomicU64::new(0);
/// The step it was last done in, and how long it took in that one so far, by the computer's counter;
static TAKES: Cell<(u64, i64)> = Cell::new((0, 0));
/// the longest one step took, in microseconds.
static LONGEST_US: AtomicU64 = AtomicU64::new(0);

/// Things X4 put up for one player's eyes alone, as the signs beside a highway (`road_signs`), in the lists of contacts.
static SIGNS: AtomicU64 = AtomicU64::new(0);

/// Those of `all` that are such things (`is_sign`, by a contact's thing) go to the end, the others keep their order. How many others
/// there are.
pub(super) fn signs_last(all: &mut [Contact], is_sign: impl Fn(usize) -> bool) -> usize {
    let mut others = 0;
    for at in 0..all.len() {
        if all[at].key != 0 || !is_sign(all[at].thing) {
            all.swap(others, at);
            others += 1;
        }
    }
    SIGNS.fetch_add((all.len() - others) as u64, Relaxed);
    others
}

/// How many there were.
pub(super) fn signs() -> u64 {
    SIGNS.load(Relaxed)
}

/// `all` by their keys, the highest first; those without one behind them, as they stood.
pub(super) fn line_up(all: &mut [Contact]) {
    all.sort_unstable_by_key(|own| (Reverse(own.key), own.at));
}

/// One number made of the keys of `all` in their order.
pub(super) fn number_of(all: &[Contact]) -> u64 {
    all.iter().fold(all.len() as u64, |sum, own| lockstep::mix(sum ^ own.key))
}

/// The list `out` for a script holds whom the radar of the ship `runtime` sees, as X4 has them: they are put in order.
pub(super) fn put(runtime: u64, out: Address) {
    if !super::may_decide() {
        return;
    }
    if !gate::on_frame_thread() {
        count(&ASIDE);
        return;
    }
    let from = os::performance_counter();
    put_now(runtime, out);
    let (tick, took) = (gate::tick(), os::performance_counter() - from);
    let took = so_far(TAKES.get(), tick, took);
    TAKES.set((tick, took));
    LONGEST_US.fetch_max(qpc_to_us(took as u64, qpc_freq()), Relaxed);
}

/// How long the step `tick` took so far, when `took` more was spent in it: `last` is the step of before and its time.
pub(super) fn so_far(last: (u64, i64), tick: u64, took: i64) -> i64 {
    if last.0 == tick { last.1 + took } else { took }
}

/// See `put`.
fn put_now(runtime: u64, out: Address) {
    let [from, to] = out.load_plain::<[usize; 2]>();
    let many = to.wrapping_sub(from) / THING;
    if many > MOST {
        count(&OVER);
        return;
    }
    let place = |at: usize| Address::new(from + at * THING);
    ROOM.with_mut(|room| {
        let all = &mut room[..many];
        for (at, own) in all.iter_mut().enumerate() {
            let thing = place(at).load_plain::<usize>();
            let key = leave::key_by_all(attention::runtime_of(Address::new(thing)));
            *own = Contact { key: key.unwrap_or(0), at, thing };
        }
        let runtime_at = |thing: usize| attention::runtime_of(Address::new(thing));
        let others = signs_last(all, |thing| routes_resolve::was_for_looks(runtime_at(thing)));
        let seen = &mut all[..others];
        let was = (number_of(seen), seen.first().map_or(0, |own| own.key));
        line_up(seen);
        note(runtime, was, seen);
        all.iter().enumerate().for_each(|(at, own)| place(at).store_plain::<usize>(own.thing));
    });
}

/// The radar of the ship `runtime` sees `all`; `was`: the number of X4's order, and the key of its first.
fn note(runtime: u64, was: (u64, u64), all: &[Contact]) {
    let ship = registry::find(runtime).map(Address::of);
    let is_all = ship.is_some_and(|own| decides(local::sector_key(own.value())) == Decides::Everyone);
    if !is_all {
        count(&OWN);
        return;
    }
    count(&LISTS);
    let whose = leave::key_by_all(runtime).unwrap_or(0);
    let add = |to: &AtomicU64, what: u64| {
        to.fetch_add(lockstep::mix(lockstep::mix(gate::tick() ^ whose) ^ what), Relaxed);
    };
    add(&SUM, number_of(all));
    add(&WAS, was.0);
    add(&FIRST, was.1);
    NAMELESS.fetch_add(all.iter().filter(|own| own.key == 0).count() as u64, Relaxed);
    seen_lists::tell(seen_lists::SCRIPT, whose, seen_lists::sums(all.iter().map(|own| own.key)));
}

/// Another session begins.
pub(super) fn forget() {
    let all = [&LISTS, &SUM, &WAS, &FIRST, &NAMELESS, &OWN, &OVER, &ASIDE, &LONGEST_US, &SIGNS];
    all.into_iter().for_each(|own| own.store(0, Relaxed));
    TAKES.set((0, 0));
}

/// The part of the `PERF_NEWEST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_io_lists", LISTS.load(Relaxed)).hex64("sown_io_sum", SUM.load(Relaxed));
    row.hex64("sown_io_first", FIRST.load(Relaxed)).hex64("sown_io_was", WAS.load(Relaxed));
    row.u64("sown_io_nameless", NAMELESS.load(Relaxed)).u64("sown_io_own", OWN.load(Relaxed));
    row.u64("sown_io_over", OVER.load(Relaxed)).u64("sown_io_aside", ASIDE.load(Relaxed));
    row.u64("sown_io_us", LONGEST_US.load(Relaxed));
}
