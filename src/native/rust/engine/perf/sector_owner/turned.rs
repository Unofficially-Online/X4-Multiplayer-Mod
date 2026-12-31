//! WHO LOOKS AT A PART THAT TURNS SAYS WHERE IT STANDS, and the others take it. X4 lets a part turn from the moment an event
//! begins it (`loops`), and nobody was told of that moment. So behind an opening every PC put such parts into a row all
//! share, also the PC whose player had them on the screen: the works of a factory beside them, or a radar on their own ship,
//! stood elsewhere from one picture to the next, once, by half a round at most. The owner's rule (29 Dec): on a player's own
//! ship, and on what it is docked at or near, nothing may jump; far things may.
//!
//! So what repeats itself and is not in the row is told, by the part's place in its thing, its state and the moment it began:
//! with each ship that crosses out of an owner's sector (`pieces`), and, when a sector is handed over, by the PCs whose
//! players are in it, soon behind that and every `EVERY` steps until it opens, when it is another than was told
//! (`records::TURNED`). The bodies are posed with that moment on every PC (`loops::behind`), and the PC that told it moves
//! nothing. WHO IS HEARD: of a thing players are in, a ship or the part of a station it is docked at, the PC of the first of
//! them, and no other. Of all else its sector's owner, when that player is there: they were there before the others. What the
//! owner does not name is in the row there. While the owner has said nothing the others are heard.
//! WHAT NOBODY TOLD goes into the row, but not before `ROW_FROM` steps behind the hand-over, for until then it may be on its way.
//! WHAT AN EVENT BEGINS ON A PLAYER'S OWN SHIP BEHIND ALL THAT is told when a posing finds it, and stays as it is there.
//! Told ones are kept for a while, and until their sector has been open for a while: all PCs have them so by then.
//!
//! In `PERF_FRESH`, the same on every PC: `sown_gy_told`, things that were told, above 0 says that this stands; `_sum`, a
//! number of them; `_refused`, those told by somebody who is not heard; `_late`, records about a sector that was open
//! already; `_full`, things without room, and `_lost`, records that are none: these two must stay 0. Each PC's own: `_sent`
//! and `_unsent`, records of this PC, and those that did not go or things one had no room for; `_taken`, things whose parts were
//! put as another PC said. WHAT JUMPED FOR THIS PC'S PLAYER, how many parts and the farthest in thousandths of a round, 500 at
//! most: `sown_gy_own` and `_own_most`, on what they are in, goal 0; `_beside` and `_beside_most`, on what is nearby or in one
//! with that, goal 0 on the PC whose player was there first; `_seen` and `_seen_most`, on what else they see in their sector.
//! What X4 only moved on by whole rounds is put, and does not count: it stands where it stood. MEASURED (crowd101-0562): with
//! those 56 parts had been counted as `_beside` on the PC that was there first, and nothing said what they were on. So in the log
//! of a test each such thing is named: `Y1` on what the player is in, `Y2` nearby, `Y3` farther off, with what `word` says.
//! `_us`: the longest look. Not covered: what a factory begins in the few steps between the last word of it and the opening; two
//! players in one part of a station, of whom the second takes what the first one's PC says; and somebody who joins while others
//! play: their PC has made all parts anew by itself.
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::{Address, Cell, Row, gate, os, registry};

use super::attention::{self, IN_SECTOR, NEARBY, are_together, chain, runtime_of};
use super::events::count;
use super::plan::NAMED_MAX;
use super::records::{self, Numbers};
use super::travel::{self, MET};
use super::values::Reader;
use super::{
    Decides, PLAN, asks, built, decides, equal, leave, local, loops, owner_now, pieces, poses, scans,
};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};

