//! A SECTOR THAT IS HANDED OVER FLIES WHILE ALL PCs LOOK WHETHER IT IS EQUAL (`equal`), instead of standing still: that is for
//! a place a player is in, where nothing may stop.
//! WHAT IT IS: from the step in which the sector was handed over to the one in which it opens it keeps its owner, and its Move
//! runs on EVERY PC, as the owner's own work does: what X4 makes in it has numbers of each PC's own list, X4's random word is
//! as before afterwards, a death and a crossing are the owner's to tell and come to all in one step. So a ship that is
//! otherwise somewhere parts nothing outside while it is found and told again. Why it may not be everybody's before it is
//! equal: the first shot of such a ship would take a number of the list all PCs share, on one PC alone.
//! ITS PEOPLE HOLD: their scripts ended on every PC before the hand-over (`travel`), and nobody begins before it opens, as in a
//! sector that stands. So nobody gives a ship an order, and one that is the same everywhere flies on the same everywhere.
//! WHAT RESTS AS WHEN IT STANDS, for one PC alone would do it: its stations' wares and builds, its scripts, a change into
//! another zone, and NEW ZONES: none is made for its ships on any PC (`may_make_zones`); X4 asks again behind the opening.
//! And no real ships are made of its small traffic, which each PC would make by its own player's view (`craft`).
//! IN THE AIR WHEN IT OPENS: bullets and missiles its guns made meanwhile. Each PC has them, from equal ships in the same steps,
//! under numbers of its own; X4 ends them by the clock or by a hit, the same everywhere, and nothing names them by number
//! (`missiles` has their next look at the same time). What falls out of somebody shot is told by the owner (`drops`). Nothing
//! is ended for the opening. INFERENCE until a fight has shown it: `sown_eq_unnamed` must be the same on every PC.
//! ITS LAST TURNS (`closes`): a place a player is in may not stop for them either. Its owner's Move goes on while they are read
//! and on their way; its people hold, no ship changes its zone and none is made, as if it stood. On the others it stands until
//! the hand-over. So whatever moved is some steps further on its owner's PC. The others have X4 fly those steps too,
//! and all look when their ships are level (`missed`); a ship that is otherwise all the same is told once more and set
//! on every PC, the owner's too (`again`). Such a turn is not written into his own sector, which would put his ships
//! back to where they were when they were read, and nobody proves it: two PCs that read one ship in the same step would
//! have it in two places. The looks are its proof.
//! THE FAR SHIPS of a sector that is shut have no turn in X4's pass (`paused`), so they would stand on that player's map. They
//! have it where the sector flies, on every PC, and during those last turns on its owner's: the others fly the turns they missed
//! too, each ship's by its own key (`missed`), so no ship rests on that map.
//! A SHIP A PLAYER IS ABOARD is not set so (`pieces::put_staying`): on that player's PC it would jump back. Its own record
//! tells it (`flown`), and the looks have to leave it out.
//! WHO SAYS SO: the owner, in the record of the hand-over, so that it is so on every PC. `X4MP_SECTOR_FLIES=1` on his PC has
//! each of his hand-overs fly, for a test by the rule `far`, and 2 its last turns as well; unset and 0: none does. By the rule
//! `near` one with a player in it, from its last turns on; and one a player waits to come into (`awaited`), from the hand-over
//! on, for nobody is in there before that. Whoever waits comes in that step (`lets_in`).
//! Not here yet: `equal` opens a sector with a player in it at once, and gives up behind 32 ships that are otherwise.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::{Row, gate, lockstep, net};

use super::events::count;
use super::near::Rule;
use super::plan::{self, NAMED_MAX};
use super::{PLAN, again, equal, missed, travel, turns};

/// The switch.
const SWITCH: &CStr = c"X4MP_SECTOR_FLIES";
/// In the last number of a hand-over's record, above the count of its objects.
const SAYS_SO: u64 = 1 << 32;
/// Above its objects it has its ships, each in so many bits: a sector has `pieces::OBJECTS` at most.
const SHIPS_AT: u32 = 16;
/// See `SHIPS_AT`.
const COUNT_BITS: u64 = (1 << SHIPS_AT) - 1;

