//! Whom the radars of a sector knew when it was handed over. A radar that begins anew (`radars`) knows nobody, so at its first
//! look everybody is new, and X4 tells its pilot of each enemy it sees. In a battle that is a flood. MEASURED (near45f-shots,
//! shipped43f, near41-shots, near43-shots, near46f-shots): the 700 radars of a battle's sector knew some 400,000 contacts, and
//! at their first look behind the opening, all in one step, at least 15,474 calls of scripts were this one event; at the nine
//! looks behind it 0 to 163 were. That step and the next took 2.0 to 3.1 s on both PCs, and 464 ships chose a target anew.
//!
//! So the radars keep whom they know. The owner tells it with the people of the sector (`travel`), which is what each pilot knew when
//! his script ended. Every PC keeps that, puts exactly that in when the sector is handed over and once more when it opens, for
//! between the two nobody hears of a look, and the first look tells what is news since then. The owner puts in what he told,
//! too, not what his radars know by then.
//! - THE FORM: the keys of the things these radars know and no record of this hand-over has told of, then for each radar its own key
//!   and a bit for each thing told so far, as what is otherwise than with the radar before: ships side by side see much the same,
//!   and what is the same packs to nothing. MEASURED (near45f-shots): a battle's people go in 24 records.
//! - THE ORDER is each PC's own: X4 searches such a list by its runtime IDs, and keeps nothing of a contact but that ID (READING,
//!   0x10acd70).
//! - WHAT IS NOT HERE YET when it is told of may be made some steps later, before the sector opens. Its key stays, and it is looked
//!   for again when the list is put in. MEASURED (s4-0557b-12-ring3): five things a turn made in 9,614 were not there when
//!   the two other PCs heard of them. They were dropped, so their radars began with 137 contacts fewer than the owner's, at the
//!   hand-over and again at the opening. What never comes is missing in this PC's lists alone.
//! - WHAT IS MADE ANEW in between has another runtime ID by then, which the lists get before they are put in: see `remade`.
//! - WHAT HAS NO KEY all PCs know, the small traffic, is told by nobody, and new for the owner's radars as well.
//! - WHO IS NOT TOLD begins anew as before, knowing nobody, on every PC: who came in since, everybody in a resync, and whoever finds
//!   no room here. The room goes by what was told, so it is the same on every PC.
//!
//! The same on every PC, or this does not do what it says: `sown_rw_told`, radars told; `sown_rw_put` and `sown_rw_sum`, contacts put
//! in and one number made of them, each of which would have been news; `sown_rw_anew`, radars of such sectors nobody was told
//! of; `sown_rw_full`, those without room, or whose records before did not come; `sown_rw_news` and `sown_rw_news_sum`, contacts
//! that were new at the first look behind an opening, while the sector is everybody's. With an owner again each PC's radars look
//! when they look: MEASURED (scan215-share-0558), in a sector that was open for 74 steps one radar had not looked on either PC,
//! and did so later, in another step on each.
//! `sown_rw_still` and `sown_rw_still_sum`, the same on every PC: radars that had not looked `LOOKS_WITHIN` steps behind an
//! opening, for X4 does not come to them. MEASURED (six openings of four games): one PC heard of 31 to 114 contacts fewer
//! than the others, nearly always the one that had owned the sector, and mostly of about half as many hundreds of steps later.
//! INFERENCE: one ship each time that X4's scan did not find there, neither as one who looks nor as one who is seen.
//! `sown_rw_still_last` names the last ones, in each PC's own order: `step:ship:what it hangs on:how near
//! somebody is to that`. X4's scan takes only zones whose nearness rose above 7 (READING), so 7 or less there says why.
//! Each PC's own: `sown_rw_lacks`, things told of that were not here then; `sown_rw_late`, contacts put in that came later than
//! that; `sown_rw_nameless`, things without a key; `sown_rw_bytes`; `sown_rw_us`, the longest time in one step.
//! Not covered: what a radar looks for beside ships, what lies about: that begins anew as before.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::c::slice_mut;
use x4::data::{component, vector};
use x4::{Address, Cell, Row, gate, lockstep, os, registry};

use super::events::count;
use super::lasts::Lasts;
use super::values::Reader;
use super::{attention, first_looks, leave, local, people_list, pieces, radars, remade, travel};
use crate::determinism::attention::view_points::PLAYERS_MAX;

