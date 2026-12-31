//! The events of an early traffic pass, kept until its join. X4's pass posts from five calls in three of its functions:
//! a lane net taken away and its ships let go (0x831440), a ship of the traffic whose time is over (0x8aae20), a zone's
//! share in the traffic (0x8bc970). The ships' own thread runs the same functions in its Move, so only the pass's thread
//! is kept, and only while an early pass is out; every other post goes on to X4 at once. At the join (frame thread) they
//! are made in the order the pass posted them, as posts_keep makes the path pass's: the source found again by its
//! runtime ID, else the event let go as X4 lets go one of a source that is no more.
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::data::event_source;
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{self, Site, Stub};
use x4::{Cell, Row, image};

use crate::determinism::navigation::path_parallel::posts_keep::{self, Kept};

/// Kept events per pass; one past this goes to X4 at once (counted, has to be 0).
const KEEP_MAX: usize = 1024;
/// A page with one jump to `post`.
const PAGE: usize = 4096;
/// The pass's calls of PostEventDeferred.
const CALLS: usize = 5;

/// One of the five calls.
const fn call(at: u32) -> facts::Site {
    facts::Site::new(at, &[], None, event_source::function::POST_EVENT_DEFERRED.rva, SiteKind::Call, 0)
}
/// Where they are (9.00 RVA).
static FACTS: [facts::Site; CALLS] =
    [call(0x0083_161c), call(0x0083_17c6), call(0x008a_b04b), call(0x008a_b05e), call(0x008b_cb12)];
/// Their patches.
static SITES: [Site; CALLS] = [const { Site::new() }; CALLS];
/// A near page with one jump to a function of ours.
pub(super) type Jump = Stub<PAGE>;
/// The jump they all call (kept across sessions).
static STUB: Cell<Option<Jump>> = Cell::new(None);

/// Slots handed out in this pass.
static TAKEN: AtomicU32 = AtomicU32::new(0);
/// The kept events: source, its runtime ID, event, the time's bits.
static LIST: [[AtomicU64; 4]; KEEP_MAX] = [const { [const { AtomicU64::new(0) }; 4] }; KEEP_MAX];
/// Events kept, made, let go, and those past the list.
static COUNTS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

/// Every counter 0, nothing kept (the arm).
pub(super) fn reset() {
    for count in &COUNTS {
        count.store(0, Relaxed);
    }
    TAKEN.store(0, Release);
}

/// The five calls are ours. False: one of them is not X4's; nothing stays changed.
pub(super) fn arm() -> bool {
    let code = Code::of(post as extern "C" fn(usize, usize, f64));
    let done = SITES.iter().zip(&FACTS).all(|(site, fact)| take(site, fact, &STUB, code));
    if !done {
        let _ = restore();
    }
    done
}

/// One call through the jump in `kept`, which leads to `code`.
pub(super) fn take(
    site: &'static Site,
    fact: &'static facts::Site,
    kept: &Cell<Option<Jump>>,
    code: Code,
) -> bool {
    if site.installed() {
        return true;
    }
    site.aim_call(fact, c"traffic_early", None);
    let stub = kept.get().or_else(|| Stub::near(fact, code, |start| site.reaches(start)));
    let Some(stub) = stub else { return false };
    kept.set(Some(stub));
    site.aim_call(fact, c"traffic_early", Some(stub.code()));
    site.reaches(stub.code()) && site.install()
}

/// X4's calls back. False: someone else changed one.
pub(super) fn restore() -> bool {
    give_back(&SITES)
}

/// These calls X4's again. False: someone else changed one.
pub(super) fn give_back(sites: &[Site]) -> bool {
    sites.iter().fold(true, |back, site| (!site.installed() || site.restore()) && back)
}

/// Another part's sum over the bytes `copy` of X4 from `rva` on: our calls in them read as X4's own. The region camera
/// asks for 0x831440 again at its turn in every running game (region_camera/site_states.h rc_pins_ok).
pub(super) fn original_view(rva: u32, copy: &mut [u8]) {
    view(&SITES, &FACTS, rva, copy);
}

/// The same for these calls.
pub(super) fn view(sites: &[Site], facts: &[facts::Site], rva: u32, copy: &mut [u8]) {
    for (_, fact) in sites.iter().zip(facts).filter(|(site, _)| site.installed()) {
        put_back(fact.rva, x4_call(fact), rva, copy);
    }
}

/// X4's own bytes of a call.
fn x4_call(fact: &facts::Site) -> [u8; 5] {
    patch::call_bytes(patch::rel32(image::address(fact.rva), image::address(fact.target)))
}

