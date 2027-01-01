//! When a ship or a station was attacked last, for the scripts that run on every PC. X4 writes that at the thing that
//! is hit (`U::Destructible`, 0x51fd80), and in a sector one PC works out for all it is hit on that PC alone. The
//! faction logic asks for it: a job ship nobody attacked for 60 to 90 minutes is sent elsewhere, and a station's next
//! part is not begun within 30 minutes of an attack. So the games would have parted an hour or more after a fight
//! (READING; MEASURED in the two saves of m68q-host: 330 ships and stations with another time).
//!
//! So such a script gets the time that was told last, on the owner's PC too. It is told as how worn a module is
//! (`worn`): when the sector gets an owner, for then the world is the same everywhere, and with each record of the
//! owner's about the sector, which has it of every ship and station that was attacked since the last one. A ship that
//! comes into the sector brings what everybody knew of it. X4 reads it from a stand-in with that time; the thing
//! itself keeps its own, by which X4 tells a pilot of the next attack. That one goes with who it was at a hand-over,
//! and with a ship that crosses (`own_snap/hits_of.h`).
//!
//! `sown_lh_sum` is made of every such look, `sown_lh_told` counts what records told: equal on every PC, or this does
//! not do what it says. Not covered: who it was (`lastattacker`), which no script of X4's own campaign asks for, and
//! other things that are attacked, modules and turrets, which none asks about.
//!
//! WHERE A TIME COMES FROM THAT NO RECORD TOLD: each PC reads its own, when a sector gets an owner and when a ship comes into an
//! owned one out of a sector of everybody's, for there all PCs have the same. MEASURED (row 528, nat-0595w1-1, both logs): c16
//! opened in 9,751, a ship of it was in c08 when that opened in 10,137, and then it had a time for everybody on PC 2 and none on
//! PC 1, with the same number of times told by records and none missing. So one of these two readings was not the same (INFERENCE).
//! `sown_lh_begun`: times read of a sector that got an owner, `_begun_sum`: of what and when; `sown_lh_brought`, `_brought_sum`:
//! the same of ships that came in: all four equal on every PC, and where they are not, `sown_lh_brought_last` (`step:key:time`,
//! the last ones) says which ship.
use core::ops::Range;
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{class_id, component, destructible};
use x4::{Address, Cell, Row, gate, lockstep, registry};

use super::events::count;
use super::lasts::Lasts;
use super::values::Reader;
use super::{Decides, decides, leave, local, pilot, told};

/// X4's number for `lastattacktime`, the time of the last attack.
const ASKED: u32 = 0x340;
/// The time of a thing that never was attacked.
pub(super) const NEVER: f64 = -1.0;
/// Ships and stations that were ever attacked, of all sectors with an owner, kept at most,
const THINGS: usize = 1 << 15;
/// and so many places are looked at for one.
const PROBES: usize = 32;
/// Those of one sector in one record, at most; the others wait for the next one.
const READ_MAX: usize = 1 << 12;
/// What a record says of one: its portable key and the time.
const TOLD_BYTES: usize = size_of::<u64>() + size_of::<f64>();

/// What everybody is told of a thing.
pub(super) trait Told: Copy {
    /// Nothing is told of it.
    const NONE: Self;
}

impl Told for f64 {
    const NONE: Self = NEVER;
}

/// One of them: its runtime ID, 0: the place is free; the sector it was told with, 0: nothing is told of it; what was told.
type Thing<T> = (u64, u64, T);

/// What was told last of the things of the sectors with an owner.
pub(super) struct Kept<T, const N: usize> {
    /// The places,
    things: [Cell<Thing<T>>; N],
    /// and a mark of the sector at each (`mark_of`): where one sector's things are is found out of these alone (`of_sector`).
    marks: [Cell<u8>; N],
}

/// So many places are passed over at once where none has the mark.
const BLOCK: usize = 64;

