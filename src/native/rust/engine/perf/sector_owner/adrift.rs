//! WHAT DRIFTS IN A SECTOR THAT FLIES WHILE ALL PCs LOOK WHETHER IT IS EQUAL (`equal`, `flies`): rocks, crates, wreckage.
//! X4 moves such a thing by a formula, from a place, a moment and a speed. The last turn tells these (own_snap/drifts_of.h), and
//! as long as nothing touches the thing it is the same everywhere from then on. When something does, the physics pushes it and
//! X4 begins its formula anew, in each step in which it is pushed (0xbfb00, READING). A sector a player is in goes on between its last
//! turn and its opening, and in this time each PC's physics pushes for itself, from where its own bodies are. The looks compared
//! ships and the guns of stations; of what drifts they saw only that it is there.
//! MEASURED (test-words-rocks33, kit 0533): sector 18653 was told in 2,867 and opened in 2,991. One step later two rocks
//! that lie against each other and turn were otherwise, of 172: one 13 and 22 cm elsewhere by two of its numbers, at -6.738 and
//! at -6.751 m/s. Their two groups of bodies stayed otherwise from the opening to the end of rocks33-meet, 3,004 to 6,004, and
//! were otherwise in rocks31-meet as well.
//! WHAT IS DONE. In a look at a sector that flies the sector itself has a number like a ship, made of all in it that drifts and
//! has a body, for only that can be pushed. Where it is otherwise the owner tells how each of them moves with the ships of the round
//! (`again`), and in the step those are put every PC, his too, lets them move so and puts their bodies where they are then
//! (`put_back`), behind the ships. What the physics kept of their touch is forgotten with the look that follows (`touches`).
//! They move on by the formula from the moment they were told at, so what pushed them in the steps until then is left out,
//! on every PC.
//! IT IS IN EVERY LOOK, for a ship that is otherwise still pushes what is around it otherwise. Until 28 Dec only the first two
//! looks were about it. MEASURED (tbr-stand-0540-a, kit 0540): sector 128ed4 opened behind seven looks. In the first two all that
//! drifts was alike, in the first six one ship was not (12bc9f, each time the same). Behind the opening some fourteen bodies
//! that are in no ship stood otherwise, to the end of the game, and 54 steps later, when that ship set out, its probe hit
//! something else on each PC and it flew otherwise. That it was one of those bodies is INFERENCE.
//! IT HOLDS NO SECTOR FOR LONG: with a ship or a gun that is otherwise it costs no round of its own, and when nothing else is
//! otherwise the sector opens all the same behind `ROUNDS` rounds that put it (`equal`), as one that is alike: so it opened with
//! that until now, and it stays in the step's check. Put is put: behind that step all PCs push the same things in the same way.
//! THE WRECK OF A SHIP IS AMONG THEM. Until 28 Dec it was left out here as a thing that is told as a ship, but to a look at ships
//! a wreck is only there. And a turn, the last one too, tells of what drifts only what has changed at its owner (READING,
//! own_snap_turn_pack): one that was pushed on another PC alone was told by nobody and seen by no look. MEASURED (rocks41-orered,
//! kit 0541, both PCs' saves and the rows): the wreck 1d3bb was pushed on PC 2 in 2,343, while its sector was PC 1's, and lay there
//! 78 m from its old place. The two last turns, 2,606 and 2,673, put it nowhere else, the three looks found all that drifts alike,
//! and in 3,036 the ship 27dd5 rammed it on PC 1 alone and flew otherwise from then on. rocks38-orered (0538) parted in 2,993 at
//! the same wreck, which PC 2 had lost in 2,042. What pushed it there is not known.
//! AND A LOAD ON A TUG'S ROPE that flies by itself, a ship or its wreck. Until 29 Dec a look saw nothing of it. While no player
//! is near X4 has it a rope's length behind its tug, by a formula; from then on it flies, and the rope pulls it. So with one
//! player beside the tug it had flown on that PC for long when the other player came, and began right behind the tug on the
//! other PC. MEASURED (kit 0557b): in s4-0557b-13-walk it lay 686 m behind the tug on one PC and 141 m on the other when the
//! sector opened, in s4-0557b-19-mods it was turned otherwise behind an opening that had put the tug once more, and both games
//! parted by that alone. X4's formula flies what is told on to the step it is put in, on every PC, behind the tug, which is put
//! in that step, too, and with the next step the rope pulls again (session/own_snap/adrift_of.h).
//! THE LOAD ON A PLAYER'S OWN ROPE IS TOLD BY THAT PLAYER'S PC, as their ship is (`again`): they see it, and the sector's owner
//! has it where it lies behind its tug there. So the owner's list leaves it out and he asks for it under a name of its own
//! (`rope_name`), and every PC puts it where the player has it, flown on for the steps between, as the tug is. FOUND BY READING.
//! `sown_rr_ropes`: loads this PC told so, above 0 on the PC of a player who tows something in a sector of another.
//! In a sector that stands nothing moves between the turn and the opening: nothing is done there.
//! BETWEEN THE LAST LOOK AND THE OPENING lie some ten steps more, and what the physics pushes in them no look sees. MEASURED
//! (tow159-0562): the wreck 30ca3 was put with 281 other things behind the look of 98fcb that found it otherwise, the next look
//! found all alike, and the sector opened in 1,226. In 1,229 and in 1,253 the wreck's bodies stood elsewhere on the two PCs,
//! alone of all bodies there, and nothing told of it until the end. That it was pushed in those steps is INFERENCE: nothing in
//! the log has its formula. So every PC keeps what its last look read, and when the sector opens each thing that moves
//! otherwise by then is put back to that (`opens`), as behind a look that had it told: the look has shown that all PCs have
//! the same there. Only what drifts by itself: a load on a rope is pulled in each step. And in the log of a test each drifting
//! thing whose body is posed has a line `Y40` to `Y7f` with 16 bits of its formula, beside `P40` to `P7f` with its place.
//! NOT COVERED: a load that flies on another PC and not on its owner's; that of a tug that comes from a player's sector into one
//! all PCs work out; one that drifts on one PC and is held still or picked up on another, which is counted (`odd`); a missile,
//! which ends with a look (`missiles`); what was pushed on a PC that is not the owner's and has no body when the sector is
//! looked at; what is pushed between the last look and an opening without a proof.
//! A THING THAT IS TOLD AND ODD HERE STAYS SO TO THE OPENING, for no look can mend it, and the log did not say which it is. MEASURED
//! (ten-0585-19-mods, kit 0585): sector 369 opened loud in 11,216 behind seven lists, in each of them one wreck on a rope that was
//! not found so on the other PC, which had 34 bodies that drift where the owner had 36. `sown_rr_odd_last` names the last two:
//! step, key, the thing's level of nearness here (0: it is not here), X4's table of what moves it, what it hangs in, the ship
//! that tows it and that one's level. Nothing hangs on it.
//! IT WAS IN ANOTHER ZONE. A place counts from the zone a thing hangs in, so one that hung in another zone here was left as it
//! was, in every round. In that game the wreck 8003b2ae2038817e was at level 5 of nearness on one PC and at 7 on the other in
//! 11,216, alone of all that is in the sector: the difference of the two `sown_at_opens_sum` has this one answer (MEASURED); that
//! its zone was another one is INFERENCE, for each zone's own level was alike. X4 takes a load on a rope from zone to zone on
//! each PC by itself, and looks at once when its sector is handed over, at a place no turn tells (`zones::drifting`).
//! So what is told goes into the zone its owner has it in first, where it is in the world, and then moves as told: every PC in
//! the same step. `sown_rr_zoned`: things that did, `sown_rr_zoned_loads`: those on a rope, each PC's own; above 0 on one says that
//! the case came up. `sown_rr_ours_went`: the farthest the load on the rope of this PC's own player was put by a list, in
//! millimetres, for that player sees it. `X4MP_LOAD_ZONES=0`: nothing goes into another zone, as before; the same on every PC, for a
//! counter-proof. `X4MP_TEST_LOAD_GAP=1` (test only, on one PC): in the step a sector is handed over each load on a rope in it goes
//! into another zone here, that with the lowest key, where it is in the world. `sown_rr_gap`: how many loads that were.
//!
//! `sown_rr_told`: sectors whose things were told and set, `sown_rr_things`: how many, `sown_rr_sum`: which, when, and how they moved
//! then: the same on every PC, and above 0 they say that this stands. `sown_rr_looks`: numbers made of a sector, the same too. Each
//! PC's own: `sown_rr_taken`, things that moved otherwise here; `sown_rr_bodies`, bodies put back; `sown_rr_odd`, things told that
//! are not here or do not drift, goal 0; `sown_rr_failed`, sectors with more than have room or whose piece is none, must be
//! 0; and `sown_rr_us`, the longest time one took. `sown_rr_late`: put behind look `ROUNDS`, the same on every PC: above 0 says that
//! the later looks are needed. `sown_rr_left`: sectors the owner opened with nothing else otherwise, his own, goal 0.
//! `sown_rr_wrecks`: wrecks of ships among the things told, the same on every PC; `sown_rr_wrecks_else`: those that lay or moved
//! otherwise here, each PC's own, above 0 on one says that the case came up. `sown_rr_loads` and `sown_rr_loads_else`: the same two
//! of loads on a rope. `sown_rr_opens`: openings behind which all was as the last look had it, and `sown_rr_opens_sum`, what that
//! was: the same on every PC, and above 0 they say that this stands; `sown_rr_since`: things that moved otherwise by then, each
//! PC's own: above 0 on one PC alone says that this was needed. `sown_rr_since_most`: the farthest such a thing went back by that,
//! in millimetres, for a player may stand beside it; the log of a test names each with that: `Y4`. `sown_rr_since_age`: the
//! most steps between that look and an opening that put something back, each PC's own: above 20 in the first games, and `KEPT_FOR`
//! goes down to 20 (share-audit). `sown_rr_opens_sum` COUNTS ONLY WHILE `sown_rr_left` IS 0 ON ALL PCs: a sector whose things had
//! their rounds opens as one that is alike and is not, each PC goes back to its own last look, and the sum is unlike from then on.
//! `sown_rr_most`: the most bodies one look found that drift, the same on every PC. There was room for 1,024 until kit 0566, each
//! of a thing's bodies counts, and a look that has no room says nothing at all: MEASURED (hulls46b-0565, both logs): 626 rocks and
//! crates in 4fa79 had two bodies each, both looks before that sector opened failed (`_failed` 2 on both PCs), and it opened
//! without anybody having compared what drifts there.
//! WHAT LIES IN A FIELD IS NOT IN `sown_rr_sum`. Until the opening each PC makes it for its own player's view, so one can have a
//! rock that another lacks. MEASURED (row 593, yardstill-0595w18-on, 7,292): of 407 things told one rock was on PC 2 alone, which
//! put 812 bodies and PC 1 810. The next look found it on one PC, both had it in 7,497, and what drifted was alike behind the
//! opening. But the sum is a chain: it was unlike from that put on, and `sown_rp_sum` with it, and neither said anything any
//! more. So the number of a put leaves out what has its name from its place (`strewn`), whether it is here or not. The looks
//! compare it as before. `sown_rr_field`: such things told that could not be put here, each PC's own, no fault; `sown_rr_odd` and
//! `sown_rr_odd_last` are about all others.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::c::slice_mut;
use x4::data::{component, positional};
use x4::math::sqrtf;
use x4::{Address, Cell, Row, gate, image, lockstep, net, os, registry};

