//! WHAT A SHIP IS TO DO, ON THE MAPS OF THE OTHERS. In a sector with an owner a ship's pilot works on that PC alone: there
//! its orders begin and end, and there it gives itself new ones. The others got the orders with the hand-over and heard no
//! more of them until the next one: a player who looks at a ship of the company in a friend's sector saw a list that was
//! minutes old. MEASURED (test-boxes-0519, 1,294 to 4,541): player 1's PC had a frigate at work on an order to collect a
//! box, player 2's PC had none for it.
//!
//! So the owner looks at the queue of each ship that belongs to a player every `EVERY` steps, and when it is another than it
//! told last, it tells it (`orders::shown`), a few ships a step. In the record's step every other PC takes away the orders
//! its copy of the ship has and makes the owner's (`orders::show`), with the state each has there, one that has begun, too.
//! They are X4's own orders, so every menu shows them as ever; no pilot's script runs on them, for a copy's scripts stand
//! still. Neither the pilot nor the way of the ship is touched. An order that only the owner knows gets a number of this
//! PC's own, and its name is noted (`order_names`): a click finds it by that on every PC. What a player ordered behind the
//! step a list was written in is not in it: such a ship is left as it is, and its owner tells it once more (as in `saves`).
//!
//! HOW LATE A MAP IS: `sown_ol_age` is the longest time, in steps, from the last look at which the others had what the owner
//! has to the step in which they got it anew: a change came at most that long before. `sown_ol_late`: the part of it from
//! the owner's word to that step. X4 counts some 25 steps a second. `sown_ol_done`, `_age`, `_late` and `_sum` are the same
//! on every PC. Each PC's own: `sown_ol_told`, lists it told, `_put`, lists it put in, `_newer`, `_stale`, `_absent`, those
//! it left alone, for a player ordered something since, the ship has left that owner's sectors, or it is not here;
//! `_unsent`, records that did not go and are tried again; `_put_us` and `_look_us`, the longest time that one record and
//! one step's looks took. The goal is 0 for `_full`, ships with more orders than a list has room for, and `_lost`, records
//! that are none.
//! Not covered: a ship a player flies himself: X4 shows no orders to change there. What an order names that only the owner
//! has is left at X4's first value. An order about a deal the others have not heard of yet comes with the next list. An
//! order a player gave that ends by itself within `EVERY` steps, while a list is on its way: the others see it until the
//! queue changes again.
//! A PLAYER'S OWN SHIP THAT ITS CREW FLIES IS TOLD, TOO, while its player walks about in it or is somewhere else. It was left out: who flies was
//! asked by `level::pilot_of`, and that names the player whose ship it is, in the chair or not (row 627, where the same question was wrong). So
//! the others saw the orders of the last hand-over on the map (READING, no game has shown it). Now it is asked of what steers the ship
//! (`hand_models::flown`). `sown_ol_crew`, the owner's own: lists of such ships that were told, above 0 THE CASE CAME AND THIS STANDS.
//! `X4MP_CREW_ORDERS=0`, the same on every PC: they are left out, as before.
//! Beside it: while X4's docking computer flies, a player in the chair has no controls either, and for that time their ship is told as its
//! crew's: a copy's list becomes the owner's, and nothing else (READING, share-audit).
//! WHAT IT COSTS (`sown_ol_asked`, the ships that were looked up so far, each PC's own). Most ships belong to no player, and to
//! find that out X4 is asked for each and its owner is read, two places in memory that are far away. MEASURED (line-late-0526,
//! the call stacks of 60 s): with all ships of all PCs looked at like that this was a third of the time of all that `turns::go`
//! does behind a step (125 of 384 samples), and near 1 ms in each. So only those in this PC's own sectors are looked up, and one
//! that is no player's only every `ROUNDS`th time. A ship may become a player's: X4's scripts and cues do that with one action
//! (`doings`), and when it runs all are looked up in the `EVERY` steps from then on (`sown_ol_anew`: how often, each PC's own),
//! so its orders are told as soon as ever. Not covered: X4 gives a ship to somebody without that action. Then the others see its
//! orders up to `EVERY` times `ROUNDS` steps later, four seconds.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::c::Opaque;
use x4::{Address, Cell, Row, gate, lockstep, os};