/// So many steps behind a hand-over what turns there is told first,
const FIRST: u64 = 1;
/// and so many lie between two looks for what is another since,
const EVERY: u64 = 25;
/// so many looks at most,
const LOOKS: u64 = 40;
/// and so many steps later than the owner the others look.
const BEHIND: u64 = 10;
/// From so many steps behind a hand-over on what nobody told is in the row.
pub(super) const ROW_FROM: u64 = 20;
/// Told ones are kept for so many steps at least, and until their sector has been open for as long, if it waits for that.
const KEPT: u64 = 100;
/// Things one record tells of, at most,
const EACH: usize = 1 << 9;
/// things that are kept,
const THINGS: usize = 1 << 11;
/// and parts of all of them.
const PARTS: usize = 1 << 15;
/// What a record's piece begins with: it is never empty.
const HEAD: [u8; 4] = *b"TURN";
/// In a record: it is about the ship its player is in, and the sector may be everybody's.
const SHIP: u64 = 1;

/// A thing that was told.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Thing {
    /// Its key,
    pub(super) key: u64,
    /// the slot of who told it,
    pub(super) by: u32,
    /// in which step,
    pub(super) tick: u64,
    /// whether all PCs heard it, or this one alone knows what it has just told,
    pub(super) is_heard: bool,
    /// where its parts begin in the table,
    first: usize,
    /// and how many they are.
    count: usize,
}

/// What was told: things, and the parts of each one behind the other.
pub(super) struct Table<const T: usize, const P: usize> {
    /// The things, in the order of their parts,
    things: [Cell<Thing>; T],
    /// how many,
    used: AtomicUsize,
    /// each part's name (`loops::away`) and the moment it began,
    parts: [Cell<(u64, u64)>; P],
    /// and how many.
    parts_used: AtomicUsize,
}

impl<const T: usize, const P: usize> Table<T, P> {
    /// Nothing yet.
    pub(super) const fn new() -> Self {
        Self {
            things: [const { Cell::new(Thing { key: 0, by: 0, tick: 0, is_heard: false, first: 0, count: 0 }) };
                T],
            used: AtomicUsize::new(0),
            parts: [const { Cell::new((0, 0)) }; P],
            parts_used: AtomicUsize::new(0),
        }
    }

    /// The things there are.
    fn all(&self) -> impl Iterator<Item = Thing> {
        self.things[..self.used.load(Relaxed)].iter().map(Cell::get)
    }

    /// The thing with this key.
    pub(super) fn of(&self, key: u64) -> Option<Thing> {
        self.all().find(|own| own.key == key)
    }

    /// When the part `name` of `thing` began; None: nothing was told of it.
    pub(super) fn start(&self, thing: &Thing, name: u64) -> Option<f64> {
        let parts = self.parts.get(thing.first..thing.first + thing.count)?;
        parts.iter().map(Cell::get).find(|own| own.0 == name).map(|own| f64::from_bits(own.1))
    }

    /// Only the things `stays` says yes to are left.
    pub(super) fn keep(&self, mut stays: impl FnMut(&Thing) -> bool) {
        let (mut used, mut parts) = (0, 0);
        for at in 0..self.used.load(Relaxed) {
            let own = self.things[at].get();
            if !stays(&own) {
                continue;
            }
            for part in 0..own.count {
                self.parts[parts + part].set(self.parts[own.first + part].get());
            }
            self.things[used].set(Thing { first: parts, ..own });
            used += 1;
            parts += own.count;
        }
        self.used.store(used, Relaxed);
        self.parts_used.store(parts, Relaxed);
    }

    /// These `parts` of the thing `own` were told, in place of what was told of it before. False: no room.
    pub(super) fn put(&self, own: Thing, parts: impl Iterator<Item = (u64, u64)>) -> bool {
        self.keep(|other| other.key != own.key);
        let (at, first) = (self.used.load(Relaxed), self.parts_used.load(Relaxed));
        let mut count = 0;
        for part in parts {
            let Some(to) = self.parts.get(first + count) else { return false };
            to.set(part);
            count += 1;
        }
        let Some(to) = self.things.get(at) else { return false };
        to.set(Thing { first, count, ..own });
        self.used.store(at + 1, Relaxed);
        self.parts_used.store(first + count, Relaxed);
        true
    }
}

impl Thing {
    /// The thing `key`, told by the PC of the slot `by` in step `tick`.
    pub(super) const fn told(key: u64, by: u32, tick: u64, is_heard: bool) -> Self {
        Self { key, by, tick, is_heard, first: 0, count: 0 }
    }
}

