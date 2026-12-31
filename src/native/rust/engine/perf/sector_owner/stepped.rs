//! WHAT THE CONTROLLER OF A PLAYER'S SHIP DOES BEHIND A CROSSING, A PUT OR AN OPENING, for the log of a test (check=true).
//! Nothing is done about it.
//! MEASURED (near11-meet-2, 0511) why: the ship of player 2 crossed in 2,154 and had the same motion solver on both PCs then. 34
//! steps later it had another one, with everything else the same, and kept it for good; player 1's had not, and in hl11-near none
//! ever had. The rows say that the solver (100 KB) is otherwise and not in what, and `after` leaves a place out that has an owner.
//! So that controller is read again and again for `READ_AFTER` steps, on every PC in the same steps, where all PCs work the
//! ship out: in a place that is nobody's, or one that flies before it opens (`flies`). It begins at a crossing, at a put, and in
//! the step from which on all PCs work the place out in which the ship is (`watch`): in near11-shapes the first look at a
//! player's ship that never crossed found its solver otherwise. MEASURED since (0509 to 0511): in all three games in which such
//! a solver ran behind a meeting (its number moved from look to look) it was otherwise in every look, 15 of 15, in near11-meet-2
//! with the ship at the same place; the ones of hl11-near stood still. Five lines a reading:
//! - `|`, the key, the steps since, and one number for the whole solver as a record has it (`Doors`); then a byte for
//!   each of its parts (`PARTS`): the first 16 words and those around the time it has flown to have one each, for its clock is
//!   there, all others go by many.
//! - `[` and `]`, the key, the steps since, the same number, and the same words once more in 64 and in 61 heaps (`heaps`): word n is
//!   in the heap n modulo that. So a word that is otherwise has three bytes that say so, and no other word has the same three:
//!   when few are, a reader has their places, though 100 KB went into four lines (rigs/share-rig/stepped.py does it).
//! - `/`, the key, the steps since, and one number for the rest of this line: the time of the controller's last update, its words
//!   by groups (`level`), the regions of the player's store that the simulation has (two numbers, a byte a region, in the table's
//!   order: the highway's flags, the coefficients the solver's clock copies), the zone that store has and the zone the
//!   ship is in, by their keys (X4 leaves the update out while the two are not one, READING, 0xd95180, and never makes up for the
//!   time), a word of the ship's flight values that the clock copies, from both buffers, and the solver's clock itself.
//! - `<`, the key, the steps since, a number for the line, and WHAT THE SHIP IS FLOWN AGAINST: X4 flies a player's ship that is
//!   within 10 m of a large object in that object's frame (READING, 0xd9a410 picks it anew in each step, 0xd9b3a0 turns the
//!   controller's place, axes and speed over). First that object's key, 0: none, 1: it has none; then the ship's place and
//!   its three axes as the controller has them, bit by bit, two numbers in one; then one number for the frame it took of the object.
//!   The same line with 0 steps says that this object is another one than before, on this PC, in a place with an owner too.
//!   MEASURED (test-pad-0512, test-scenes-0512, near12-meet) why: player 1's ship at a gate pointed 1.3e-7 to one side on their
//!   own PC and 2.1e-7 to the other side on the other one, behind a put and without one, and stayed so until it was through. Each
//!   way into such a frame and out of it rounds the axes once more.
//! The first step in which one of them is otherwise on two PCs says when, and the byte says what.
//! - `+`, the key and 0 steps: THE SHIP IS IN ANOTHER ZONE than after the step before, on this PC, in a place with an owner too.
//!   Then the last change of its space X4 had for it (`word`), and the words of the line `/`.
//!   MEASURED (docks15-land1) why: player 2's ship came into a sector that was handed over and flew. From the second step on it
//!   was in another zone there on its own PC than on the owner's, for five steps. X4 leaves the solver's update out when the
//!   zone changes, so its clock was seven steps apart for good, the ship otherwise in every look, and the place opened loud.
//! - `;`, the key and 1 step: THE FIRST FIFTEEN WORDS of the controller (`first`), which are one byte of the line `/`.
//!   MEASURED (0514, 0515) why: behind every crossing something among them is otherwise on the two PCs for both players' ships,
//!   in games that stay in step for 33,000 steps, too, and nothing says what.
//! - `)`, the key and 0 to 3: EVERY WORD of the controller, a byte each, then those of the frame it took last (`each_word`): right
//!   before a player who waited for a sector is let in there (0 and 1), and right behind it (2 and 3).
//!   MEASURED (0514 to 0518, two machines) why: of 7 players let in while they were flown against a large object, 2 had nearly all
//!   groups of the line `+` otherwise on the two PCs (test-meets-0518, 2,049; docks17-own1, 1,965), of 34 others none had. In the
//!   first the frame was the same on both, and no line says which words they are, or whether they were otherwise before.
//! `sown_sg_read` counts the readings, the same on every PC as long as all have the same places; `sown_sg_against` how often a
//! player's ship was flown against another object than before, which is each PC's own number.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{component, zone};
use x4::{Address, Cell, Row, gate, lockstep};