/// The bytes `own` of the call at `at` into `copy`, X4's bytes from `rva` on, as far as they lie in it.
fn put_back(at: u32, own: [u8; 5], rva: u32, copy: &mut [u8]) {
    for (n, byte) in own.into_iter().enumerate() {
        let place = (at as usize + n).checked_sub(rva as usize);
        if let Some(to) = place.and_then(|place| copy.get_mut(place)) {
            *to = byte;
        }
    }
}

/// All five are ours (the tick check of an armed switch).
pub(super) fn owned() -> bool {
    SITES.iter().all(Site::owned)
}

/// A pass is about to begin.
pub(super) fn begin() {
    TAKEN.store(0, Release);
}

/// In X4's place, any thread: the pass's own event kept, any other posted.
pub(super) extern "C" fn post(source: usize, event: usize, time: f64) {
    if !super::works_for() || !keep(source, event, time) {
        posts_keep::x4_post(source, event, time);
    }
}

/// One event into the next slot; false when the list is full.
fn keep(source: usize, event: usize, time: f64) -> bool {
    let slot = TAKEN.fetch_add(1, AcqRel) as usize;
    let Some(room) = LIST.get(slot) else {
        COUNTS[3].fetch_add(1, Relaxed);
        return false;
    };
    let words = [source as u64, posts_keep::source_id(source), event as u64, time.to_bits()];
    for (word, value) in room.iter().zip(words) {
        word.store(value, Relaxed);
    }
    COUNTS[0].fetch_add(1, Relaxed);
    true
}

/// The kept events in the order they were posted; `room` takes them.
fn taken(room: &mut [Kept]) -> usize {
    let count = (TAKEN.swap(0, AcqRel) as usize).min(room.len());
    for (slot, (kept, words)) in room.iter_mut().zip(&LIST).enumerate().take(count) {
        let [source, id, event, time] = [0, 1, 2, 3].map(|n| words[n].load(Relaxed));
        *kept = Kept::new([source, id, event, time], slot);
    }
    count
}

/// At the join (the pass is over): the kept events made.
pub(super) fn make() {
    if TAKEN.load(Acquire) == 0 {
        return;
    }
    let mut room = [Kept::default(); KEEP_MAX];
    let count = taken(&mut room);
    let (made, gone) = posts_keep::make(&mut room[..count]);
    COUNTS[1].fetch_add(made, Relaxed);
    COUNTS[2].fetch_add(gone, Relaxed);
}

/// The row's part.
pub(super) fn fields(row: &mut Row<'_>) {
    row.key("te_posts");
    for (n, count) in COUNTS.iter().enumerate() {
        if n != 0 {
            row.append_text("/");
        }
        row.append_u64(count.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sum over a function sees X4's call where ours stands, cut at either end, and nothing else changed.
    #[test]
    fn another_parts_sum_reads_x4s_call() {
        let mut copy = [0xaa; 12];
        put_back(0x1004, [0xe8, 1, 2, 3, 4], 0x1000, &mut copy);
        assert_eq!(copy, [0xaa, 0xaa, 0xaa, 0xaa, 0xe8, 1, 2, 3, 4, 0xaa, 0xaa, 0xaa]);
        put_back(0x0ffe, [0xe8, 5, 6, 7, 8], 0x1000, &mut copy);
        put_back(0x100a, [0xe8, 5, 6, 7, 8], 0x1000, &mut copy);
        assert_eq!(copy, [6, 7, 8, 0xaa, 0xe8, 1, 2, 3, 4, 0xaa, 0xe8, 5]);
        put_back(0x2000, [0; 5], 0x1000, &mut copy);
        assert_eq!(copy[11], 5);
    }

    /// Events come back in the order they were posted, the ones past the list are X4's and counted.
    #[test]
    fn the_list_keeps_the_order_and_ends() {
        reset();
        for n in 0..KEEP_MAX + 2 {
            // no source: nothing of X4 is read
            assert_eq!(keep(0, 0x1000 + n, n as f64), n < KEEP_MAX);
        }
        let mut room = [Kept::default(); KEEP_MAX];
        assert_eq!(taken(&mut room), KEEP_MAX);
        assert_eq!(room[0], Kept::new([0, 0, 0x1000, 0f64.to_bits()], 0));
        assert_eq!(room[7], Kept::new([0, 0, 0x1007, 7f64.to_bits()], 7));
        assert_eq!(COUNTS.each_ref().map(|count| count.load(Relaxed)), [KEEP_MAX as u64, 0, 0, 2]);
        assert_eq!(taken(&mut room), 0);
        reset();
    }
}
