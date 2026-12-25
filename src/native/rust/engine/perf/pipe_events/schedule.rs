//! X4's due-event schedule: one red-black set of (earliest pending time, source) (node: parent +0, left +8, right
//! +0x10, time +0x20, source +0x28; the header is its own end). Modes 1 and 3 check it once a second: every
//! scheduled source has a vtable inside the image and is keyed by the first time of its own queue. Mode 3 also
//! takes a freed source out before the due-event pass can call it.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::event_system::global::{
    COMMAND_QUEUE_DIRTY, SOURCE_SCHEDULE, SOURCE_SCHEDULE_2F6A9C8, SOURCE_SCHEDULE_COUNT,
    SOURCE_SCHEDULE_LEFTMOST,
};
use x4::{Address, Row, image, os, tls};

/// X4's erase of a schedule entry: (unused, pointer to {time, source}).
const ERASE_RVA: u32 = 0xa46f90;
/// Its first instructions up to the RIP-relative operand: sub rsp, 28h; mov rcx, [rip + ...].
const ERASE_HEAD: [u8; 7] = [0x48, 0x83, 0xec, 0x28, 0x48, 0x8b, 0x0d];
/// X4's per-thread game time.
const GAME_TIME: usize = 0x300;
/// The sweep looks this far past now (seconds): a due pass of one step at ten times the speed.
const AHEAD: f64 = 0.25;
/// Freed sources taken out by one sweep.
const CAP: usize = 32;
/// X4's erase.
type Erase = extern "C" fn(usize, usize, usize, usize) -> usize;

/// Checks made.
static AUDITS: AtomicU64 = AtomicU64::new(0);
/// Entries seen by them.
static NODES: AtomicU64 = AtomicU64::new(0);
/// Entries whose source has no vtable of the image: freed while scheduled.
static BAD_VTABLE: AtomicU64 = AtomicU64::new(0);
/// Entries keyed by another time than the first of the source's queue.
static BAD_KEY: AtomicU64 = AtomicU64::new(0);
/// Entries whose source has nothing pending.
static BAD_EMPTY: AtomicU64 = AtomicU64::new(0);
/// Walks that hit an unreadable link.
static BROKEN: AtomicU64 = AtomicU64::new(0);
/// Freed sources taken out.
static SWEPT: AtomicU64 = AtomicU64::new(0);
/// Time in checks and sweeps.
static NS: AtomicU64 = AtomicU64::new(0);

/// A word of X4's memory.
fn word(at: usize, offset: usize) -> Option<usize> {
    Address::new(at).offset(offset).read::<usize>()
}

/// A time of X4's memory.
fn time(at: usize, offset: usize) -> Option<f64> {
    Address::new(at).offset(offset).read::<f64>()
}

/// The next entry in order.
fn next(node: usize) -> Option<usize> {
    let mut right = word(node, 0x10)?;
    if right != 0 {
        loop {
            let left = word(right, 8)?;
            if left == 0 {
                return Some(right);
            }
            right = left;
        }
    }
    let mut child = node;
    let mut parent = word(node, 0)?;
    while word(parent, 8)? != child {
        child = parent;
        parent = word(parent, 0)?;
    }
    Some(parent)
}

/// Visit (time, source) in order until `visit` answers false. False: a broken link.
fn walk(mut visit: impl FnMut(f64, usize) -> bool) -> bool {
    let header = image::load_global(&SOURCE_SCHEDULE).value();
    let end = image::address(SOURCE_SCHEDULE.rva).value();
    let count = image::read_global::<usize>(&SOURCE_SCHEDULE_COUNT).unwrap_or(0);
    let mut node = image::read_global::<usize>(&SOURCE_SCHEDULE_LEFTMOST).unwrap_or(0);
    let mut seen = 0;
    while node != 0 && node != header && node != end {
        if seen > count {
            return false;
        }
        let (Some(at), Some(source)) = (time(node, 0x20), word(node, 0x28)) else { return false };
        if !visit(at, source) {
            return true;
        }
        seen += 1;
        let Some(after) = next(node) else { return false };
        node = after;
    }
    true
}

