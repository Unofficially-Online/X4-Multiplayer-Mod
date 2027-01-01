//! Whether a place for people is free, as a script hears it that looks for one. X4 counts who is at a place, and takes whoever
//! is tied to it in any way. Two such ties are the same on every PC: a script has kept the place for somebody, and somebody
//! sits in its chair. The third is this PC's own: with a body somebody walks there, and X4 ties the walker to the place where
//! the walk ends. It does so near a player alone. Without a body X4 puts the person there at once, and ties nobody. And the tie
//! stays behind when the walker has arrived, until the next walk: long after the script has given the place back, and also when
//! nobody is near any longer.
//! So the PC with the bodies found fewer free places than the others. X4 shuffles what it finds with the script's dice and takes
//! the first: another place for the same person on each PC (MEASURED, near99-land: `ENTER_move_to_assignment_find` in step 743 of
//! the second round, all else the script asked for alike; that this tie is the cause is READING). From there on the ways are
//! others, and the shared numbers with them.
//! Every walk to such a place keeps it for the walker, by the scripts of the game (READING), so that tie says nothing the first
//! does not. It is left out here, on every PC and in every sector, for it outlasts a sector's owner.
//! WHICH TIE IT IS says the walker's end alone. X4 has a list of ties for each kind, and at the room's end the kind is that of the
//! place: the walker's tie lies in one list with those of the places that are kept (a first form looked in the list for way
//! points and would have found nobody; share-audit saw it by reading). At a person's end each tie has its own kind, and that of a
//! walk is `WALK`. So all lists are gone over, as X4 does when it counts.
//! One thing hangs on it: a chair in a ship. X4 looks who sits there, too, and without a body the person does at once. As long
//! as the walker with a body is on the way to it the tie counts, so the chair is taken on every PC. In a station's modules X4
//! does not look at chairs (`spots`). Somebody is on the way from being sent off to the end of it, also
//! while X4's speed mark is 0: as they set off, turn and are about to sit down (pull request 86). `sown_vc_way`, each PC's
//! own: how many counted by that alone. `X4MP_CHAIR_BY_WAY=0`, the same on every PC, for the red game: the speed mark alone
//! decides, as before, and `sown_vc_way` says how many that left out. That a game parted by it is not shown.
//!
//! `sown_vc_asked` and `_sum` are the same on every PC; the first above 0 says that scripts ask here. `sown_vc_left`, the answers
//! that would have been others here, and `_coming`, the chairs somebody was on the way to, are each PC's own: `_left` above 0 on
//! the PC with the bodies says that this works.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{class_id, component};
use x4::{Address, Row, gate, image, lockstep};

use super::events::count;
use super::wanted::x4s;
use super::{answers, asks, attention, leave, looks, persons, pilot, spots, told, turns};
use crate::determinism::scripts::radar::target_asks::people;

/// X4 counts who is at a place: what that belongs to, the place. How much room they take.
pub(super) type FilledFn = extern "C" fn(Address, Address) -> i32;
/// Where that stands (9.00).
pub(super) const FILLED: u32 = 0x3d_6650;
/// The chair of a place: what both belong to, the place. Null: it has none.
type ChairFn = extern "C" fn(Address, Address) -> Address;
/// Where that stands for a room
const CHAIR_IN_ROOM: u32 = 0x77_1780;
/// and for a ship one sits in without a room.
const CHAIR_IN_SHIP: u32 = 0x45_62e0;
/// Their first 16 bytes; `trade::sites` looks at them before it writes anything.
pub(super) const CALLED: [(u32, &CStr); 2] = [(CHAIR_IN_ROOM, CHAIR), (CHAIR_IN_SHIP, CHAIR)];
/// Both begin alike.
const CHAIR: &CStr = c"75862074f004d21bedc0287a7d7e9097074e9088c48d3c6fdb0fac3988d36779";

