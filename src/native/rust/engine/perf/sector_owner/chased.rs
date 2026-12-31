//! A SHIP SOMEBODY ELSEWHERE FLIES AFTER GOES INTO A HIGHWAY AND OUT OF IT ON EVERY PC IN THE SAME STEP.
//! The way into a highway of a sector and out of it is no crossing: X4 delivers it on each PC by itself, as the ship has it there,
//! and between two turns the others' copies fly some steps ahead of the owner's or behind it. Nobody saw that but by what the
//! owner told. X4's pathing does: a ship that flies after another looks in each of its updates whether something the other hangs
//! on is a highway (0xe8c380, READING). As long as it is, that update gives it no way, and at the tenth in a row X4 tells the
//! ship's pilot that the target is no good, and throws the path away.
//! MEASURED (gate23b-bn, 0523): the police ship 4d3a1, in a sector every PC works out, flew after 4bf8f in a sector with an owner.
//! That one went into the highway 1f136 in step 7,115 on PC 1 and in 7,139 on PC 2. Eight steps behind each the pilot of 4d3a1
//! woke, 7,123 | 7,147, and from 7,175 on the two PCs were otherwise.
//! THE CURE. Such a ship waits at the ring as one that crosses a border does, and nobody else does: its owner tells the way by a
//! record (`leave::keep_road`), and every PC does it in the record's step (`leave::follow`). The other PCs drop what X4 has for
//! their copies (`holds`).
//! WHO IS FLOWN AFTER every PC knows alike: X4's order that gives a ship a point of a way names the point's target. It is noted as
//! it is carried out (`orders`), `WAYS` for one target, when that is a ship and the one that is sent is in a sector every PC works
//! out: no other is sent on every PC, and the list has to be the same on all. When a ship asks for a highway those are looked at:
//! one counts when it still has that target in its way. Nothing is gone through for a ship nobody was sent after.
//! A PART OF A SHIP, a turret or an engine a fighter is sent at, or its dock, is the ship here (`whose`), as it is for X4 (0xe8c380,
//! READING): who flies after the part gets no way either while the ship is in a highway.
//! A CHASE THAT WAS UNDER WAY BEFORE (share-audit's find in reading this): nobody gives its orders anew. So the ways of all ships of a
//! sector are gone through in the step in which it becomes one that every PC works out, behind the beginning of a session too
//! (`opened`), and those of a ship that crosses a border into such a sector (`came`).
//! IT ENDS. The owner's X4 does it by itself, here alone and as before, for a ship that was not told after `PATIENCE` steps or whose
//! sector is about to be handed over (`look`): the last turns say where it is. One the others wait for in vain is put right by the
//! owner's next turn. `sown_hi_alone` counts them, and the goal is 0 but for hand-overs.
//! The same on every PC: `sown_hi_told`, ways done by a record, `sown_hi_sum`, a number of who, whereto and when, and
//! `sown_hi_longest`, the most steps from X4's ask to the record. Each PC's own: `sown_hi_kept`, ways this PC keeps back as the
//! owner; `sown_hi_dropped`, those of the others' ships; `sown_hi_there`, ships that were there already; `sown_hi_unread`, ways that
//! could not be told; `sown_hi_us`, the longest look at who flies after a ship, with the wait for a pass at work, or through the
//! ships of an opened sector. The same on every PC again: `sown_hi_noted`, those noted, `sown_hi_noted_part`, those of them that were
//! sent after a part of the ship, and `sown_hi_opened`, steps with such a look.
//! WHAT A PLAYER MAY SEE: a ship with a follower stands at the ring for the time of a record, some ten steps.
//! DOES IT COME UP AT ALL. MEASURED: `sown_hi_told` stood at 0 in all 59 games of the kits 0531 to 0536, and nothing said whether no
//! such chase came up or this does not see it. So in a test, where the log has the rows of who asked what, each `SEEN_EVERY` steps the
//! ways of ALL ships of the sectors every PC works out are gone through, noted or not (`seen`). `sown_hi_over` counts those that fly
//! after a ship of a sector with an owner; `sown_hi_in` those of them whose target is in a highway then, which is what this is about;
//! `sown_hi_in_next` those of these that have it as the next point of their way, the only one X4 looks at; `sown_hi_in_part` those that
//! fly after a part of it; `sown_hi_in_lost` those nobody noted. `sown_hi_in_since` is the step of the first, `sown_hi_in_who` and
//! `sown_hi_in_whom` the keys of the last one and of its target. `sown_hi_asked` counts the ships of such sectors that asked for
//! the way into a highway or out of it. Each PC's own, all of them. `sown_hi_in` 0: it never came up. Above 0 with `sown_hi_told`
//! 0: it did, and this did nothing.
//! Not covered: one that begins to fly after the ship between the ways of two PCs; a player's ship flown into a highway by hand, which
//! does not ask; a ship that tows something; one that lies in a dock of the ship that goes. A ship that docks stays seen alike:
//! no dock is a highway or in another cluster (READING).
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{add_target_point_to_path_order, component, flight_point, navigation_agent, pathing_manager};
use x4::sync::X4Lock;
use x4::{Address, Cell, Row, gate, image, lockstep, os, registry};