/// The source's memory still starts with a vtable of X4.
fn has_vtable(source: usize) -> bool {
    word(source, 0).is_some_and(|table| image::contains(table as *const u8))
}

/// The first time of the source's own queue; None when it is empty.
fn first_pending(source: usize) -> Option<f64> {
    let queue = word(source, 0x20).filter(|&queue| queue != 0)?;
    word(queue, 0x28).filter(|&count| count != 0)?;
    word(queue, 0x20).and_then(|begin| time(begin, 0x20))
}

/// The whole schedule once (main thread, before a step).
pub(super) fn audit() {
    let start = os::now_ns();
    // A pending command may still change a queue: keys are compared only when X4 has none.
    let settled = image::read_global::<i32>(&COMMAND_QUEUE_DIRTY) == Some(0);
    let whole = walk(|at, source| {
        NODES.fetch_add(1, Relaxed);
        if !has_vtable(source) {
            BAD_VTABLE.fetch_add(1, Relaxed);
        } else {
            match first_pending(source) {
                None => {
                    BAD_EMPTY.fetch_add(1, Relaxed);
                }
                Some(first) if settled && first.to_bits() != at.to_bits() => {
                    BAD_KEY.fetch_add(1, Relaxed);
                }
                Some(_) => {}
            }
        }
        true
    });
    BROKEN.fetch_add(u64::from(!whole), Relaxed);
    AUDITS.fetch_add(1, Relaxed);
    NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
}

/// Mode 3, main thread, before a step: freed sources the next due-event pass would call leave the schedule.
pub(super) fn sweep() {
    let start = os::now_ns();
    let entry = image::address(ERASE_RVA);
    let known = image::mapped(ERASE_RVA) && entry.read::<[u8; 7]>() == Some(ERASE_HEAD);
    let (Some(now), true) = (tls::block_load::<f64>(GAME_TIME), known) else { return };
    let mut dead = [(0.0f64, 0usize); CAP];
    let mut found = 0;
    walk(|at, source| {
        if at > now + AHEAD || found == CAP {
            return false;
        }
        if !has_vtable(source) {
            dead[found] = (at, source);
            found += 1;
        }
        true
    });
    if let Some(erase) = entry.as_c_fn::<Erase>() {
        for (at, source) in &dead[..found] {
            let key = [at.to_bits(), *source as u64];
            super::locked(|| erase(0, key.as_ptr() as usize, 0, 0));
            SWEPT.fetch_add(1, Relaxed);
        }
    }
    NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
}

/// Before X4's source destructor runs on the main thread: the source's entry, if it has one, is where the
/// destructor will look for it. False = it would leave an entry behind (key drift).
pub(super) fn keyed_as_expected(source: usize) -> bool {
    let Some(first) = first_pending(source) else { return true };
    let mut node = image::read_global::<usize>(&SOURCE_SCHEDULE_2F6A9C8).unwrap_or(0);
    for _ in 0..128 {
        if node == 0 {
            return false;
        }
        let (Some(at), Some(other)) = (time(node, 0x20), word(node, 0x28)) else { return true };
        if at == first && other == source {
            return true;
        }
        let later = at < first || (at == first && other < source);
        node = word(node, if later { 0x10 } else { 8 }).unwrap_or(0);
    }
    true
}

/// Counters.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("pev_sch_audits", AUDITS.load(Relaxed));
    row.u64("pev_sch_nodes", NODES.load(Relaxed));
    row.u64("pev_sch_bad_vt", BAD_VTABLE.load(Relaxed));
    row.u64("pev_sch_bad_key", BAD_KEY.load(Relaxed));
    row.u64("pev_sch_bad_empty", BAD_EMPTY.load(Relaxed));
    row.u64("pev_sch_broken", BROKEN.load(Relaxed));
    row.u64("pev_sch_swept", SWEPT.load(Relaxed));
    row.u64("pev_sch_ns", NS.load(Relaxed));
}
