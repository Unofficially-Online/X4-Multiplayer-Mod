//! What the weapons of a ship or a station do in a second (`dps`), for the scripts that run on every PC. X4 adds up its guns:
//! those of the groups that are chosen, and the turrets that work. A gun does less the less hull it has, and a launcher counts
//! only while there is one missile of the kind it has loaded, however many there are (READING). All that changes on the
//! owner's PC alone in a sector one PC works out for all: there it shoots, and is hit and mended. MEASURED in near16-long,
//! step 21,357: a ship in everybody's sector took flight, and asked how dangerous its attacker was, which lay in such a
//! sector. The answers were two on the two PCs, and so was how hard X4 took the fight to be.
//!
//! So such a script gets what was told last, on the owner's PC too: X4's own sums, of all weapons together, of the guns, the
//! launchers and the turrets. They are told as hull and shield are (`hurt`): when the sector gets an owner, for then the world
//! is the same everywhere, and with each record of the owner's about the sector where they are others since. A shot changes
//! none of them, the last missile of a kind does, and the first new one; so does a gun that is hit, breaks or works again, or
//! gets another kind. No record is written for that: they go with the one about the sector, each thing once at most. What
//! nothing is told of can do no harm, on every PC: most things have no weapon.
//!
//! X4 draws random numbers while it adds up, more of them where a weapon works. A script on every PC would be behind by some of
//! them on one. So it gets the answer without a draw, and what this PC asks for itself leaves X4's next draw as it was
//! (`answers::for_us`).
//!
//! `sown_mg_asked` and `sown_mg_sum` are made of every such look, `sown_mg_told` counts what records told, `sown_mg_begun` is
//! made of what everything could do as its sector got an owner: equal on every PC, or this does not do what it says.
//! `sown_mg_otherwise`: looks whose answer X4 would have given otherwise on this PC. `sown_mg_us` is what the questions to X4
//! took since the start.
//! Not covered, and counted by `sown_mg_others`: what such a script asks of one side's turrets, of one of the two groups, or for
//! one target. X4's own scripts ask that of a ship they fight close by only (READING). A drone made in an owned sector can do
//! nothing until its owner's next record.
use core::ops::Range;
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::property_path::proposed as property_path;
use x4::data::{component, value};
use x4::{Address, Cell, Row, gate, lockstep, os, registry};

use super::events::count;
use super::struck::{Kept, Told};
use super::values::Reader;
use super::{Decides, answers, decides, hurt, leave, local};
use crate::perf::step_breakdown::{qpc_freq, qpc_to_us};

/// X4's number for `dps`,
pub(super) const ASKED: u32 = 0x13f;
/// for the word behind it, or behind one of the next, that means all of them,
const ALL: u32 = 0x20;
/// and for the words that mean some of the weapons: `lasers`, `missiles` and `turrets`.
const SOME: [u32; 3] = [0x33b, 0x399, 0x527];
/// The type of X4's answer, a long fraction (its writer of that, 0xccd880).
const KIND: u32 = 7;
/// X4's number for what can have weapons, a `defensible` (its test of that, 0x126690).
const ARMED: i32 = 0x23;
/// What can do harm, in all sectors with an owner, kept at most,
const THINGS: usize = 1 << 14;
/// and what changed in one sector for one record; the others wait for the next one.
const READ_MAX: usize = 1 << 11;
/// What a record says of one: its portable key and the sums.
pub(super) const TOLD_BYTES: usize = size_of::<u64>() + size_of::<Might>();

/// What the weapons of one thing do in a second, each as X4 has it, bit by bit: all of them, its guns, its launchers, its
/// turrets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Might(pub(super) [u64; 1 + SOME.len()]);

impl Told for Might {
    /// It can do nothing.
    const NONE: Self = Self([0; 1 + SOME.len()]);
}

/// What the things of the sectors with an owner can do, for everybody.
static KEPT: Kept<Might, THINGS> = Kept::new();
/// What the owner has read of a sector for its next record: the runtime IDs of those that changed since,
static READ: [Cell<(u64, Might)>; READ_MAX] = [const { Cell::new((0, Might::NONE)) }; READ_MAX];
/// and how many.
pub(super) static READ_COUNT: AtomicUsize = AtomicUsize::new(0);

/// Looks of scripts all PCs run: the same on every PC,
static ASKS: AtomicU64 = AtomicU64::new(0);
/// one number made of them in order,
static SUM: AtomicU64 = AtomicU64::new(0);
/// and those that asked for something nobody is told of.
static OTHERS: AtomicU64 = AtomicU64::new(0);
/// Looks that got another answer than X4's own here: without this they would have gone by that.
static OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// Things that records told of: the same on every PC,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// and what all could do as their sectors got an owner, in no order.
static BEGUN: AtomicU64 = AtomicU64::new(0);
/// Things a record of the owner's could not name,
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// things a record named that are not in its sector here,
static MISSING: AtomicU64 = AtomicU64::new(0);
/// those nobody will know of, for want of room,
static FULL: AtomicU64 = AtomicU64::new(0);
/// and those that wait for the next record.
static LATER: AtomicU64 = AtomicU64::new(0);
/// How long this PC has asked X4, in the ticks of the clock.
static TICKS: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    KEPT.clear();
    READ_COUNT.store(0, Relaxed);
    [&ASKS, &SUM, &OTHERS, &TOLD, &BEGUN].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// A script asks for the property with X4's number `number`: what weapons do.