use super::events::count;
use super::hand_models::{Flies, flown};
use super::orders;
use super::records::{self, Numbers};
use super::values::{self, Reader};
use super::{
    Decides, PLAN, built, decides, failed, hushed, leave, level, local, owner_now, pieces, pilot, told,
    travel, turns,
};
use crate::determinism::attention::view_points;
use crate::players::factions::faction_present;

/// The switch of what a player's own ship does while its crew flies it.
const CREW_SWITCH: &CStr = c"X4MP_CREW_ORDERS";
/// See `CREW_SWITCH`.
static BY_CREW: AtomicBool = AtomicBool::new(true);
/// Lists of such ships that this PC told.
static CREW: AtomicU64 = AtomicU64::new(0);
/// Each ship is looked at every so many steps: half a second.
pub(super) const EVERY: u64 = 12;
/// One that is no player's only every so many times.
pub(super) const ROUNDS: u64 = 8;
/// Lists told in one step at most.
const EACH: usize = 6;
/// Words of them at most.
const ROOM: usize = 1 << 14;
/// Words before a ship's own: its key, the step up to which the others had what its owner has, which orders of its have failed
/// (`failed::held`), and how many words follow.
const HEAD: usize = 7;
/// Ships of players in this PC's sectors at most.
const SHIPS: usize = 4096;
/// Places a ship can have among them.
const PROBES: usize = 16;
/// So many records stay free for others.
const SPARE: usize = 256;

/// A ship of this PC's sectors as it was told.
pub(super) struct Known {
    /// Its runtime ID, 0: the place is free.
    runtime: Cell<u64>,
    /// Its queue then at a glance (`orders::glance`); 0: it is to be told again.
    glance: Cell<u64>,
    /// The words that were told.
    words: Cell<u64>,
    /// The step up to which the others had what this PC has.
    same: Cell<u64>,
    /// The last step it was looked at in.
    seen: Cell<u64>,
}

/// They.
pub(super) struct Told<const N: usize>([Known; N]);

impl<const N: usize> Told<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self(
            [const {
                Known {
                    runtime: Cell::new(0),
                    glance: Cell::new(0),
                    words: Cell::new(0),
                    same: Cell::new(0),
                    seen: Cell::new(0),
                }
            }; N],
        )
    }

    /// The ship `runtime`, looked at in step `tick`: one that was not looked at the last time has been elsewhere, and begins
    /// anew. None: no room.
    pub(super) fn of(&self, runtime: u64, tick: u64) -> Option<&Known> {
        let first = lockstep::mix(runtime) as usize;
        let places = || (0..PROBES).map(|i| &self.0[first.wrapping_add(i) % N]);
        let is_past = |own: &&Known| own.runtime.get() == 0 || own.seen.get() + EVERY < tick;
        let own = places().find(|own| own.runtime.get() == runtime).or_else(|| places().find(is_past))?;
        if own.runtime.get() != runtime || own.seen.get() + EVERY < tick {
            own.runtime.set(runtime);
            own.glance.set(0);
            own.words.set(0);
            own.same.set(tick);
        }
        own.seen.set(tick);
        Some(own)
    }

    /// Nothing was told.
    fn forget(&self) {
        self.0.iter().for_each(|own| own.runtime.set(0));
    }
}

impl Known {
    /// In step `tick` its queue looks like `glance`: the others have it as it is.
    pub(super) fn is_told(&self, glance: u64, tick: u64) -> bool {
        let is_told = self.glance.get() == glance && glance != 0;
        if is_told {
            self.same.set(tick);
        }
        is_told
    }

