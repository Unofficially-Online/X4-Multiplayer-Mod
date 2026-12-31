//! A sector is found equal WHILE IT GOES ON. `equal` does that for one that stands still between its hand-over and its
//! opening, and then nobody may be in it. Where a player is the sector may not stand, so it opens at once, and what was
//! otherwise in it stays so. Here every PC looks at such a sector behind its opening: all at the same ships in the same step,
//! and that is enough, for a step is the same moment everywhere, whether the sector stands or not.
//! One reading a step goes through its ships, some in each group (`equal::groups`), and each PC tells its number of the group
//! at once. When all have told every PC knows by itself, in the same step, whether a group is otherwise somewhere: then each
//! ship of it is read alone, in the next steps, and who is not the judge tells him what it has. The judge is the PC that had
//! the sector last. What he has counts: he writes the ships down that are otherwise, and in the record's step every PC, his too,
//! makes them what is written, and all aboard begin anew (`pieces::put_staying`). A ship that was the same everywhere is
//! touched on no PC.
//! What is otherwise spreads: MEASURED (m80-late), one ship was four within 40 steps. So no group waits for the others, and
//! the sector is only found equal by a whole pass over all its groups in which none was otherwise. From that step on the
//! step's check looks at it (`back`). When that takes too long it goes on as it is, is counted, and stays out of the check.
//! `X4MP_SECTOR_MEND`, the same on every PC: 0 or not set, nothing of this; 1, behind each opening that was not found equal
//! or had a player in it; 2, a test's: no sector stands any longer, each opens at once and is looked at behind that, so that
//! an ordinary game goes this way at every opening, with nobody there to see it.
//! A ship with a player in it is told by that player's own PC alone, and no other PC may set it back on their screen: it is
//! left out of the groups. Whether such ships are the same everywhere is told by a number of their own, once in a pass, and only
//! counted (`sown_mn_flown`).
//! Not here yet:
//! - A ship is put where it was when the judge wrote it down, some steps ago (v3-apart carries it on by those steps).
//! - Of all else in the sector, stations, zones and what drifts, only their keys are compared, once in a pass: when one PC
//!   has something alone nobody mends that, and the sector counts as otherwise (`sown_mn_things`).
//! - A ship one PC has in this sector and another one in a sector with an owner is left as it is (`sown_mn_stray`).
//! - Two ships that follow each other can be otherwise round after round: each is put where it was some steps ago, and the other
//!   has gone by it since. `sown_mn_passes` shows it.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Cell, Row, gate, lockstep, net, os, registry};

use super::again::Line;
use super::equal::{self, GROUPS, MOST, Made};
use super::events::count;
use super::pieces::{self, us_since};
use super::records::{self, Numbers};
use super::{PLAN, asks, back, hangs, leave, local, owner_now, touches, travel};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};

/// See the head.
const SWITCH: &CStr = c"X4MP_SECTOR_MEND";
/// The test's value of it.
const EVERY: u64 = 2;

/// Sectors that are looked at in one time, at most.
const SIDE: usize = 64;
/// Ships of one sector, at most.
const SHIPS: usize = 1 << 11;
/// Ships read alone in one pass, at most.
const CLOSE: usize = 1 << 9;
/// Readings a step has, for all such sectors together: half a millisecond and 13 microseconds for each object (`equal`).
const READINGS: usize = 1;
/// Steps in which the ships of one group are read alone.
const PARTS: u32 = 4;
/// Passes over one sector, at most,
const PASSES: u32 = 40;
/// and steps: a minute,
const PATIENCE: u64 = 1_200;
/// or ten seconds while a save or somebody who joins waits for the sector.
const PATIENCE_CLOSED: u64 = 200;
/// Ships that wait to be told, at most.
const LINE_MAX: usize = 8 * MOST;
/// Ships written down in one step, at most.
const EACH_STEP: usize = 2;
/// So many steps a ship is waited for that can not be written down yet: a record about it is on its way, or a deal of it ends.
const WAITS: u32 = 40;

