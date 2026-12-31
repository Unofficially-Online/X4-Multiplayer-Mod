//! SOMEBODY WHO IS ON A WAY WHEN THEIR SECTOR IS EVERYBODY'S GOES ON BY ONE PC'S WORD UNTIL THAT WAY HAS ENDED. In a sector with
//! an owner the people near its player have a body there and walk step by step; elsewhere nobody is near, and X4 puts them at the
//! end of each way at once. Scripts hear on every PC what the owner told (`persons`). That word counted no longer in the step the
//! ship they are on crossed into everybody's sector, or their sector opened: from then on a script asked each PC's own person,
//! and that one still walked on the owner's PC and stood at the end on the others.
//! MEASURED (near10-jump, kit 0510): player 1's ship crossed in step 2,847 with somebody aboard who had just been sent off. In 2,848
//! the script that waits for the end of a way went on in another way on each PC, took one shared number more on PC 1, and the
//! worlds parted. INFERENCE from the scripts' places: the question was `iswalking`.
//!
//! So these people stay with who told of them. All who were told of go on so, whether told to walk or not: that somebody has just been
//! sent off may still be under way. Their teller goes on telling, scripts on every PC get that, and the events about them come from
//! the teller alone (`who`). What the owner told of them before is still listened to. Every PC, the teller too, says when its own
//! person does not walk any longer, `SETTLES` steps after the border at the earliest (`arrived`), and whoever stands on all of them
//! is let go, on every PC in the same step. From then on each PC asks its own person, which stands at the end of the same way:
//! those who walked on any PC, and those who came over a border, begin their resting clip anew then (`clips`), for their body is
//! each PC's own until then. Nobody's walk is cut off.
//! Until kit 0514 the teller's word alone let them go. MEASURED (near14-shot): the sector opened at 1,713, PC 2 had made the body of
//! one who walked later and was behind, and still walked when PC 1 let them go in 1,792: from then on X4 told the scripts of the
//! end of that walk on one PC sooner than on the other, and in 1,797 the worlds parted.
//! WHOEVER STANDS IS OFF THEIR WAY, not only slow. MEASURED in the same game: on PC 1, too, the two let go in 1,792 did not walk any
//! more and had not arrived (`sown_cp_unlaid`), and it heard of the end of a walk in 1,796, four steps later. So a way counts to
//! its end (`Person::walks`), from its first step on, when nobody has any speed yet, and X4's word to the scripts comes with the
//! events of the next step: so a PC says it one look later (`is_on_a_way`). `sown_uw_slow`: the steps in which somebody
//! was on a way here and did not walk, each PC's own number: above 0 says that this stands.
//! A script every PC runs may send one off again meanwhile (`sent_off`): then all wait for the end of that way.
//! For a save, when their teller leaves and when a sector with an owner takes them in they are let go at once, wherever they are
//! (`sown_uw_cut`: the same on every PC).
//! NOBODY IS LET GO BECAUSE IT TAKES LONG. Until kit 0522 that was so after 1,200 steps, a minute. Whoever paces up and down
//! beside a player is sent off again as soon as their way has ended, so they never stand on all PCs at once, and a minute later
//! each PC's scripts had a person of its own. MEASURED in both games of the scene test-meets (0520 and 0521): two people were held
//! from the opening in 1,209 on and let go in 2,409. For two of the crew of player 1's ship the script that waits for the end of a
//! walk went on in 2,676 on PC 2 and in 2,795 on PC 1; what scripts asked of people was another number from 2,600 on
//! (`sown_ps_ask_sum`), and the look at that ship found the order of its children unlike in round after round, until its sector
//! opened loud. INFERENCE: that these are the two, and that they were sent off again and again; their teller told of some 12 half metres
//! in every 60 steps, a walker's pace. Whom nobody is near to any longer X4 puts at the end of the way, so those are let go as
//! ever. `sown_uw_longest` above 1,200 says that this stands.
//! WHOEVER IS SENT OFF BESIDE ONE OF THEM GOES ON BY THE SAME WORD (`along`): X4's walkers make way for each other, and those
//! held are elsewhere on each PC. MEASURED (r49-0545f, world 2, a ship of player 1): its sector opened in 1,053 with three of the
//! crew on their way, who walked beside player 1 on PC 1 and stood at the end on PC 2, where nobody had been near. A fourth, who
//! stood, was sent off in 1,324 by a script every PC runs. Both PCs moved him alike until 1,516 and otherwise from 1,546 on, his
//! way ended in 3,718 on PC 2 and in 3,759 on PC 1, X4's word of that came to the scripts of one PC first, and the worlds parted
//! in 3,721. READING: that it was the others who turned him. So he is held as well, from the step he is sent off in, as long as
//! one of them is in the same ship or station, and so is whoever is sent off beside him then. That changes nothing about where he
//! walks, only whose word counts. `sown_uw_along`: how many, the same on every PC, above 0 says that this stands.
//! Not covered: somebody who was on a way already when one of them came into the station, and who stands and is pushed aside.
//! `sown_uw_behind` those who still walked on some PC when their teller said that they stand: above 0 says that this stands.
//! `sown_uw_held` how many, `_walks` those of them who were on a way in that time (above 0: this stood), `_ended`, `_asked` the
//! answers to scripts every PC runs, `_longest` the most steps and `_sum`, a number made of all: the same on every PC. `_otherwise`
//! the answers that are not what this PC has: without this the scripts would have gone by that. `_full` must be none.
//! What hangs on them goes by the same word: whether there is a way for one of them, who is on the way to a place in the ship or
//! station they are in, and how a lift stands there (`ways`).
//! THE CENSUS OF THE WORLD TAKES NOTHING OF THEM (`is_left_out`), for where they are on their way is each PC's own by this design,
//! and one it read there called the worlds unlike. MEASURED (hulls42-dfw, kit 0542): somebody on the bridge of player 1's ship set
//! off in 4,337, the ship crossed in 4,338, and PC 2 had made the body in 4,331. They walked until 4,990 and were held until
//! 5,120. The census of 4,800 was unlike by that one of 727,936 things, by its place alone, and a player reads that as a parting;
//! that of 5,400 was alike. Who is held is the same on every PC in every step, so all leave out the same ones. `sown_uw_uncounted`:
//! how often, the same on every PC, above 0 says that this stands.
//! Not covered: somebody who is near a player for the first time in the steps the news of it takes; and that they stand at the
//! same place to the centimetre in the end (`sown_cp_apart`).
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::npc;
use x4::{Address, Cell, Row, gate, lockstep, registry};