use super::asks::{self, NAMED};
use super::{flies, hangs, leave, level, local, owner_now};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};
use crate::players::slots::pilot_slots::{self, Stored};

/// Ships that are followed at one time, at most: a new one takes the place of the oldest.
const KEPT_MAX: usize = 8;
/// So many steps after its crossing or its put a ship is read.
const READ_AFTER: [u64; 14] = [1, 2, 3, 4, 6, 8, 11, 15, 20, 26, 34, 44, 60, 90];
/// The bytes of the solver (session/own_snap/solvers_of.h asks that they are the join's).
const SOLVER_BYTES: usize = 0x18f60;
/// The parts of the solver, eight to a number: from which word on, and how many words each has.
pub(super) const PARTS: [(usize, usize); NAMED] =
    [(0, 1), (8, 1), (16, 6), (64, 1), (72, 528), (4296, 528), (8520, 528), (12736, 6)];
const _: () = {
    let (from, each) = PARTS[NAMED - 1];
    assert!((from + 8 * each) * 8 >= SOLVER_BYTES, "the end of the solver is in no part");
};
/// The heaps of the lines `[` and `]`: no two words of the solver are in the same one of both and in the same part.
pub(super) const HEAPS: [usize; 2] = [64, 61];
/// The solver's clock, in seconds, from the controller on.
const CLOCK: usize = 0x3b0 + 0x40;
/// The controller's two buffers of flight values,
const BUFFERS: usize = 0x30;
/// the bytes of one,
const BUFFER: usize = 0x1a0;
/// and the word that the solver's clock copies.
const COPIED: usize = 0xc8;
/// The controller's own numbers for its ship: its place and its three axes, four numbers a row,
pub(super) const POSE: usize = 0x100;
/// the object they are seen from, null: from the ship's zone,
pub(super) const AGAINST: usize = 0x19390;
/// and where that is and how it moves, as the controller took it, in words.
pub(super) const FRAME: core::ops::Range<usize> = 0x193a0 / 8..0x19400 / 8;
/// Places for a byte of each word of the controller and of that frame.
const EACH: usize = 2 * NAMED * size_of::<u64>();
const _: () = assert!(level::WORDS + FRAME.end - FRAME.start <= EACH);
/// Objects a ship can be in, one in the other, at most.
const DEEP: usize = 32;

/// A ship that is followed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Followed {
    /// Its key, 0: none,
    pub(super) key: u64,
    /// the step in which it was put,
    pub(super) at: u64,
    /// and how often it was read since.
    pub(super) read: usize,
}

impl Followed {
    /// None.
    const NOBODY: Self = Self { key: 0, at: 0, read: 0 };

    /// The step it is to be read in next; None: it is no longer.
    pub(super) fn due(&self) -> Option<u64> {
        READ_AFTER.get(self.read).filter(|_| self.key != 0).map(|after| self.at + after)
    }
}

/// What only C has (session/own_snap/solvers_of.h own_snap_stepped_doors).
#[repr(C)]
#[derive(Clone, Copy)]
struct Doors {
    /// The own solver of the PlayerController here as a record of the join has it: pointers into itself and the image are
    /// offsets, addresses are all one word, and what each PC has its own is left out. Good until the next record; null: it can
    /// not be read.
    solver: extern "C" fn(*const u8) -> *const u8,
}