/// What a record says, the lowest bits of its MORE: a PC's number of a group,
const MARK: u64 = 1;
/// what it has of each ship of one, in a piece,
const LIST: u64 = 2;
/// the judge: this ship is to be what is in the piece,
const SHIP: u64 = 3;
/// or no ship of the group is otherwise any more.
const NONE: u64 = 4;
/// Bits of these; those above say how many ships of the group follow.
const KIND_BITS: u32 = 4;
/// Where a MARK has the number of all that is no ship; 0 but for the first group.
const THINGS_AT: usize = 2;
/// Where it has the number of the ships with a player in them; 0 but for the first group.
const FLOWN_AT: usize = 7;
/// Bits of an opening's step in a look's number.
const SINCE_BITS: u32 = 10;
/// Of a pass.
const PASS_BITS: u32 = 10;
/// Of a group.
const GROUP_BITS: u32 = 6;

/// Which group of which pass over which sector a record is about.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Look {
    /// The sector's place in the plan.
    pub(super) place: usize,
    /// The step of its opening, the lowest bits: a record about an earlier look at the same sector may be on its way still.
    pub(super) since: u32,
    /// See `Mend::pass`.
    pub(super) pass: u32,
    /// The group.
    pub(super) group: u32,
}

impl Look {
    /// In one number.
    pub(super) const fn code(self) -> u64 {
        let of_place = (self.place as u64) << SINCE_BITS | self.since as u64;
        (of_place << PASS_BITS | self.pass as u64) << GROUP_BITS | self.group as u64
    }

    /// Out of it.
    pub(super) const fn of(code: u64) -> Self {
        let of_place = code >> (PASS_BITS + GROUP_BITS);
        Self {
            place: (of_place >> SINCE_BITS) as usize,
            since: low(of_place, SINCE_BITS),
            pass: low(code >> GROUP_BITS, PASS_BITS),
            group: low(code, GROUP_BITS),
        }
    }
}

/// The lowest `bits` of a number.
pub(super) const fn low(number: u64, bits: u32) -> u32 {
    (number & ((1 << bits) - 1)) as u32
}

/// What is read next in a sector.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Read {
    /// All ships of this group, for one number.
    Group(u32),
    /// This part of the ships of this group, each alone.
    Ships(u32, u32),
}

/// One pass over the groups of a sector, a bit for each group: the same on every PC.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Pass {
    /// How many there are,
    groups: u32,
    /// and how many of them, the first ones, are read.
    read: u32,
    /// Those all PCs have told their number of.
    judged: u64,
    /// Those that were otherwise, and whose ships are to be read,
    closer: u64,
    /// the one whose ships are read now, and how many parts of it are,
    close: Option<(u32, u32)>,
    /// and those the judge has not said his last word of yet.
    waits: u64,
    /// One was otherwise.
    is_dirty: bool,
}

impl Pass {
    /// It begins.
    pub(super) const fn new(groups: u32) -> Self {
        Self { groups, read: 0, judged: 0, closer: 0, close: None, waits: 0, is_dirty: false }
    }

    /// What is read next; None: nothing before somebody has told something. The ships of a group that was otherwise go first,
    /// for that spreads.
    pub(super) fn next(&self) -> Option<Read> {
        if let Some((group, part)) = self.close {
            return Some(Read::Ships(group, part));
        }
        if self.closer != 0 {
            return Some(Read::Ships(self.closer.trailing_zeros(), 0));
        }
        (self.read < self.groups).then_some(Read::Group(self.read))
    }

    /// It is read.
    pub(super) fn did(&mut self, read: Read) {
        match read {
            Read::Group(group) => self.read = group + 1,
            Read::Ships(group, part) => {
                self.closer &= !(1 << group);
                let is_last = part + 1 >= PARTS;
                self.close = (!is_last).then_some((group, part + 1));
                self.waits |= u64::from(is_last) << group;
            }
        }
    }

    /// All have told their number of `group`, which `is_equal`, or not.
    pub(super) fn hears(&mut self, group: u32, is_equal: bool) {
        if !self.is_judged(group) {
            self.judged |= 1 << group;
            self.closer |= u64::from(!is_equal) << group;
            self.is_dirty |= !is_equal;
        }
    }

    /// See `hears`.
    pub(super) const fn is_judged(&self, group: u32) -> bool {
        self.judged >> group & 1 == 1
    }

    /// The judge has said his last word of `group`: its ships are put, or none was otherwise.
    pub(super) fn ends(&mut self, group: u32) {
        self.waits &= !(1 << group);
    }

    /// The judge has not.
    pub(super) const fn waits_for(&self, group: u32) -> bool {
        self.waits >> group & 1 == 1
    }