/// The switch's value from which on the last turns fly, too.
const LAST_TURNS: u32 = 2;

/// The switch.
static ALWAYS: AtomicU32 = AtomicU32::new(0);
/// The sectors that fly, by their place in the plan. The same on every PC.
static FLIES: [AtomicBool; NAMED_MAX] = [const { AtomicBool::new(false) }; NAMED_MAX];

/// Hand-overs whose sector flew,
static FLEW: AtomicU64 = AtomicU64::new(0);
/// the Moves of such sectors,
static MOVES: AtomicU64 = AtomicU64::new(0);
/// and one number of which and when. The same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Moves of this PC's own sectors during their last turns,
static LAST_MOVES: AtomicU64 = AtomicU64::new(0);
/// and zones that X4 wanted for the ships of such sectors and did not get: each PC's own numbers.
static ZONES: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0u8; 8];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    let own = text.get(..length).and_then(plan::number).and_then(|own| u32::try_from(own).ok());
    ALWAYS.store(own.unwrap_or(0), Relaxed);
    FLIES.iter().for_each(|own| own.store(false, Relaxed));
    [&FLEW, &MOVES, &SUM, &LAST_MOVES, &ZONES].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The owner: the last number of the record that hands the sector `key` over, of which so many objects are in so many ships.
pub(super) fn say(key: u64, counts: [u64; 2]) -> u64 {
    said(counts, is_to_fly(key))
}

/// The owner: the sector `key` flies from its hand-over on.
pub(super) fn is_to_fly(key: u64) -> bool {
    let is_awaited = || PLAN.place_of(key).is_some_and(travel::is_quick);
    goes_flying(ALWAYS.load(Relaxed), PLAN.rule(), turns::is_played(key), is_awaited)
}

/// See `is_to_fly`: by the switch's value, for a player in it, or by the rule `near` for one it `is_awaited` by.
pub(super) fn goes_flying(
    switch: u32,
    rule: Option<Rule>,
    is_played: bool,
    is_awaited: impl FnOnce() -> bool,
) -> bool {
    switch != 0 || is_played || rule == Some(Rule::Near) && is_awaited()
}

/// See `say`. A sector that stands is told as ever: its ships are not read one by one.
pub(super) fn said([objects, ships]: [u64; 2], flies: bool) -> u64 {
    objects.min(COUNT_BITS) | if flies { SAYS_SO | ships.min(COUNT_BITS) << SHIPS_AT } else { 0 }
}

/// The objects in ships and the ships that `say` told.
pub(super) const fn counts(number: u64) -> [u32; 2] {
    [(number & COUNT_BITS) as u32, (number >> SHIPS_AT & COUNT_BITS) as u32]
}

/// What `say` made says that the sector flies.
pub(super) const fn says_so(number: u64) -> bool {
    number & SAYS_SO != 0
}

/// Every PC, in the step the sector at `place` is handed over and is not open yet; `number`: see `say`.
pub(super) fn begins(place: usize, number: u64) {
    let flies = says_so(number);
    FLIES[place].store(flies, Relaxed);
    FLEW.fetch_add(flies.into(), Relaxed);
}

/// The sector at `place` was handed over and has flown since. The same on every PC.
pub(super) fn has_flown(place: usize) -> bool {
    FLIES[place].load(Relaxed)
}

/// Every PC, in the step the sector at `place` opens.
pub(super) fn ends(place: usize) {
    FLIES[place].store(false, Relaxed);
    again::opens(place);
    missed::ends(place);
}

/// The sectors that fly and that no PC has steps to make up for (`missed`): the same on every PC, in the same order.
pub(super) fn all() -> impl Iterator<Item = u64> {
    let is_one = |&place: &usize| {
        FLIES[place].load(Relaxed) && equal::is_standing(place) && !missed::is_behind(place)
    };
    (0..PLAN.count()).filter(is_one).filter_map(|place| Some(PLAN.named(place)?.0))
}