use super::events::count;
use super::plan::NAMED_MAX;
use super::{
    Decides, PLAN, asks, built, hushed, laid_out, leave, local, may_decide, owner_now, pieces, pilot, travel,
    turns, waits, wings,
};
use crate::perf::pipe_path;
use crate::perf::v3_register::wake;

/// So many steps such a ship waits at most until it is told.
const PATIENCE: u64 = 60;
/// So often `seen` looks.
const SEEN_EVERY: u64 = 10;
/// The random word's domain of `SUM`, "X4LCHASE".
const DOMAIN: u64 = 0x5834_4c43_4841_5345;
/// The ships noted for one target; those noted last stay.
pub(super) const WAYS: usize = 8;
/// The places for targets.
const TARGETS: usize = 1024;
/// The ways an Agent has {begin, end} and those it does not fly yet, both lists of `U::Path::FlightPoint`.
pub(super) const LISTS: [usize; 2] = [navigation_agent::PATH_FIRST, navigation_agent::PATH_PENDING];
/// In such a point: the runtime ID of what it is on; 0: a place in space.
const TARGET: usize = 0x10;
/// More points than any way has.
const POINTS: usize = 256;

/// Who was sent after whom, by runtime IDs.
pub(super) struct Notes<const N: usize>([[Cell<[u64; 2]>; WAYS]; N]);

impl<const N: usize> Notes<N> {
    /// Nobody.
    pub(super) const fn new() -> Self {
        Self([const { [const { Cell::new([0; 2]) }; WAYS] }; N])
    }

    /// Those that share a place with `target`.
    fn row(&self, target: u64) -> &[Cell<[u64; 2]>; WAYS] {
        &self.0[lockstep::mix(target) as usize % N]
    }

    /// `ship` was sent after `target` now.
    pub(super) fn add(&self, ship: u64, target: u64) {
        let row = self.row(target);
        let own = [ship, target];
        let last = row.iter().position(|kept| kept.get() == own).unwrap_or(WAYS - 1);
        for at in (0..last).rev() {
            row[at + 1].set(row[at].get());
        }
        row[0].set(own);
    }

    /// Those that were sent after `target`, the last one first.
    pub(super) fn after(&self, target: u64) -> impl Iterator<Item = u64> + '_ {
        let of_it = move |own: &[u64; 2]| own[1] == target && target != 0;
        self.row(target).iter().map(Cell::get).filter(of_it).map(|[ship, _]| ship)
    }

    /// Nobody was sent anywhere.
    pub(super) fn clear(&self) {
        self.0.iter().flatten().for_each(|own| own.set([0; 2]));
    }
}

/// Some of the plan's sectors, by their places in it.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Places([u64; NAMED_MAX.div_ceil(64)]);

impl Places {
    /// The one at `place` is among them now.
    pub(super) fn add(&mut self, place: usize) {
        if let Some(own) = self.0.get_mut(place / 64) {
            *own |= 1 << (place % 64);
        }
    }