/// X4 puts one more at the end of a full list: the list, its end, the new one.
type GrowFn = extern "C" fn(Address, Address, Address) -> usize;

/// Bytes of a key.
const LONG: usize = size_of::<u64>();
/// Bytes in front of the keys: how many were told before, and how many come.
const HEAD: usize = 2 * size_of::<u32>();
/// No sector's place in the plan.
const NO_PLACE: usize = usize::MAX;
/// Things the radars of one sector know, at most: a battle's has some 2,000. Nobody is told of more.
pub(super) const THINGS: usize = 1 << 12;
/// The bits of all of them.
const WORDS: usize = THINGS / u64::BITS as usize;
/// Places to find a thing by its runtime ID, four for each.
pub(super) const SLOTS: usize = THINGS * 4;
/// In a place: a thing without a key.
const NAMELESS: u32 = u32::MAX;
/// Radars of all sectors that wait to open, at most,
const RADARS: usize = 1 << 13;
/// and what they know together.
const CONTACTS: usize = 1 << 20;
/// Steps behind an opening within which every radar X4 comes to has looked: it is due after ten, and X4 is once around the
/// sectors in some ten more (READING). A sector that opens stays open longer: 67 steps at least in five games (MEASURED).
pub(super) const LOOKS_WITHIN: u64 = 40;

/// What one radar knew.
#[derive(Clone, Copy)]
struct Radar {
    /// Its sector's place in the plan,
    place: usize,
    /// and the key of its ship or station.
    key: u64,
    /// Its contacts begin there: so many are here, by their runtime IDs,
    from: usize,
    count: usize,
    /// and so many were told, which is the room they have. Those that are not here stand behind the others, by their keys.
    room: usize,
    /// One number made of those that are here.
    sum: u64,
}

/// Nobody's radar.
const NOBODYS: Radar = Radar { place: 0, key: 0, from: 0, count: 0, room: 0, sum: 0 };

/// What radars knew, until their sectors open.
pub(super) struct Kept<const R: usize, const C: usize> {
    radars: [Cell<Radar>; R],
    contacts: [Cell<u64>; C],
    /// How many of both are in use.
    used: Cell<[usize; 2]>,
}

impl<const R: usize, const C: usize> Kept<R, C> {
    /// Nobody's.
    pub(super) const fn new() -> Self {
        Self {
            radars: [const { Cell::new(NOBODYS) }; R],
            contacts: [const { Cell::new(0) }; C],
            used: Cell::new([0; 2]),
        }
    }