    /// The pass is over: whether all groups were the same everywhere; None: it is not.
    pub(super) fn end(&self) -> Option<bool> {
        let is_open = self.read < self.groups
            || (0..self.groups).any(|group| !self.is_judged(group))
            || self.closer | self.waits != 0
            || self.close.is_some();
        (!is_open).then_some(!self.is_dirty)
    }
}

/// What the PCs have told of one group.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) struct Heard {
    /// Who has, bit slot - 1,
    slots: u32,
    /// what the first one had,
    first: u32,
    /// and that somebody had something else.
    is_apart: bool,
}

impl Heard {
    /// `slot` told `mark`.
    pub(super) fn hears(&mut self, slot: u32, mark: u32) {
        self.is_apart |= self.slots != 0 && self.first != mark;
        self.first = if self.slots == 0 { mark } else { self.first };
        self.slots |= 1 << (slot - 1);
    }

    /// Whether those `there` had all the same; None: one of them has not told yet.
    pub(super) const fn verdict(&self, there: u32) -> Option<bool> {
        if there & !self.slots != 0 { None } else { Some(!self.is_apart) }
    }
}

/// A sector that is looked at. Every PC has the same, but for what is said to be the judge's.
#[derive(Clone, Copy)]
struct Mend {
    /// Its place in the plan,
    place: usize,
    /// the slot of the judge,
    judge: u32,
    /// and the step of its opening.
    since: u64,
    /// Which pass it is, from 1 on,
    pass: u32,
    /// how far that is,
    now: Pass,
    /// and the step its ships were listed in.
    from: u64,
    /// How many there are here,
    ships: usize,
    /// the number of all else,
    things: u32,
    /// and how many ships were read alone in this pass.
    made: usize,
    /// What was told of all else,
    others: Heard,
    /// which is not the same everywhere.
    is_lone: bool,
    /// What was told of the ships with a player in them.
    flown: Heard,
    /// The judge's: the groups he has said his last word of, though it is on its way still.
    said: u64,
    /// Ships that were otherwise in this pass.
    found: usize,
}

/// See the head.
static MODE: AtomicU64 = AtomicU64::new(0);
/// They.
static MENDS: [Cell<Option<Mend>>; SIDE] = [const { Cell::new(None) }; SIDE];
/// The ships of each, by their keys, and the runtime IDs they have here.
static ALL: [[Cell<(u64, u64)>; SHIPS]; SIDE] = [const { [const { Cell::new((0, 0)) }; SHIPS] }; SIDE];
/// What was told of its groups.
static HEARD: [[Cell<Heard>; GROUPS as usize]; SIDE] =
    [const { [const { Cell::new(Heard { slots: 0, first: 0, is_apart: false }) }; GROUPS as usize] }; SIDE];
/// The ships read alone, each with its group.
static MADE: [[Cell<(u32, Made)>; CLOSE]; SIDE] =
    [const { [const { Cell::new((0, Made { of: 0, sum: 0, parts: 0 })) }; CLOSE] }; SIDE];
/// The judge's: who has told what of each group, bit slot - 1,
static LISTS: [[Cell<u32>; GROUPS as usize]; SIDE] =
    [const { [const { Cell::new(0) }; GROUPS as usize] }; SIDE];
/// and the ships that are otherwise, each with its group.
static FOUND: [[Cell<(u32, u64)>; MOST]; SIDE] = [const { [const { Cell::new((0, 0)) }; MOST] }; SIDE];
/// The ships he has to tell; the place of each is its look's code.
static LINE: Line<LINE_MAX> = Line::new();
/// How many steps the first of them has waited.
static WAITED: AtomicU32 = AtomicU32::new(0);
/// The runtime IDs of the ships that are read at once.
static GROUP: [Cell<u64>; SHIPS] = [const { Cell::new(0) }; SHIPS];