    /// The list with the sum `words` stands for `glance`: it is the one the others have. False: it is to be told.
    pub(super) fn is_as_told(&self, [glance, words]: [u64; 2], tick: u64) -> bool {
        self.words.get() == words && words != 0 && {
            self.glance.set(glance);
            self.is_told(glance, tick)
        }
    }

    /// The list with the sum `words` went out behind step `tick`.
    pub(super) fn went(&self, [glance, words]: [u64; 2], tick: u64) {
        self.glance.set(glance);
        self.words.set(words);
        self.same.set(tick);
    }

    /// The others have left the ship as it was, and had it right last in step `same`.
    pub(super) fn again(&self, same: u64) {
        self.glance.set(0);
        self.words.set(0);
        self.same.set(self.same.get().min(same));
    }

    /// See `same`.
    pub(super) fn same(&self) -> u64 {
        self.same.get()
    }
}

/// This PC's.
static TOLD: Told<SHIPS> = Told::new();
/// The words of the record that is written.
static WORDS: [Cell<u32>; ROOM] = [const { Cell::new(0) }; ROOM];

/// See above: `sown_ol_told`,
static LISTS: AtomicU64 = AtomicU64::new(0);
/// `sown_ol_unsent`,
static UNSENT: AtomicU64 = AtomicU64::new(0);
/// `sown_ol_full`,
static FULL: AtomicU64 = AtomicU64::new(0);
/// `sown_ol_done`,
static DONE: AtomicU64 = AtomicU64::new(0);
/// `sown_ol_sum`,
static SUM: AtomicU64 = AtomicU64::new(0);
/// `sown_ol_late`,
static LATE: AtomicU64 = AtomicU64::new(0);
/// `sown_ol_age`,
static AGE: AtomicU64 = AtomicU64::new(0);
/// `sown_ol_put`,
static PUT: AtomicU64 = AtomicU64::new(0);
/// `sown_ol_newer`,
static NEWER: AtomicU64 = AtomicU64::new(0);
/// `sown_ol_stale`,
static STALE: AtomicU64 = AtomicU64::new(0);
/// `sown_ol_absent`,
static ABSENT: AtomicU64 = AtomicU64::new(0);
/// `sown_ol_lost`
static LOST: AtomicU64 = AtomicU64::new(0);
/// `sown_ol_put_us`
static PUT_US: AtomicU64 = AtomicU64::new(0);
/// `sown_ol_look_us`
static LOOK_US: AtomicU64 = AtomicU64::new(0);
/// `sown_ol_asked`
static ASKED: AtomicU64 = AtomicU64::new(0);
/// and `sown_ol_anew`.
static ANEW: AtomicU64 = AtomicU64::new(0);
/// All ships are looked up before this step.
static ALL_UNTIL: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    TOLD.forget();
    [
        &LISTS, &UNSENT, &FULL, &DONE, &SUM, &LATE, &AGE, &PUT, &NEWER, &STALE, &ABSENT, &LOST, &PUT_US,
        &LOOK_US, &ASKED, &ANEW, &ALL_UNTIL, &CREW,
    ]
    .into_iter()
    .for_each(|own| own.store(0, Relaxed));
    BY_CREW.store(turns::number(CREW_SWITCH) != Some(0), Relaxed);
}

/// `ship` belongs to a player.
fn is_a_players(ship: &Address) -> bool {
    faction_present::is_a_players(Opaque::of_value(ship.value()))
}

/// The orders of a ship that is flown so are told: no player flies it. `slot`: whose ship it is, 0: nobody's. `by_crew`: one of a
/// player's that its crew flies is told as well.
pub(super) fn is_told(flies: Flies, slot: u32, by_crew: bool) -> bool {
    slot == 0 || by_crew && flies == Flies::Crew
}

/// See `is_told`: of the live `ship`.
fn is_no_players(ship: Address) -> bool {
    is_told(flown(ship), level::pilot_of(ship), BY_CREW.load(Relaxed))
}

/// Its pilot flies `ship`, no player.
fn has_its_pilot(ship: &Address) -> bool {
    is_no_players(*ship) && pilot::of(*ship).is_some()
}