    /// The radar of `key` in the sector at `place` knew the first `told` of `contacts`, those that are `Here::NOT_YET` in front.
    /// False: no room.
    pub(super) fn keep<'a>(
        &self,
        (place, key): (usize, u64),
        told: usize,
        contacts: impl Iterator<Item = &'a Here>,
    ) -> bool {
        let [radars, from] = self.used.get();
        let room = self.contacts.get(from..from + told);
        let Some((at, room)) = self.radars.get(radars).zip(room) else { return false };
        let (mut count, mut left, mut sum) = (0, told, 0u64);
        for own in contacts.take(told) {
            if own.runtime == Here::NOT_YET {
                left -= 1;
                room[left].set(own.key);
            } else {
                room[count].set(own.runtime);
                count += 1;
                sum = sum.wrapping_add(lockstep::mix(own.key));
            }
        }
        at.set(Radar { place, key, from, count, room: told, sum });
        self.used.set([radars + 1, from + told]);
        true
    }

    /// Whom the radar of `key` in the sector at `place` knew, as it was told last, as far as they are here now by
    /// `runtime_of` (0: it is not), in X4's order; the number made of them; and how many of them came since they were asked for last.
    pub(super) fn of(
        &self,
        place: usize,
        key: u64,
        mut runtime_of: impl FnMut(u64) -> u64,
    ) -> Option<(&[Cell<u64>], u64, usize)> {
        let [radars, _] = self.used.get();
        let mut all = self.radars[..radars].iter().rev();
        let at = all.find(|own| own.get().key == key && own.get().place == place)?;
        let Radar { from, count: before, room, mut sum, .. } = at.get();
        let all = &self.contacts[from..from + room];
        let mut count = before;
        for next in before..room {
            let key = all[next].get();
            let runtime = runtime_of(key);
            if runtime != Here::NOT_YET {
                // The first one that is not here takes its place, and the new one goes where X4 looks for it.
                all[next].set(all[count].get());
                let to = all[..count].partition_point(|own| own.get() < runtime);
                (to..count).rev().for_each(|at| all[at + 1].set(all[at].get()));
                all[to].set(runtime);
                count += 1;
                sum = sum.wrapping_add(lockstep::mix(key));
            }
        }
        at.set(Radar { count, sum, ..at.get() });
        Some((&all[..count], sum, count - before))
    }

    /// The thing with the runtime ID `old` was made anew and has `new` now: so it is in the lists of all radars of the sector at `place`
    /// that knew it, where X4 looks for it. How many those are.
    pub(super) fn renew(&self, place: usize, old: u64, new: u64) -> usize {
        let [radars, _] = self.used.get();
        let mut renewed = 0;
        for own in self.radars[..radars].iter().map(Cell::get).filter(|own| own.place == place) {
            let all = &self.contacts[own.from..own.from + own.count];
            let at = all.partition_point(|own| own.get() < old);
            if all.get(at).is_none_or(|own| own.get() != old) {
                continue;
            }
            let to = all.partition_point(|own| own.get() < new);
            if to > at {
                (at + 1..to).for_each(|next| all[next - 1].set(all[next].get()));
                all[to - 1].set(new);
            } else {
                (to..at).rev().for_each(|next| all[next + 1].set(all[next].get()));
                all[to].set(new);
            }
            renewed += 1;
        }
        renewed
    }

    /// Nobody asks for the sector at `place` any longer: the others move up.
    pub(super) fn end(&self, place: usize) {
        let [radars, _] = self.used.get();
        let (mut left, mut to) = (0, 0);
        for own in self.radars[..radars].iter().map(Cell::get).filter(|own| own.place != place) {
            if own.from != to {
                for at in 0..own.room {
                    self.contacts[to + at].set(self.contacts[own.from + at].get());
                }
            }
            self.radars[left].set(Radar { from: to, ..own });
            left += 1;
            to += own.room;
        }
        self.used.set([left, to]);
    }

    /// Radars and contacts in use.
    pub(super) fn used(&self) -> [usize; 2] {
        self.used.get()
    }

    /// Nobody's.
    fn clear(&self) {
        self.used.set([0; 2]);
    }
}

/// The things some radars know, each with a number, by their runtime IDs.
pub(super) struct Things<const T: usize, const S: usize> {
    /// A runtime ID, and one more than the thing's number; 0: nobody's place.
    slots: [Cell<(u64, u32)>; S],
    /// Their keys,
    keys: [Cell<u64>; T],
    /// and how many.
    used: Cell<usize>,
}

impl<const T: usize, const S: usize> Things<T, S> {
    /// None.
    pub(super) const fn new() -> Self {
        Self {
            slots: [const { Cell::new((0, 0)) }; S],
            keys: [const { Cell::new(0) }; T],
            used: Cell::new(0),
        }
    }

    /// None any longer.
    pub(super) fn clear(&self) {
        self.slots.iter().for_each(|slot| slot.set((0, 0)));
        self.used.set(0);
    }

    /// The place of `runtime`, or the one it would get; None: all are somebody's.
    fn slot(&self, runtime: u64) -> Option<&Cell<(u64, u32)>> {
        let first = lockstep::mix(runtime) as usize;
        let mut all = (0..S).map(|next| &self.slots[first.wrapping_add(next) % S]);
        all.find(|slot| slot.get().1 == 0 || slot.get().0 == runtime)
    }

    /// `runtime` is one of them, with the key `name` finds. False: it has none, or there is no room for it.
    pub(super) fn add(&self, runtime: u64, name: impl FnOnce() -> Option<u64>) -> bool {
        let Some(slot) = self.slot(runtime) else { return false };
        if slot.get().1 != 0 {
            return true;
        }
        let used = self.used.get();
        let own = name().zip(self.keys.get(used));
        slot.set((runtime, own.map_or(NAMELESS, |_| used as u32 + 1)));
        if let Some((key, to)) = own {
            to.set(key);
            self.used.set(used + 1);
        }
        own.is_some()
    }

    /// The number of `runtime`; None: it has no key.
    pub(super) fn number(&self, runtime: u64) -> Option<usize> {
        let (_, own) = self.slot(runtime)?.get();
        (own != 0 && own != NAMELESS).then(|| own as usize - 1)
    }

