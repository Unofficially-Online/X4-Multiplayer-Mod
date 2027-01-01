//! WHEN SOMEBODY NEXT LOOKS WHOM TO GREET IS THE SAME ON EVERY PC. Whoever has a body has a clock for that in X4: when it has run
//! out X4 looks who stands within five metres and face to face, tells its scripts to have the two greet each other, and sets the
//! clock again, to 0.9 seconds from then and up to 0.1 more by its random word (READING: 0x6bc420, 0x6c5690). So the clock goes by
//! the step the body was made in, and by nothing else. In a sector with an owner each PC makes these bodies when its own player
//! comes near, and nobody tells of the clocks.
//! `clips` begins the people near a player anew when their sector opens, by X4's own calls, and one of those sets the clock, too.
//! But these are the people the owner tells of, and of a ship that is its pilot alone. The rest of a crew kept each PC's own.
//! MEASURED (row 210, rope-0567-26walk, kit 0567, both logs): the sector 18653 opened in 6,848. Of the five beside the pilot on the
//! bridge 1e564 one looked in 6,849 and 6,861 on PC 1 and in 6,862 on PC 2, found another one there, and the greeting took four
//! numbers all PCs share. The game parted in 6,861, and the same greeting came one step apart some 22 steps later, again and again.
//!
//! So every PC sets the clocks of all who have a body, by their key and the step: at once when a sector opens and when a ship comes
//! out of a sector with an owner into one without, and `AGAIN` steps later once more. By then X4 has looked who is near on every PC
//! and has made the bodies that were missing (`just_open`). Nobody looks in between, for X4 gives a new body its 0.9 seconds, too.
//! With X4's time sped up (SETA) a step is longer by as much, and 0.9 seconds may be three steps: so whenever half of that has gone
//! by before the last time, the clocks are set in between as well (share-audit's question, READING).
//! WHO STANDS IN A DOCK IS AMONG THEM. X4 says of a station near a player how near somebody is, and of the bay they stand in, but
//! not of the module the bay belongs to: that says nobody is near. MEASURED (row 406, states303-0571, kit 0571, both logs and
//! every word of the sector 18653): the shipyard 1e52a stood at 9, its dock 1e53c at 7, the bay 1e564 in it at 11. The way down
//! ended at the dock, and the crew of 1e564, for whom all this was made, kept each PC's own clocks through the opening of 6,812:
//! one of them greeted another in 6,811 and 6,835 on PC 1 and in 6,805 and 6,829 on PC 2, where the game parted. A person in the
//! control room of the same station had one clock on both PCs. So inside of something near the way goes on through all that may
//! have a floor.
//! What it costs: the first greeting there comes up to a second later. Whom X4 lets greet nobody for a minute or more looks sooner
//! once, on every PC alike, and is given a minute again.
//!
//! FROM ONE LOOK TO THE NEXT (row 467). X4 draws the time of the next look in the person's Move, behind the next animation when
//! one has just come to its end, and both from one word. The animation is a picture and may stand otherwise on each PC; so the
//! time was another number wherever an animation ended in the step of a look. MEASURED (seated-0594, both logs): 18653 opened in
//! 6,644, both PCs looked in 6,672 and 6,691, by the clocks set here. In 6,691 the looker 800454aeeb1f658f began another animation
//! on PC 2, on PC 1 in 6,695; the next look came in 6,729 there and in 6,730 here, and with it two numbers all PCs share.
//! So behind a Move in which X4 set the time, it is set once more by the key and the step (`moves`), the looker's and that of whom
//! X4 found, whose clock it sets, too (`sees`). It stays within what X4 gives: 0.9 to 1 second, or 60 to 90 for whoever is to greet
//! nobody.
//! In `PERF_NOW`: `sown_gg_looks`, times set so where every PC works the sector out, and `sown_gg_looks_sum`, a number of who and
//! when: UNLIKE says that somebody looked in another step or on one PC alone. Each PC's own: `sown_gg_behind`, looks whose time X4
//! had drawn behind something else: above 0 says that the case came and that this stands.
//!
//! In `PERF_SINCE`. The same on every PC: `sown_gg_evened`, how many sectors and ships were gone through the second time: above 0
//! says that this stands; `sown_gg_people`, whose clocks were set then, `sown_gg_docks`, how many of them stood behind something X4
//! says nobody is near to, above 0 says that these are found; and `sown_gg_sum`, a number of who and when: UNLIKE says that
//! somebody has a body on one PC alone; `sown_gg_between`, how often some were set in between, 0 at X4's usual speed. Each PC's
//! own: `sown_gg_first`, the clocks set at once, and `sown_gg_us`, the longest time one took. Goal 0: `sown_gg_full`, sectors and
//! ships there was no room to note: theirs were set at once and not again.
//!
//! Not covered: who goes on by one PC's word (`underway`) and walks: they are elsewhere on each PC until they are let go, and may
//! meet somebody on one alone. And somebody whose body is made more than `AGAIN` steps behind the opening on one PC and was there
//! before on another.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::npc;
use x4::{Address, Cell, Row, gate, lockstep, os, registry};

