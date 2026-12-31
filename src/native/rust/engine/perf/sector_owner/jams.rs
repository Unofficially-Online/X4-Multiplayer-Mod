//! How long the lines at a station's docks are, as X4's scripts see it: normal, busy or a gridlock (`istrafficlevel`). X4 works
//! that out from the longest of the three lists of who waits at the station (`books`), and in an owned sector its owner alone
//! has those. A pilot from outside that looks for a place to restock passes over a station with a gridlock (X4's script
//! interrupt.restock, the only one that asks). That script runs on every PC: MEASURED in hl14-loop, step 9,842, it heard of a
//! gridlock on PC 2 and of none on PC 1, passed the station over on the one and went on asking it on the other, and from there
//! the shared random numbers parted.
//!
//! So whoever asks from outside gets what the owner told, on the owner's PC too. The owner tells each change after the step it
//! came in; between that step and the one of the record everybody hears the level before. When a sector gets an owner the world
//! is the same everywhere: every PC keeps the levels it finds then. A station nothing is known of is normal. When it is
//! everybody's again nobody waits at any dock of it (`books::close`), so all are normal on every PC. So is a ship with docks that
//! goes to another sector (`books::leaves`): what was told of it goes with the old one (`enters`), and news from there that comes
//! behind it says nothing here.
//!
//! X4 reads the level from a stand-in; the station keeps its own, by which its docks take their time.
//!
//! `sown_jm_asked`, `_told`, `_late` and `_sum`, which is made of every level found, told and answered in order, are the same on
//! every PC, and so is `sown_jm_steps`, the longest from X4's change to the step from which everybody hears it; `_told` above 0
//! says that this stands. `sown_jm_otherwise`: answers that are not what this PC has, without this its
//! scripts would have gone by that. Goal 0: `_thread`, `_missing`, `_full` and `_nameless`.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::event_source::function::POST_EVENT;
use x4::{Address, Cell, Row, gate, lockstep, registry};

use super::attention::{chain, runtime_of};
use super::events::count;
use super::struck::{Kept, Told};
use super::values::Reader;
use super::{Decides, decides, leave, local, news, pilot};

/// X4 posts an event: whose, the event, when it is due, and whether one due now is heard at once.
pub(super) type PostFn = extern "C" fn(Address, Address, f64, u8);

/// See `PostFn`: X4 calls it where the level of a station has changed, and only there.
pub(super) const POST: u32 = POST_EVENT.rva;
/// The first word of such news, where that for a script has its `news::Ear`.
pub(super) const CODE: u32 = 21;
/// X4's number for `istrafficlevel`.
const ASKED_FOR: u32 = 0x301;
/// A station or a ship with docks: its level.
const LEVEL: usize = 0xa10;
/// The random word's domain of `SUM`, "X4JMLEVL".
const DOMAIN: u64 = 0x5834_4a4d_4c45_564c;
/// Stations kept at most: those that are not normal.
const STATIONS: usize = 1 << 9;
/// Changes that wait to be told, at most.
const DUE_MAX: usize = 64;

/// X4's level of a station: `NONE` is normal, 2 busy, 3 a gridlock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Level(pub(super) u32);

impl Told for Level {
    const NONE: Self = Self(1);
}

/// The stations of the sectors with an owner that are not normal for everybody.
static KEPT: Kept<Level, STATIONS> = Kept::new();
/// The stations of this PC's sectors whose level has changed, by their runtime IDs, each with the step it did so in,
static DUE: [Cell<(u64, u64)>; DUE_MAX] = [const { Cell::new((0, 0)) }; DUE_MAX];
/// and how many.
static DUE_COUNT: AtomicUsize = AtomicUsize::new(0);

/// Words of a station up to its level, and it.
pub(super) const WORDS: usize = LEVEL / size_of::<u64>() + 1;
/// The first words of a station.
pub(super) type Head = [u64; WORDS];
/// Stand-ins, one after the other: X4 asks one station at a time and keeps none.
static STAND_INS: [Cell<Head>; 2] = [const { Cell::new([0; WORDS]) }; 2];
/// The next one's number.
static NEXT: AtomicUsize = AtomicUsize::new(0);

