//! Is what ships and stations hold, and what is booked there, the same on every PC, in the sectors that go by turns? The
//! deals' records change both in the same step everywhere, so it should be; what came or went by a door nobody has closed
//! shows here. Only looked at, nothing is set (`trade::holds` does that where the carry is one stop).
//! After a turn, when the sector is the same everywhere, every PC works out a number for each of its parts, one part a
//! step, in the same steps. The owner tells its numbers with the next turn, and the others compare. An object belongs to
//! the part its key says, so no PC needs another's order, and a number says in which eighth to look.
//! In the same way: who leads each of them, as what, and which roles the groups of its own followers have. X4 keeps the
//! role of a follower at its leader, so a ship every PC works out may do another thing on one of them because of a leader
//! out there.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Cell, Row, gate, lockstep, os};

use super::leaders;
use super::leave;
use super::pieces::us_since;
use super::plan::NAMED_MAX;
use super::trade::holds;
use super::values::Reader;

/// Parts of a sector.
pub(super) const PARTS: usize = 8;
/// The numbers of a sector: for each part what is held, then for each part who leads whom.
pub(super) const SUMS: usize = 2 * PARTS;
/// Bytes that are told: the step the numbers are of (0: there are none), and the numbers.
pub(super) const TOLD: usize = 8 * (1 + SUMS);
/// Sectors whose numbers are worked out at one time, at most.
const SECTORS: usize = 8;
/// Ships and stations in one, at most.
const HOLDERS: usize = 4096;
/// Objects in one, at most.
const OBJECTS: usize = 32_768;
/// No sector.
const NONE: u64 = u64::MAX;
/// The bits of `parts_apart` that say what is held is not the same.
const HOLDS_APART: u64 = (1 << PARTS) - 1;

/// C's list of the objects in a sector: its key, the room and its size; how many there are, -1: it can not be read.
pub(super) type Under = extern "C" fn(u64, *mut u64, usize) -> i64;

/// Room for such a list.
static LIST: [Cell<u64>; OBJECTS] = [const { Cell::new(0) }; OBJECTS];
/// The runtime IDs of what holds something in the sectors at work, each with its part.
static HOLDS: [[Cell<(u64, u8)>; HOLDERS]; SECTORS] =
    [const { [const { Cell::new((0, 0)) }; HOLDERS] }; SECTORS];

/// A sector whose numbers are worked out.
#[derive(Clone, Copy)]
struct Work {
    /// Its place in the plan, `NONE`: free.
    place: u64,
    /// Its key.
    key: u64,
    /// The step its turn ended.
    step: u64,
    /// So many of `HOLDS`.
    count: usize,
    /// The part that comes next; `None`: the list.
    part: Option<usize>,
    /// The numbers so far.
    sums: [u64; SUMS],
}

/// See `Work`.
static WORK: [Cell<Work>; SECTORS] =
    [const { Cell::new(Work { place: NONE, key: 0, step: 0, count: 0, part: None, sums: [0; SUMS] }) };
        SECTORS];
/// This PC's numbers of each sector of the plan and the step they are of; 0: none.
static KNOWN: [Cell<(u64, [u64; SUMS])>; NAMED_MAX] = [const { Cell::new((0, [0; SUMS])) }; NAMED_MAX];

/// Ships and stations looked at: the same on every PC.
static OBJECTS_SEEN: AtomicU64 = AtomicU64::new(0);
/// Parts of others' sectors compared,
static COMPARED: AtomicU64 = AtomicU64::new(0);
/// and those that were not the owner's.
static APART: AtomicU64 = AtomicU64::new(0);
/// Those with other leaders or roles than the owner's.
static LED_APART: AtomicU64 = AtomicU64::new(0);
/// Sectors that could not be compared: the first turn, or more than there is room for.
static UNSURE: AtomicU64 = AtomicU64::new(0);
/// The first that was not the owner's: the sector's key,
static FIRST_KEY: AtomicU64 = AtomicU64::new(0);
/// a bit for each number, and the step before.
static FIRST_PARTS: AtomicU64 = AtomicU64::new(0);
/// See `FIRST_PARTS`.
static FIRST_STEP: AtomicU64 = AtomicU64::new(0);
/// The most microseconds this took in one step.
static MAX_US: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    for work in &WORK {
        work.set(Work { place: NONE, ..work.get() });
    }
    KNOWN.iter().for_each(|known| known.set((0, [0; SUMS])));
    FIRST_KEY.store(0, Relaxed);
}

/// The part of the object with the key `key`.
pub(super) fn part_of(key: u64) -> usize {
    (lockstep::mix(key) % PARTS as u64) as usize
}

/// Every PC: the turn of the sector `key`, which has the place `place` in the plan, ended in this step.
pub(super) fn begin(place: usize, key: u64) {
    let Some(known) = KNOWN.get(place) else {
        return;
    };
    known.set((0, [0; SUMS]));
    let place = place as u64;
    let same = WORK.iter().find(|work| work.get().place == place);
    if let Some(free) = same.or_else(|| WORK.iter().find(|work| work.get().place == NONE)) {
        free.set(Work { place, key, step: gate::tick(), count: 0, part: None, sums: [0; SUMS] });
    }
}