/// See `Table`.
static TABLE: Table<THINGS, PARTS> = Table::new();
/// The step in which the sector at a place was handed over and since which it waits to open; 0: it does not,
static HANDED: [Cell<u64>; NAMED_MAX] = [const { Cell::new(0) }; NAMED_MAX];
/// that in which it opened last,
static OPENED: [Cell<u64>; NAMED_MAX] = [const { Cell::new(0) }; NAMED_MAX];
/// whether its owner said where parts stand since it was handed over: what the owner did not name is in the row there,
static IS_SPOKEN: [Cell<bool>; NAMED_MAX] = [const { Cell::new(false) }; NAMED_MAX];
/// and a number of what this PC told of it last.
static LAST: [Cell<u64>; NAMED_MAX] = [const { Cell::new(0) }; NAMED_MAX];
/// A posing found something on this player's own ship that is not in the row, and nobody knows of it.
static IS_ASKED: AtomicBool = AtomicBool::new(false);

/// See the head.
static TOLD: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static REFUSED: AtomicU64 = AtomicU64::new(0);
static LATE: AtomicU64 = AtomicU64::new(0);
static FULL: AtomicU64 = AtomicU64::new(0);
static LOST: AtomicU64 = AtomicU64::new(0);
static SENT: AtomicU64 = AtomicU64::new(0);
static UNSENT: AtomicU64 = AtomicU64::new(0);
static TAKEN: AtomicU64 = AtomicU64::new(0);
static US: AtomicU64 = AtomicU64::new(0);
/// On what a player is in, on what is nearby, and on what else they see: how many parts jumped,
static JUMPED: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// and the farthest.
static MOST: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// Another session begins.
pub(super) fn forget() {
    TABLE.keep(|_| false);
    [&HANDED, &OPENED, &LAST].into_iter().flatten().for_each(|own| own.set(0));
    IS_SPOKEN.iter().for_each(|own| own.set(false));
    IS_ASKED.store(false, Relaxed);
    let all = [&TOLD, &SUM, &REFUSED, &LATE, &FULL, &LOST, &SENT, &UNSENT, &TAKEN, &US];
    all.into_iter().chain(&JUMPED).chain(&MOST).for_each(|own| own.store(0, Relaxed));
}

/// The player in `slot` is in the live thing `own`, or on it.
fn is_in(slot: u32, own: Address) -> bool {
    let player = scans::player_in(slot);
    !player.is_null() && chain(player).any(|at| at == own)
}

/// The first of the players in the live thing `own`: the PC of that one is heard of it, and no other. Who has left the game is in
/// it still, but has no PC. None: nobody is in it.
fn first_in(own: Address) -> Option<u32> {
    (1..=PLAYERS_MAX as u32).find(|&slot| travel::is_there(slot) && is_in(slot, own))
}

/// Where a part of a thing is to stand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Place {
    /// Where it stands,
    Stays,
    /// in the row,
    Row,
    /// or where it stands when it began at this moment.
    From(f64),
}

/// What is known of where the parts of a thing are to stand.
#[derive(Clone, Copy, Debug)]
pub(super) struct Known {
    /// This PC is heard of the thing, for its player is in it.
    pub(super) is_led: bool,
    /// What was told of it, and whether this PC did.
    pub(super) told: Option<(Thing, bool)>,
    /// What nobody told goes into the row.
    pub(super) to_row: bool,
}

impl Known {
    /// Nobody is asked, and all goes into the row.
    pub(super) const NOTHING: Self = Self { is_led: false, told: None, to_row: true };

    /// See `Place`: the part whose moment `start` gives of what was told.
    pub(super) fn place(&self, start: impl FnOnce(&Thing) -> Option<f64>) -> Place {
        if self.is_led {
            return Place::Stays;
        }
        match self.told.and_then(|(own, is_ours)| Some((start(&own)?, is_ours))) {
            // It began anew since, perhaps, and this PC tells that next; when it is too late for that, all go by what was heard.
            Some((_, true)) if !self.to_row => Place::Stays,
            Some((start, _)) => Place::From(start),
            None if self.to_row => Place::Row,
            None => Place::Stays,
        }
    }