use super::attention::{NEARBY, here, is_space, may_have_floor, runtime_of};
use super::events::count;
use super::pieces::us_since;
use super::{Decides, ahead, built, decides, far_people, leave, local, persons};

/// In a person with a body: the game time from which X4 looks whom to greet, in seconds.
const LOOKS_AT: usize = 0x5d8;
/// X4 sets it so many seconds ahead,
const LEAST: f64 = 0.9;
/// and up to so many more.
const MORE: f64 = 0.1;
/// Whoever is to greet nobody for now gets so many seconds,
const LONG: f64 = 60.0;
/// and up to so many more.
const LONG_MORE: f64 = 30.0;
/// So many steps later they are set for the last time: X4 has made all bodies by then.
pub(super) const AGAIN: u64 = 8;
/// Sectors and ships that wait for that, at most.
pub(super) const ROOM: usize = 64;
/// So deep below a sector is somebody in a room of a station, at most.
const DEPTH: usize = 16;
/// The number's domain, "X4LGREET".
const DOMAIN: u64 = 0x5834_4c47_5245_4554;

/// A sector or ship whose people are gone through once more: its runtime ID, 0: none; the step of the last time; and the game time
/// the clocks were set at.
type Waiting = (u64, u64, f64);

/// Nobody waits here.
const NONE: Waiting = (0, 0, 0.0);
static WAITS: [Cell<Waiting>; ROOM] = [const { Cell::new(NONE) }; ROOM];

/// See the module's head for all of these.
static EVENED: AtomicU64 = AtomicU64::new(0);
static PEOPLE: AtomicU64 = AtomicU64::new(0);
static DOCKS: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static FIRST: AtomicU64 = AtomicU64::new(0);
static BETWEEN: AtomicU64 = AtomicU64::new(0);
static LONGEST_US: AtomicU64 = AtomicU64::new(0);
static FULL: AtomicU64 = AtomicU64::new(0);
static LOOKS: AtomicU64 = AtomicU64::new(0);
static LOOKS_SUM: AtomicU64 = AtomicU64::new(0);
static BEHIND: AtomicU64 = AtomicU64::new(0);

/// Whom X4 looked at last in the Move that runs, and their clock before that; null: nobody.
static SEEN: Cell<(Address, f64)> = Cell::new((Address::NULL, 0.0));