use super::events::count;
use super::{Decides, attention, local, persons, travel};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};

/// Nobody is let go sooner: by then all that was told before has come, and X4 has made the bodies on every PC.
const SETTLES: u64 = 40;
/// People at most.
pub(super) const PEOPLE: usize = 1 << 8;

/// Somebody who goes on by the word of one PC.
#[derive(Clone, Copy)]
pub(super) struct Held {
    /// The runtime ID,
    pub(super) runtime: u64,
    /// the key all know them by,
    key: u64,
    /// the slot whose word it is,
    pub(super) slot: u32,
    /// the sector its owner told of them in before,
    pub(super) before: u64,
    /// since which step,
    since: u64,
    /// and whether their resting clip begins anew in the end.
    is_due: bool,
    /// Told to walk since.
    walks: bool,
    /// On the PCs of these slots, the first in the lowest bit, they stand,
    there: u32,
    /// said in this step or later,
    off: u64,
    /// and their teller said so before another PC did.
    is_behind: bool,
    /// All have said so, and each PC says it once more when it has the floor (`floors`). All of this is the same on every PC.
    pub(super) again: bool,
    /// This PC's own: this one has said so,
    has_said: bool,
    /// and they have walked here since,
    has_walked: bool,
    /// and were on a way at the last look.
    was_on_a_way: bool,
}

/// See `HELD`.
const NOBODY: Held = Held {
    runtime: 0,
    key: 0,
    slot: 0,
    before: 0,
    since: 0,
    is_due: false,
    walks: false,
    there: 0,
    off: 0,
    is_behind: false,
    again: false,
    has_said: false,
    has_walked: false,
    was_on_a_way: false,
};
/// They, without a gap,
static HELD: [Cell<Held>; PEOPLE] = [const { Cell::new(NOBODY) }; PEOPLE];
/// and how many.
static USED: AtomicUsize = AtomicUsize::new(0);