    /// The part `name` as it was told.
    pub(super) fn of(&self, name: u64) -> Place {
        self.place(|own| TABLE.start(own, name))
    }

    /// What only starts up goes on at once: somebody else has it further, or nobody looks.
    pub(super) const fn goes_on(&self) -> bool {
        !self.is_led && (self.to_row || matches!(self.told, Some((_, false))))
    }
}

/// What is known of the live thing `own` with this `key`; `is_open`: it is in a place that is everybody's.
pub(super) fn known(own: Address, key: u64, is_open: bool) -> Known {
    let here = view_points::local_slot_now();
    let is_settled = || {
        let sector = local::sector_key(own.value());
        let handed = PLAN.place_of(sector).and_then(|place| Some((place, waits_since(place)?)));
        // Who looks at it tells it with the next look.
        handed.is_some_and(|(place, handed)| gate::tick() >= handed + ROW_FROM && !looks_at(sector, place))
    };
    let told = TABLE.of(key).filter(|told| told.is_heard || !is_open).map(|told| (told, told.by == here));
    let is_led = super::is_near() && first_in(own) == Some(here);
    Known { is_led, told, to_row: is_open || is_settled() }
}

/// This PC is the one that is heard of what nobody is in, in the sector `sector` at `place`, which was handed over: its player is
/// there, and it is the owner's PC, or the owner has said nothing.
fn looks_at(sector: u64, place: usize) -> bool {
    let here = view_points::local_slot_now();
    let player = scans::player_in(here);
    !player.is_null()
        && local::sector_key(player.value()) == sector
        && (owner_now(sector) == here || !IS_SPOKEN[place].get())
}

/// So many parts of the live thing `own` with this `key` were `put` as `known`, and `many` of them stand elsewhere now, the
/// farthest by `most` thousandths of a round.
pub(super) fn moved(own: Address, key: u64, [put, many]: [u64; 2], most: u64, known: &Known) {
    if put != 0 && matches!(known.told, Some((_, false))) {
        count(&TAKEN);
    }
    if many == 0 {
        return;
    }
    let here = view_points::local_slot_now();
    let player = scans::player_in(here);
    if player.is_null() || local::sector_key(player.value()) != local::sector_key(own.value()) {
        return;
    }
    let level = attention::here(own);
    let how = if is_in(here, own) {
        0
    } else if level >= NEARBY || are_together(player, own) {
        1
    } else if level > IN_SECTOR {
        2
    } else {
        return;
    };
    JUMPED[how].fetch_add(many, Relaxed);
    MOST[how].fetch_max(most, Relaxed);
    if asks::wanted() {
        let by = known.told.map(|(_, is_ours)| is_ours);
        asks::of_things(LETTER, how as u64 + 1, |write| write(key, word(many, most, by).into()));
    }
}

/// The letter of a test's lines about what jumped: `Y1` on what a player is in, `Y2` nearby, `Y3` farther off.
const LETTER: u8 = b'Y';

/// What such a line says of a thing: how far (nine bits), whether this PC told of it (2), another one (1) or nobody, and how many
/// parts (31: or more).
pub(super) fn word(many: u64, most: u64, by_us: Option<bool>) -> u16 {
    let by = by_us.map_or(0, |is_ours| 1 + u16::from(is_ours));
    (most.min(0x1ff) as u16) << 7 | by << 5 | many.min(31) as u16
}

/// A posing found a part on a thing with this PC's player in it that is not in the row, and began at `start`: it is told next,
/// unless it was.
pub(super) fn asks(known: &Known, name: u64, start: f64) {
    let told = known.told.and_then(|(own, _)| TABLE.start(&own, name));
    if told.map(f64::to_bits) != Some(start.to_bits()) {
        IS_ASKED.store(true, Relaxed);
    }
}

/// Every PC in the same step: the sector at `place` was handed over and waits to open. What was told of things in it before is
/// over.
pub(super) fn handed(place: usize) {
    let Some((sector, _)) = PLAN.named(place) else { return };
    let is_there =
        |own: &Thing| leave::here(own.key).is_some_and(|thing| local::sector_key(thing.value()) == sector);
    TABLE.keep(|own| !is_there(own));
    HANDED[place].set(gate::tick());
    IS_SPOKEN[place].set(false);
    LAST[place].set(0);
}