/// Another session begins.
pub(super) fn forget() {
    WAITS.iter().for_each(|own| own.set(NONE));
    SEEN.set((Address::NULL, 0.0));
    [&EVENED, &PEOPLE, &DOCKS, &SUM, &FIRST, &BETWEEN, &LONGEST_US, &FULL, &LOOKS, &LOOKS_SUM, &BEHIND]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// What somebody's clock is set to at the game time `now`; `number` is made of who it is and the step.
pub(super) fn looks_at(now: f64, number: u64) -> f64 {
    now + LEAST + MORE * f64::from((number >> 32) as u32) / f64::from(u32::MAX)
}

/// The time X4 set somebody's clock to at the game time `now`, by their `number` in place of what it drew: it was `was` and `is`
/// now. None: X4 did not set it.
pub(super) fn instead(was: f64, is: f64, now: f64, number: impl FnOnce() -> u64) -> Option<f64> {
    if was.to_bits() == is.to_bits() {
        return None;
    }
    let number = number();
    if is - now < LONG / 2.0 {
        return Some(looks_at(now, number));
    }
    Some(now + LONG + LONG_MORE * f64::from((number >> 32) as u32) / f64::from(u32::MAX))
}

/// X4 set a clock `ahead` seconds on in a Move that began with `word`: whether that is not the first number of it.
pub(super) fn is_behind(ahead: f64, word: u64) -> bool {
    let next = word.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(0x1405_7b7e_f767_814f) >> 30;
    let first = LEAST + MORE * f64::from(next as u32) / 4_294_967_296.0;
    ahead < LONG / 2.0 && (ahead - first).abs() > 1e-5
}

/// The number of the person with the key `key` in the step `tick`.
fn number_of(key: u64, tick: u64) -> u64 {
    lockstep::seed(DOMAIN, tick, key, 0, 0, 0)
}

/// `runtime` is gone through once more `AGAIN` steps behind `tick`, and its clocks were set at the game time `now`. False: there
/// is no room.
pub(super) fn notes(runtime: u64, tick: u64, now: f64) -> bool {
    let of = |runtime: u64| WAITS.iter().find(|own| own.get().0 == runtime);
    of(runtime).or_else(|| of(0)).map(|own| own.set((runtime, tick + AGAIN, now))).is_some()
}

/// One that is due behind the step `tick`, at the game time `now`, and whether it is the last time for it. Else the clocks are set
/// in between: somebody would look before that.
pub(super) fn takes(tick: u64, now: f64) -> Option<(u64, bool)> {
    let is_last = |own: Waiting| own.1 <= tick;
    let is_due = |own: Waiting| own.0 != 0 && (is_last(own) || now - own.2 >= LEAST / 2.0);
    let place = WAITS.iter().find(|own| is_due(own.get()))?;
    let own = place.get();
    place.set(if is_last(own) { NONE } else { (own.0, own.1, now) });
    Some((own.0, is_last(own)))
}

/// Where the way down to the people is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    /// In space.
    Outside,
    /// In a ship or station somebody is near to, and in nothing but what somebody is near to.
    Near,
    /// In something in there of which X4 says that nobody is near.
    Behind,
}

/// The way from `from` on into a thing: it is a space, somebody is near to it, `has_floor` says whether it may have one.
/// None: nobody in it has a body. `has_floor` is asked inside of something near alone: a sector has thousands of rocks.
pub(super) fn into(
    from: Way,
    is_space: bool,
    is_near: bool,
    has_floor: impl FnOnce() -> bool,
) -> Option<Way> {
    match (is_space, is_near) {
        (true, _) => Some(from),
        (false, true) if from == Way::Outside => Some(Way::Near),
        (false, true) => Some(from),
        (false, false) => (from != Way::Outside && has_floor()).then_some(Way::Behind),
    }
}

/// `each` of the people below `own` who may have a body, and the way to them, which led to `own` by `from`: X4 gives a body to
/// nobody in a ship or station no player is near.
fn people(own: Address, from: Way, depth: usize, each: &mut impl FnMut(Address, Way)) {
    if persons::is_person(own) {
        each(own, from);
    } else if depth > 0
        && let Some(way) = into(from, is_space(own), here(own) >= NEARBY, || may_have_floor(own))
    {
        built::children(own).for_each(|part| people(part, way, depth - 1, each));
    }
}

/// The number of the live `person` in this step. Whoever has no name all PCs know gets one time everywhere.
fn number_now(person: Address) -> u64 {
    leave::key_by_all(runtime_of(person)).map_or(0, |key| number_of(key, gate::tick()))
}

/// When the live `person` looks next.
fn clock(person: Address) -> f64 {
    person.offset(LOOKS_AT).load_plain::<f64>()
}

/// The live `person` looks no sooner than whoever's clock is set at the game time `now`.
pub(super) fn waits(person: Address, now: f64) {
    person.offset(LOOKS_AT).store_plain::<f64>(looks_at(now, number_now(person)));
}

/// X4 looks whether whoever's Move runs may greet the live person `other`.
pub(crate) fn sees(other: Address) {
    if super::requested() && gate::on_frame_thread() && !other.is_null() {
        SEEN.set((other, clock(other)));
    }
}