/// See `Doors`; None: no solver is read.
static DOORS: Cell<Option<Doors>> = Cell::new(None);
/// They.
static KEPT: [Cell<Followed>; KEPT_MAX] = [const { Cell::new(Followed::NOBODY) }; KEPT_MAX];
/// The ship of each player, by its key, while all PCs work it out; 0: they do not.
static ALIKE: [AtomicU64; PLAYERS_MAX] = [const { AtomicU64::new(0) }; PLAYERS_MAX];
/// What the ship of each player was flown against after the last step, by its key.
static FLOWN_AGAINST: [AtomicU64; PLAYERS_MAX] = [const { AtomicU64::new(0) }; PLAYERS_MAX];
/// How often that was another object than before: each PC's own number.
static TURNS: AtomicU64 = AtomicU64::new(0);
/// The zone the ship of each player was in after the last step, by its key,
static ZONES: [AtomicU64; PLAYERS_MAX] = [const { AtomicU64::new(0) }; PLAYERS_MAX];
/// and the last change of its space X4 had for it, as `word` makes it.
static WARPED: [AtomicU64; PLAYERS_MAX] = [const { AtomicU64::new(0) }; PLAYERS_MAX];
/// How many there were.
static COUNT: AtomicUsize = AtomicUsize::new(0);
/// Readings.
static READ: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    KEPT.iter().for_each(|own| own.set(Followed::NOBODY));
    ALIKE.iter().chain(&FLOWN_AGAINST).chain(&ZONES).chain(&WARPED).for_each(|own| own.store(0, Relaxed));
    COUNT.store(0, Relaxed);
    [&READ, &TURNS].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Every PC in the same step: the ship `key`, which a player flies, has crossed, was put once more, or is in a place that opened.
pub(super) fn begins(key: u64) {
    if !asks::wanted() {
        return;
    }
    KEPT.iter().filter(|own| own.get().key == key).for_each(|own| own.set(Followed::NOBODY));
    let place = COUNT.fetch_add(1, Relaxed) % KEPT_MAX;
    KEPT[place].set(Followed { key, at: gate::tick(), read: 0 });
}

/// All PCs work out the sector `sector`.
pub(super) fn is_everybodys(sector: u64) -> bool {
    owner_now(sector) == 0 || flies::is_so(sector)
}

/// Every PC after a step: a player's ship that all work out from this step on is followed, unless it is already.
fn watch() {
    for (slot, was) in (1..).zip(&ALIKE) {
        let ship = view_points::player_ship(slot).map(Address::of);
        let ship = ship.filter(|own| is_everybodys(local::sector_key(own.value())));
        let key = ship.map_or(0, name);
        let is_followed = || KEPT.iter().any(|own| own.get().key == key && own.get().due().is_some());
        if was.swap(key, Relaxed) != key && key > 1 && !is_followed() {
            begins(key);
        }
    }
}

/// What the controller at `hands` flies its ship against: see the file's head, `<`.
fn against(hands: Address) -> [u64; NAMED] {
    let object = hands.offset(AGAINST).load_plain::<Address>();
    let one = |at: usize| u64::from(hands.offset(POSE + at).load_plain::<u32>());
    let two = |low: usize, high: usize| one(low) | one(high) << u32::BITS;
    let frame = || sum(FRAME.map(|word| hands.offset(8 * word).load_plain::<u64>()));
    [
        name(object),
        two(0, 4),
        two(8, 0x10),
        two(0x14, 0x18),
        two(0x20, 0x24),
        two(0x28, 0x30),
        two(0x34, 0x38),
        if object.is_null() { 0 } else { frame() },
    ]
}

/// The line of it, so many `steps` behind what the ship `key` is followed for; 0: the object is another one.
fn tell_against(key: u64, steps: u32, own: [u64; NAMED]) {
    asks::of_words(b'<', key, steps, sum(own.into_iter()), own, NAMED);
}

/// One byte for each of `words`, those behind the last place left out.
pub(super) fn bytes_each(words: impl Iterator<Item = u64>) -> [[u64; NAMED]; 2] {
    let mut all = [0u8; EACH];
    for (to, word) in all.iter_mut().zip(words) {
        *to = lockstep::mix(word) as u8;
    }
    let one = |of: usize| u64::from_le_bytes(core::array::from_fn(|own| all[size_of::<u64>() * of + own]));
    core::array::from_fn(|half| core::array::from_fn(|of| one(NAMED * half + of)))
}