use super::events::count;
use super::lasts::Lasts;
use super::{
    again, asks, attention, bays, equal, forts, hangs, laid_out, leave, local, pieces, poses, put_back, tows,
};
use crate::determinism::attention::view_points;
use crate::determinism::creation::world_created;

/// Words of a thing, and the bytes they are.
const WORDS: usize = 15;
const BYTES: usize = WORDS * size_of::<u64>();
/// How a thing moves, as C has it (session/own_snap/adrift_of.h): its key first.
pub(super) type Adrift = [u64; WORDS];

/// Bodies of things that drift in one sector, at most (`sown_rr_most`).
const MOST: usize = 1 << 12;
/// Rounds in which they may hold a sector alone.
pub(super) const ROUNDS: u32 = 2;
/// The word of a thing with what moves it and, in its upper half, its marks,
const MARKS: usize = 6;
/// The word with the key of what it hangs in, from where its place counts.
pub(super) const IN: usize = 8;
/// and the one of a ship's wreck (OWN_SNAP_DRIFT_SHIP).
const WRECK: u64 = 0x100 << u32::BITS;
/// and the one of a load on a rope (OWN_SNAP_DRIFT_ROPE).
const ROPE: u64 = 0x400 << u32::BITS;
/// The name of a load in the record that asks for it is its key turned over like a station's (`forts`), and otherwise here.
const NAMED: u64 = 1 << 57;
/// What the piece of a sector begins with, "SODRFT01": a ship's begins with its key.
const MAGIC: u64 = 0x3130_5446_5244_4f53;
/// That, and the key of the sector.
const HEAD: usize = 2 * size_of::<u64>();
/// The two bits of a number that say in which part a ship is otherwise: here its place (`own_snap_section_names`).
const PLACE: u32 = 2;