    /// It is.
    pub(super) fn has(&self, place: usize) -> bool {
        self.0.get(place / 64).is_some_and(|own| own >> (place % 64) & 1 != 0)
    }

    /// Those that were not among `before`.
    pub(super) fn since(&self, before: &Self) -> Self {
        Self(core::array::from_fn(|at| self.0[at] & !before.0[at]))
    }
}

/// A ship that flies after one of a sector with an owner.
#[derive(Clone, Copy)]
pub(super) struct Chase {
    /// The target is in a highway.
    pub(super) is_in: bool,
    /// It is what the next point of the way is on.
    pub(super) is_next: bool,
    /// The point is on a part of the ship.
    pub(super) is_part: bool,
    /// It was noted.
    pub(super) is_noted: bool,
}

/// How many such chases a look found: all, those in a highway, and of these the next ones, those after a part and those not noted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Chases {
    /// See above, in this order.
    pub(super) counts: [u64; 5],
    /// The step of the first in a highway; 0: none.
    pub(super) since: u64,
    /// The last one of those and its target.
    pub(super) last: [u64; 2],
}

impl Chases {
    /// None.
    const NONE: Self = Self { counts: [0; 5], since: 0, last: [0; 2] };

    /// `chase` was found in step `tick`; `names` gives the ship and its target.
    pub(super) fn add(&mut self, tick: u64, chase: Chase, names: impl FnOnce() -> [u64; 2]) {
        let Chase { is_in, is_next, is_part, is_noted } = chase;
        let own = [true, is_in, is_in && is_next, is_in && is_part, is_in && !is_noted];
        for (all, is_so) in self.counts.iter_mut().zip(own) {
            *all += u64::from(is_so);
        }
        if is_in {
            self.last = names();
            if self.since == 0 {
                self.since = tick;
            }
        }
    }
}

/// On the frame thread: what `seen` found.
static SEEN: Cell<Chases> = Cell::new(Chases::NONE);
/// `sown_hi_asked`
static ASKED: AtomicU64 = AtomicU64::new(0);
/// On the frame thread.
static NOTES: Notes<TARGETS> = Notes::new();
/// The sectors every PC worked out at the last look (`opened`).
static OPEN: Cell<Places> = Cell::new(Places([0; NAMED_MAX.div_ceil(64)]));
/// See above: `sown_hi_told`,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// `sown_hi_sum`,
static SUM: AtomicU64 = AtomicU64::new(0);
/// `sown_hi_longest`,
static LONGEST: AtomicU64 = AtomicU64::new(0);
/// `sown_hi_kept`,
static KEPT: AtomicU64 = AtomicU64::new(0);
/// `sown_hi_dropped`,
static DROPPED: AtomicU64 = AtomicU64::new(0);
/// `sown_hi_there`,
static THERE: AtomicU64 = AtomicU64::new(0);
/// `sown_hi_alone`,
static ALONE: AtomicU64 = AtomicU64::new(0);
/// `sown_hi_unread`,
static UNREAD: AtomicU64 = AtomicU64::new(0);
/// `sown_hi_us`
static LOOK_US: AtomicU64 = AtomicU64::new(0);
/// `sown_hi_noted`
static NOTED: AtomicU64 = AtomicU64::new(0);
/// `sown_hi_noted_part`
static NOTED_PARTS: AtomicU64 = AtomicU64::new(0);
/// and `sown_hi_opened`.
static OPENED: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    NOTES.clear();
    OPEN.set(Places::default());
    SEEN.set(Chases::NONE);
    ASKED.store(0, Relaxed);
    [
        &TOLD,
        &SUM,
        &LONGEST,
        &KEPT,
        &DROPPED,
        &THERE,
        &ALONE,
        &UNREAD,
        &LOOK_US,
        &NOTED,
        &NOTED_PARTS,
        &OPENED,
    ]
    .into_iter()
    .for_each(|own| own.store(0, Relaxed));
}