/// The step in which the sector at `place` was handed over; None: it does not wait to open. The same on every PC.
fn waits_since(place: usize) -> Option<u64> {
    Some(HANDED[place].get()).filter(|&handed| handed != 0 && equal::is_standing(place))
}

/// Every PC in the same step: it is everybody's.
pub(super) fn opens(place: usize) {
    HANDED[place].set(0);
    OPENED[place].set(gate::tick());
}

/// Write what turns on the things `runtimes` and is not in the row into `room`, for those this PC is heard of; the bytes, None: no
/// room.
pub(super) fn write(runtimes: &[u64], room: &mut [u8]) -> Option<usize> {
    let here = view_points::local_slot_now();
    let player = scans::player_in(here);
    if player.is_null() || !loops::is_whole() {
        return Some(0);
    }
    let sector = local::sector_key(player.value());
    let mut used = 0;
    for &runtime in runtimes {
        let Some(own) = registry::find(runtime).map(Address::of) else { continue };
        if !loops::can_turn(own) || local::sector_key(own.value()) != sector {
            continue;
        }
        let Some(key) = leave::key_with_drones(runtime) else { continue };
        let mut writer = One::begins(room.get_mut(used..)?, key)?;
        loops::away(own, |name, start| writer.part(name, start));
        let bytes = writer.ends()?;
        if bytes != 0 && first_in(own).is_none_or(|first| first == here) {
            used += bytes;
        }
    }
    Some(used)
}

/// One thing as it is written: its key, how many parts, and of each its name and the moment it began.
pub(super) struct One<'a> {
    /// The room,
    room: &'a mut [u8],
    /// parts written,
    count: usize,
    /// and whether all had room.
    is_whole: bool,
}

impl<'a> One<'a> {
    /// Bytes ahead of the parts,
    const HEAD: usize = 12;
    /// and of each of them.
    const PART: usize = 16;

    /// The thing `key`; None: no room.
    pub(super) fn begins(room: &'a mut [u8], key: u64) -> Option<Self> {
        room.get_mut(..Self::HEAD)?.split_at_mut(8).0.copy_from_slice(&key.to_le_bytes());
        Some(Self { room, count: 0, is_whole: true })
    }

    /// One part more.
    pub(super) fn part(&mut self, name: u64, start: f64) {
        let at = Self::HEAD + self.count * Self::PART;
        let Some(to) = self.room.get_mut(at..at + Self::PART) else {
            self.is_whole = false;
            return;
        };
        let (one, two) = to.split_at_mut(8);
        one.copy_from_slice(&name.to_le_bytes());
        two.copy_from_slice(&start.to_bits().to_le_bytes());
        self.count += 1;
    }

    /// Its bytes; 0: it has no part to tell of, None: no room.
    pub(super) fn ends(self) -> Option<usize> {
        self.room.get_mut(8..Self::HEAD)?.copy_from_slice(&(self.count as u32).to_le_bytes());
        let bytes = if self.count == 0 { 0 } else { Self::HEAD + self.count * Self::PART };
        self.is_whole.then_some(bytes)
    }
}

/// `each` thing in the `bytes` of `write`: its key and its parts. False: they are not whole.
pub(super) fn read<'a>(bytes: &'a [u8], mut each: impl FnMut(u64, Parts<'a>)) -> bool {
    let mut from = Reader(bytes);
    while !from.0.is_empty() {
        let head = from.long().zip(from.word());
        let parts = head.and_then(|(_, count)| from.bytes((count as usize).checked_mul(One::PART)?));
        let Some(((key, _), parts)) = head.zip(parts) else { return false };
        each(key, Parts(Reader(parts)));
    }
    true
}

/// The parts of a thing that was told.
pub(super) struct Parts<'a>(Reader<'a>);

impl Iterator for Parts<'_> {
    type Item = (u64, u64);

    fn next(&mut self) -> Option<(u64, u64)> {
        self.0.long().zip(self.0.long())
    }
}