/// See the head for all of these.
static TAKEN: AtomicU64 = AtomicU64::new(0);
/// Those on a way.
static WALKS: AtomicU64 = AtomicU64::new(0);
/// Those let go because they stand on every PC,
static ENDED: AtomicU64 = AtomicU64::new(0);
/// and those of them who still walked on some PC when their teller said that they stand.
static BEHIND: AtomicU64 = AtomicU64::new(0);
/// Steps in which one was on a way here and did not walk.
static SLOW: AtomicU64 = AtomicU64::new(0);
/// Those let go otherwise.
static CUT: AtomicU64 = AtomicU64::new(0);
/// Answers to scripts every PC runs,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// and those that are not what this PC has.
static OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// The most steps.
static MOST: AtomicU64 = AtomicU64::new(0);
/// One number made of who, and of when they were taken and let go.
static SUM: AtomicU64 = AtomicU64::new(0);
/// No room.
static FULL: AtomicU64 = AtomicU64::new(0);
/// How often the census left one out.
static UNCOUNTED: AtomicU64 = AtomicU64::new(0);
/// Those held because they were sent off beside another one.
static ALONG: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    USED.store(0, Relaxed);
    [
        &TAKEN, &WALKS, &ENDED, &BEHIND, &SLOW, &CUT, &ASKED, &OTHERWISE, &MOST, &SUM, &FULL, &UNCOUNTED,
        &ALONG,
    ]
    .into_iter()
    .for_each(|own| own.store(0, Relaxed));
}

/// What stands for the sector of those who go on by the word of `slot`: no sector has such a key.
pub(super) const fn key_of(slot: u32) -> u64 {
    u64::MAX - slot as u64
}

/// The slot `key` stands for; None: that is a sector.
pub(super) fn teller(key: u64) -> Option<u32> {
    let slot = u64::MAX - key;
    (1..=PLAYERS_MAX as u64).contains(&slot).then_some(slot as u32)
}

/// Who works out the sector `key`, or whose word it stands for.
pub(super) fn decides(key: u64) -> Decides {
    match teller(key) {
        Some(slot) if slot == view_points::local_slot_now() => Decides::Here,
        Some(_) => Decides::Elsewhere,
        None => super::decides(key),
    }
}

/// All of them.
pub(super) fn all() -> impl Iterator<Item = Held> {
    HELD[..USED.load(Relaxed).min(PEOPLE)].iter().map(Cell::get)
}

/// The person `runtime`, if they are one of them.
pub(super) fn held(runtime: u64) -> Option<Held> {
    all().find(|own| own.runtime == runtime)
}

/// The census leaves out the live thing at `object`, whose functions are `kind`: one of them.
pub(super) fn is_left_out(object: Address, kind: u32) -> bool {
    let is_one = kind == npc::global::VTABLE.rva && held(attention::runtime_of(object)).is_some();
    if is_one {
        count(&UNCOUNTED);
    }
    is_one
}

/// The sector the live thing at `object` is in, or what stands for it.
pub(super) fn sector_of(object: Address) -> u64 {
    let own = if USED.load(Relaxed) == 0 { None } else { held(attention::runtime_of(object)) };
    own.map_or_else(|| local::sector_key(object.value()), |own| key_of(own.slot))
}

/// What stands for the sector of the live thing at `object`, where nobody owns that, as long as one of them was told to be in the
/// same ship or station: on this PC they may not be there yet, or any more. Every PC has them in the same order.
pub(super) fn around(object: Address) -> Option<u64> {
    let is_there =
        |own: &Held| place_of(own).is_some_and(|place| attention::are_together(object, place));
    all().find(is_there).map(|own| key_of(own.slot))
}

/// What `own` was told to be in; None: they are not there any longer. The same on every PC.
pub(super) fn place_of(own: &Held) -> Option<Address> {
    let at = registry::find(own.runtime).map(Address::of)?;
    Some(persons::place_of(at, key_of(own.slot)).map_or(at, |(place, _)| place))
}

/// The live thing at `object` is a room, or what rooms hang on, in the same ship or station as one of them: who stands at its
/// doors is each PC's own as long as that one is under way. The same on every PC in every step.
pub(super) fn is_room_by(object: Address) -> bool {
    let is = |class: i32| object.component().and_then(|own| own.is_class(class)) == Some(true);
    USED.load(Relaxed) != 0 && attention::is_inside(is) && is_by(object)
}

/// The live thing at `object` is in the same ship or station as one of them, or is that itself. The same on every PC in every
/// step.
pub(super) fn is_by(object: Address) -> bool {
    USED.load(Relaxed) != 0 && around(object).is_some()
}

/// By whose word somebody goes on from now on whom a script every PC runs sends off in a place that `decides`; `beside` is what
/// stands for the sector of one of them in the same ship or station (`around`). None: each PC goes by its own, as before.
pub(super) fn along(decides: Decides, beside: Option<u64>) -> Option<u32> {
    beside.filter(|_| decides == Decides::Everyone).and_then(teller)
}

/// Every PC in the same step: somebody is held for that reason.
pub(super) fn came_along() {
    count(&ALONG);
}