/// Sectors that were looked at: the same on every PC,
static BEGUN: AtomicU64 = AtomicU64::new(0);
/// and those there was no room for: also the same, and must stay 0.
static NO_ROOM: AtomicU64 = AtomicU64::new(0);
/// Those that were the same everywhere in their first pass,
static EQUAL: AtomicU64 = AtomicU64::new(0);
/// in a later one,
static HEALED: AtomicU64 = AtomicU64::new(0);
/// or not at all: each the same on every PC. Must stay 0.
static LOUD: AtomicU64 = AtomicU64::new(0);
/// Those that got an owner before that, or whose judge left.
static CUT: AtomicU64 = AtomicU64::new(0);
/// Passes: the same on every PC.
static PASSES_DONE: AtomicU64 = AtomicU64::new(0);
/// Numbers this PC made,
static READ: AtomicU64 = AtomicU64::new(0);
/// and what could not be read. Must stay 0.
static UNREAD: AtomicU64 = AtomicU64::new(0);
/// Groups that were otherwise somewhere: the same on every PC.
static APART: AtomicU64 = AtomicU64::new(0);
/// The judge's: ships that were.
static UNLIKE: AtomicU64 = AtomicU64::new(0);
/// Ships put as they were told,
static PUT: AtomicU64 = AtomicU64::new(0);
/// and what they were then, in one number: both the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Ships that are not here, or whose piece was none,
static ABSENT: AtomicU64 = AtomicU64::new(0);
/// that a player went aboard of meanwhile: the same on every PC,
static ABOARD: AtomicU64 = AtomicU64::new(0);
/// that are in a sector with an owner here,
static STRAY: AtomicU64 = AtomicU64::new(0);
/// and that the judge could not write down.
static UNTOLD: AtomicU64 = AtomicU64::new(0);
/// Records about a look that is over: the same on every PC.
static STALE: AtomicU64 = AtomicU64::new(0);
/// Passes in which the keys of all else were not the same: the same on every PC.
static THINGS: AtomicU64 = AtomicU64::new(0);
/// Passes in which a ship with a player in it was otherwise somewhere: the same on every PC.
static FLOWN: AtomicU64 = AtomicU64::new(0);
/// What had no room or could not be told. Must stay 0.
static LOST: AtomicU64 = AtomicU64::new(0);
/// Steps from an opening until all was the same, at most: the same on every PC.
static STEPS_MAX: AtomicU64 = AtomicU64::new(0);
/// The most microseconds a step of this took,
static MAX_US: AtomicU64 = AtomicU64::new(0);
/// and the list of a sector's ships.
static LIST_US: AtomicU64 = AtomicU64::new(0);
/// The last ship that was otherwise, by its key,
static LAST: AtomicU64 = AtomicU64::new(0);
/// and in which parts: two bits each.
static LAST_PARTS: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0u8; 4];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    MODE.store(text.get(..length).and_then(super::plan::number).unwrap_or(0), Relaxed);
    MENDS.iter().for_each(|mend| mend.set(None));
    LINE.clear();
    WAITED.store(0, Relaxed);
    let own = [&BEGUN, &NO_ROOM, &EQUAL, &HEALED, &LOUD, &CUT, &PASSES_DONE, &READ, &UNREAD, &APART, &UNLIKE];
    let rest = [&PUT, &SUM, &ABSENT, &STRAY, &UNTOLD, &STALE, &THINGS, &LOST, &STEPS_MAX, &MAX_US, &LIST_US];
    own.into_iter()
        .chain(rest)
        .chain([&FLOWN, &ABOARD, &LAST, &LAST_PARTS])
        .for_each(|own| own.store(0, Relaxed));
}

/// Those that are looked at, each with its place in `MENDS`.
fn mends() -> impl Iterator<Item = (usize, Mend)> {
    MENDS.iter().enumerate().filter_map(|(at, mend)| Some((at, mend.get()?)))
}

/// The one `look` is about, in that pass.
fn found(look: Look) -> Option<(usize, Mend)> {
    mends().find(|(_, mend)| self::look(mend, look.group) == look && look.group < mend.now.groups)
}

/// The sector at `place` is looked at: nobody else compares it. The same on every PC.
pub(super) fn is_on(place: usize) -> bool {
    mends().any(|(_, mend)| mend.place == place)
}

/// Some sector is: one PC's world is not everybody's yet.
pub(super) fn is_busy() -> bool {
    mends().next().is_some()
}

/// No sector is to stand before it opens (a test). The same on every PC.
pub(super) fn opens_all() -> bool {
    MODE.load(Relaxed) == EVERY
}

/// Every PC, in the step the sector at `place` opens without having been found equal: from the next step on all look at it, in
/// so many `groups`, and `judge`, who had it, says what is right.
pub(super) fn begin(place: usize, judge: u32, groups: u32) {
    if MODE.load(Relaxed) == 0 || !travel::others_are_there() || is_on(place) {
        return;
    }
    let Some(at) = MENDS.iter().position(|mend| mend.get().is_none()) else {
        return count(&NO_ROOM);
    };
    count(&BEGUN);
    let mend = Mend {
        place,
        judge,
        since: gate::tick(),
        pass: 0,
        now: Pass::new(groups.clamp(1, GROUPS)),
        from: 0,
        ships: 0,
        things: 0,
        made: 0,
        others: Heard::default(),
        is_lone: false,
        flown: Heard::default(),
        said: 0,
        found: 0,
    };
    pass(at, mend);
}