pub(super) fn covers(number: u32) -> bool {
    number == ASKED
}

/// The place in `Might` of what the words behind `dps` ask for; None: it is not told. A word that is no property is None.
pub(super) fn which(words: &[Option<u32>]) -> Option<usize> {
    match *words {
        [Some(ALL)] => Some(0),
        [Some(some), Some(ALL)] => SOME.iter().position(|&own| own == some).map(|at| at + 1),
        _ => None,
    }
}

/// See `which`: of the script on its way along `way`, which is at `dps`.
fn asked(way: Address) -> Option<usize> {
    let [next, many] =
        [property_path::NEXT, property_path::MANY].map(|at| way.offset(at).load_plain::<usize>());
    let left = many.checked_sub(next).filter(|left| (1..=2).contains(left))?;
    let words = way.load_plain::<Address>();
    let word = |at: usize| {
        let [kind, held] = words.offset((next + at) * size_of::<[u64; 2]>()).load_plain::<[u64; 2]>();
        (kind as u32 == value::proposed::TYPE_PROPERTY).then_some(held as u32)
    };
    if left == 1 { which(&[word(0)]) } else { which(&[word(0), word(1)]) }
}

/// The runtime ID of the object at `object`.
fn runtime_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// The live object at `object` can have weapons.
fn is_thing(object: Address) -> bool {
    object.component().and_then(|own| own.is_class(ARMED)) == Some(true)
}

/// What X4 itself says here to `dps` and the `words` behind it, about the live `object`. Its next draw is what it was.
fn x4s(object: Address, words: &[u32]) -> Option<u64> {
    let from = os::performance_counter();
    let mut further = [[u64::from(value::proposed::TYPE_PROPERTY), 0]; 2];
    let further = further.get_mut(..words.len())?;
    further.iter_mut().zip(words).for_each(|(to, &word)| to[1] = u64::from(word));
    let answer = answers::for_us(|| hurt::answered_along(object, ASKED, further));
    TICKS.fetch_add(os::performance_counter().wrapping_sub(from) as u64, Relaxed);
    answer.filter(|own| own[0] as u32 == KIND).map(|own| own[1])
}

/// What the live `object` can do on this PC, all its weapons together `all`.
fn here(object: Address, all: u64) -> Might {
    let mut own = Might::NONE;
    if all != 0 {
        own.0[0] = all;
        for (to, some) in own.0[1..].iter_mut().zip(SOME) {
            *to = x4s(object, &[some, ALL]).unwrap_or(0);
        }
    }
    own
}

/// Every PC: the thing `runtime` in the sector `sector` can do so much for everybody.
fn keep(runtime: u64, sector: u64, own: Might) {
    if own == Might::NONE {
        KEPT.left(runtime);
    } else if !KEPT.tell((runtime, sector, own), |gone| registry::find(gone).is_none()) {
        count(&FULL);
    }
}

/// A script that every PC runs (`is_common`), or that of a ship outside, asks at `dps` of the object at `object`, and further
/// along `way`. X4's value it gets for all of that, and the way is at its end; None: X4's own answer is right.
pub(super) fn answer(object: usize, way: Address, is_common: bool) -> Option<[u64; 2]> {
    let (own, sector) = (Address::new(object), local::sector_key(object));
    if own.is_null() || decides(sector) == Decides::Everyone || !is_thing(own) {
        return None;
    }
    let Some(which) = asked(way) else {
        OTHERS.fetch_add(is_common.into(), Relaxed);
        return None;
    };
    let runtime = runtime_of(own);
    let held = KEPT.of(runtime, sector).0[which];
    if is_common {
        let key = leave::key_by_all(runtime).unwrap_or(0);
        SUM.store(lockstep::seed(SUM.load(Relaxed), gate::tick(), key, held, which as u64, 0), Relaxed);
        count(&ASKS);
    }
    let x4s = here(own, x4s(own, &[ALL]).unwrap_or(0)).0[which];
    OTHERWISE.fetch_add((x4s != held).into(), Relaxed);
    let many = way.offset(property_path::MANY).load_plain::<usize>();
    way.offset(property_path::NEXT).store_plain(many);
    Some([u64::from(KIND), held])
}

/// The owner begins to read a sector.
pub(super) fn begin_read() {
    READ_COUNT.store(0, Relaxed);
}

/// The others know something else than that a thing does `all` in a second: `told` is what they were told, if anything was.
pub(super) fn is_news(told: Option<Might>, all: u64) -> bool {
    told.unwrap_or(Might::NONE).0[0] != all
}