/// X4's class number of a ship one sits in without a room.
const SEATED: i32 = 0x70;
/// The kind of the tie to where a walk ends, at the walker's end.
pub(super) const WALK: u32 = 4;

/// In an object: its ties, null: none.
const TIES: usize = 0xc0;
/// There is a list for each kind of tie, the first kind has the number 1: where one tie of it stands, how many there are, and
/// one word more.
const KIND: usize = 3 * size_of::<usize>();
/// In a tie: its other end,
const OTHER_END: usize = 0x20;
/// and the place it is at here.
const PLACE: usize = 0x30;
/// In an end: whose it is,
const WHOSE: usize = 0x18;
/// by which place of theirs,
const BY: usize = 0x20;
/// and which kind it is there.
const KIND_THERE: usize = 0x30;
/// In a place: how much room it gives or takes.
const TAKES: usize = 0x38;
/// In an object: in which state it is.
const STATE: usize = 0x68;

/// The number the log has for these answers (`asks`).
const FREE: u32 = 0x4003;

/// Questions of scripts all PCs run: the same on every PC,
static ASKS: AtomicU64 = AtomicU64::new(0);
/// and one number made of them with what they heard.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Those that would have been answered otherwise here.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// Ties that counted, for somebody was on the way to a ship's chair,
static COMING: AtomicU64 = AtomicU64::new(0);
/// and of those, walkers whose speed mark was 0 and only `clips::has_way` kept the chair taken.
static WAY: AtomicU64 = AtomicU64::new(0);
/// Off: X4's speed mark alone says who is on the way to a chair.
const WAY_SWITCH: &CStr = c"X4MP_CHAIR_BY_WAY";
/// See `WAY_SWITCH`.
static BY_MARK: AtomicBool = AtomicBool::new(false);

/// Another session begins.
pub(super) fn forget() {
    [&ASKS, &SUM, &LEFT, &COMING, &WAY].iter().for_each(|own| own.store(0, Relaxed));
    BY_MARK.store(turns::number(WAY_SWITCH) == Some(0), Relaxed);
}

/// Somebody who is tied to a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Tied {
    /// Who,
    pub(super) who: Address,
    /// of which kind the tie is at their end,
    pub(super) kind: u32,
    /// and how much room that takes there.
    pub(super) takes: i32,
}

/// Those who are tied to `place` of the live `object`, as X4 goes over them: `states` has a bit for each state that counts, 0:
/// all do.
pub(super) fn tied(object: Address, place: Address, states: u8) -> impl Iterator<Item = Tied> {
    let ties = object.offset(TIES).load_plain::<Address>();
    let [first, end] = if ties.is_null() { [0; 2] } else { ties.load_plain::<[usize; 2]>() };
    (first..end).step_by(KIND).flat_map(move |list| {
        let [ring, many] = Address::new(list).load_plain::<[usize; 2]>();
        let next = |at: usize| Address::new(at).load_plain::<usize>();
        let start = (many != 0 && ring != 0).then(|| next(ring));
        let all = core::iter::successors(start, move |&at| Some(next(at))).take_while(move |&at| at != ring);
        all.filter_map(move |at| tied_by(Address::new(at), place, states))
    })
}

/// The live `object` has a tie of this kind at its own end.
pub(super) fn is_tied(object: Address, kind: u32) -> bool {
    let ties = object.offset(TIES).load_plain::<Address>();
    let [first, end] = if ties.is_null() { [0; 2] } else { ties.load_plain::<[usize; 2]>() };
    let list = first + (kind as usize - 1) * KIND;
    list < end && Address::new(list).load_plain::<[usize; 2]>()[1] != 0
}