/// Questions of scripts all PCs run: the same on every PC,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// and so are the changes that were told,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// those of them whose sector was everybody's by then, or that were in another one,
static LATE: AtomicU64 = AtomicU64::new(0);
/// the most steps from a change to when it was told,
static STEPS: AtomicU64 = AtomicU64::new(0);
/// and one number made of all levels in order.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Answers that are not what this PC has.
static OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// What this PC told,
static SENT: AtomicU64 = AtomicU64::new(0);
/// and what had to wait for a later step: there was no room.
static WAITS: AtomicU64 = AtomicU64::new(0);
/// Stations that had no key to tell them by,
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// that are not here though they were told,
static MISSING: AtomicU64 = AtomicU64::new(0);
/// and those there was no place for.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Changes on another thread than X4's own.
static OTHER_THREAD: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    KEPT.clear();
    DUE_COUNT.store(0, Relaxed);
    [&ASKED, &TOLD, &LATE, &STEPS, &SUM].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Everybody gets the same answer to a question with X4's number `number`.
pub(super) fn covers(number: u32) -> bool {
    number == ASKED_FOR
}

/// The level of the live `station` on this PC.
fn here(station: Address) -> Level {
    Level(station.offset(LEVEL).load_plain::<u32>())
}

/// `SUM` with one thing more: `what` is 1 for a level that was told, 2 for an answer.
fn add(what: u64, key: u64, level: Level) {
    SUM.store(mark(SUM.load(Relaxed), what, key, level), Relaxed);
}

/// One number made of `sum` and a level.
fn mark(sum: u64, what: u64, key: u64, level: Level) -> u64 {
    lockstep::seed(sum ^ DOMAIN, gate::tick(), what, key, level.0.into(), 0)
}

/// What news says of its sector.
fn name_of(sector: u64) -> u32 {
    lockstep::mix(sector) as u32
}

/// Every PC in the same step: the station `runtime` in the sector `sector` with an owner has this level for everybody.
fn keep(runtime: u64, sector: u64, level: Level) {
    if !note(&KEPT, (runtime, sector, level), |gone| registry::find(gone).is_none()) {
        count(&FULL);
    }
}

/// `kept` has the level `own.2` of the station `own.0` in the sector `own.1`; one that is normal needs no place. False: there is
/// none.
pub(super) fn note<const N: usize>(
    kept: &Kept<Level, N>,
    own: (u64, u64, Level),
    is_gone: impl Fn(u64) -> bool,
) -> bool {
    if own.2 == Level::NONE {
        kept.left(own.0);
        return true;
    }
    kept.tell(own, is_gone)
}

/// Every PC: from now on somebody decides for the sector `sector`, or nobody; `begin` says what is in it.
pub(super) fn begins(sector: u64) {
    KEPT.forget(sector);
}

/// Every PC: the live `object` with the key `key` is in the sector `sector` that begins, and the same everywhere.
pub(super) fn begin(sector: u64, key: u64, object: Address) {
    if !pilot::has_posts(object) || here(object) == Level::NONE {
        return;
    }
    let level = here(object);
    // each PC finds what is in a sector in an order of its own
    SUM.fetch_add(mark(0, 0, key, level), Relaxed);
    keep(runtime_of(object), sector, level);
}

/// Every PC in the same step: the ship at `ship` goes from the sector `before` into the sector `sector`, and so do the ships in
/// its docks.
pub(super) fn enters(ship: Address, before: u64, sector: u64) {
    if before == sector {
        return;
    }
    let is_in = |own: &(u64, u64, Level)| {
        registry::find(own.0).is_some_and(|at| chain(Address::of(at)).any(|at| at == ship))
    };
    KEPT.of_sector(before, true).filter(is_in).for_each(|own| KEPT.left(own.0));
}

/// A script from outside asks for the level of the live thing at `object`; `is_common`: every PC runs it. The one X4 answers
/// from.
pub(super) fn seen(object: usize, is_common: bool) -> usize {
    let own = Address::new(object);
    if own.is_null() || !pilot::has_posts(own) {
        return object; // X4 has no answer
    }
    let sector = local::sector_key(object);
    if decides(sector) == Decides::Everyone {
        return object;
    }
    let runtime = runtime_of(own);
    let level = KEPT.of(runtime, sector);
    if is_common {
        count(&ASKED);
        add(2, leave::key_by_all(runtime).unwrap_or(0), level);
    }
    if level == here(own) {
        return object;
    }
    count(&OTHERWISE);
    let place = &STAND_INS[NEXT.fetch_add(1, Relaxed) % STAND_INS.len()];
    place.set(with_level(own.load_plain::<Head>(), level));
    core::ptr::from_ref(place).expose_provenance()
}