    /// The keys, in the order of the numbers.
    pub(super) fn keys(&self) -> impl ExactSizeIterator<Item = u64> + '_ {
        self.keys[..self.used.get()].iter().map(Cell::get)
    }
}

/// A bit for each thing.
pub(super) type Bits = [u64; WORDS];

/// A thing that was told of: its runtime ID on this PC, its key, and its number in the record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Here {
    pub(super) runtime: u64,
    pub(super) key: u64,
    pub(super) number: usize,
}

impl Here {
    /// In the place of a runtime ID: this PC has not got it, or not yet.
    pub(super) const NOT_YET: u64 = 0;
    /// Nothing.
    const NONE: Self = Self { runtime: Self::NOT_YET, key: 0, number: 0 };
}

static KEPT: Kept<RADARS, CONTACTS> = Kept::new();
/// What this PC has told of in the hand-over it is about,
static TOLD_OF: Things<THINGS, SLOTS> = Things::new();
/// and its sector's place in the plan.
static TOLD_PLACE: Cell<usize> = Cell::new(NO_PLACE);
/// What the records of each PC have told of, by its player's slot (1 to PLAYERS_MAX).
static HEARD_OF: [Told<THINGS>; PLAYERS_MAX + 1] = [const { Told::new() }; PLAYERS_MAX + 1];
/// Radars that have yet to look for the first time behind their sector's opening: whose, by runtime ID, and the step
/// it opened in,
static AWAITED: [Cell<(u64, u64)>; RADARS] = [const { Cell::new((0, 0)) }; RADARS];
/// and how many.
static AWAITED_COUNT: Cell<usize> = Cell::new(0);

/// See above: the same on every PC,
static TOLD: AtomicU64 = AtomicU64::new(0);
static PUT: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static ANEW: AtomicU64 = AtomicU64::new(0);
static FULL: AtomicU64 = AtomicU64::new(0);
static NEWS: AtomicU64 = AtomicU64::new(0);
static NEWS_SUM: AtomicU64 = AtomicU64::new(0);
static STILL: AtomicU64 = AtomicU64::new(0);
static STILL_SUM: AtomicU64 = AtomicU64::new(0);
static STILL_LAST: Lasts<4, 16> = Lasts::new();
/// and this PC's own.
static LACKS: AtomicU64 = AtomicU64::new(0);
static LATE: AtomicU64 = AtomicU64::new(0);
static WITHOUT: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);
static MAX_US: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    KEPT.clear();
    TOLD_PLACE.set(NO_PLACE);
    HEARD_OF.iter().for_each(Told::clear);
    AWAITED_COUNT.set(0);
    STILL_LAST.clear();
    let same = [&TOLD, &PUT, &SUM, &ANEW, &FULL, &NEWS, &NEWS_SUM, &STILL, &STILL_SUM];
    let own = [&LACKS, &LATE, &WITHOUT, &BYTES, &MAX_US];
    same.into_iter().chain(own).for_each(|own| own.store(0, Relaxed));
}

/// What this did since the count `from` was one step's work.
pub(super) fn took(from: i64) {
    MAX_US.fetch_max(pieces::us_since(from), Relaxed);
}

/// The key of a thing a radar knows.
fn name(runtime: u64) -> Option<u64> {
    leave::key_with_drones(runtime).or_else(|| leave::key_told(runtime))
}

/// The owner: whom the radars of the objects `runtimes` in the sector at `place` know, into `room`; `is_first`: with these its
/// hand-over begins. The bytes, None: there is no room.
pub(super) fn write(place: usize, is_first: bool, runtimes: &[u64], room: &mut [u8]) -> Option<usize> {
    if travel::hurries() {
        return Some(0); // that session ends with a save, and a radar begins anew behind a load
    }
    let from = os::performance_counter();
    if is_first || TOLD_PLACE.get() != place {
        TOLD_PLACE.set(place);
        TOLD_OF.clear();
    }
    let first = TOLD_OF.keys().len();
    radars::each_sight(runtimes, |_, other| {
        TOLD_OF.add(other, || {
            let key = name(other);
            WITHOUT.fetch_add(key.is_none().into(), Relaxed);
            key
        });
    });
    let known = runtimes.iter().filter_map(|&own| {
        let mut bits = [0; WORDS];
        radars::each_sight(&[own], |_, other| {
            if let Some(number) = TOLD_OF.number(other) {
                bits[number / u64::BITS as usize] |= 1 << (number % u64::BITS as usize);
            }
        });
        let is_any = bits.iter().any(|&word| word != 0);
        is_any.then(|| leave::key_with_drones(own)).flatten().map(|key| (key, bits))
    });
    let bytes = pack(room, first, TOLD_OF.keys(), known)?;
    BYTES.fetch_add(bytes as u64, Relaxed);
    took(from);
    Some(bytes)
}

