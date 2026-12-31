//! Who takes and gives back numbers. What the simulation does with the shared lists is the same on every PC, to the order
//! of the free numbers behind it; what a page or the picture does to them is named, with X4's functions on the way.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::sync::X4Lock;
use x4::{Address, Cell, Row, gate, image, stack};

use super::bank::{self, FIRST, LAST, UNUSED, USED};
use super::doors::{LISTS, LOCK};

/// A shared number was taken.
pub(super) const TAKEN: usize = 0;
/// One was given back.
pub(super) const GIVEN: usize = 1;
/// An own number was taken, by another look than the page 'Exchange wares'.
const OWN: usize = 2;
/// A shared number was taken on a thread nobody takes one on.
const ELSEWHERE: usize = 3;
/// Their names in the row.
const KINDS: [&str; 4] = ["taken", "given", "own", "elsewhere"];
/// The lists' names.
const NAMES: [&str; 2] = ["orders", "accounts"];

/// So many of X4's functions are named, from the number's maker outwards.
const CALLERS: usize = 6;
/// Frames of a walk; those outside X4's code are left out.
const WALK: usize = 24;
/// Of what looks did to the shared lists, and of their own numbers, the first and the last so many are kept.
const KEPT: usize = 4;
/// Of the own numbers one in so many: the map can take some for each picture.
const SELDOM: usize = 64;
/// So many free numbers from each end of a list go into its sums.
const ENDS: usize = 1024;
/// How a sum goes on.
const PRIME: u64 = 0x100_0000_01b3;

/// One number a look took or gave back.
#[derive(Clone, Copy)]
struct Look {
    /// The step.
    step: u64,
    /// What it did.
    kind: usize,
    /// With the number.
    handle: u64,
    /// X4's functions on the way, 9.00 RVAs.
    callers: [u32; CALLERS],
}

/// Nothing.
const NONE: Look = Look { step: 0, kind: 0, handle: 0, callers: [0; CALLERS] };

/// All that was done to each shared list since the first step, in its order, and the step of each taking: where one PC
/// takes the same numbers a step later the lists come out alike, and what was made in between has another number
/// (MEASURED, sells-buys-0500: two orders late, unlike in one row, and 48 steps later the PCs were apart).
static DONE: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Shared numbers looks took and gave back.
static BY_LOOKS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Own numbers taken.
static OWN_TAKEN: AtomicU64 = AtomicU64::new(0);
/// Those of them that are not a page's exchange offers.
static OWN_ELSE: AtomicU64 = AtomicU64::new(0);
/// Own numbers given back.
static OWN_GIVEN: AtomicU64 = AtomicU64::new(0);
/// Looks that found no own number free.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Shared numbers taken where neither a step nor a look is known to run.
static STRAYS: AtomicU64 = AtomicU64::new(0);
/// See `KEPT`: the shared lists' first and last ones, then the own ones'.
static LOOKS: Cell<[[Look; KEPT]; 4]> = Cell::new([[NONE; KEPT]; 4]);

/// A session begins.
pub(super) fn forget() {
    for count in DONE.iter().chain(&BY_LOOKS).chain([&OWN_TAKEN, &OWN_ELSE, &OWN_GIVEN, &FULL, &STRAYS]) {
        count.store(0, Relaxed);
    }
    LOOKS.set([[NONE; KEPT]; 4]);
}

/// Somebody joins, behind the same step on every PC: what was done to the lists is told from here on.
pub(super) fn anew() {
    DONE.iter().for_each(|done| done.store(0, Relaxed));
}

/// Keep who does `kind` with `handle` now, the `nth` of its kind.
fn keep(kind: usize, handle: u64, nth: u64) {
    let nth = nth as usize;
    let (from, step) = if kind == OWN { (2, SELDOM) } else { (0, 1) };
    if nth >= KEPT && !nth.is_multiple_of(step) {
        return;
    }
    let place = if nth < KEPT { (from, nth) } else { (from + 1, nth / step % KEPT) };
    let (mut callers, mut on_the_way) = ([0; CALLERS], [0; WALK]);
    let found = stack::capture_rvas(0, &mut on_the_way).min(CALLERS);
    callers[..found].copy_from_slice(&on_the_way[..found]);
    LOOKS.set_at2(place.0, place.1, Look { step: gate::tick(), kind, handle, callers });
}

/// `sum`, and `kind` was done with the number `handle` in step `step`. The step counts for a taking only.
pub(super) fn with(sum: u64, kind: usize, handle: u64, step: u64) -> u64 {
    let step = if kind == TAKEN { step.rotate_left(40) } else { 0 };
    (sum ^ (handle << 1 | kind as u64) ^ step).wrapping_mul(PRIME).rotate_left(23)
}