/// What C does for this (session/own_snap/adrift_of.h).
#[derive(Clone, Copy)]
#[repr(C)]
struct Doors {
    /// How the thing with this runtime ID drifts; 0: it does not.
    read: extern "C" fn(u64, *mut Adrift) -> i32,
    /// It drifts so from now on. 1: it did otherwise, 0: it did so, -1: it can not be.
    set: extern "C" fn(*const Adrift) -> i32,
}

/// See `Doors`; None: nothing is looked at.
static DOORS: Cell<Option<Doors>> = Cell::new(None);
/// The things of the sector that is read now, on the frame thread.
static THOSE: [Cell<Adrift>; MOST] = [const { Cell::new([0; WORDS]) }; MOST];

/// Sectors of which the last look is kept at a time,
const SECTORS: usize = 4;
/// and for so many steps: an opening comes some ten behind it.
const KEPT_FOR: u64 = 60;

/// What one look read of a sector: its key, 0: none, the step, and how many things.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Look {
    pub(super) key: u64,
    pub(super) tick: u64,
    pub(super) used: usize,
}

/// No look.
pub(super) const NO_LOOK: Look = Look { key: 0, tick: 0, used: 0 };
/// The last look at each of some sectors,
static LAST: [Cell<Look>; SECTORS] = [const { Cell::new(NO_LOOK) }; SECTORS];
/// and what it read.
static AS_SEEN: [[Cell<Adrift>; MOST]; SECTORS] =
    [const { [const { Cell::new([0; WORDS]) }; MOST] }; SECTORS];