/// Write the keys `things` from the number `first` on, which the records before did not tell, and of each radar its key and which of
/// all of them it knows, into `room`; the bytes, None: no room.
pub(super) fn pack(
    room: &mut [u8],
    first: usize,
    things: impl ExactSizeIterator<Item = u64>,
    radars: impl Iterator<Item = (u64, Bits)>,
) -> Option<usize> {
    let all = things.len();
    let words = all.div_ceil(u64::BITS as usize);
    if words == 0 {
        return Some(0);
    }
    let (heads, rest) = room.split_at_mut_checked(HEAD)?;
    for (to, own) in heads.chunks_exact_mut(size_of::<u32>()).zip([first, all - first]) {
        to.copy_from_slice(&(own as u32).to_le_bytes());
    }
    let mut places = rest.chunks_exact_mut(LONG);
    let mut longs = 0;
    let mut write = |own: u64| {
        longs += 1;
        places.next().map(|to| to.copy_from_slice(&own.to_le_bytes()))
    };
    for key in things.skip(first) {
        write(key)?;
    }
    let mut before = [0; WORDS];
    for (key, bits) in radars {
        write(key)?;
        for (own, last) in bits.iter().zip(&before).take(words) {
            write(own ^ last)?;
        }
        before = bits;
    }
    Some(HEAD + longs * LONG)
}

/// What `pack` wrote.
pub(super) struct Record<'a> {
    /// So many things were told of before,
    pub(super) first: usize,
    /// the keys of the next ones,
    pub(super) things: &'a [u8],
    /// the radars,
    pub(super) radars: &'a [u8],
    /// and how many words each has beside its key.
    pub(super) words: usize,
}

/// `told` as `pack` wrote it; None: it is cut short.
pub(super) fn split(told: &[u8]) -> Option<Record<'_>> {
    let mut from = Reader(told);
    let [first, count] = [from.word()? as usize, from.word()? as usize];
    let all = first.checked_add(count).filter(|&all| all <= THINGS)?;
    let things = from.bytes(count * LONG)?;
    let words = all.div_ceil(u64::BITS as usize);
    (from.0.len() % ((1 + words) * LONG) == 0).then_some(Record { first, things, radars: from.0, words })
}

/// The keys and other long words in `bytes`.
fn longs(bytes: &[u8]) -> impl Iterator<Item = u64> + '_ {
    bytes.chunks_exact(LONG).filter_map(|own| own.first_chunk().map(|own| u64::from_le_bytes(*own)))
}

/// The things the records of one PC have told of, as this PC has them.
pub(super) struct Told<const T: usize> {
    /// Their sector's place in the plan, and how many were told:
    now: Cell<(usize, usize)>,
    /// these, first those that are not here, then the others in the order X4 searches its lists in.
    here: [Cell<Here>; T],
}

impl<const T: usize> Told<T> {
    /// None.
    pub(super) const fn new() -> Self {
        Self { now: Cell::new((NO_PLACE, 0)), here: [const { Cell::new(Here::NONE) }; T] }
    }

    /// Of the sector at `place` the things with the keys `things` are told, behind `first` others; this PC has them by
    /// `runtime_of` (`Here::NOT_YET`: it has not). All that were told; None: the ones before were not, or there is no room.
    pub(super) fn more(
        &self,
        place: usize,
        first: usize,
        things: &[u8],
        mut runtime_of: impl FnMut(u64) -> u64,
    ) -> Option<&[Here]> {
        if first != 0 && self.now.get() != (place, first) {
            return None;
        }
        let told = first + things.len() / LONG;
        for ((number, to), key) in self.here.get(..told)?.iter().enumerate().skip(first).zip(longs(things)) {
            to.set(Here { runtime: runtime_of(key), key, number });
        }
        self.now.set((place, told));
        let all = slice_mut(self.here[..told].as_ptr().cast::<Here>().cast_mut(), told);
        all.sort_unstable();
        Some(&*all)
    }