/// The ship `ship`, which is in a sector every PC works out, flies to what has the runtime ID `target`: noted when that is a ship or
/// a part of one.
fn note(ship: u64, target: u64) {
    let whom = whose(target);
    if whom != 0 {
        NOTES.add(ship, whom);
        count(&NOTED);
        NOTED_PARTS.fetch_add((whom != target).into(), Relaxed);
    }
}

/// Whoever the ship of `agent`, which is in a sector every PC works out, has in its ways is noted.
fn note_ways(agent: Address) {
    let ship = agent.offset(navigation_agent::COMPONENT).load_plain::<Address>();
    if !ship.is_null() {
        let own = ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
        ways_of(agent).for_each(|target| note(own, target));
    }
}

/// On the frame thread, no pass at work: sectors that every PC works out from now on, and did not at the last look. The ways of
/// their ships are noted, in the order of the ships' runtime IDs.
fn opened(manager: Address) {
    let mut now = Places::default();
    for (place, (key, _)) in (0..).map_while(|at| PLAN.named(at)).enumerate() {
        if owner_now(key) == 0 {
            now.add(place);
        }
    }
    let new = now.since(&OPEN.get());
    OPEN.set(now);
    if new == Places::default() {
        return;
    }
    let from = os::performance_counter();
    let is_new = |ship: Address| PLAN.place_of(local::sector_key(ship.value())).is_some_and(|at| new.has(at));
    wake::each_agent(manager, |agent| {
        if !agent.is_null() && is_new(agent.offset(navigation_agent::COMPONENT).load_plain::<Address>()) {
            note_ways(agent);
        }
    });
    count(&OPENED);
    LOOK_US.fetch_max(pieces::us_since(from), Relaxed);
}

/// The ship X4 takes as flown after where the point of a way is on the object with the runtime ID `target`: that, or the one it is a
/// part of.
pub(super) fn flown_after(target: u64) -> Option<Address> {
    let own = registry::find(target).map(Address::of)?;
    if pilot::is_ship(own) { Some(own) } else { built::ship_around(own) }
}

/// The runtime ID of that ship; 0: none.
fn whose(target: u64) -> u64 {
    if target == 0 { 0 } else { flown_after(target).map_or(0, runtime_of) }
}

/// The first ship of a sector with an owner that `agent` flies after, and how; None: none, or its own sector has an owner.
fn chase_of(agent: Address) -> Option<(Chase, [Address; 2])> {
    let ship = agent.offset(navigation_agent::COMPONENT).load_plain::<Address>();
    let next = targets(agent.offset(LISTS[0])).next().unwrap_or(0);
    let (point, target) = ways_of(agent)
        .filter(|&point| point != 0)
        .filter_map(|point| flown_after(point).map(|target| (point, target)))
        .find(|(_, target)| owner_now(local::sector_key(target.value())) != 0)?;
    if ship.is_null() || wings::side_of(agent) != 0 {
        return None;
    }
    let [own, whom] = [ship, target].map(runtime_of);
    let over = comes_from(target);
    let chase = Chase {
        is_in: !over.is_null() && laid_out::is_highway(over),
        is_next: next == point,
        is_part: point != whom,
        is_noted: NOTES.after(whom).any(|noted| noted == own),
    };
    Some((chase, [ship, target]))
}