/// See the head.
static TOLD: AtomicU64 = AtomicU64::new(0);
static THINGS: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static LOOKS: AtomicU64 = AtomicU64::new(0);
static TAKEN: AtomicU64 = AtomicU64::new(0);
static BODIES: AtomicU64 = AtomicU64::new(0);
static ODD: AtomicU64 = AtomicU64::new(0);
static FIELD: AtomicU64 = AtomicU64::new(0);
/// The last things told and odd here, see `odd`.
static ODD_LAST: Lasts<7, 2> = Lasts::new();
static FAILED: AtomicU64 = AtomicU64::new(0);
static LATE: AtomicU64 = AtomicU64::new(0);
static LEFT: AtomicU64 = AtomicU64::new(0);
static WRECKS: AtomicU64 = AtomicU64::new(0);
static WRECKS_ELSE: AtomicU64 = AtomicU64::new(0);
static LOADS: AtomicU64 = AtomicU64::new(0);
static LOADS_ELSE: AtomicU64 = AtomicU64::new(0);
static US: AtomicU64 = AtomicU64::new(0);
static OPENS: AtomicU64 = AtomicU64::new(0);
static OPENS_SUM: AtomicU64 = AtomicU64::new(0);
static SINCE: AtomicU64 = AtomicU64::new(0);
static SINCE_MOST: AtomicU64 = AtomicU64::new(0);
static SINCE_AGE: AtomicU64 = AtomicU64::new(0);
static MOST_READ: AtomicU64 = AtomicU64::new(0);
static ZONED: AtomicU64 = AtomicU64::new(0);
static ZONED_LOADS: AtomicU64 = AtomicU64::new(0);
static OURS_WENT: AtomicU64 = AtomicU64::new(0);
static ROPES: AtomicU64 = AtomicU64::new(0);
/// See the head.
const SWITCH: &CStr = c"X4MP_LOAD_ZONES";
/// See `SWITCH`.
static GOES: AtomicBool = AtomicBool::new(true);
/// See the head.
const TEST: &CStr = c"X4MP_TEST_LOAD_GAP";
/// See `TEST`,
static TESTS: AtomicBool = AtomicBool::new(false);
/// and `sown_rr_gap`.
static GAP: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let all = [&TOLD, &THINGS, &SUM, &LOOKS, &TAKEN, &BODIES, &ODD, &FAILED, &LATE, &LEFT, &US];
    let kinds =
        [&WRECKS, &WRECKS_ELSE, &LOADS, &LOADS_ELSE, &OPENS, &OPENS_SUM, &SINCE, &SINCE_MOST, &SINCE_AGE];
    let says = |switch, what| {
        let mut text = [0; 4];
        net::environment_variable(switch, &mut text) == 1 && text[0] == what
    };
    GOES.store(!says(SWITCH, b'0'), Relaxed);
    TESTS.store(says(TEST, b'1'), Relaxed);
    let zoned = [&MOST_READ, &ZONED, &ZONED_LOADS, &OURS_WENT, &ROPES, &GAP, &FIELD];
    all.into_iter().chain(kinds).chain(zoned).for_each(|own| own.store(0, Relaxed));
    LAST.iter().for_each(|own| own.set(NO_LOOK));
    ODD_LAST.clear();
}

/// The looks are about what drifts, too, all of them.
pub(super) fn is_in() -> bool {
    DOORS.get().is_some()
}

/// The owner opens a sector though what drifts there is otherwise: it had its rounds.
pub(super) fn leaves() {
    count(&LEFT);
}

/// The live object at `own` is a sector: in a look's list it stands for what drifts in it.
fn is_sector(own: Address) -> bool {
    own.component().and_then(|own| own.is_class(component::CLASS_SECTOR as i32)) == Some(true)
}

/// The same of the one with this runtime ID,
pub(super) fn is_one(runtime: u64) -> bool {
    registry::find(runtime).map(Address::of).is_some_and(is_sector)
}

/// and of the one with this key.
pub(super) fn is_named(key: u64) -> bool {
    leave::here(key).is_some_and(is_sector)
}

/// The thing is what is left of a ship.
pub(super) fn is_wreck(own: &Adrift) -> bool {
    own[MARKS] & WRECK != 0
}

/// The thing hangs on a tug's rope and flies by itself.
pub(super) fn is_load(own: &Adrift) -> bool {
    own[MARKS] & ROPE != 0
}

/// `own` goes behind the `used` ones of `all`; how many they are then, None: there was no room.
pub(super) fn add(all: &[Cell<Adrift>], used: usize, own: Adrift) -> Option<usize> {
    all.get(used)?.set(own);
    Some(used + 1)
}