/// The mark of the sector `sector`: 0 for none, and another sector can have the same one.
fn mark_of(sector: u64) -> u8 {
    if sector == 0 { 0 } else { (lockstep::mix(sector) % 255) as u8 + 1 }
}

/// When the ships and stations of the sectors with an owner were attacked last, for everybody.
pub(super) type Times<const N: usize> = Kept<f64, N>;

impl<T: Told, const N: usize> Kept<T, N> {
    /// Nothing.
    const FREE: Thing<T> = (0, 0, T::NONE);

    /// None.
    pub(super) const fn new() -> Self {
        Self { things: [const { Cell::new(Self::FREE) }; N], marks: [const { Cell::new(0) }; N] }
    }

    /// The places the thing `runtime` can have, and what is there; 0 has none.
    fn places(&self, runtime: u64) -> impl Iterator<Item = (usize, Thing<T>)> {
        let first = lockstep::mix(runtime) as usize;
        let all = (0..PROBES).filter(move |_| runtime != 0).map(move |i| first.wrapping_add(i) % N);
        all.map(|at| (at, self.things[at].get()))
    }

    /// `own` is at the place `at` from now on.
    fn put(&self, at: usize, own: Thing<T>) {
        self.things[at].set(own);
        self.marks[at].set(mark_of(own.1));
    }

    /// From now on it is in the sector `own.1`, and that was told of it. False: there is no room for it;
    /// `is_gone`: the thing with this runtime ID needs none any longer.
    pub(super) fn tell(&self, own: Thing<T>, is_gone: impl Fn(u64) -> bool) -> bool {
        let kept = self.places(own.0).find(|(_, there)| there.0 == own.0);
        let free = || self.places(own.0).find(|(_, there)| there.1 == 0);
        let left = || self.places(own.0).find(|(_, there)| is_gone(there.0));
        let place = kept.or_else(free).or_else(left);
        if let Some((at, _)) = place {
            self.put(at, own);
        }
        place.is_some()
    }

    /// What was told last of the thing `runtime`, which is in the sector `sector`; None: nothing.
    pub(super) fn told(&self, runtime: u64, sector: u64) -> Option<T> {
        let own = self.places(runtime).map(|(_, own)| own).find(|own| own.0 == runtime);
        own.filter(|own| own.1 == sector && sector != 0).map(|own| own.2)
    }

    /// The same, `T::NONE` for nothing.
    pub(super) fn of(&self, runtime: u64, sector: u64) -> T {
        self.told(runtime, sector).unwrap_or(T::NONE)
    }

    /// Nothing is told of the thing `runtime` any longer.
    pub(super) fn left(&self, runtime: u64) {
        self.places(runtime).filter(|(_, own)| own.0 == runtime).for_each(|(at, _)| self.put(at, Self::FREE));
    }

    /// Nothing is told of anything.
    pub(super) fn clear(&self) {
        (0..N).for_each(|at| self.put(at, Self::FREE));
    }

    /// What is at the places `places`, where something is.
    pub(super) fn some(&self, places: impl Iterator<Item = usize>) -> impl Iterator<Item = Thing<T>> {
        places.filter_map(|at| self.things.get(at)).map(Cell::get).filter(|own| own.1 != 0)
    }

    /// All that is told, in the order of the places; many places with nothing are passed over at once.
    pub(super) fn all(&self) -> impl Iterator<Item = Thing<T>> {
        let has_one = |marks: &[Cell<u8>]| marks.iter().fold(0, |all, own| all | own.get()) != 0;
        let blocks = self.marks.chunks(BLOCK).zip(self.things.chunks(BLOCK));
        let read = blocks.filter(move |(marks, _)| has_one(marks));
        read.flat_map(|(_, things)| things).map(Cell::get).filter(|own| own.1 != 0)
    }