/// Who hears X4's event about the thing at `object` for all, and its sector; that of those who go on so is not known (0).
pub(super) fn who(object: Address) -> (Decides, u64) {
    who_in(sector_of(object))
}

/// The same of somebody in the sector `key`, as `sector_of` says it.
pub(super) fn who_in(key: u64) -> (Decides, u64) {
    (decides(key), if teller(key).is_some() { 0 } else { key })
}

/// The step it is. A unit test has none.
fn now() -> u64 {
    if cfg!(test) { 0 } else { gate::tick() }
}

/// One number made of what happens to `own` now, in whatever order they come.
fn sums(own: Held, what: u64) {
    SUM.fetch_add(lockstep::seed(0, now(), own.key, own.slot.into(), what, 0), Relaxed);
}

/// Every PC in the same step: the person with this runtime ID and key, of the sector `before`, goes on by the word of `slot`, on a
/// ship that crosses a border if `is_border`, and was told to walk if `walks`. False: there is no room.
pub(super) fn takes([runtime, key]: [u64; 2], before: u64, slot: u32, is_border: bool, walks: bool) -> bool {
    lets_go(runtime);
    let Some(place) = HELD.get(USED.load(Relaxed)) else {
        count(&FULL);
        return false;
    };
    let is_due = is_border || walks;
    let own = Held { runtime, key, slot, before, since: now(), is_due, walks, off: now(), ..NOBODY };
    place.set(own);
    USED.fetch_add(1, Relaxed);
    count(&TAKEN);
    WALKS.fetch_add(walks.into(), Relaxed);
    sums(own, 1 | u64::from(walks) << 1);
    true
}

/// The person `runtime`, if they are one of them, is `with` them from now on.
fn change(runtime: u64, with: impl FnOnce(Held) -> Held) {
    let mut all = HELD[..USED.load(Relaxed).min(PEOPLE)].iter();
    if let Some(place) = all.find(|own| own.get().runtime == runtime) {
        place.set(with(place.get()));
    }
}

/// Every PC in the same step: the person `runtime` is told to walk.
pub(super) fn sets_off(runtime: u64) {
    change(runtime, |own| {
        WALKS.fetch_add((!own.walks).into(), Relaxed);
        // They stood on every PC before these were asked once more.
        let there = if own.again { u32::MAX } else { own.there } & !bit(own.slot);
        Held { walks: true, is_due: true, there, is_behind: false, again: false, ..own }
    });
}

/// Every PC in the same step: a script all run has sent the person `runtime` on their way. Nobody stands any longer, and what a PC
/// said before that does not count.
pub(super) fn sent_off(runtime: u64) {
    change(runtime, |own| Held {
        is_due: true,
        there: 0,
        off: now(),
        is_behind: false,
        again: false,
        has_said: false,
        was_on_a_way: true,
        ..own
    });
}

/// Every PC in the same step: the person `runtime` stands on all of them, and each says so once more when it has the floor. Whether
/// they are to be laid where they were told: they have walked.
pub(super) fn says_it_again(runtime: u64) -> bool {
    change(runtime, |own| Held {
        there: 0,
        off: now(),
        again: true,
        has_said: false,
        has_walked: false,
        ..own
    });
    held(runtime).is_some_and(|own| own.is_due)
}

/// The bit of `slot` in `Held::there`.
const fn bit(slot: u32) -> u32 {
    match slot {
        1..=32 => 1 << (slot - 1),
        _ => 0,
    }
}

/// Every PC in the same step: the person `runtime` stands on the PC of `slot`, which said so in the step `said`, and has walked
/// there since if `walked`.
pub(super) fn arrived(runtime: u64, slot: u32, said: u64, walked: bool) {
    change(runtime, |own| {
        if said < own.off {
            return own;
        }
        let there = own.there | bit(slot);
        let is_behind = own.is_behind || walked && slot != own.slot && own.there & bit(own.slot) != 0;
        Held { there, is_due: own.is_due || walked, is_behind, ..own }
    });
}

/// This PC, for `own`, who is on a way here now if `is_now`: whether the scripts may still have to hear of its end.
pub(super) fn is_on_a_way(own: Held, is_now: bool) -> bool {
    change(own.runtime, |own| Held { was_on_a_way: is_now, ..own });
    is_now || own.was_on_a_way
}

/// This PC, for `own`, one of another PC's word, who walks here now or not; `is_ready`: it may say so (`floors`). Whether it says
/// now that they stand: Some(whether they have walked here since).
pub(super) fn stands_here(own: Held, walks: bool, is_ready: bool) -> Option<bool> {
    if walks {
        change(own.runtime, |own| Held { has_walked: true, ..own });
        return None;
    }
    (is_ready && !own.has_said && is_over(own, false)).then_some(own.has_walked)
}