/// The things of `all` in the order of their keys, each one once: some have two bodies.
pub(super) fn in_order(all: &mut [Adrift]) -> &[Adrift] {
    all.sort_unstable_by_key(|own| own[0]);
    let mut count = 0;
    for at in 0..all.len() {
        if count == 0 || all[count - 1][0] != all[at][0] {
            all[count] = all[at];
            count += 1;
        }
    }
    &all[..count]
}

/// How everything moves that drifts in the live `sector`, has a body and is in no ship, wrecks of ships too. None: it has no room.
fn those(sector: Address) -> Option<&'static [Adrift]> {
    DOORS.get()?;
    let (mut used, mut many) = (Some(0), 0);
    poses::each_body(|_, _, owner| {
        let is_there = attention::chain(owner).any(|at| at == sector);
        let own = is_there
            .then(|| of(owner))
            .flatten()
            .filter(|_| hangs::ship_over(owner).is_none_or(|ship| ship == owner));
        if let Some(own) = own {
            used = used.and_then(|used| add(&THOSE, used, own));
            many += 1;
        }
    });
    MOST_READ.fetch_max(many, Relaxed);
    Some(in_order(room(used?)))
}

/// How the live object at `own` moves. None: it does not drift, or X4 moves it by another formula than these two.
pub(super) fn of(own: Address) -> Option<Adrift> {
    let mut how = [0; WORDS];
    ((DOORS.get()?.read)(hangs::runtime_of(own), &raw mut how) != 0).then_some(how)
}

/// The first `count` of `THOSE`.
fn room(count: usize) -> &'static mut [Adrift] {
    slice_mut(THOSE.as_ptr().cast::<Adrift>().cast_mut(), count)
}

/// One number of how these move, never 0.
pub(super) fn number_of(all: &[Adrift]) -> u32 {
    let sum = all.iter().flatten().fold(all.len() as u64, |sum, &word| lockstep::mix(sum ^ word));
    (sum >> u32::BITS) as u32 | 1
}

/// `what` came of a sector since the count `from`: how long it took, and whether it was anything.
fn done<T>(from: i64, what: Option<T>) -> Option<T> {
    US.fetch_max(pieces::us_since(from), Relaxed);
    FAILED.fetch_add(what.is_none().into(), Relaxed);
    what
}

/// One number of what drifts in the sector with this runtime ID, and two bits of it as `equal` has them of a ship's place. None:
/// it could not be read.
pub(super) fn number(runtime: u64) -> Option<(u32, u64)> {
    let from = os::performance_counter();
    count(&LOOKS);
    let all = registry::find(runtime).map(Address::of).and_then(those);
    if let Some((key, all)) = leave::key_by_all(runtime).zip(all) {
        keep(&LAST, &AS_SEEN, key, gate::tick(), all);
    }
    done(from, all).map(number_of).map(|sum| (sum, u64::from(sum >> 1 & 3) << PLACE))
}

/// The place of `last` for a look at the sector `key`: its own, a free one, or that of the oldest look.
pub(super) fn place_of(last: &[Cell<Look>], key: u64) -> usize {
    let age = |own: Look| if own.key == key { 0 } else { 1 + own.tick * u64::from(own.key != 0) };
    (0..last.len()).min_by_key(|&at| age(last[at].get())).unwrap_or(0)
}

/// The look of the step `tick` at the sector `key` read `all` that drifts by itself: that is kept, instead of the one before.
pub(super) fn keep<const N: usize>(
    last: &[Cell<Look>],
    seen: &[[Cell<Adrift>; N]],
    key: u64,
    tick: u64,
    all: &[Adrift],
) {
    let at = place_of(last, key);
    let mut used = 0;
    for (to, own) in seen[at].iter().zip(all.iter().filter(|own| !is_load(own))) {
        to.set(*own);
        used += 1;
    }
    last[at].set(Look { key, tick, used });
}