    /// What is told of the things in the sector `sector`, in the order of the places. `by_marks`: only the blocks with its mark
    /// are read, else all of them; it is the same either way. A thing may be told anew, or left, while this goes on.
    pub(super) fn of_sector(&self, sector: u64, by_marks: bool) -> impl Iterator<Item = Thing<T>> {
        let mark = mark_of(sector);
        // Without a way out at the first one: so the compiler takes many at a time.
        let has_one =
            move |marks: &[Cell<u8>]| marks.iter().fold(false, |has, own| has | (own.get() == mark));
        let blocks = self.marks.chunks(BLOCK).zip(self.things.chunks(BLOCK));
        let read = blocks.filter(move |(marks, _)| !by_marks || has_one(marks));
        read.flat_map(|(_, things)| things).map(Cell::get).filter(move |own| own.1 == sector && sector != 0)
    }

    /// Nothing of the sector `sector` is told any longer.
    pub(super) fn forget(&self, sector: u64) {
        (0..N).filter(|&at| self.things[at].get().1 == sector).for_each(|at| self.put(at, Self::FREE));
    }
}

/// This session's.
static KEPT: Times<THINGS> = Times::new();
/// What the owner has read of a sector for its next record: the runtime IDs of those that were attacked since,
static READ: [Cell<(u64, f64)>; READ_MAX] = [const { Cell::new((0, NEVER)) }; READ_MAX];
/// and how many.
pub(super) static READ_COUNT: AtomicUsize = AtomicUsize::new(0);

/// Looks of scripts all PCs run: the same on every PC,
static ALL: AtomicU64 = AtomicU64::new(0);
/// and one number made of them in order.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Looks that got another time than this PC has: without this they would have gone by that.
static OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// Times that records told: the same on every PC.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Things a record of the owner's could not name,
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// things a record named that are not in its sector here,
static MISSING: AtomicU64 = AtomicU64::new(0);
/// and those there was no room for.
static FULL: AtomicU64 = AtomicU64::new(0);

/// See the head: times read when a sector got an owner,
static BEGUN: AtomicU64 = AtomicU64::new(0);
/// one number made of them, in no order;
static BEGUN_SUM: AtomicU64 = AtomicU64::new(0);
/// of ships that came in out of a sector of everybody's,
static BROUGHT: AtomicU64 = AtomicU64::new(0);
/// one number made of these,
static BROUGHT_SUM: AtomicU64 = AtomicU64::new(0);
/// and the last ones: the step, the ship's key, the time.
static BROUGHT_LAST: Lasts<3, 6> = Lasts::new();

/// Words of a ship or a station up to the time, and it.
const WORDS: usize = destructible::ATTACK_TIMES / size_of::<u64>() + 1;
/// Stand-ins, one after the other: X4 asks one thing at a time and keeps none.
static STAND_INS: [Cell<[u64; WORDS]>; 4] = [const { Cell::new([0; WORDS]) }; 4];
/// The next one's number.
static NEXT: AtomicUsize = AtomicUsize::new(0);

/// Another session begins.
pub(super) fn forget() {
    KEPT.clear();
    READ_COUNT.store(0, Relaxed);
    for own in [&ALL, &SUM, &BEGUN, &BEGUN_SUM, &BROUGHT, &BROUGHT_SUM] {
        own.store(0, Relaxed);
    }
    BROUGHT_LAST.clear();
}

/// What a time of the thing with the key `key` adds to a number in no order.
fn mixed(key: u64, time: f64) -> u64 {
    lockstep::mix(key ^ time.to_bits().rotate_left(1))
}

/// Everybody gets the same answer to a question with X4's number `number`.
pub(super) fn covers(number: u32) -> bool {
    number == ASKED
}

/// The live object at `object` is a ship or a station.
pub(super) fn is_thing(object: Address) -> bool {
    let is_station = || object.component().and_then(|own| own.is_class(class_id::proposed::STATION as i32));
    pilot::is_ship(object) || is_station() == Some(true)
}