/// Every PC after each step.
pub(super) fn look() {
    if PLAN.rule().is_none() || !travel::others_are_there() {
        return;
    }
    let from = os::performance_counter();
    tell(gate::tick());
    LOOK_US.fetch_max(pieces::us_since(from), Relaxed);
}

/// Something gets another owner in this step: a ship that was no player's may be one now.
pub(super) fn owner_changes() {
    count(&ANEW);
    ALL_UNTIL.store(all_until(gate::tick()), Relaxed);
}

/// All ships are looked up before this step when an owner changes in step `tick`, or by a record between it and the next: then the
/// look of `tick` itself is over, and the ships it had are looked up once more at the end.
pub(super) const fn all_until(tick: u64) -> u64 {
    tick + EVERY + 1
}

/// One ship in how many of those that are no player's is looked up in step `tick`, when all are before step `all_until`.
pub(super) const fn rounds(tick: u64, all_until: u64) -> u64 {
    if tick < all_until { 1 } else { ROUNDS }
}

/// Tell the queues of some ships of this PC's own sectors that are others than told.
fn tell(tick: u64) {
    let mut gone_out = [([0; 2], None::<&Known>); EACH];
    let (mut many, mut used, mut first, mut crews) = (0, 0, 0, 0);
    let has_way = records::free() > SPARE && pieces::small_ones_have_way();
    let is_own = |sector: u64| decides(sector) == Decides::Here;
    let round = [tick / EVERY, rounds(tick, ALL_UNTIL.load(Relaxed))];
    for (at, runtime) in told::part_of([tick % EVERY, EVERY], round, is_own) {
        count(&ASKED);
        let ship = told::ship_of(runtime).filter(is_a_players);
        told::passes(at, ship.is_none());
        let Some(ship) = ship.filter(has_its_pilot) else { continue };
        if decides(local::sector_key(ship.value())) != Decides::Here {
            continue;
        }
        let held = failed::held(ship);
        let glance = lockstep::mix(orders::glance(ship) ^ lockstep::mix(held));
        let Some(known) = TOLD.of(runtime, tick) else {
            count(&FULL);
            continue;
        };
        if known.is_told(glance, tick) || !has_way || many == EACH {
            continue; // or at its next look
        }
        let Some(key) = leave::key_with_drones(runtime) else { continue };
        let Some(words) = orders::shown(ship) else {
            count(&FULL);
            continue;
        };
        let sums = [glance, values::sum(words) ^ lockstep::mix(held)];
        if known.is_as_told(sums, tick) {
            continue;
        }
        let Some(room) = WORDS.get(used..used + HEAD + words.len()) else {
            FULL.fetch_add((many == 0).into(), Relaxed);
            break;
        };
        let same = known.same();
        let [key_low, same_low, held_low] = [key, same, held].map(|long| [long as u32, (long >> 32) as u32]);
        let head = [key_low, same_low, held_low].into_iter().flatten().chain([words.len() as u32]);
        room.iter().zip(head.chain(words.iter().map(Cell::get))).for_each(|(to, word)| to.set(word));
        if many == 0 {
            first = key;
        }
        used += room.len();
        crews += u64::from(level::pilot_of(ship) != 0);
        gone_out[many] = (sums, Some(known));
        many += 1;
    }
    if many == 0 {
        return;
    }
    let sent = pieces::post(records::LISTS, tick, [first, many as u64], |room| {
        let room = room.get_mut(..used * size_of::<u32>())?;
        for (to, word) in room.chunks_exact_mut(size_of::<u32>()).zip(&WORDS) {
            to.copy_from_slice(&word.get().to_le_bytes());
        }
        Some(used * size_of::<u32>())
    });
    if sent.is_none() {
        return count(&UNSENT);
    }
    LISTS.fetch_add(many as u64, Relaxed);
    CREW.fetch_add(crews, Relaxed);
    for (sums, own) in gone_out[..many].iter().filter_map(|&(sums, own)| Some((sums, own?))) {
        own.went(sums, tick);
    }
}