/// Every PC, in the step the sector `key` opens: what drifts there is as the last look had it, if that has shown that all PCs are
/// alike (`is_equal`) and is not from long ago. Nothing is kept of the sector behind that.
pub(super) fn opens(key: u64, is_equal: bool) {
    let Some((at, look)) = LAST.iter().map(Cell::get).enumerate().find(|(_, own)| own.key == key) else {
        return;
    };
    LAST[at].set(NO_LOOK);
    let Some(doors) = DOORS.get().filter(|_| is_equal && look.tick + KEPT_FOR >= gate::tick()) else {
        return;
    };
    let from = os::performance_counter();
    let told = slice_mut(AS_SEEN[at][..look.used].as_ptr().cast::<Adrift>().cast_mut(), look.used);
    let (mut put, mut away) = (0, 0u64);
    for at in 0..told.len() {
        match (doors.set)(&raw const told[at]) {
            0 => {}
            1 => {
                told.swap(put, at); // the first `put` ones are those whose bodies follow
                put += 1;
            }
            _ => away += 1, // it has ended since, or something has picked it up
        }
    }
    if put != 0 {
        SINCE_AGE.fetch_max(gate::tick().saturating_sub(look.tick), Relaxed);
        poses::each_body(|record, body, owner| {
            let key = leave::key_by_all(hangs::runtime_of(owner));
            let Some(key) = key.filter(|&key| told[..put].iter().any(|own| own[0] == key)) else { return };
            if let (before, Some(now)) = put_back::again(record, body) {
                let way = apart(&before, &now);
                SINCE_MOST.fetch_max(way, Relaxed);
                if asks::wanted() {
                    asks::of_things(LETTER, WENT_BACK, |write| write(key, way.min(0xffff)));
                }
            }
        });
    }
    // In the order of their keys again: which were put is this PC's own.
    let number = u64::from(number_of(in_order(told)));
    count(&OPENS);
    SINCE.fetch_add(put as u64, Relaxed);
    OPENS_SUM
        .store(again::sum(OPENS_SUM.load(Relaxed), key, gate::tick(), number ^ away << u32::BITS), Relaxed);
    US.fetch_max(pieces::us_since(from), Relaxed);
}

/// How far these two places are from each other, in millimetres.
pub(super) fn apart(one: &put_back::Place, other: &put_back::Place) -> u64 {
    let way = |at: usize| f32::from_bits(one[at]) - f32::from_bits(other[at]);
    (sqrtf((0..3).map(|at| way(at) * way(at)).sum()) * 1_000.0) as u64
}

/// The letter of a test's lines of how things drift,
const LETTER: u8 = b'Y';
/// and the group of those that went back when their sector opened (`turned` has 1 to 3).
const WENT_BACK: u64 = 4;

/// For the log of a test: how the thing at `own` with this `key` drifts, if it does, in the line of its `group`.
pub(super) fn name(own: Address, key: u64, group: u64) {
    if let Some(own) = of(own) {
        asks::of_things(LETTER, group, |write| write(key, u64::from(number_of(&[own]) >> 16)));
    }
}

/// Write down how everything moves that drifts in the sector with this key, but what another player's PC tells; the bytes, None:
/// it could not be done.
pub(super) fn write(to: &mut [u8], key: u64) -> Option<usize> {
    let from = os::performance_counter();
    let count = leave::here(key).and_then(those).map(<[Adrift]>::len);
    let count = count.map(|count| without(&THOSE[..count], |own| teller(own) != 0));
    done(from, count.and_then(|count| lay(to, key, room(count))))
}

/// `all` without those `is_out` says yes to, in their order; how many they are then.
pub(super) fn without(all: &[Cell<Adrift>], is_out: impl Fn(&Adrift) -> bool) -> usize {
    let mut used = 0;
    for own in all.iter().map(Cell::get) {
        if !is_out(&own) {
            all[used].set(own);
            used += 1;
        }
    }
    used
}

/// The slot of the player whose PC tells the load `own`, for they are in its tug; 0: the owner of the sector does, as all else.
fn teller(own: &Adrift) -> u32 {
    let load = Some(own).filter(|own| is_load(own)).and_then(|own| leave::here(own[0]));
    load.and_then(tows::towed_by).and_then(registry::find).map_or(0, |tug| again::teller(Address::of(tug)))
}

/// The owner of the sector `key`: the names of the loads in it he asks other players' PCs for, and their slots.
pub(super) fn theirs(key: u64) -> impl Iterator<Item = (u64, u32)> {
    let all = leave::here(key).and_then(those).unwrap_or_default();
    all.iter().map(|own| (rope_name(own[0]), teller(own))).filter(|&(_, slot)| slot != 0)
}

/// What the load with this key goes by in the record that asks for it, and the key of the one with this name.
pub(super) const fn rope_name(key: u64) -> u64 {
    forts::name_of(key) ^ NAMED
}

/// The key of the load that goes by `name`; None: it is the key or the name of something else, or nobody tows it here.
pub(super) fn load_of(name: u64) -> Option<u64> {
    let is_one = |&key: &u64| leave::here(name).is_none() && leave::here(key).is_some_and(tows::is_on_a_rope);
    Some(rope_name(name)).filter(is_one)
}

/// Write down how the load with this key moves, as a sector's piece with it alone; the bytes, None: it could not be done.
pub(super) fn write_load(to: &mut [u8], key: u64) -> Option<usize> {
    let load = leave::here(key)?;
    let bytes = lay(to, local::sector_key(load.value()), &[of(load)?]);
    ROPES.fetch_add(bytes.is_some().into(), Relaxed);
    bytes
}