/// The runtime ID of the object at `object`.
fn runtime_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// When the ship or station at `object` was attacked last on this PC.
fn here(object: Address) -> f64 {
    object.offset(destructible::ATTACK_TIMES).load_plain::<f64>()
}

/// When the live `object` in the sector `sector`, which has an owner or had one until this step, was attacked last for everybody;
/// `NEVER` too for what is neither a ship nor a station.
pub(super) fn for_all(object: Address, sector: u64) -> f64 {
    if is_thing(object) { KEPT.of(runtime_of(object), sector) } else { NEVER }
}

/// The thing `runtime` is not there any longer.
fn is_gone(runtime: u64) -> bool {
    registry::find(runtime).is_none()
}

/// Every PC: the thing `runtime` in the sector `sector` was attacked at `time` for everybody.
fn keep(runtime: u64, sector: u64, time: f64) {
    if !KEPT.tell((runtime, sector, time), is_gone) {
        count(&FULL);
    }
}

/// A script at work asks for the property `number` of the object at `object`. The one X4 answers from.
pub(super) fn seen(object: usize, number: u32) -> usize {
    if covers(number) && told::is_outside() { answer(object, told::is_common()) } else { object }
}

/// A script asks when the thing at `object` was attacked last; `is_common`: every PC runs it. The one X4 answers from.
pub(super) fn answer(object: usize, is_common: bool) -> usize {
    if object == 0 {
        return object;
    }
    let (sector, own) = (local::sector_key(object), Address::new(object));
    if decides(sector) == Decides::Everyone || !is_thing(own) {
        return object;
    }
    let runtime = runtime_of(own);
    let time = KEPT.of(runtime, sector);
    if is_common {
        let key = leave::key_of(runtime).unwrap_or(0);
        SUM.store(lockstep::seed(SUM.load(Relaxed), gate::tick(), key, time.to_bits(), 0, 0), Relaxed);
        count(&ALL);
    }
    if time == here(own) {
        return object;
    }
    count(&OTHERWISE);
    let place = &STAND_INS[NEXT.fetch_add(1, Relaxed) % STAND_INS.len()];
    let mut words = own.load_plain::<[u64; WORDS]>();
    words[WORDS - 1] = time.to_bits();
    place.set(words);
    core::ptr::from_ref(place).expose_provenance()
}

/// The owner begins to read a sector.
pub(super) fn begin_read() {
    READ_COUNT.store(0, Relaxed);
}

/// The owner of the sector `sector`, right after a step: it has read the live `object` for a record.
pub(super) fn read(sector: u64, object: Address) {
    if !is_thing(object) {
        return;
    }
    let (runtime, time) = (runtime_of(object), here(object));
    if KEPT.of(runtime, sector) == time {
        return;
    }
    let at = READ_COUNT.load(Relaxed);
    let Some(place) = READ.get(at) else {
        return count(&FULL);
    };
    place.set((runtime, time));
    READ_COUNT.store(at + 1, Relaxed);
}

/// The owner: of what is read of a sector the times in these places, into `room` for its record. Its bytes, None: no room.
pub(super) fn write(read: Range<usize>, room: &mut [u8]) -> Option<usize> {
    let read = READ.get(read)?.iter().map(Cell::get);
    let named = read.filter_map(|(runtime, time)| {
        let key = leave::key_of(runtime);
        if key.is_none() {
            count(&NAMELESS);
        }
        key.map(|key| (key, time))
    });
    pack(room, named)
}

/// Write `things`, each its key and its time, into `room`, their count first; the bytes, None: no room.
pub(super) fn pack(room: &mut [u8], things: impl Iterator<Item = (u64, f64)>) -> Option<usize> {
    let (number, rest) = room.split_first_chunk_mut()?;
    let mut places = rest.chunks_exact_mut(TOLD_BYTES);
    let mut told = 0u32;
    for (key, time) in things {
        let (to_key, to_time) = places.next()?.split_at_mut(size_of_val(&key));
        to_key.copy_from_slice(&key.to_le_bytes());
        to_time.copy_from_slice(&time.to_bits().to_le_bytes());
        told += 1;
    }
    *number = told.to_le_bytes();
    Some(number.len() + told as usize * TOLD_BYTES)
}