/// `own` is on a way here and does not walk: where only the speed counted, this PC would have said that they stand.
pub(super) fn is_slow(own: Held) {
    SLOW.fetch_add(is_over(own, false).into(), Relaxed);
}

/// This PC has said so.
pub(super) fn has_said(runtime: u64) {
    change(runtime, |own| Held { has_said: true, ..own });
}

/// The PC of each slot that `is_there` has said that `own` stands. The same on every PC.
pub(super) fn stands_everywhere(own: &Held, is_there: impl Fn(u32) -> bool) -> bool {
    let slots = (1..=PLAYERS_MAX as u32).filter(|&slot| is_there(slot)).fold(0, |all, slot| all | bit(slot));
    own.there & bit(own.slot) != 0 && slots & !own.there == 0
}

/// Every PC after a step: one who stands on the PC of each slot that `is_there`, and for whom nothing `is_due` first; None: there
/// is none.
pub(super) fn to_end(is_there: impl Fn(u32) -> bool, is_due: impl Fn(&Held) -> bool) -> Option<Held> {
    all().find(|own| stands_everywhere(own, &is_there) && !is_due(own))
}

/// The person `runtime` is none of them any longer. Who that was.
fn lets_go(runtime: u64) -> Option<Held> {
    let used = USED.load(Relaxed);
    let at = all().position(|own| own.runtime == runtime)?;
    let own = HELD[at].get();
    HELD[at].set(HELD[used - 1].get());
    USED.store(used - 1, Relaxed);
    MOST.fetch_max(now().saturating_sub(own.since), Relaxed);
    Some(own)
}

/// Every PC in the same step: the word about the person `runtime` counts no longer, for they stand everywhere, or a script has put
/// them somewhere. Whether their resting clip begins anew.
pub(super) fn ends(runtime: u64) -> bool {
    lets_go(runtime).is_some_and(|own| {
        count(&ENDED);
        BEHIND.fetch_add(own.is_behind.into(), Relaxed);
        sums(own, 4);
        own.is_due
    })
}

/// Every PC in the same step: the same, for another reason.
pub(super) fn cuts(runtime: u64) {
    if let Some(own) = lets_go(runtime) {
        count(&CUT);
        sums(own, 5);
    }
}

/// A script every PC runs asked for one of them; `is_otherwise`: this PC has them otherwise.
pub(super) fn answered(is_common: bool, is_otherwise: bool) {
    ASKED.fetch_add(is_common.into(), Relaxed);
    OTHERWISE.fetch_add(is_otherwise.into(), Relaxed);
}

/// This PC says of `own` now that they stand, who walk here still or not.
pub(super) fn is_over(own: Held, walks: bool) -> bool {
    is_time(own.since, walks, now())
}

/// See `is_over`, in step `tick`.
pub(super) const fn is_time(since: u64, walks: bool, tick: u64) -> bool {
    !walks && tick >= since + SETTLES
}

/// Every PC after a step: one who is let go without a word; None: there is none.
pub(super) fn to_cut() -> Option<u64> {
    let is_closed = travel::is_closed();
    let is_one =
        |own: &Held| is_closed || !travel::is_there(own.slot) || registry::find(own.runtime).is_none();
    all().find(is_one).map(|own| own.runtime)
}

/// The part of the `PERF_NEAR` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_uw_held", TAKEN.load(Relaxed));
    row.u64("sown_uw_walks", WALKS.load(Relaxed));
    row.u64("sown_uw_ended", ENDED.load(Relaxed));
    row.u64("sown_uw_behind", BEHIND.load(Relaxed));
    row.u64("sown_uw_cut", CUT.load(Relaxed));
    row.u64("sown_uw_asked", ASKED.load(Relaxed));
    row.u64("sown_uw_longest", MOST.load(Relaxed));
    row.hex_u64("sown_uw_sum", SUM.load(Relaxed));
    row.u64("sown_uw_otherwise", OTHERWISE.load(Relaxed));
    row.u64("sown_uw_full", FULL.load(Relaxed));
}

/// The part of the `PERF_HANDS` row.
pub(super) fn slow_fields(row: &mut Row<'_>) {
    row.u64("sown_uw_slow", SLOW.load(Relaxed));
}

/// The part of the `PERF_NEWEST` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_uw_uncounted", UNCOUNTED.load(Relaxed));
    row.u64("sown_uw_along", ALONG.load(Relaxed));
}