/// The piece of the sector `key` whose things move like `all`; its bytes, None: too little room.
pub(super) fn lay(room: &mut [u8], key: u64, all: &[Adrift]) -> Option<usize> {
    let bytes = HEAD + size_of_val(all);
    let words = [MAGIC, key].into_iter().chain(all.iter().flatten().copied());
    for (to, word) in room.get_mut(..bytes)?.chunks_exact_mut(size_of::<u64>()).zip(words) {
        to.copy_from_slice(&word.to_le_bytes());
    }
    Some(bytes)
}

/// The key of a piece `lay` made, and its things; None: it is another one.
pub(super) fn read(piece: &[u8]) -> Option<(u64, impl Iterator<Item = Adrift>)> {
    let word = |from: &[u8]| from.first_chunk().map_or(0, |own| u64::from_le_bytes(*own));
    let (head, rest) = piece.split_at_checked(HEAD)?;
    let is_one = word(head) == MAGIC && rest.len().is_multiple_of(BYTES);
    let thing = move |own: &[u8]| core::array::from_fn(|at| word(&own[at * size_of::<u64>()..]));
    is_one.then(|| (word(&head[size_of::<u64>()..]), rest.chunks_exact(BYTES).map(thing)))
}

/// The piece is a sector's.
pub(super) fn is_piece(piece: &[u8]) -> bool {
    read(piece).is_some()
}

/// What this PC has of the thing with this `key`, told in step `tick` as one that drifts, which is not so here: `ODD_LAST`.
fn odd(tick: u64, key: u64) -> [u64; 7] {
    let Some(thing) = leave::here(key) else { return [tick, key, 0, 0, 0, 0, 0] };
    let named = |own: Address| leave::key_by_all(hangs::runtime_of(own)).unwrap_or(0);
    let level = |own: Address| u64::from(attention::here(own).unsigned_abs());
    let moves = thing.offset(positional::MOVEMENT_CONTROLLER).load_plain::<Address>();
    let table = if moves.is_null() { 0 } else { image::rva900_of(moves.load_plain::<Address>()) as u64 };
    let up = thing.offset(component::PARENT.offset).load_plain::<Address>();
    let tug = tows::towed_by(thing).and_then(registry::find).map(Address::of);
    let [ship, near] = tug.map_or([0, 0], |own| [named(own), level(own)]);
    [tick, key, level(thing), table, if up.is_null() { 0 } else { named(up) }, ship, near]
}

/// The thing with this `key` has its name from its place: X4 made it out of a field, for whoever looks on.
const fn is_of_a_field(key: u64) -> bool {
    world_created::is_by_place(key)
}

/// `told` as they move behind the put, each as `read` has the one with its key; how many they are, for one may not be here. Only
/// these, for a sector can come in two pieces: what the second one tells is still otherwise on some PC behind the first. None of
/// them is of a field.
pub(super) fn behind(told: &[Cell<Adrift>], read: impl Fn(u64) -> Option<Adrift>) -> usize {
    let mut used = 0;
    let keys = told.iter().map(|own| own.get()[0]).filter(|&key| !is_of_a_field(key));
    for own in keys.filter_map(read) {
        told[used].set(own);
        used += 1;
    }
    used
}

/// The thing `own` moves as told: what `set` says of it (`Doors::set`). Where it can not be, for it hangs in another zone here, it
/// `goes` into its owner's first, by both keys. True: it did.
pub(super) fn put_one(
    own: &Adrift,
    set: impl Fn(&Adrift) -> i32,
    goes: impl FnOnce([u64; 2]) -> bool,
) -> (i32, bool) {
    match set(own) {
        -1 if goes([own[0], own[IN]]) => (set(own), true),
        was => (was, false),
    }
}

/// The `thing` with this key goes into the `zone` with that one, where it is in the world. False: it is there, or can not go.
fn into_zone([thing, zone]: [u64; 2]) -> bool {
    bays::is_zone(zone) && pieces::into_place(thing, zone) == Some(1)
}

/// Every PC in the step in which the sector with these `objects` (their runtime IDs) is handed over; see `TEST`.
pub(super) fn handed(objects: &[Cell<u64>]) {
    if !TESTS.load(Relaxed) {
        return;
    }
    let live = || objects.iter().filter_map(|own| registry::find(own.get())).map(Address::of);
    let key = |own: Address| leave::key_by_all(hangs::runtime_of(own));
    for load in live().filter(|&own| tows::is_on_a_rope(own)) {
        let up = load.offset(component::PARENT.offset).load_plain::<Address>();
        let others = live().filter(|&own| own != up && !laid_out::is_highway(own));
        let other = others.filter_map(key).filter(|&key| bays::is_zone(key)).min();
        GAP.fetch_add(key(load).zip(other).is_some_and(|(load, to)| into_zone([load, to])).into(), Relaxed);
    }
}