/// What `pack` wrote at the beginning of `bytes`, without the count, and what comes behind it; None: it is cut short.
pub(super) fn split(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let mut from = Reader(bytes);
    let count = from.word()? as usize;
    Some((from.bytes(count.checked_mul(TOLD_BYTES)?)?, from.0))
}

/// Those in what `split` found: the key and the time of each.
pub(super) fn unpack(told: &[u8]) -> impl Iterator<Item = (u64, f64)> + '_ {
    told.chunks_exact(TOLD_BYTES).filter_map(|own| {
        let mut from = Reader(own);
        Some((from.long()?, f64::from_bits(from.long()?)))
    })
}

/// Every PC, the owner too: its record of the sector `sector`, which has an owner, is done here and says `told` (`split`).
pub(super) fn tell(sector: u64, told: &[u8]) {
    for (key, time) in unpack(told) {
        count(&TOLD);
        match leave::here(key).filter(|own| local::sector_key(own.value()) == sector) {
            Some(own) => keep(runtime_of(own), sector, time),
            None => count(&MISSING),
        }
    }
}

/// Every PC: from now on somebody decides for the sector `sector`, or nobody; `begin` says what is in it.
pub(super) fn begins(sector: u64) {
    KEPT.forget(sector);
}

/// Every PC: the live `object` is in the sector `sector` that begins.
pub(super) fn begin(sector: u64, object: Address) {
    if is_thing(object) && here(object) != NEVER {
        let runtime = runtime_of(object);
        keep(runtime, sector, here(object));
        count(&BEGUN);
        BEGUN_SUM.fetch_add(mixed(leave::key_of(runtime).unwrap_or(0), here(object)), Relaxed);
    }
}

/// Every PC in the same step: the ship at `ship` goes from the sector `before` into the sector `sector`.
pub(super) fn enters(ship: Address, before: u64, sector: u64) {
    let runtime = runtime_of(ship);
    let time = match decides(before) {
        Decides::Everyone => here(ship),
        _ => KEPT.of(runtime, before),
    };
    KEPT.left(runtime);
    if decides(sector) != Decides::Everyone && time != NEVER {
        keep(runtime, sector, time);
        if decides(before) == Decides::Everyone {
            let key = leave::key_of(runtime).unwrap_or(0);
            count(&BROUGHT);
            BROUGHT_SUM.fetch_add(mixed(key, time), Relaxed);
            BROUGHT_LAST.add([gate::tick(), key, time.to_bits()]);
        }
    }
}

/// The part of the `PERF_NEXT` row: see the head.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_lh_begun", BEGUN.load(Relaxed)).hex_u64("sown_lh_begun_sum", BEGUN_SUM.load(Relaxed));
    row.u64("sown_lh_brought", BROUGHT.load(Relaxed))
        .hex_u64("sown_lh_brought_sum", BROUGHT_SUM.load(Relaxed));
    BROUGHT_LAST.field(row, "sown_lh_brought_last");
}

/// The part of the `PERF_MORE` row. The first three are the same on every PC.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_lh_asked", ALL.load(Relaxed));
    row.hex_u64("sown_lh_sum", SUM.load(Relaxed));
    for (name, value) in [
        ("sown_lh_told", &TOLD),
        ("sown_lh_otherwise", &OTHERWISE),
        ("sown_lh_nameless", &NAMELESS),
        ("sown_lh_missing", &MISSING),
        ("sown_lh_full", &FULL),
    ] {
        row.u64(name, value.load(Relaxed));
    }
}