/// The next ship in `from`: its key, the step up to which the others had what its owner has, which orders have failed, and its
/// words.
pub(super) fn next<'a>(from: &mut Reader<'a>) -> Option<([u64; 3], &'a [u8])> {
    let numbers = [from.long()?, from.long()?, from.long()?];
    let words = from.word()? as usize;
    Some((numbers, from.bytes(words * size_of::<u32>())?))
}

/// Every PC in the record's step.
pub(super) fn go(slot: u32, _: u8, numbers: &Numbers) {
    let Some(bytes) = pieces::fetch(slot, numbers) else {
        return count(&LOST);
    };
    let (tick, written) = (gate::tick(), numbers[pieces::WRITTEN_AT]);
    count(&DONE);
    LATE.fetch_max(tick.saturating_sub(written), Relaxed);
    SUM.store(built::more(SUM.load(Relaxed), slot.into(), written, pieces::digest(bytes)), Relaxed);
    let is_own = slot == view_points::local_slot_now();
    let from = os::performance_counter();
    let mut words = Reader(bytes);
    for _ in 0..numbers[pieces::MORE] {
        let Some(([key, same, held], list)) = next(&mut words) else {
            return count(&LOST);
        };
        AGE.fetch_max(tick.saturating_sub(same), Relaxed);
        if is_own {
            look_back(key, [written, same], tick);
        } else {
            put(slot, [key, written, held], list);
        }
    }
    if !is_own {
        PUT_US.fetch_max(pieces::us_since(from), Relaxed);
    }
}

/// The owner in its record's step: the others have left the ship `key` as it was when it got an order behind step `written`.
fn look_back(key: u64, [written, same]: [u64; 2], tick: u64) {
    let Some(ship) = leave::here(key).filter(|&ship| orders::is_ordered_since(ship, key, written)) else {
        return;
    };
    if let Some(known) = TOLD.of(told::runtime_of(ship), tick) {
        known.again(same);
    }
}

/// Another PC than the owner: its copy of the ship `key` gets the orders in `list`, as they were behind step `written`, and keeps
/// of those that failed the ones in `held`.
fn put(slot: u32, [key, written, held]: [u64; 3], list: &[u8]) {
    let Some(ship) = leave::here(key).filter(|&ship| pilot::is_ship(ship)) else {
        return count(&ABSENT);
    };
    if owner_now(local::sector_key(ship.value())) != slot || !is_no_players(ship) {
        return count(&STALE);
    }
    if orders::is_ordered_since(ship, key, written) {
        return count(&NEWER);
    }
    let mut is_put = false;
    local::by_some(|| {
        leave::as_owner(false, || {
            is_put = failed::kept(ship, held, || orders::show(ship, list));
            // Nobody hears that the old ones were called off, nor that the new ones may begin.
            hushed::orders(ship);
        });
    });
    count(if is_put { &PUT } else { &LOST });
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_ol_asked", ASKED.load(Relaxed));
    row.u64("sown_ol_anew", ANEW.load(Relaxed));
    row.u64("sown_ol_crew", CREW.load(Relaxed));
}

/// The part of the `PERF_FRESH` row.
pub(super) fn player_fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_ol_told", &LISTS),
        ("sown_ol_done", &DONE),
        ("sown_ol_age", &AGE),
        ("sown_ol_late", &LATE),
        ("sown_ol_put", &PUT),
        ("sown_ol_newer", &NEWER),
        ("sown_ol_stale", &STALE),
        ("sown_ol_absent", &ABSENT),
        ("sown_ol_unsent", &UNSENT),
        ("sown_ol_full", &FULL),
        ("sown_ol_lost", &LOST),
        ("sown_ol_put_us", &PUT_US),
        ("sown_ol_look_us", &LOOK_US),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex64("sown_ol_sum", SUM.load(Relaxed));
}