    /// None any longer.
    fn clear(&self) {
        self.now.set((NO_PLACE, 0));
    }
}

/// Each radar in `radars`, which has so many `words`: its key and what it knows.
pub(super) fn each_radar(radars: &[u8], words: usize, mut found: impl FnMut(u64, &Bits)) {
    let mut bits = [0; WORDS];
    for own in radars.chunks_exact((1 + words) * LONG) {
        let mut own = longs(own);
        let key = own.next().unwrap_or(0);
        bits.iter_mut().zip(own).for_each(|(to, other)| *to ^= other);
        found(key, &bits);
    }
}

/// Which of the things `here` a radar with these `bits` knows.
pub(super) fn known<'a>(here: &'a [Here], bits: &'a Bits) -> impl Iterator<Item = &'a Here> {
    here.iter()
        .filter(|own| bits[own.number / u64::BITS as usize] >> (own.number % u64::BITS as usize) & 1 != 0)
}

/// What the records of the PC of `slot` have told of. None: no player has that slot.
pub(super) fn heard_of(slot: u32) -> Option<&'static Told<THINGS>> {
    HEARD_OF.get(slot as usize)
}

/// Every PC, the owner too, in the step some people of the sector at `place` end: `told` is what the PC of `slot` wrote. None: it is
/// cut short.
pub(super) fn take(slot: u32, place: usize, told: &[u8]) -> Option<()> {
    if told.is_empty() {
        return Some(());
    }
    let from = os::performance_counter();
    let Record { first, things, radars, words } = split(told)?;
    let heard = heard_of(slot)?;
    let mut here_now = 0;
    let here = heard.more(place, first, things, |key| {
        let runtime = leave::runtime_of(key);
        here_now += usize::from(runtime != 0);
        runtime
    });
    LACKS.fetch_add((things.len() / LONG).saturating_sub(here_now) as u64, Relaxed);
    let new = here.unwrap_or_default().iter().filter(|own| own.number >= first);
    remade::told(place, new.map(|own| (own.key, own.runtime)));
    each_radar(radars, words, |key, bits| {
        let is_kept = here.is_some_and(|here| {
            let many = bits.iter().map(|word| word.count_ones() as usize).sum();
            KEPT.keep((place, key), many, known(here, bits))
        });
        count(if is_kept { &TOLD } else { &FULL });
    });
    took(from);
    Some(())
}

/// Every PC, in the step the sector at `place` is handed over or opens, before its radars are asked for: see `remade`.
pub(super) fn renew(place: usize) {
    remade::renew(place, |old, new| KEPT.renew(place, old, new));
}

/// Every PC, in the step the sector at `place` is handed over or opens: whom the radar of the object `runtime` in it knew, by
/// runtime ID. None: nobody was told, and it begins anew.
pub(super) fn of(place: usize, runtime: u64) -> Option<&'static [Cell<u64>]> {
    let key = leave::key_with_drones(runtime)?;
    let Some((contacts, sum, late)) = KEPT.of(place, key, leave::runtime_of) else {
        count(&ANEW);
        return None;
    };
    LATE.fetch_add(late as u64, Relaxed);
    PUT.fetch_add(contacts.len() as u64, Relaxed);
    SUM.fetch_add(lockstep::mix(key ^ sum), Relaxed);
    Some(contacts)
}

/// A radar's empty list of contacts at `list` has `contacts` from now on.
pub(super) fn put(list: Address, contacts: &[Cell<u64>]) {
    fill(list, contacts.iter().map(Cell::get), |list, end, own| {
        vector::function::GROW_INSERT.as_c_fn::<GrowFn>()(list, end, own);
    });
}

/// X4's `list` of runtime IDs gets `all` at its end; `grow` is X4's own way to put one there when it is full.
pub(super) fn fill(
    list: Address,
    all: impl Iterator<Item = u64>,
    mut grow: impl FnMut(Address, Address, Address),
) {
    for own in all {
        let [_, end, room] = list.load_plain::<[usize; 3]>();
        if end == room {
            grow(list, Address::new(end), Address::new(core::ptr::from_ref(&own).expose_provenance()));
        } else {
            Address::new(end).store_plain::<u64>(own);
            list.offset(vector::END).store_plain::<usize>(end + size_of::<u64>());
        }
    }
}