/// The first words of a station, but with the level `level`; what stands beside it in the same word stays.
pub(super) fn with_level(mut own: Head, level: Level) -> Head {
    let last = &mut own[WORDS - 1];
    *last = *last & !u64::from(u32::MAX) | u64::from(level.0);
    own
}

/// X4 has given `station` another level and posts the `event` of it.
pub(super) extern "C" fn on_change(station: Address, event: Address, due_at: f64, at_once: u8) {
    if super::requested() {
        if !gate::on_frame_thread() {
            count(&OTHER_THREAD);
        } else if decides(local::sector_key(station.value())) == Decides::Here {
            due(runtime_of(station), gate::tick());
        }
    }
    POST_EVENT.as_c_fn::<PostFn>()(station, event, due_at, at_once);
}

/// The owner: the level of the station `runtime` is to be told, which has changed in the step `at`.
fn due(runtime: u64, at: u64) {
    let many = DUE_COUNT.load(Relaxed);
    if DUE[..many].iter().any(|own| own.get().0 == runtime) {
        return;
    }
    let Some(place) = DUE.get(many) else { return count(&FULL) };
    place.set((runtime, at));
    DUE_COUNT.store(many + 1, Relaxed);
}

/// The owner, after a step: the changes of it are told. What has no room waits for the next step.
pub(super) fn say() {
    let many = DUE_COUNT.swap(0, Relaxed);
    // One that waits again has a place in front of those not looked at yet.
    for place in &DUE[..many] {
        let (runtime, at) = place.get();
        if !is_done(runtime, at) {
            count(&WAITS);
            due(runtime, at);
        }
    }
}

/// See `say`: the station `runtime`, changed in the step `at`. It is told each time X4 changes it, whatever was told last, for
/// that may still be on its way. False: there is no room.
fn is_done(runtime: u64, at: u64) -> bool {
    let Some(station) = registry::find(runtime).map(Address::of) else { return true };
    let sector = local::sector_key(station.value());
    if decides(sector) != Decides::Here {
        return true;
    }
    let Some(key) = leave::key_told(runtime) else {
        count(&NAMELESS);
        return true;
    };
    let is_sent = news::send(|out| {
        out.word(CODE);
        out.long(key);
        out.word(here(station).0);
        out.word(at as u32);
        out.word(name_of(sector));
    });
    SENT.fetch_add(is_sent.into(), Relaxed);
    is_sent
}

/// Every PC in the same step: this level the station has for everybody.
pub(super) fn go(mut from: Reader<'_>) -> Option<&'static AtomicU64> {
    let (key, level, at, name) = (from.long()?, Level(from.word()?), from.word()?, from.word()?);
    STEPS.fetch_max((gate::tick() as u32).wrapping_sub(at).into(), Relaxed);
    add(1, key, level);
    let Some(own) = leave::here(key) else {
        count(&MISSING);
        return Some(&TOLD);
    };
    let sector = local::sector_key(own.value());
    if decides(sector) == Decides::Everyone || name_of(sector) != name {
        count(&LATE);
    } else {
        keep(runtime_of(own), sector, level);
    }
    Some(&TOLD)
}

/// The part of the `PERF_NEAR` row. The first four are the same on every PC, and `sown_jm_sum`.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_jm_asked", &ASKED),
        ("sown_jm_told", &TOLD),
        ("sown_jm_late", &LATE),
        ("sown_jm_steps", &STEPS),
        ("sown_jm_otherwise", &OTHERWISE),
        ("sown_jm_sent", &SENT),
        ("sown_jm_waits", &WAITS),
        ("sown_jm_nameless", &NAMELESS),
        ("sown_jm_missing", &MISSING),
        ("sown_jm_full", &FULL),
        ("sown_jm_thread", &OTHER_THREAD),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_jm_sum", SUM.load(Relaxed));
}