/// The player's ship `key` is let into a sector it waited for, now or `behind` us: the line `)`.
pub(super) fn each_word(key: u64, behind: bool) {
    if !asks::wanted() {
        return;
    }
    let Some(hands) = leave::here(key).and_then(level::hands_of) else { return };
    let frame = || FRAME.map(|word| hands.offset(8 * word).load_plain::<u64>());
    let words = || level::words_of(hands).chain(frame());
    for (half, own) in (0..).zip(bytes_each(words())) {
        asks::of_words(b')', key, 2 * u32::from(behind) + half, sum(words()), own, NAMED);
    }
}

/// Every PC after a step: the players' ships that are flown against another object than after the step before.
fn turns() {
    for (slot, was) in (1..).zip(&FLOWN_AGAINST) {
        let ship = view_points::player_ship(slot).map(Address::of);
        let Some((ship, hands)) = ship.and_then(|own| Some((own, level::hands_of(own)?))) else { continue };
        let own = against(hands);
        if was.swap(own[0], Relaxed) != own[0] {
            TURNS.fetch_add(1, Relaxed);
            tell_against(name(ship), 0, own);
        }
    }
}

/// X4 has a change of its space for `ship`, and `how` says of it what `word` keeps.
pub(super) fn warps(ship: Address, how: impl FnOnce() -> [bool; 5]) {
    if !asks::wanted() {
        return;
    }
    let is_its = |slot: u32| view_points::player_ship(slot).map(Address::of) == Some(ship);
    if let Some((_, own)) = (1..).zip(&WARPED).find(|&(slot, _)| is_its(slot)) {
        own.store(word(gate::tick(), how()), Relaxed);
    }
}

/// A step and what is said of the change X4 had for a ship in it, the first as the lowest bit: the flight asked for it, it may
/// leave the sector, this PC decides for the sector, another one does, and it was not delivered.
pub(super) fn word(tick: u64, how: [bool; 5]) -> u64 {
    how.into_iter().rev().fold(tick, |word, is_so| word << 1 | u64::from(is_so))
}

/// Every PC after a step: the players' ships that are in another zone than after the step before.
fn moves() {
    for ((slot, was), how) in (1..).zip(&ZONES).zip(&WARPED) {
        let ship = view_points::player_ship(slot).map(Address::of);
        let Some((ship, hands)) = ship.and_then(|own| Some((own, level::hands_of(own)?))) else { continue };
        let zone = name(zone_of(ship));
        if !matches!(was.swap(zone, Relaxed), before if before == 0 || before == zone) {
            asks::of_words(b'+', name(ship), 0, how.load(Relaxed), rest(ship, hands), NAMED);
        }
    }
}

/// Every PC after step `tick`.
pub(super) fn go(tick: u64) {
    if !asks::wanted() {
        return;
    }
    turns();
    moves();
    watch();
    for place in &KEPT {
        let own = place.get();
        if own.due().is_some_and(|due| due <= tick) {
            place.set(Followed { read: own.read + 1, ..own });
            read(own.key, (tick - own.at) as u32);
        }
    }
}

/// One byte for each `each` words of `bytes` from the word `from` on, eight of them: the first is the lowest. 0: there are none.
pub(super) fn part(bytes: &[u8], (from, each): (usize, usize)) -> u64 {
    let words = bytes.as_chunks::<8>().0;
    let one = |own: usize| {
        let its = words.iter().skip(from + own * each).take(each);
        its.fold(0, |number, &word| lockstep::mix(number ^ u64::from_le_bytes(word)))
    };
    u64::from_le_bytes(core::array::from_fn(|own| one(own) as u8))
}

/// One byte for each of `count` heaps of the words of `bytes`, at most 64: word n is in the heap n modulo `count`.
pub(super) fn heaps(bytes: &[u8], count: usize) -> [u64; NAMED] {
    let mut all = [0u64; 8 * NAMED];
    for (n, &word) in bytes.as_chunks::<8>().0.iter().enumerate() {
        if let Some(own) = all.get_mut(n % count) {
            *own = lockstep::mix(*own ^ u64::from_le_bytes(word));
        }
    }
    let one = |of: usize| u64::from_le_bytes(core::array::from_fn(|own| all[8 * of + own] as u8));
    core::array::from_fn(one)
}