/// Who is tied to `place` by the tie at `at`; None: nobody who counts, or to another one.
fn tied_by(at: Address, place: Address, states: u8) -> Option<Tied> {
    let other = at.offset(OTHER_END).load_plain::<Address>();
    if at.offset(PLACE).load_plain::<Address>() != place || other.is_null() {
        return None;
    }
    let who = other.offset(WHOSE).load_plain::<Address>();
    if who.is_null() || !counts(states, who.offset(STATE).load_plain::<u32>()) {
        return None;
    }
    let by = other.offset(BY).load_plain::<Address>();
    let kind = other.offset(KIND_THERE).load_plain::<u32>();
    Some(Tied { who, kind, takes: by.offset(TAKES).load_plain::<i32>() })
}

/// A thing in the state `state` counts by `states`, see `tied`.
pub(super) fn counts(states: u8, state: u32) -> bool {
    states == 0 || 1u32.wrapping_shl(state) as u8 & states != 0
}

/// How much of what X4 counts at `place` of the live `object` is left out: who walks there or has once.
fn left_out(object: Address, place: Address) -> i32 {
    let states = image::address(component::global::CONNECTION_FIND_FLAGS.rva).load_plain::<u8>();
    let walkers = tied(object, place, states).filter(|own| own.kind == WALK && persons::is_person(own.who));
    let mut walkers = walkers.peekable();
    if walkers.peek().is_none() {
        return 0;
    }
    let is = |class: i32| object.component().and_then(|own| own.is_class(class)) == Some(true);
    let chair = if is(class_id::proposed::ROOM as i32) {
        Some(CHAIR_IN_ROOM)
    } else {
        is(SEATED).then_some(CHAIR_IN_SHIP)
    };
    let has_chair = |at: u32| !x4s::<ChairFn>(at)(object, place).is_null();
    let is_chair = attention::chain(object).any(pilot::is_ship) && chair.is_some_and(has_chair);
    walkers
        .filter(|own| {
            let (is_on_way, by_way) = if is_chair { persons::walks(own.who) } else { (false, false) };
            WAY.fetch_add(by_way.into(), Relaxed);
            let is_coming = is_on_way && !(by_way && BY_MARK.load(Relaxed));
            COMING.fetch_add(is_coming.into(), Relaxed);
            !is_coming
        })
        .map(|own| own.takes)
        .sum()
}

/// X4 looks whether a place is free: how much room those take who are at `place` of the live `object`.
pub(super) extern "C" fn on_filled(object: Address, place: Address) -> i32 {
    let here = image::address(FILLED).as_c_fn::<FilledFn>().expect("vacant: who is there")(object, place);
    if !attention::is_on() || !gate::on_frame_thread() {
        return here;
    }
    let left = if here == 0 { 0 } else { left_out(object, place) };
    LEFT.fetch_add((left != 0).into(), Relaxed);
    let filled = here - left;
    if told::is_common() && !answers::asking() && !looks::is_checking() {
        note(object, place, filled);
    }
    filled
}

/// Every PC has asked how much of `place` of the live `object` is filled, and heard this.
fn note(object: Address, place: Address, filled: i32) {
    count(&ASKS);
    let key = leave::key_by_all(attention::runtime_of(object)).unwrap_or(0);
    let which = spots::Ties::of(object).number(place.value()).map_or(0, |number| u64::from(number) + 1);
    let answer = which << 32 | u64::from(filled.cast_unsigned());
    SUM.store(lockstep::seed(SUM.load(Relaxed), gate::tick(), key, answer, 0, 0), Relaxed);
    people::asked(people::PLACE, key, which, u64::from(filled.cast_unsigned()), 0);
    if asks::wanted() {
        asks::answered(0, object.value(), FREE, answer);
    }
}

/// Its part of the `PERF_UNLIKE` row. The first two are the same on every PC.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_vc_asked", ASKS.load(Relaxed));
    row.hex64("sown_vc_sum", SUM.load(Relaxed));
    row.u64("sown_vc_left", LEFT.load(Relaxed));
    row.u64("sown_vc_coming", COMING.load(Relaxed));
}

/// Its part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_vc_way", WAY.load(Relaxed));
}