/// The owner of the sector `sector`, right after a step: it has read the live `object` for a record.
pub(super) fn read(sector: u64, object: Address) {
    if !is_thing(object) {
        return;
    }
    let runtime = runtime_of(object);
    let all = x4s(object, &[ALL]).unwrap_or(0);
    if !is_news(KEPT.told(runtime, sector), all) {
        return;
    }
    let at = READ_COUNT.load(Relaxed);
    let Some(place) = READ.get(at) else {
        return count(&LATER);
    };
    place.set((runtime, here(object, all)));
    READ_COUNT.store(at + 1, Relaxed);
}

/// The owner: of what is read of a sector the things in these places, into `room` for its record. Its bytes, None: no room.
pub(super) fn write(read: Range<usize>, room: &mut [u8]) -> Option<usize> {
    let read = READ.get(read)?.iter().map(Cell::get);
    let named = read.filter_map(|(runtime, own)| {
        let key = leave::key_told(runtime);
        if key.is_none() {
            count(&NAMELESS);
        }
        key.map(|key| (key, own))
    });
    pack(room, named)
}

/// Write `things`, each its key and what it can do, into `room`, their count first; the bytes, None: no room.
pub(super) fn pack(room: &mut [u8], things: impl Iterator<Item = (u64, Might)>) -> Option<usize> {
    let (number, rest) = room.split_first_chunk_mut()?;
    let mut places = rest.chunks_exact_mut(TOLD_BYTES);
    let mut told = 0u32;
    for (key, own) in things {
        let words = core::iter::once(key).chain(own.0);
        for (to, word) in places.next()?.chunks_exact_mut(size_of::<u64>()).zip(words) {
            to.copy_from_slice(&word.to_le_bytes());
        }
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

/// Those in what `split` found: the key of each and what it can do.
pub(super) fn unpack(told: &[u8]) -> impl Iterator<Item = (u64, Might)> + '_ {
    told.chunks_exact(TOLD_BYTES).filter_map(|own| {
        let mut from = Reader(own);
        let key = from.long()?;
        let mut own = Might::NONE;
        for to in &mut own.0 {
            *to = from.long()?;
        }
        Some((key, own))
    })
}

/// Every PC, the owner too: its record of the sector `sector`, which has an owner, is done here and says `told` (`split`).
pub(super) fn tell(sector: u64, told: &[u8]) {
    for (key, own) in unpack(told) {
        count(&TOLD);
        match leave::here(key).filter(|there| local::sector_key(there.value()) == sector) {
            Some(there) => keep(runtime_of(there), sector, own),
            None => count(&MISSING),
        }
    }
}

/// Every PC: from now on somebody decides for the sector `sector`, or nobody; `begin` says what is in it.
pub(super) fn begins(sector: u64) {
    KEPT.forget(sector);
}

/// Every PC: the live `object`, with the portable key `key`, is in the sector `sector` that begins.
pub(super) fn begin(sector: u64, key: u64, object: Address) {
    if !is_thing(object) {
        return;
    }
    let own = here(object, x4s(object, &[ALL]).unwrap_or(0));
    if own != Might::NONE {
        BEGUN.fetch_add(lockstep::seed(0, sector, key, own.0[0], 0, 0), Relaxed);
        keep(runtime_of(object), sector, own);
    }
}

/// Every PC in the same step: the ship at `ship`, in the sector `sector` with an owner, has just been made.
pub(super) fn made(ship: Address, sector: u64) {
    let runtime = runtime_of(ship);
    if KEPT.told(runtime, sector).is_none() {
        keep(runtime, sector, here(ship, x4s(ship, &[ALL]).unwrap_or(0)));
    }
}

/// Every PC in the same step: the ship at `ship` goes from the sector `before` into the sector `sector`.
pub(super) fn enters(ship: Address, before: u64, sector: u64) {
    let runtime = runtime_of(ship);
    if decides(sector) == Decides::Everyone {
        return KEPT.left(runtime);
    }
    let own = match decides(before) {
        Decides::Everyone => here(ship, x4s(ship, &[ALL]).unwrap_or(0)),
        _ => KEPT.of(runtime, before),
    };
    keep(runtime, sector, own);
}

/// The part of the `PERF_HANDS` row. The first five are the same on every PC.
pub(super) fn hands_fields(row: &mut Row<'_>) {
    row.u64("sown_mg_told", TOLD.load(Relaxed));
    row.hex_u64("sown_mg_begun", BEGUN.load(Relaxed));
    row.u64("sown_mg_asked", ASKS.load(Relaxed));
    row.hex64("sown_mg_sum", SUM.load(Relaxed));
    row.u64("sown_mg_others", OTHERS.load(Relaxed));
    for (name, own) in [
        ("sown_mg_otherwise", &OTHERWISE),
        ("sown_mg_nameless", &NAMELESS),
        ("sown_mg_missing", &MISSING),
        ("sown_mg_full", &FULL),
        ("sown_mg_later", &LATER),
    ] {
        row.u64(name, own.load(Relaxed));
    }
    row.u64("sown_mg_us", qpc_to_us(TICKS.load(Relaxed), qpc_freq()));
}