/// The next pass over the sector of `mend`, in the place `at`: its ships are listed now, and read from the next step on.
fn pass(at: usize, mend: Mend) {
    let from = os::performance_counter();
    let (ships, things) = equal::listed(key_of(&mend), &ALL[at]);
    LIST_US.fetch_max(us_since(from), Relaxed);
    HEARD[at].iter().for_each(|heard| heard.set(Heard::default()));
    LISTS[at].iter().for_each(|told| told.set(0));
    count(&PASSES_DONE);
    MENDS[at].set(Some(Mend {
        pass: mend.pass + 1,
        now: Pass::new(mend.now.groups),
        from: gate::tick(),
        ships,
        things,
        made: 0,
        others: Heard::default(),
        is_lone: false,
        flown: Heard::default(),
        said: 0,
        found: 0,
        ..mend
    }));
}

/// The key of its sector.
fn key_of(mend: &Mend) -> u64 {
    PLAN.named(mend.place).map_or(0, |(key, _)| key)
}

/// Every PC after step `tick`, in the same order: what was told is weighed, some ships are read, and the judge says what is to
/// be put. Somebody plays in the slots `there`.
pub(super) fn go(tick: u64, there: u32) {
    if !is_busy() {
        return;
    }
    let from = os::performance_counter();
    for (at, mend) in mends() {
        let has_judge = there >> (mend.judge - 1) & 1 == 1;
        if owner_now(key_of(&mend)) != 0 || !has_judge || travel::hurries() {
            count(&CUT); // its owner tells all of it, or everybody loads one PC's world
            MENDS[at].set(None);
        } else {
            weigh(tick, at, mend, there);
        }
    }
    let reads = |(_, mend): &(usize, Mend)| mend.from < tick && mend.now.next().is_some();
    for _ in 0..READINGS {
        // In the order they opened in, which is the same on every PC.
        let next = mends().filter(reads).min_by_key(|(_, mend)| (mend.since, mend.place));
        let Some((at, mend)) = next else { break };
        read(tick, at, mend);
    }
    let own = view_points::local_slot_now();
    for (at, mend) in mends().filter(|(_, mend)| mend.judge == own) {
        judge(tick, at, mend, there);
    }
    MAX_US.fetch_max(us_since(from), Relaxed);
}

/// Which groups were the same everywhere, by what was told up to now; then whether the pass is over, and the sector equal.
fn weigh(tick: u64, at: usize, mut mend: Mend, there: u32) {
    for group in 0..mend.now.read {
        if mend.now.is_judged(group) {
            continue;
        }
        if let Some(is_equal) = HEARD[at][group as usize].get().verdict(there) {
            APART.fetch_add((!is_equal).into(), Relaxed);
            mend.now.hears(group, is_equal);
        }
    }
    if mend.others.verdict(there) == Some(false) && !mend.is_lone {
        mend.is_lone = true;
        count(&THINGS);
    }
    MENDS[at].set(Some(mend));
    let end = mend.now.end();
    let is_flown = mend.flown.verdict(there) == Some(false);
    FLOWN.fetch_add((is_flown && end.is_some()).into(), Relaxed);
    let steps = tick.saturating_sub(mend.since);
    if end == Some(true) && !mend.is_lone && !is_flown {
        count(if mend.pass == 1 { &EQUAL } else { &HEALED });
        STEPS_MAX.fetch_max(steps, Relaxed);
        back::at_once(mend.place);
        return MENDS[at].set(None);
    }
    let patience = if travel::is_closed() { PATIENCE_CLOSED } else { PATIENCE };
    let is_late = steps > patience || mend.pass >= PASSES;
    // Nobody mends what is no ship, so another pass would find the same.
    if is_late || end == Some(true) && mend.is_lone {
        count(&LOUD); // it goes on as it is, and stays out of the step's check (`back`)
        return MENDS[at].set(None);
    }
    if end.is_some() {
        pass(at, mend);
    }
}