/// Every PC, its owner's too, in the step the ships of its round are put, behind them: what drifts in the sector moves as `piece`
/// says. How these move then, in one number, as `pieces::put_staying` says it; None: the sector is not here, or it could not be done.
pub(super) fn put(piece: &[u8]) -> Option<[u64; 2]> {
    let from = os::performance_counter();
    let is_set = read(piece).zip(DOORS.get()).and_then(|((key, all), doors)| {
        let sector = leave::here(key)?;
        let used = all.into_iter().try_fold(0, |used, own| add(&THOSE, used, own))?;
        let told = in_order(room(used));
        for own in told {
            let (was, is_zoned) =
                put_one(own, |own| (doors.set)(own), |to| GOES.load(Relaxed) && into_zone(to));
            ZONED.fetch_add(is_zoned.into(), Relaxed);
            ZONED_LOADS.fetch_add((is_zoned && is_load(own)).into(), Relaxed);
            match was {
                0 => {}
                1 => count(&TAKEN),
                _ if is_of_a_field(own[0]) => count(&FIELD),
                _ => {
                    count(&ODD);
                    ODD_LAST.add(odd(gate::tick(), own[0]));
                }
            }
            let kinds = [(is_wreck(own), &WRECKS, &WRECKS_ELSE), (is_load(own), &LOADS, &LOADS_ELSE)];
            for (_, all, other) in kinds.into_iter().filter(|kind| kind.0) {
                count(all);
                other.fetch_add((was != 0).into(), Relaxed);
            }
        }
        let is_told = |thing: u64| told.binary_search_by_key(&thing, |own| own[0]).is_ok();
        let ours = view_points::player_ship_addr(view_points::local_slot_now()).map(hangs::runtime_of);
        poses::each_body(|record, body, owner| {
            if attention::chain(owner).any(|at| at == sector)
                && leave::key_by_all(hangs::runtime_of(owner)).is_some_and(is_told)
            {
                let (before, now) = put_back::again(record, body);
                BODIES.fetch_add(now.is_some().into(), Relaxed);
                if let Some(now) = now.filter(|_| ours.is_some() && tows::towed_by(owner) == ours) {
                    OURS_WENT.fetch_max(apart(&before, &now), Relaxed);
                }
            }
        });
        let count = told.len();
        THINGS.fetch_add(count as u64, Relaxed);
        let count = behind(&THOSE[..count], |key| leave::here(key).and_then(of));
        Some((key, number_of(room(count))))
    });
    let (key, number) = done(from, is_set)?;
    count(&TOLD);
    LATE.fetch_add(equal::is_late(key).into(), Relaxed);
    SUM.store(again::sum(SUM.load(Relaxed), key, gate::tick(), number.into()), Relaxed);
    Some([lockstep::mix(number.into()), 0])
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_rr_told", TOLD.load(Relaxed)).u64("sown_rr_things", THINGS.load(Relaxed));
    row.hex64("sown_rr_sum", SUM.load(Relaxed)).u64("sown_rr_looks", LOOKS.load(Relaxed));
    row.u64("sown_rr_taken", TAKEN.load(Relaxed)).u64("sown_rr_bodies", BODIES.load(Relaxed));
    row.u64("sown_rr_odd", ODD.load(Relaxed)).u64("sown_rr_failed", FAILED.load(Relaxed));
    row.u64("sown_rr_us", US.load(Relaxed));
}

/// The part of the row for the newest.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_rr_late", LATE.load(Relaxed)).u64("sown_rr_left", LEFT.load(Relaxed));
    row.u64("sown_rr_wrecks", WRECKS.load(Relaxed));
    row.u64("sown_rr_wrecks_else", WRECKS_ELSE.load(Relaxed));
}

/// The part of the `PERF_FRESH` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_rr_loads", LOADS.load(Relaxed)).u64("sown_rr_loads_else", LOADS_ELSE.load(Relaxed));
    row.u64("sown_rr_opens", OPENS.load(Relaxed)).hex64("sown_rr_opens_sum", OPENS_SUM.load(Relaxed));
    row.u64("sown_rr_since", SINCE.load(Relaxed)).u64("sown_rr_since_most", SINCE_MOST.load(Relaxed));
    row.u64("sown_rr_since_age", SINCE_AGE.load(Relaxed)).u64("sown_rr_most", MOST_READ.load(Relaxed));
}

/// The newest of all, in the `PERF_NOW` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    ODD_LAST.field(row, "sown_rr_odd_last");
    row.u64("sown_rr_zoned", ZONED.load(Relaxed)).u64("sown_rr_zoned_loads", ZONED_LOADS.load(Relaxed));
    row.u64("sown_rr_ours_went", OURS_WENT.load(Relaxed)).u64("sown_rr_ropes", ROPES.load(Relaxed));
    row.u64("sown_rr_gap", GAP.load(Relaxed));
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_rr_field", FIELD.load(Relaxed));
}

/// What C calls (session/own_snap/sums.h).
mod to_c {
    x4::c_api_function! { [] x4sown adrift_by(doors: *const super::Doors) =
    super::DOORS.set(x4::c::slice(doors, 1).first().copied()) }
}