/// The sector `key` has an owner, was handed over, is looked at and flies. The same on every PC.
pub(crate) fn is_so(key: u64) -> bool {
    (0..PLAN.count())
        .filter(|&place| FLIES[place].load(Relaxed))
        .any(|place| PLAN.named(place).is_some_and(|(named, _)| named == key) && equal::is_standing(place))
}

/// Every PC flies the ships of the sector at `place` though it has an owner: it flies (`is_so`), or it is this PC's own and
/// has its last turns in flight, whose steps the others fly later (`closes`).
pub(super) fn is_shared(place: usize) -> bool {
    FLIES[place].load(Relaxed) && equal::is_standing(place)
        || travel::leaves(place) && PLAN.named(place).is_some_and(|(key, _)| closes(key))
}

/// A player may come into the sector `key` though it has an owner: it was handed over and flies on every PC, and none has steps
/// of it to make up for. The same on every PC.
pub(super) fn lets_in(key: u64) -> bool {
    is_so(key) && !PLAN.place_of(key).is_some_and(missed::is_behind)
}

/// This PC's own sector `key` has its last turns, and goes on flying: nothing of its people does.
pub(crate) fn closes(key: u64) -> bool {
    has_last_turns_in_flight(ALWAYS.load(Relaxed), || turns::is_played(key)) && turns::has_last_turns(key)
}

/// The ships of the sector `key`, which is shut for its hand-over, have their turns in X4's pass all the same: not
/// where they have yet to make up for those they missed.
pub(super) fn has_ways(key: u64) -> bool {
    is_so(key) && !missed::stands(key) || closes(key)
}

/// The ships of the sector `key`, which stands on this PC, are flown on through the steps it stands (`missed`), or may be: its owner
/// has its last turns in flight, or it was handed over and this PC is behind.
pub(super) fn are_flown_on(key: u64) -> bool {
    missed::stands(key) || has_last_turns_in_flight(ALWAYS.load(Relaxed), || turns::is_played(key))
}

/// Sectors of this session may fly through their last turns.
pub(super) fn may_close() -> bool {
    ALWAYS.load(Relaxed) >= LAST_TURNS || PLAN.rule() == Some(Rule::Near)
}

/// See `closes`: by the switch's value, or for one that `is_played`.
pub(super) fn has_last_turns_in_flight(switch: u32, is_played: impl FnOnce() -> bool) -> bool {
    switch >= LAST_TURNS || is_played()
}

/// The Move of a sector of which `closes` is true runs now.
pub(crate) fn moves_on() {
    count(&LAST_MOVES);
}

/// The Move of the sector `key`, which flies, runs now.
pub(crate) fn moves(key: u64) {
    count(&MOVES);
    SUM.store(sum(SUM.load(Relaxed), key, gate::tick()), Relaxed);
}

/// `before` with one Move more: of the sector `key`, in step `tick`.
pub(super) const fn sum(before: u64, key: u64, tick: u64) -> u64 {
    before.wrapping_add(lockstep::mix(lockstep::mix(key) ^ tick))
}

/// X4 wants a zone for a ship in the sector `key`: no PC makes one in a sector that flies, or each would have another. Its owner
/// makes none during its last turns: the others would never hear of it.
pub(super) fn may_make_zones(key: u64) -> bool {
    let is_one = is_so(key) || closes(key);
    ZONES.fetch_add(is_one.into(), Relaxed);
    !is_one
}

/// The part of the `PERF_UNLIKE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_fy_flew", FLEW.load(Relaxed));
    row.u64("sown_fy_moves", MOVES.load(Relaxed));
    row.hex64("sown_fy_sum", SUM.load(Relaxed));
    row.u64("sown_fy_last_moves", LAST_MOVES.load(Relaxed));
    row.u64("sown_fy_zones", ZONES.load(Relaxed));
}