/// The ship with the runtime ID `runtime` is in the sector `key` still, and in no other ship.
pub(super) fn is_there(runtime: u64, key: u64) -> bool {
    registry::find(runtime).map(Address::of).is_some_and(|own| {
        local::sector_key(own.value()) == key && hangs::ship_over(hangs::parent_of(own)).is_none()
    })
}

/// One number of the ships of the sector `key` with a player in them, and of how many there are; 0: there are none.
fn flown(key: u64, tick: u64) -> u32 {
    let mut count = 0;
    for own in equal::with_players().map(|ship| ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>())
    {
        if is_there(own, key) && GROUP[..count].iter().all(|other| other.get() != own) {
            GROUP[count].set(own);
            count += 1;
        }
    }
    if count == 0 { 0 } else { mark(number(&GROUP[..count], tick).0, count) }
}

/// Which part of its group the ship `key` is read in.
pub(super) fn part_of(key: u64) -> u32 {
    (lockstep::mix(key) >> u32::BITS) as u32 % PARTS
}

/// The next reading of the sector of `mend`, in the place `at`.
fn read(tick: u64, at: usize, mut mend: Mend) {
    let Some(next) = mend.now.next() else { return };
    let key = key_of(&mend);
    let here = ALL[at][..mend.ships].iter().map(Cell::get);
    let of_group = |of: u32| {
        here.filter(move |&(ship, runtime)| {
            let is_flown = || {
                registry::find(runtime)
                    .map(Address::of)
                    .is_some_and(|ship| equal::with_players().any(|own| own == ship))
            };
            equal::group_of(ship, mend.now.groups) == of && is_there(runtime, key) && !is_flown()
        })
    };
    match next {
        Read::Group(group) => {
            let count = of_group(group).zip(&GROUP).map(|((_, runtime), to)| to.set(runtime)).count();
            let sum = number(&GROUP[..count], tick).0;
            let flown = if group == 0 { flown(key, tick) } else { 0 };
            tell_mark(&mend, group, mark(sum, count), flown);
        }
        Read::Ships(group, part) => {
            for (ship, runtime) in of_group(group).filter(|&(ship, _)| part_of(ship) == part) {
                GROUP[0].set(runtime);
                let (sum, parts) = number(&GROUP[..1], tick);
                match MADE[at].get(mend.made) {
                    Some(to) => to.set((group, Made { of: ship, sum, parts })),
                    None => count(&LOST),
                }
                mend.made = (mend.made + 1).min(CLOSE);
            }
        }
    }
    mend.now.did(next);
    MENDS[at].set(Some(mend));
    if let Read::Ships(group, _) = next
        && mend.now.waits_for(group)
        && mend.judge != view_points::local_slot_now()
    {
        tell_list(tick, at, &mend, group);
    }
}

/// One number of the ships `runtimes`, and two bits of each part; 0: they could not be read.
fn number(runtimes: &[Cell<u64>], tick: u64) -> (u32, u64) {
    if runtimes.is_empty() {
        return (1, 0);
    }
    READ.fetch_add(1, Relaxed);
    equal::number_of_all(runtimes, tick).unwrap_or_else(|| {
        count(&UNREAD);
        (0, 0)
    })
}

/// What a PC tells of a group whose so many `ships` have the number `sum`; never 0.
pub(super) fn mark(sum: u32, ships: usize) -> u32 {
    (lockstep::mix(u64::from(sum) << u32::BITS | ships as u64) >> u32::BITS) as u32 | 1
}

/// This PC tells its number of `group`, with the first one also that of all that is no ship, and that of the ships with a
/// player in them (`flown`).
fn tell_mark(mend: &Mend, group: u32, mark: u32, flown: u32) {
    let mut numbers: Numbers = [0; records::NUMBERS];
    numbers[0] = mark.into();
    numbers[THINGS_AT] = if group == 0 { mend.things.into() } else { 0 };
    numbers[FLOWN_AT] = flown.into();
    numbers[pieces::MORE] = MARK;
    numbers[pieces::PART] = look(mend, group).code();
    if !records::tell(records::MEND, &numbers) {
        count(&LOST);
    }
}

/// The look at `group` in this pass over the sector of `mend`.
fn look(mend: &Mend, group: u32) -> Look {
    Look {
        place: mend.place,
        since: low(mend.since, SINCE_BITS),
        pass: low(mend.pass.into(), PASS_BITS),
        group,
    }
}