/// Every PC, in the step the sector at `place` opens, behind its radars: nobody asks for them again. `objects` are in it.
pub(super) fn opens(place: usize, objects: &[Cell<u64>]) {
    KEPT.end(place);
    remade::opens(place);
    let used = AWAITED_COUNT.get();
    let mut left = used;
    for (to, own) in AWAITED[used..].iter().zip(objects) {
        to.set((own.get(), gate::tick()));
        left += 1;
    }
    AWAITED_COUNT.set(left);
    if !people_list::is_full_log() {
        return;
    }
    for own in objects.iter().map(Cell::get).filter(|&own| radars::news(own, |_| ()).is_some()) {
        if let Some(object) = registry::find(own).map(Address::of) {
            first_looks::begins(own, object, gate::tick());
        }
    }
}

/// Whether a radar waits on for its first look, so many `steps` behind its sector's opening, as X4 has it: `looked`, see
/// `radars::news`. True: it has waited so long now that it is told of, once.
pub(super) const fn waits_on(looked: Option<bool>, steps: u64) -> Option<bool> {
    match looked {
        Some(false) => Some(steps == LOOKS_WITHIN),
        Some(true) | None => None,
    }
}

/// Every PC after every step: who was new to the radars that have just looked for the first time behind an opening.
pub(super) fn look() {
    let used = AWAITED_COUNT.get();
    let mut left = 0;
    for (own, since) in AWAITED[..used].iter().map(Cell::get) {
        let Some(object) = registry::find(own).map(Address::of) else { continue };
        if local::owned(object.value()) {
            continue;
        }
        let mut new = 0;
        let looked = radars::news(own, |other| {
            new += 1;
            if let Some(key) = name(other) {
                count(&NEWS);
                NEWS_SUM.fetch_add(lockstep::mix(key ^ leave::key_with_drones(own).unwrap_or(0)), Relaxed);
            }
        });
        let after = gate::tick() - since;
        if looked == Some(true) {
            first_looks::ends(own, object, Some(after), new);
        }
        let Some(is_long) = waits_on(looked, after) else { continue };
        if is_long {
            first_looks::ends(own, object, None, 0);
            still(own, object);
        }
        AWAITED[left].set((own, since));
        left += 1;
    }
    AWAITED_COUNT.set(left);
}

/// The radar of the live `object` has not looked yet, long behind the opening. What only this PC has is in no number of all.
fn still(runtime: u64, object: Address) {
    let Some(key) = leave::key_with_drones(runtime) else { return };
    count(&STILL);
    STILL_SUM.fetch_add(lockstep::mix(key ^ gate::tick()), Relaxed);
    let up = Some(object.offset(component::PARENT.offset).load_plain::<Address>()).filter(|up| !up.is_null());
    let runtime_of = |own: Address| own.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let near = up.map_or(0, |up| u64::from(attention::here(up).unsigned_abs()));
    STILL_LAST.add([gate::tick(), key, up.map(runtime_of).and_then(leave::key_by_all).unwrap_or(0), near]);
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_rw_told", TOLD.load(Relaxed));
    row.u64("sown_rw_put", PUT.load(Relaxed));
    row.hex_u64("sown_rw_sum", SUM.load(Relaxed));
    row.u64("sown_rw_anew", ANEW.load(Relaxed));
    row.u64("sown_rw_full", FULL.load(Relaxed));
    row.u64("sown_rw_news", NEWS.load(Relaxed));
    row.hex_u64("sown_rw_news_sum", NEWS_SUM.load(Relaxed));
    row.u64("sown_rw_still", STILL.load(Relaxed));
    row.hex_u64("sown_rw_still_sum", STILL_SUM.load(Relaxed));
    STILL_LAST.field(row, "sown_rw_still_last");
    row.u64("sown_rw_lacks", LACKS.load(Relaxed));
    row.u64("sown_rw_late", LATE.load(Relaxed));
    row.u64("sown_rw_nameless", WITHOUT.load(Relaxed));
    row.u64("sown_rw_bytes", BYTES.load(Relaxed));
    row.u64("sown_rw_us", MAX_US.load(Relaxed));
}