/// `slot` is heard of a thing in a sector of `owner`, who has spoken or not; `first`: the first of those who are in it.
pub(super) fn is_heard(slot: u32, first: Option<u32>, owner: u32, is_spoken: bool) -> bool {
    first.map_or(slot == owner || !is_spoken, |first| first == slot)
}

/// Every PC in the same step, between two: `slot` told these `bytes` of things in a sector of `owner`, who has spoken or not.
/// They stand so from now on.
fn take(slot: u32, [owner, is_spoken]: [u32; 2], bytes: &[u8]) {
    let tick = gate::tick();
    let is_whole = read(bytes, |key, parts| {
        let own = leave::here(key);
        if !is_heard(slot, own.and_then(first_in), owner, is_spoken != 0) {
            return count(&REFUSED);
        }
        if !TABLE.put(Thing::told(key, slot, tick, true), parts) {
            count(&FULL);
        }
        count(&TOLD);
        SUM.store(built::more(SUM.load(Relaxed), key, slot.into(), tick), Relaxed);
        if let Some(own) = own {
            loops::as_told(own, key);
        }
    });
    if !is_whole {
        count(&LOST);
    }
}

/// Every PC in the same step, between two: the PC of `slot` told this with a ship that crosses, or is put once more.
pub(super) fn comes_with(slot: u32, bytes: &[u8]) {
    take(slot, [slot, 1], bytes);
}

/// Every PC in the record's step, between two: X4's functions run as they are already.
pub(super) fn record(slot: u32, _: u8, numbers: &Numbers) {
    let sector = numbers[pieces::KEY];
    let is_ship = numbers[pieces::MORE] == SHIP;
    if !is_ship && decides(sector) == Decides::Everyone {
        return count(&LATE); // all of it is in the row, on the PC that told it, too
    }
    let Some(bytes) = pieces::fetch(slot, numbers).and_then(|bytes| bytes.strip_prefix(&HEAD)) else {
        return count(&LOST);
    };
    let place = PLAN.place_of(sector).filter(|_| !is_ship);
    let owner = if is_ship { slot } else { owner_now(sector) };
    if slot == owner
        && let Some(place) = place.filter(|&place| !IS_SPOKEN[place].get())
    {
        IS_SPOKEN[place].set(true);
        // What others told before is not so for the one who was there before them.
        let is_others = |own: &Thing| {
            own.by != owner
                && leave::here(own.key).is_some_and(|thing| {
                    PLAN.place_of(local::sector_key(thing.value())) == Some(place)
                        && first_in(thing).is_none()
                })
        };
        TABLE.keep(|own| !is_others(own));
    }
    let is_spoken = is_ship || place.is_some_and(|place| IS_SPOKEN[place].get());
    take(slot, [owner, is_spoken.into()], bytes);
}

/// This PC tells what turns on the first `many` things in `MET`, in the sector `sector`, unless it is what `last` says. With
/// nothing to tell it says that, if it `must`.
fn tell(tick: u64, [sector, more]: [u64; 2], many: usize, must: bool, last: &Cell<u64>) {
    let mut things = [0; EACH];
    let things = &mut things[..many.min(EACH)];
    things.iter_mut().zip(&MET).for_each(|(to, own)| *to = own.get());
    let mut mark = 0;
    let sent = pieces::post(records::TURNED, tick, [sector, more], |room| {
        let (head, rest) = room.split_at_mut_checked(HEAD.len())?;
        head.copy_from_slice(&HEAD);
        let bytes = write(things, rest).filter(|&bytes| must || bytes != 0)?;
        mark = pieces::digest(&room[..HEAD.len() + bytes]);
        if mark == last.get() {
            return None;
        }
        // From here on this PC leaves them as they are: the others put them so when they hear of it.
        read(&room[HEAD.len()..][..bytes], |key, parts| {
            if TABLE.of(key).is_none() {
                TABLE.put(Thing::told(key, view_points::local_slot_now(), tick, false), parts);
            }
        });
        Some(HEAD.len() + bytes)
    });
    match sent {
        Some(_) => {
            last.set(mark);
            count(&SENT);
        }
        None if mark != 0 && mark != last.get() => count(&UNSENT),
        None => (),
    }
}