/// The ship `key` is read, so many `steps` behind its crossing or its put.
fn read(key: u64, steps: u32) {
    let Some(ship) = leave::here(key) else { return };
    if !is_everybodys(local::sector_key(ship.value())) {
        return; // each PC has it elsewhere there
    }
    let Some(hands) = level::hands_of(ship) else { return };
    READ.fetch_add(1, Relaxed);
    let solver = DOORS.get().map(|doors| (doors.solver)(hands.as_c())).filter(|solver| !solver.is_null());
    if let Some(solver) = solver {
        let bytes = x4::c::slice(solver, SOLVER_BYTES);
        let sum = sum(bytes.as_chunks::<8>().0.iter().map(|&word| u64::from_le_bytes(word)));
        asks::of_words(b'|', key, steps, sum, PARTS.map(|own| part(bytes, own)), NAMED);
        for (letter, count) in [b'[', b']'].into_iter().zip(HEAPS) {
            asks::of_words(letter, key, steps, sum, heaps(bytes, count), NAMED);
        }
    }
    let rest = rest(ship, hands);
    asks::of_words(b'/', key, steps, sum(rest.into_iter()), rest, NAMED);
    if steps == 1 {
        asks::of_words(b';', key, steps, 1, first(level::words_of(hands)), NAMED);
    }
    tell_against(key, steps, against(hands));
}

/// The first fifteen of a controller's `words` in eight numbers: the word at 0x58, one number for the eight that say where the
/// ship is and how it lies (0x60 to 0x98), and those at 0xa0 to 0xc8, each for itself.
pub(super) fn first(words: impl Iterator<Item = u64>) -> [u64; NAMED] {
    let mut all = [0, 1, 0, 0, 0, 0, 0, 0];
    for (n, word) in words.take(15).enumerate() {
        match n {
            0 => all[0] = word,
            1..=8 => all[1] = lockstep::mix(all[1] ^ word),
            _ => all[n - 7] = word,
        }
    }
    all
}

/// One number of `words`.
fn sum(words: impl Iterator<Item = u64>) -> u64 {
    words.fold(1, |sum, word| lockstep::mix(sum ^ word))
}

/// The key of the object at `object`; 0: it is none, 1: it has none that all PCs know.
fn name(object: Address) -> u64 {
    if object.is_null() {
        return 0;
    }
    leave::key_by_all(object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()).unwrap_or(1)
}

/// The zone the ship at `ship` is in.
fn zone_of(ship: Address) -> Address {
    zone_around(hangs::parent_of(ship))
}

/// The zone at `at`, or the first one around it; null: there is none.
pub(super) fn zone_around(mut at: Address) -> Address {
    for _ in 0..DEEP {
        let is_zone = || at.component().and_then(|own| own.is_class(zone::CLASS_ZONE as i32)) == Some(true);
        if at.is_null() || is_zone() {
            return at;
        }
        at = hangs::parent_of(at);
    }
    Address::NULL
}

/// The rest of what the controller at `hands` of the ship at `ship` flies by: see the file's head.
fn rest(ship: Address, hands: Address) -> [u64; NAMED] {
    let (_, words) = level::number_of(level::all_words_of(hands));
    let (mut store, mut its_zone, mut count) = ([0u8; 16], Address::NULL, 0);
    pilot_slots::sim_regions(level::pilot_of(ship), |own| match own {
        Stored::Number(number) => {
            let to = &mut store[count.min(15)];
            *to = lockstep::mix(u64::from(*to) ^ number) as u8;
            count += 1;
        }
        Stored::Component(at) => its_zone = at,
    });
    let [low, high] = [0, 8].map(|from| u64::from_le_bytes(core::array::from_fn(|own| store[from + own])));
    let buffers = hands.offset(BUFFERS).load_plain::<Address>();
    let copied = |own: usize| {
        if buffers.is_null() { 0 } else { buffers.offset(own * BUFFER + COPIED).load_plain::<u32>() }
    };
    [
        hands.offset(level::LAST_UPDATE.into()).load_plain::<u64>(),
        words,
        low,
        high,
        name(its_zone),
        name(zone_of(ship)),
        u64::from(copied(0)) | u64::from(copied(1)) << u32::BITS,
        hands.offset(CLOCK).load_plain::<u64>(),
    ]
}

/// The part of the `PERF_HANDS` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_sg_read", READ.load(Relaxed));
    row.u64("sown_sg_against", TURNS.load(Relaxed));
}

/// What C calls (session/own_snap/sums.h).
mod to_c {
    x4::c_api_function! { [] x4sown stepped_by(doors: *const super::Doors) =
    super::DOORS.set(x4::c::slice(doors, 1).first().copied()) }
}
