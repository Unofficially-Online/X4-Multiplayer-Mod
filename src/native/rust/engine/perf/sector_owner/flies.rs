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
//! WHAT THAT RECORD WENT BY COUNTS UNTIL IT IS HEARD (`travel::said_to_fly`). Whether the owner's Move goes on was asked anew
//! in every step, by who is in the sector. MEASURED (row 565, r60on-dayA-0595w12-1): a sector stood, all its 5,553 objects were
//! proved alike in 55,536, and its record said that it stands. Before that was heard, in 55,554, player 1 came in, and for three
//! Moves the sector flew on that player's PC alone (`sown_fy_last_moves` 423 to 426, on the other PC 427 as before). Nobody made
//! those steps up and nobody looked again, for nobody had said that it flies: seven ships that were on their way stood 0.066 s
//! of it further there, and the game parted in the step the sector opened. Now it stands for those few steps on every PC, as it
//! was proved; one that flew as its record was written flies on, also when the player has left. And a sector that flew on since
//! its last turn was read, for a player who came in and left again before the record, says that it flies, so that all look at it
//! (`travel::flies_on`; READING, no game has shown it). `sown_fy_as_said`: steps in
//! which the two were unlike, on the owner's PC alone: above 0 this was needed. `X4MP_FLIES_AS_SAID=0`: as before, for the red
//! game. The same on every PC.
//! AND IT FLIES FROM THE HAND-OVER ON, whatever that record said, when a player is inside by then (`for_all`). Before, such a sector
//! opened at once, without a look, by the proof of its last turn alone (`sown_eq_inside` 0 to 1 in the same step, the first of 87
//! openings). That is not enough: in the same hour every proof was good (`sown_tu_unproved` 0), and the looks behind the hand-overs
//! healed 13 sectors all the same (MEASURED). Who is inside is the same on every PC in that step, so all take the record as
//! `flies` and look while it goes on. So the owner tells how many ships there are in any case. `sown_fy_taken`, in `PERF_NEXT`,
//! the same on every PC: records taken so; above 0 the case came, and `sown_eq_inside` stays 0 by the rule `near`.
//! `X4MP_INSIDE_FLIES=0`: as before, for the red game of this half. The same on every PC.
//! Not here yet: `equal` opens a sector with a player in it at once by the rule `far`, and gives up behind 32 ships that are
//! otherwise.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::{Row, gate, lockstep, net};

use super::events::count;
use super::near::Rule;
use super::plan::{self, NAMED_MAX};
use super::{PLAN, again, equal, forts, missed, travel, turns};

/// The switch.
const SWITCH: &CStr = c"X4MP_SECTOR_FLIES";
/// See the head: what the record went by counts.
const AS_SAID: &CStr = c"X4MP_FLIES_AS_SAID";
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
/// See `AS_SAID`.
static GOES_AS_SAID: AtomicBool = AtomicBool::new(true);
/// See the head: with a player inside it flies.
const INSIDE: &CStr = c"X4MP_INSIDE_FLIES";
/// See `INSIDE`.
static INSIDE_FLIES: AtomicBool = AtomicBool::new(true);
/// See the head: `sown_fy_taken`.
static TAKEN: AtomicU64 = AtomicU64::new(0);
/// See the head: `sown_fy_as_said`,
static UNLIKE: AtomicU64 = AtomicU64::new(0);
/// and the last of these steps.
static UNLIKE_IN: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0u8; 8];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    let own = text.get(..length).and_then(plan::number).and_then(|own| u32::try_from(own).ok());
    ALWAYS.store(own.unwrap_or(0), Relaxed);
    let length = net::environment_variable(AS_SAID, &mut text) as usize;
    GOES_AS_SAID.store(text.get(..length) != Some(b"0"), Relaxed);
    let length = net::environment_variable(INSIDE, &mut text) as usize;
    INSIDE_FLIES.store(text.get(..length) != Some(b"0"), Relaxed);
    FLIES.iter().for_each(|own| own.store(false, Relaxed));
    [&FLEW, &MOVES, &SUM, &LAST_MOVES, &ZONES, &UNLIKE, &UNLIKE_IN, &TAKEN]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// The owner: the last number of the record that hands the sector `key` over, of which so many objects are in so many ships. One
/// that `has_moved` since it was read flies, too, though nobody is in there any longer: so all look at it again.
pub(super) fn say(key: u64, counts: [u64; 2], has_moved: bool) -> u64 {
    said(counts, has_moved && GOES_AS_SAID.load(Relaxed) || is_to_fly(key))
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

/// See `say`. How many ships there are is told of one that stands, too: it may fly all the same (`for_all`).
pub(super) fn said([objects, ships]: [u64; 2], flies: bool) -> u64 {
    objects.min(COUNT_BITS) | ships.min(COUNT_BITS) << SHIPS_AT | if flies { SAYS_SO } else { 0 }
}

/// Every PC, in the step the sector `key` is handed over: its owner's `number`, as all take it. See the head.
pub(super) fn for_all(key: u64, number: u64) -> u64 {
    let is_on = PLAN.rule() == Some(Rule::Near) && INSIDE_FLIES.load(Relaxed);
    let taken = taken(number, is_on && equal::is_inside(key));
    TAKEN.fetch_add((taken != number).into(), Relaxed);
    taken
}

/// The `number` of a sector with a player in it, or with none: with one it says that it flies.
pub(super) const fn taken(number: u64, is_inside: bool) -> u64 {
    if is_inside { number | SAYS_SO } else { number }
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
    if let Some((sector, _)) = PLAN.named(place) {
        forts::opens(sector);
    }
    again::opens(place);
    missed::ends(place);
}

/// The sectors that fly and that no PC has steps to make up for (`missed`): the same on every PC, in the same order.
pub(super) fn all() -> impl Iterator<Item = u64> {
    let is_one =
        |&place: &usize| FLIES[place].load(Relaxed) && equal::is_standing(place) && !missed::is_behind(place);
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
    let now = has_last_turns_in_flight(ALWAYS.load(Relaxed), || turns::is_played(key));
    let said = travel::said_to_fly(key);
    if said.is_none() {
        let is_one = now && turns::has_last_turns(key);
        if is_one {
            travel::flies_on(key);
        }
        return is_one;
    }
    let is_one = turns::has_last_turns(key);
    if is_one && said != Some(now) && UNLIKE_IN.swap(gate::tick(), Relaxed) != gate::tick() {
        count(&UNLIKE);
    }
    is_one && as_said(now, said, GOES_AS_SAID.load(Relaxed))
}

/// Whether it flies on that would do so `now`, when its record `said` something else, and that counts when the switch `is_on`.
pub(super) fn as_said(now: bool, said: Option<bool>, is_on: bool) -> bool {
    said.filter(|_| is_on).unwrap_or(now)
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

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_fy_as_said", UNLIKE.load(Relaxed)).u64("sown_fy_taken", TAKEN.load(Relaxed));
}