/// The runtime ID of `ship`.
fn runtime_of(ship: Address) -> u64 {
    ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// On the frame thread, no pass at work: see above. Only in a test, for all Agents are gone through.
fn seen(manager: Address) {
    let tick = gate::tick();
    if !tick.is_multiple_of(SEEN_EVERY) || !asks::wanted() {
        return;
    }
    let mut all = SEEN.get();
    wake::each_agent(manager, |agent| {
        if let Some((chase, ships)) = Some(agent).filter(|agent| !agent.is_null()).and_then(chase_of) {
            all.add(tick, chase, || ships.map(|ship| leave::key_of(runtime_of(ship)).unwrap_or(0)));
        }
    });
    SEEN.set(all);
}

/// Every PC in the record's step: the ship with the runtime ID `ship` has crossed a border.
pub(super) fn came(ship: u64) {
    pipe_path::before_lock(); // a pass at work goes along these ways
    if let Some(agent) = wings::agent_of(ship).filter(|&agent| wings::side_of(agent) == 0) {
        note_ways(agent);
    }
}

/// On the frame thread: X4 is about to carry out the orders that wait in `manager`. Who is sent after whom is noted.
pub(super) fn orders(manager: Address) {
    if !may_decide() {
        return;
    }
    opened(manager);
    seen(manager);
    let table = image::address(add_target_point_to_path_order::global::VTABLE.rva);
    let list = manager.offset(pathing_manager::ORDERS);
    X4Lock::at(manager.offset(pathing_manager::ORDER_LOCK)).plain(|| {
        let nodes = core::iter::successors(hushed::first_of(list), |&node| hushed::behind(list, node));
        for node in nodes.take(hushed::ENTRIES) {
            let order = node.offset(hushed::ORDER).load_plain::<Address>();
            if order.is_null() || order.load_plain::<Address>() != table {
                continue;
            }
            let target = order.offset(add_target_point_to_path_order::POINT + TARGET).load_plain::<u64>();
            let ship = node.offset(hushed::SHIP).load_plain::<u64>();
            if target != 0 && wings::agent_of(ship).is_some_and(|agent| wings::side_of(agent) == 0) {
                note(ship, target);
            }
        }
    });
}

/// What the points of the way at `list` are on.
pub(super) fn targets(list: Address) -> impl Iterator<Item = u64> {
    let [begin, end] = [0, size_of::<usize>()].map(|at| list.offset(at).load_plain::<usize>());
    let bytes = flight_point::proposed::SIZE as usize;
    let count = if begin == 0 { 0 } else { end.saturating_sub(begin) / bytes };
    (0..count.min(POINTS)).map(move |i| Address::new(begin).offset(i * bytes + TARGET).load_plain::<u64>())
}

/// What the points of the way of `agent`, and of the one it flies next, are on; 0: a place in space.
pub(super) fn ways_of(agent: Address) -> impl Iterator<Item = u64> {
    LISTS.into_iter().flat_map(move |at| targets(agent.offset(at)))
}

/// The ship `agent` flies after: the last one on its way, or one a part of which is there. None: it flies after none.
pub(super) fn goal_of(agent: Address) -> Option<Address> {
    ways_of(agent).filter(|&point| point != 0).filter_map(flown_after).last()
}

/// `agent` has the ship with the runtime ID `target` in its way, or in the one it flies next, or a part of it: `whose` gives the ship.
pub(super) fn is_after(agent: Address, target: u64, whose: impl Fn(u64) -> u64) -> bool {
    target != 0 && ways_of(agent).any(|own| own != 0 && (own == target || whose(own) == target))
}

/// Somebody in a sector every PC works out flies after the ship with the runtime ID `target`.
fn is_chased(target: u64) -> bool {
    let mut ships = NOTES.after(target).peekable();
    if ships.peek().is_none() {
        return false;
    }
    let from = os::performance_counter();
    pipe_path::before_lock(); // a pass at work goes along these ways
    let is_so = ships.any(|ship| {
        let agent = wings::agent_of(ship).filter(|&agent| wings::side_of(agent) == 0);
        agent.is_some_and(|agent| is_after(agent, target, whose))
    });
    LOOK_US.fetch_max(pieces::us_since(from), Relaxed);
    is_so
}

/// Sector `key`, which `who` works out, has a turn behind this step that tells of its ships, and none is under way.
fn goes_on(key: u64, who: Decides) -> bool {
    let place = PLAN.place_of(key);
    let is_free = !turns::is_still(key) && !place.is_some_and(travel::somebody_begins);
    is_free && (who == Decides::Elsewhere || leave::has_next_turn(who, place.is_some_and(travel::leaves)))
}

/// X4 is about to deliver `event`: `ship`, whose runtime ID is `runtime`, asked to go from what it hangs on into `space`, both in the
/// sector `from`, which `who` works out. True: X4 must not deliver it.
pub(super) fn holds(
    event: Address,
    [ship, space]: [Address; 2],
    runtime: u64,
    from: u64,
    who: Decides,
) -> bool {
    let over = comes_from(ship);
    if !laid_out::is_highway(space) && (over.is_null() || !laid_out::is_highway(over)) {
        return false; // it hangs in no zone, and goes into one
    }
    count(&ASKED);
    if who == Decides::Elsewhere && over == space {
        // A record had it go before its copy here came to the ring.
        count(&THERE);
        return waits::stays(runtime);
    }
    if !goes_on(from, who) || leave::only_here(runtime) || !is_chased(runtime) || pieces::tows(runtime) {
        return false;
    }
    if who == Decides::Elsewhere {
        count(&DROPPED);
        waits::begins(runtime, gate::tick(), false);
        return true;
    }
    let is_kept = leave::keep_road(event, runtime, space);
    count(if is_kept { &KEPT } else { &UNREAD });
    if is_kept {
        waits::begins(runtime, gate::tick(), true);
    }
    is_kept
}

/// What `ship` hangs on.
fn comes_from(ship: Address) -> Address {
    ship.offset(component::PARENT.offset).load_plain::<Address>()
}

/// One that X4 asked for in step `since` can not wait any longer after step `tick`: its sector `has_turns` that tell of it, or not.
pub(super) const fn is_over(since: u64, tick: u64, has_turns: bool) -> bool {
    !has_turns || tick > since + PATIENCE
}

/// This PC, after step `tick` and before its message: what can not wait any longer X4 does here, and nowhere else.
pub(super) fn look(tick: u64) {
    leave::end_roads(|since, sector| {
        let who = super::decides(sector);
        let is_so = is_over(since, tick, goes_on(sector, who));
        ALONE.fetch_add(is_so.into(), Relaxed);
        is_so
    });
}

/// Every PC in the record's step: the ship with the key `ship`, here `own`, goes into the space with the key `target`, here `space`;
/// X4 asked for it in step `since`. False: it is there.
pub(super) fn goes([ship, target]: [u64; 2], [own, space]: [Address; 2], since: u64) -> bool {
    let tick = gate::tick();
    count(&TOLD);
    LONGEST.fetch_max(tick.saturating_sub(since), Relaxed);
    SUM.fetch_add(lockstep::seed(DOMAIN, tick, ship, target, 0, 0), Relaxed);
    let is_there = comes_from(own) == space;
    THERE.fetch_add(is_there.into(), Relaxed);
    !is_there
}

/// The part of the `PERF_LATEST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_hi_told", TOLD.load(Relaxed));
    row.hex_u64("sown_hi_sum", SUM.load(Relaxed));
    row.u64("sown_hi_longest", LONGEST.load(Relaxed));
    row.u64("sown_hi_kept", KEPT.load(Relaxed));
    row.u64("sown_hi_dropped", DROPPED.load(Relaxed));
    row.u64("sown_hi_there", THERE.load(Relaxed));
    row.u64("sown_hi_alone", ALONE.load(Relaxed));
    row.u64("sown_hi_unread", UNREAD.load(Relaxed));
    row.u64("sown_hi_us", LOOK_US.load(Relaxed));
    row.u64("sown_hi_noted", NOTED.load(Relaxed));
    row.u64("sown_hi_noted_part", NOTED_PARTS.load(Relaxed));
    row.u64("sown_hi_opened", OPENED.load(Relaxed));
    let Chases { counts, since, last } = SEEN.get();
    let names = ["sown_hi_over", "sown_hi_in", "sown_hi_in_next", "sown_hi_in_part", "sown_hi_in_lost"];
    for (name, of_it) in names.into_iter().zip(counts) {
        row.u64(name, of_it);
    }
    row.u64("sown_hi_in_since", since);
    row.hex_u64("sown_hi_in_who", last[0]);
    row.hex_u64("sown_hi_in_whom", last[1]);
    row.u64("sown_hi_asked", ASKED.load(Relaxed));
}