/// X4 `moves` the live `person`, by the random word `word`, on the step's thread. Behind that the clocks it set are set once more.
pub(crate) fn moves(person: Address, word: u64, moves: impl FnOnce()) {
    if !super::requested() {
        return moves();
    }
    SEEN.set((Address::NULL, 0.0));
    let was = clock(person);
    moves();
    let Some(now) = ahead::now() else { return };
    let is = clock(person);
    let (other, other_was) = SEEN.get();
    if let Some(next) = instead(was, is, now, || number_now(person)) {
        person.offset(LOOKS_AT).store_plain::<f64>(next);
        BEHIND.fetch_add(is_behind(is - now, word).into(), Relaxed);
        if was <= now && decides(local::sector_key(person.value())) == Decides::Everyone {
            count(&LOOKS);
            LOOKS_SUM.fetch_add(lockstep::mix(number_now(person)), Relaxed);
        }
    }
    if !other.is_null()
        && let Some(next) = instead(other_was, clock(other), now, || number_now(other))
    {
        other.offset(LOOKS_AT).store_plain::<f64>(next);
    }
}

/// The clocks of all below `own` who have a body are set, at the game time `now`. How many, how many of them stand behind something
/// nobody is near to, and a number of who.
fn set(own: Address, now: f64) -> (u64, u64, u64) {
    let from = os::performance_counter();
    let (mut many, mut behind, mut sum) = (0, 0, 0_u64);
    people(own, Way::Outside, DEPTH, &mut |person, way| {
        if person.offset(npc::ANIMATION_STATE).load_plain::<u64>() == 0 {
            return;
        }
        let number = number_now(person);
        person.offset(LOOKS_AT).store_plain::<f64>(looks_at(now, number));
        many += 1;
        behind += u64::from(way == Way::Behind);
        sum = sum.wrapping_add(lockstep::mix(number));
    });
    LONGEST_US.fetch_max(us_since(from), Relaxed);
    (many, behind, sum)
}

/// Every PC in the same step, between two steps: the sector or ship `runtime` is everybody's from now on.
pub(super) fn opens(runtime: u64) {
    if let Some((own, now)) = registry::find(runtime).map(Address::of).zip(ahead::now()) {
        far_people::waits(own, now);
        FIRST.fetch_add(set(own, now).0, Relaxed);
        if !notes(runtime, gate::tick(), now) {
            count(&FULL);
        }
    }
}

/// Every PC after the step `tick`: those that are due are gone through once more, unless they have an owner again.
pub(super) fn go(tick: u64) {
    let Some(now) = ahead::now() else { return };
    while let Some((runtime, is_last)) = takes(tick, now) {
        let own = registry::find(runtime).map(Address::of);
        let is_everybodys = |own: &Address| decides(local::sector_key(own.value())) == Decides::Everyone;
        let Some(own) = own.filter(is_everybodys) else { continue };
        if is_last {
            far_people::takes(own);
        } else {
            far_people::waits(own, now);
        }
        let (many, behind, sum) = set(own, now);
        if is_last {
            count(&EVENED);
            PEOPLE.fetch_add(many, Relaxed);
            DOCKS.fetch_add(behind, Relaxed);
            SUM.fetch_add(sum, Relaxed);
            far_people::looks(own);
        } else {
            count(&BETWEEN);
        }
    }
}

/// The part of the `PERF_NOW` row.
pub(super) fn now_fields(row: &mut Row<'_>) {
    row.u64("sown_gg_looks", LOOKS.load(Relaxed)).hex_u64("sown_gg_looks_sum", LOOKS_SUM.load(Relaxed));
    row.u64("sown_gg_behind", BEHIND.load(Relaxed));
}

/// The part of the `PERF_SINCE` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_gg_evened", EVENED.load(Relaxed));
    row.u64("sown_gg_people", PEOPLE.load(Relaxed));
    row.u64("sown_gg_docks", DOCKS.load(Relaxed));
    row.hex_u64("sown_gg_sum", SUM.load(Relaxed));
    row.u64("sown_gg_first", FIRST.load(Relaxed));
    row.u64("sown_gg_between", BETWEEN.load(Relaxed));
    row.u64("sown_gg_us", LONGEST_US.load(Relaxed));
    row.u64("sown_gg_full", FULL.load(Relaxed));
}