/// What this PC has of the ships of `group`, in the order of their keys, as `equal::compare` wants them.
fn of_group(at: usize, mend: &Mend, group: u32) -> impl Iterator<Item = Made> {
    let all = &MADE[at][..mend.made];
    let next = move |after: Option<u64>| {
        let own = all.iter().map(Cell::get).filter(move |&(of, _)| of == group).map(|(_, made)| made);
        own.filter(|made| after.is_none_or(|after| made.of > after)).min_by_key(|made| made.of)
    };
    core::iter::successors(next(None), move |made| next(Some(made.of)))
}

/// This PC, which is not the judge's, tells him what it has of the ships of `group`.
fn tell_list(tick: u64, at: usize, mend: &Mend, group: u32) {
    let about = [0, LIST, look(mend, group).code()];
    let write = |room: &mut [u8]| equal::write(room, of_group(at, mend, group));
    if pieces::post_part(records::MEND, tick, about, write).is_none() {
        count(&LOST);
    }
}

/// The judge, after step `tick`: of each group all others there have told him he says which ships are put, or that none is.
fn judge(tick: u64, at: usize, mut mend: Mend, there: u32) {
    let others = there & !(1 << (mend.judge - 1));
    let is_due = |group: u32| {
        mend.now.waits_for(group)
            && mend.said >> group & 1 == 0
            && others & !LISTS[at][group as usize].get() == 0
    };
    let Some(group) = (0..mend.now.groups).find(|&group| is_due(group)) else {
        return;
    };
    let mut ships = [0; MOST];
    let mut many = 0;
    let all = FOUND[at][..mend.found].iter().map(Cell::get).filter(|&(of, _)| of == group);
    for (to, (_, ship)) in ships.iter_mut().zip(all) {
        *to = ship;
        many += 1;
    }
    let code = look(&mend, group).code();
    if !LINE.add(code as usize, &ships[..many], |_| false) {
        LOST.fetch_add((many != 0).into(), Relaxed);
        let mut numbers: Numbers = [0; records::NUMBERS];
        (numbers[3], numbers[pieces::MORE], numbers[pieces::PART]) = (tick, NONE, code);
        if !records::tell(records::MEND, &numbers) {
            return count(&LOST); // again after the next step
        }
    }
    mend.said |= 1 << group;
    MENDS[at].set(Some(mend));
}

/// The judge, after step `tick` and before his message for the next input: the next ships are written down, each when nothing
/// he told about it is on its way. One that is gone or can not be written is told as well, with no piece: the others wait for
/// the last.
pub(super) fn write(tick: u64) {
    for _ in 0..EACH_STEP {
        let Some(due) = LINE.first() else { return };
        let is_on = found(Look::of(due.place as u64)).is_some();
        if is_on && (records::free() == 0 || !pieces::small_ones_have_way()) {
            return;
        }
        let waits = is_on && !pieces::is_quiet(due.ship);
        if waits && WAITED.fetch_add(1, Relaxed) < WAITS {
            return;
        }
        WAITED.store(0, Relaxed);
        LINE.drop_first();
        if !is_on {
            continue;
        }
        let about = [due.ship, SHIP | due.follow << KIND_BITS, due.place as u64];
        let writes = |room: &mut [u8]| pieces::write_staying(room, due.ship, tick);
        let sent = if waits { None } else { pieces::post_part(records::MEND, tick, about, writes) };
        if sent.is_none() {
            count(&UNTOLD);
            let [ship, more, code] = about;
            if !records::tell(records::MEND, &[0, 0, 0, tick, ship, more, code, 0]) {
                count(&LOST);
            }
        }
    }
}

/// What a record says (`MARK` and those behind it).
const fn kind_of(numbers: &Numbers) -> u64 {
    numbers[pieces::MORE] & ((1 << KIND_BITS) - 1)
}

/// A record with these numbers names no piece.
pub(super) const fn names_none(numbers: &Numbers) -> bool {
    match kind_of(numbers) {
        MARK | NONE => true,
        SHIP => numbers[pieces::BYTES_AT] == 0,
        _ => false,
    }
}