/// Every PC, after every step.
pub(super) fn go(under: Under) {
    if WORK.iter().all(|work| work.get().place == NONE) {
        return;
    }
    let from = os::performance_counter();
    for (work, holders) in WORK.iter().zip(&HOLDS) {
        if work.get().place != NONE {
            work.set(on(work.get(), holders, under));
        }
    }
    MAX_US.fetch_max(us_since(from), Relaxed);
}

/// The next piece of `work`.
fn on(mut work: Work, holders: &[Cell<(u64, u8)>], under: Under) -> Work {
    let Some(part) = work.part else {
        match list(work.key, holders, under) {
            Some(count) => (work.count, work.part) = (count, Some(0)),
            None => work.place = NONE, // nothing is known of it: the next comparison says "unsure"
        }
        return work;
    };
    let of_part = || {
        let all = holders[..work.count].iter().map(Cell::get);
        all.filter(|&(_, own)| usize::from(own) == part).map(|(runtime, _)| runtime)
    };
    let (sum, seen) = holds::sum(of_part());
    let led = leaders::sum(of_part());
    work.sums[part] = sum;
    work.sums[PARTS + part] = led;
    OBJECTS_SEEN.fetch_add(seen, Relaxed);
    if part + 1 < PARTS {
        work.part = Some(part + 1);
    } else {
        KNOWN[work.place as usize].set((work.step, work.sums));
        work.place = NONE;
    }
    work
}

/// What holds something in the sector `key`, into `holders`; how many. None: it can not be read, or there is no room.
fn list(key: u64, holders: &[Cell<(u64, u8)>], under: Under) -> Option<usize> {
    let count = usize::try_from(under(key, LIST.as_ptr().cast_mut().cast::<u64>(), OBJECTS)).ok()?;
    let mut used = 0;
    for runtime in LIST.get(..count)?.iter().map(Cell::get).filter(|&runtime| holds::is_holder(runtime)) {
        if let Some(key) = leave::key_of(runtime) {
            holders.get(used)?.set((runtime, part_of(key) as u8));
            used += 1;
        }
    }
    Some(used)
}

/// The owner: its numbers of the sector with this place in the plan, for its next piece.
pub(super) fn told(place: usize) -> [u8; TOLD] {
    let (step, sums) = KNOWN.get(place).map_or((0, [0; SUMS]), Cell::get);
    let mut bytes = [0; TOLD];
    for (room, number) in bytes.chunks_exact_mut(8).zip(core::iter::once(step).chain(sums)) {
        room.copy_from_slice(&number.to_le_bytes());
    }
    bytes
}

/// A bit for each number the owner told (`told`) that is not `own`, of the same step. None: they are not of the same step,
/// or there are none.
pub(super) fn parts_apart(told: &[u8], own: (u64, [u64; SUMS])) -> Option<u64> {
    let mut from = Reader(told);
    let step = from.long()?;
    if step == 0 || step != own.0 {
        return None;
    }
    let mut apart = 0;
    for (part, sum) in own.1.into_iter().enumerate() {
        apart |= u64::from(from.long()? != sum) << part;
    }
    Some(apart)
}

/// Another PC than the owner of the sector `key`: `told` came with its turn, and this PC has not begun anew yet.
pub(super) fn compare(place: usize, key: u64, told: &[u8]) {
    let own = KNOWN.get(place).map_or((0, [0; SUMS]), Cell::get);
    let Some(apart) = parts_apart(told, own) else {
        UNSURE.fetch_add(1, Relaxed);
        return;
    };
    COMPARED.fetch_add(PARTS as u64, Relaxed);
    APART.fetch_add(u64::from((apart & HOLDS_APART).count_ones()), Relaxed);
    LED_APART.fetch_add(u64::from((apart & !HOLDS_APART).count_ones()), Relaxed);
    if apart != 0 && FIRST_KEY.load(Relaxed) == 0 {
        FIRST_KEY.store(key, Relaxed);
        FIRST_PARTS.store(apart, Relaxed);
        FIRST_STEP.store(own.0, Relaxed);
    }
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ht_objects", OBJECTS_SEEN.load(Relaxed));
    row.u64("sown_ht_compared", COMPARED.load(Relaxed));
    row.u64("sown_ht_apart", APART.load(Relaxed));
    row.u64("sown_ht_led_apart", LED_APART.load(Relaxed));
    row.u64("sown_ht_unsure", UNSURE.load(Relaxed));
    row.u64("sown_ht_us_max", MAX_US.load(Relaxed));
    let key = FIRST_KEY.load(Relaxed);
    if key != 0 {
        row.key("sown_ht_first").append_hex_u64(key).append_char(b':');
        row.append_hex_u64(FIRST_PARTS.load(Relaxed)).append_char(b':').append_u64(FIRST_STEP.load(Relaxed));
    }
}