/// `own` goes into `MET` behind the `many` that are there, if this PC is heard of it (`looks`: of what nobody is in, too) and
/// something turns on it that is not in the row; how many then.
fn notes(own: Address, many: usize, looks: bool) -> usize {
    let runtime = runtime_of(own);
    let is_known = MET[..many].iter().any(|at| at.get() == runtime);
    let is_heard = || first_in(own).map_or(looks, |first| first == view_points::local_slot_now());
    if is_known || !loops::is_away(own) || !is_heard() {
        return many;
    }
    if many >= EACH {
        count(&UNSENT);
        return many;
    }
    MET[many].set(runtime);
    many + 1
}

/// A PC looks at the sector its player is in, `since` so many steps after it was handed over. The owner's looks come first, so
/// that nobody else says where the parts stand that the owner's player sees.
pub(super) fn is_due(since: u64, is_owner: bool) -> bool {
    let on = since.checked_sub(if is_owner { FIRST } else { FIRST + BEHIND });
    on.is_some_and(|on| on.is_multiple_of(EVERY) && on / EVERY < LOOKS)
}

/// Every PC after step `tick`, before all bodies that are due are posed.
pub(super) fn go(tick: u64) {
    if !super::is_near() || !loops::is_whole() {
        return;
    }
    if tick.is_multiple_of(KEPT) {
        TABLE.keep(|own| !is_over(own, tick));
    }
    let here = view_points::local_slot_now();
    let player = scans::player_in(here);
    let sector = if player.is_null() { 0 } else { local::sector_key(player.value()) };
    let Some(place) = PLAN.place_of(sector).filter(|_| sector != 0) else { return };
    if IS_ASKED.swap(false, Relaxed) {
        let many =
            chain(player).filter(|&own| loops::can_turn(own)).fold(0, |many, own| notes(own, many, false));
        tell(tick, [sector, SHIP], many, false, &Cell::new(0));
    }
    let is_owner = owner_now(sector) == here;
    if !waits_since(place).is_some_and(|handed| is_due(tick.saturating_sub(handed), is_owner)) {
        return;
    }
    let from = os::performance_counter();
    let looks = looks_at(sector, place);
    let mut many = 0;
    poses::each_body(|_, _, own| {
        if local::sector_key(own.value()) == sector {
            many = notes(own, many, looks);
        }
    });
    tell(tick, [sector, 0], many, is_owner, &LAST[place]);
    US.fetch_max(pieces::us_since(from), Relaxed);
}

/// `own` is as told on every PC by now, or its thing is gone. The same on every PC.
fn is_over(own: &Thing, tick: u64) -> bool {
    let Some(thing) = leave::here(own.key) else { return true };
    let place = PLAN.place_of(local::sector_key(thing.value()));
    let opened = place.map_or(0, |place| OPENED[place].get());
    is_old(place.is_some_and(|place| waits_since(place).is_some()), [opened, own.tick], tick)
}

/// What was told in step `told` is not asked for any more: its sector does not wait to open (`waits`) and did not open just now.
/// In a sector with an owner nothing is posed anew but what came with a ship, soon behind that.
pub(super) fn is_old(waits: bool, [opened, told]: [u64; 2], tick: u64) -> bool {
    !waits && tick > told.max(opened) + KEPT
}

/// The part of the `PERF_FRESH` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_gy_told", &TOLD),
        ("sown_gy_refused", &REFUSED),
        ("sown_gy_late", &LATE),
        ("sown_gy_full", &FULL),
        ("sown_gy_lost", &LOST),
        ("sown_gy_sent", &SENT),
        ("sown_gy_unsent", &UNSENT),
        ("sown_gy_taken", &TAKEN),
        ("sown_gy_own", &JUMPED[0]),
        ("sown_gy_own_most", &MOST[0]),
        ("sown_gy_beside", &JUMPED[1]),
        ("sown_gy_beside_most", &MOST[1]),
        ("sown_gy_seen", &JUMPED[2]),
        ("sown_gy_seen_most", &MOST[2]),
        ("sown_gy_us", &US),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_gy_sum", SUM.load(Relaxed));
}