/// The shared number `handle` of list `list` was taken or given back (`kind`), by a look or the simulation.
pub(super) fn shared(list: usize, kind: usize, handle: u64, look: bool) {
    let done = &DONE[list];
    done.store(with(done.load(Relaxed), kind, handle, gate::tick()), Relaxed);
    by_look(kind, handle, look);
}

/// As `shared`, and the number is laid aside: every PC does that at another time.
pub(super) fn by_look(kind: usize, handle: u64, look: bool) {
    if look {
        keep(kind, handle, BY_LOOKS.iter().map(|count| count.load(Relaxed)).sum());
        BY_LOOKS[kind].fetch_add(1, Relaxed);
    }
}

/// The shared number `handle` was taken where neither a step nor a look is known to run.
pub(super) fn elsewhere(handle: u64) {
    keep(ELSEWHERE, handle, STRAYS.fetch_add(1, Relaxed));
}

/// A look took the own number `handle`: a page's exchange offer, or something else.
pub(super) fn own_taken(handle: u64, exchange: bool) {
    OWN_TAKEN.fetch_add(1, Relaxed);
    if !exchange {
        keep(OWN, handle, OWN_ELSE.fetch_add(1, Relaxed));
    }
}

/// An own number is free again.
pub(super) fn own_given() {
    OWN_GIVEN.fetch_add(1, Relaxed);
}

/// A look found no own number free: the shared list gives it one.
pub(super) fn full() {
    FULL.fetch_add(1, Relaxed);
}

/// The sum of the next free numbers of a list, or of the last ones.
pub(super) fn sum(numbers: impl Iterator<Item = u64>) -> u64 {
    numbers.take(ENDS).fold(0, |sum: u64, number| (sum ^ number).wrapping_mul(PRIME).rotate_left(23))
}

/// The next free number of a list. It moves when the simulation takes one, and only then: what is given back goes to the end, and
/// the own ones stand elsewhere.
pub(super) fn head(map: Address) -> u32 {
    bank::words(map)[FIRST]
}

/// `head` of each shared list; 0: there is none.
pub(super) fn heads() -> [u32; 2] {
    LISTS.map(|list| {
        let map = image::load_global(list);
        if map.is_null() { 0 } else { X4Lock::at(map.offset(LOCK)).plain(|| head(map)) }
    })
}

/// Of each list, the same on every PC that began with the others: numbers ever given, in use, free, the next one and the
/// last one, the sums of the first and the last free ones, and of all that was done to it, with the step of each taking.
/// This PC's own: `own` taken:given back:taken for something else than a page's exchange offers, `full`; `by_looks` shared
/// numbers taken:given back by looks, 0:0 when all is well; `elsewhere` shared ones taken on a thread that neither runs the
/// step nor is known to look, 0 as well; `looks` step:what:number:X4's functions of some of these.
pub(super) fn fields(row: &mut Row<'_>) {
    for ((name, list), done) in NAMES.iter().zip(LISTS).zip(&DONE) {
        let map = image::load_global(list);
        if map.is_null() {
            continue;
        }
        let (words, ends) = X4Lock::at(map.offset(LOCK))
            .plain(|| (bank::words(map), [true, false].map(|ahead| sum(bank::queue(map, ahead)))));
        row.key(name).append_u64(u64::from(words[1]) << 32 | u64::from(words[0]));
        for word in [USED, UNUSED, FIRST, LAST] {
            row.append_text(":").append_uint(words[word]);
        }
        for sum in [ends[0], ends[1], done.load(Relaxed)] {
            row.append_text(":").append_hex_u64(sum);
        }
    }
    row.key("own").append_u64(OWN_TAKEN.load(Relaxed)).append_text(":").append_u64(OWN_GIVEN.load(Relaxed));
    row.append_text(":").append_u64(OWN_ELSE.load(Relaxed));
    row.u64("full", FULL.load(Relaxed)).key("by_looks").append_u64(BY_LOOKS[TAKEN].load(Relaxed));
    row.append_text(":").append_u64(BY_LOOKS[GIVEN].load(Relaxed)).u64("elsewhere", STRAYS.load(Relaxed));
    row.key("looks").append_text("-");
    for look in LOOKS.get().iter().flatten().filter(|look| look.handle != 0) {
        row.append_text(",").append_u64(look.step).append_text(":").append_text(KINDS[look.kind]);
        row.append_text(":").append_hex_u64(look.handle);
        for caller in look.callers {
            row.append_text(":").append_hex(caller);
        }
    }
}