/// Do a record of `slot`: every PC, between two steps.
pub(super) fn record(slot: u32, _: u8, numbers: &Numbers) {
    let look = Look::of(numbers[pieces::PART]);
    let Some((at, mut mend)) = found(look).filter(|_| (1..=PLAYERS_MAX as u32).contains(&slot)) else {
        return count(&STALE);
    };
    match kind_of(numbers) {
        MARK => {
            let to = &HEARD[at][look.group as usize];
            let mut heard = to.get();
            heard.hears(slot, numbers[0] as u32);
            to.set(heard);
            if look.group == 0 {
                mend.others.hears(slot, numbers[THINGS_AT] as u32);
                mend.flown.hears(slot, numbers[FLOWN_AT] as u32);
            }
        }
        LIST if mend.judge == view_points::local_slot_now() => {
            compare(slot, at, &mut mend, look.group, numbers)
        }
        SHIP => {
            put(slot, numbers);
            if numbers[pieces::MORE] >> KIND_BITS == 0 {
                mend.now.ends(look.group);
            }
        }
        NONE => mend.now.ends(look.group),
        _ => return,
    }
    MENDS[at].set(Some(mend));
}

/// The judge: `slot` has told what it has of the ships of `group`.
fn compare(slot: u32, at: usize, mend: &mut Mend, group: u32, numbers: &Numbers) {
    let Some(bytes) = pieces::fetch(slot, numbers) else {
        return count(&LOST);
    };
    let own = *mend;
    equal::compare(of_group(at, &own, group), equal::numbers(bytes), |ship, parts| {
        count(&UNLIKE);
        LAST.store(ship, Relaxed);
        LAST_PARTS.store(parts, Relaxed);
        if asks::wanted() {
            asks::of_ship(b'~', ship, own.pass, parts, u64::from(group));
        }
        let is_known = FOUND[at][..mend.found].iter().any(|known| known.get().1 == ship);
        // Without room it is found by the next pass.
        if let Some(to) = FOUND[at].get(mend.found).filter(|_| !is_known) {
            to.set((group, ship));
            mend.found += 1;
        }
    });
    let told = &LISTS[at][group as usize];
    told.set(told.get() | 1 << (slot - 1));
}

/// Every PC in the same step: the judge, `slot`, told what a ship is, and here it is made that.
fn put(slot: u32, numbers: &Numbers) {
    let key = numbers[pieces::KEY];
    // Also where the ship is not: what is forgotten of all sectors is forgotten on every PC or on none.
    let runtime = |ship: Address| ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    touches::begins_anew(&[Cell::new(leave::here(key).map_or(0, runtime))]);
    let Some(ship) = leave::here(key).filter(|_| !names_none(numbers)) else {
        return count(&ABSENT);
    };
    if owner_now(local::sector_key(ship.value())) != 0 {
        return count(&STRAY);
    }
    if equal::with_players().any(|own| own == ship) {
        return count(&ABOARD); // somebody went aboard since it was read
    }
    let Some([mark, _]) = pieces::put_staying(slot, numbers) else {
        return count(&ABSENT);
    };
    count(&PUT);
    SUM.store(super::again::sum(SUM.load(Relaxed), key, gate::tick(), mark), Relaxed);
}

/// The part of the `PERF_UNLIKE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    if MODE.load(Relaxed) == 0 {
        return;
    }
    for (name, value) in [
        ("sown_mn_begun", &BEGUN),
        ("sown_mn_no_room", &NO_ROOM),
        ("sown_mn_equal", &EQUAL),
        ("sown_mn_healed", &HEALED),
        ("sown_mn_loud", &LOUD),
        ("sown_mn_cut", &CUT),
        ("sown_mn_passes", &PASSES_DONE),
        ("sown_mn_read", &READ),
        ("sown_mn_unread", &UNREAD),
        ("sown_mn_apart", &APART),
        ("sown_mn_unlike", &UNLIKE),
        ("sown_mn_put", &PUT),
        ("sown_mn_absent", &ABSENT),
        ("sown_mn_aboard", &ABOARD),
        ("sown_mn_stray", &STRAY),
        ("sown_mn_untold", &UNTOLD),
        ("sown_mn_stale", &STALE),
        ("sown_mn_things", &THINGS),
        ("sown_mn_flown", &FLOWN),
        ("sown_mn_lost", &LOST),
        ("sown_mn_steps", &STEPS_MAX),
        ("sown_mn_us", &MAX_US),
        ("sown_mn_list_us", &LIST_US),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.u64("sown_mn_now", mends().count() as u64);
    row.hex64("sown_mn_sum", SUM.load(Relaxed));
    row.hex_u64("sown_mn_last", LAST.load(Relaxed));
    row.hex_u64("sown_mn_parts", LAST_PARTS.load(Relaxed));
}
