//! X4MP_PIPE_VIEW: the objects of a zone written by the bank writer's jobs, not only what is below them.
//!
//! X4's body of a zone writes every child's entry (PropagateCacheFlags) before it calls the child, about 1,600 a step
//! on the frame thread; only that call was a job. Here a zone with enough children is taken whole: its entries are
//! read as X4's body has them when its child loop begins (`Resolved::level`), the children go to the jobs in spans,
//! and the end of its body (attachments, its own timers) follows the join.
//!
//! An entry's write touches nothing but the child's own entry, except when it drops a reference: to a former parent
//! (a ship that changed its zone) or a former child (a turret shot off). The last one ends the object and gives its
//! runtime ID back to X4's queue of free IDs, so those writes stay on the frame thread, here, in X4's order; so do
//! the ones that ask an animation (`walk::beside`). A player's own ship is written on the frame thread after the
//! join: its pose functions are routed by player.
//!
//! 0 off (unset), 1 verify (X4's bodies run; what `level` reads is compared with X4's stacks at the zone's first
//! deferred child), 2 on, 3 on and the animated ones in the jobs too (X4's sampler runs on any thread: the parts below
//! an object ask theirs there already); "0/2": client 1's, client 2's. The same bytes in every mode: clients may differ.
use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::{Cell, Row, guard, os};

use super::walk::{self, Resolved, SNAP_MAX, SnapEntry, Walk};
use super::{
    ARENA, ARENA_E, ARENA_N, BUDGET_USED, CAP, COUNT, HEADS, HEAVY_COUNT, JOBS, PASS, SNAPS, SNAPS_N,
};
use crate::determinism::navigation::path_determinism::client_slot;
use crate::perf::ab::{self, Change};
use crate::perf::{pipe_far, step_breakdown, switches};

/// The zones' depth below the pass root.
pub(super) const DEPTH: i64 = super::DEFER_DEPTH - 1;
/// The switch.
const SWITCH: &CStr = c"X4MP_PIPE_VIEW";
/// Verify.
const VERIFY: u32 = 1;
/// On.
const ON: u32 = 2;
/// On, an object's animation asked by the jobs too.
const ANIMATED: u32 = 3;
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// A zone with fewer children stays X4's own.
const FEW: usize = 8;
/// The children of one job.
const SPAN: usize = 4;
/// The children whose lines are asked for ahead of the frame thread's look at them.
const AHEAD: usize = 12;
/// Zones a pass can take (more stay X4's own).
const ZONES: usize = 1024;
/// Players' ships a pass can keep for the frame thread (more are written under the pose lock).
const KEPT: usize = 64;

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// This pass's mode (frame thread; the jobs read `SPANS` only).
static MODE: Cell<u32> = Cell::new(0);
/// The children of a job (0: an ordinary one).
static SPANS: Cell<[u8; CAP]> = Cell::new([0; CAP]);
/// The due flags of a zone's snapshot.
static DUES: Cell<[u32; HEADS]> = Cell::new([0; HEADS]);
/// The last snapshot is a zone's: no sibling may share it.
static SNAPPED: Cell<bool> = Cell::new(false);
/// The zones taken: the component and its last job.
static TAKEN: Cell<[(usize, u32); ZONES]> = Cell::new([(0, 0); ZONES]);
/// How many.
static TAKEN_N: Cell<usize> = Cell::new(0);
/// The kept ships' places (job, place in its span).
static KEPT_KEY: [AtomicU64; KEPT] = [const { AtomicU64::new(0) }; KEPT];
/// The kept ships.
static KEPT_SHIP: [AtomicUsize; KEPT] = [const { AtomicUsize::new(0) }; KEPT];
/// How many asked for a place.
static KEPT_N: AtomicUsize = AtomicUsize::new(0);
/// Verify: what `level` read of the zone whose body runs (entries, how many, total, truncated).
static EXPECTED: Cell<[SnapEntry; SNAP_MAX]> = Cell::new([SnapEntry::EMPTY; SNAP_MAX]);
/// Their number and the two depths; None: nothing to compare.
static EXPECTED_AT: Cell<Option<(usize, u64, u64)>> = Cell::new(None);

/// What the passes did.
struct Counters {
    /// Zones taken.
    zones: AtomicU64,
    /// Zones with enough children left to X4 (no room, no snapshot).
    left: AtomicU64,
    /// Children written by the helpers and by the frame thread's share of the jobs.
    children: [AtomicU64; 2],
    /// The helpers' time in passes with a zone taken, raw clock.
    helped: AtomicU64,
    /// Children written in place: a former parent, a former child, an animation.
    here: [AtomicU64; 3],
    /// Players' ships written after the join.
    kept: AtomicU64,
    /// Verify: snapshots compared.
    checked: AtomicU64,
    /// Verify: snapshots that differ.
    wrong: AtomicU64,
}

/// The one record.
static COUNTERS: Counters = Counters {
    zones: AtomicU64::new(0),
    left: AtomicU64::new(0),
    children: [const { AtomicU64::new(0) }; 2],
    helped: AtomicU64::new(0),
    here: [const { AtomicU64::new(0) }; 3],
    kept: AtomicU64::new(0),
    checked: AtomicU64::new(0),
    wrong: AtomicU64::new(0),
};

/// The switch.
fn mode() -> u32 {
    let known = SWITCHED.load(Acquire);
    if known != UNREAD {
        return known;
    }
    let mut text = [0; 16];
    let length = switches::setting(SWITCH, &mut text) as usize;
    let text = text.get(..length).unwrap_or(&[]);
    let slot = if text.contains(&b'/') { client_slot() } else { 1 };
    if slot == 0 {
        return 0; // no session yet: asked again
    }
    let read = pipe_far::parse_to(text, slot, b'0' + ANIMATED as u8);
    SWITCHED.store(read, Release);
    read
}

/// A pass of the writer begins (frame thread).
pub(super) fn begin() {
    MODE.set(if ab::on(Change::PipeView) { mode() } else { 0 });
    TAKEN_N.set(0);
    KEPT_N.store(0, Relaxed);
    SNAPPED.set(false);
    EXPECTED_AT.set(None);
}

/// This pass took a zone.
pub(super) fn taken() -> bool {
    TAKEN_N.get() != 0
}

/// Job `job` is an ordinary one.
#[inline]
pub(super) fn one(job: usize) {
    SPANS.set_at(job, 0);
}

/// The children of job `job` (0: an ordinary one).
#[inline]
pub(super) fn span(job: usize) -> usize {
    usize::from(SPANS.at(job))
}

/// The last snapshot is a zone's.
pub(super) fn snapped_last() -> bool {
    SNAPPED.get()
}

/// The last snapshot is an object's.
pub(super) fn snapped_here() {
    SNAPPED.set(false);
}

/// One more job at `at`: `children` from a slot, or (0) a child that is written already.
fn push(at: usize, children: usize, snap: usize) {
    let n = COUNT.get();
    JOBS.set_at(n as usize, (at, snap as u32, true));
    SPANS.set_at(n as usize, children as u8);
    HEAVY_COUNT.set(HEAVY_COUNT.get() + 1);
    COUNT.set(n + 1);
}

/// From `defer` at the zones' depth, before X4's body of `zone`: true when it was taken, or X4's gate is shut so
/// that its body would do nothing.
pub(super) fn take(zone: usize, res: &Resolved) -> bool {
    let mode = MODE.get();
    if mode == 0 {
        return false;
    }
    if !res.gate_open(zone) {
        return mode >= ON;
    }
    EXPECTED_AT.set(None);
    let (bank, now) = PASS.get();
    let (first, children) = walk::children(zone, bank);
    if children < FEW {
        return false;
    }
    let mut snap = [SnapEntry::EMPTY; SNAP_MAX];
    let Some(level) = res.level(zone, now, &mut snap) else {
        COUNTERS.left.fetch_add(1, Relaxed);
        return false;
    };
    if mode == VERIFY {
        EXPECTED.store(snap);
        EXPECTED_AT.set(Some((level.entries, level.total, level.truncated)));
        return false;
    }
    let (index, start, zones) = (SNAPS_N.get(), ARENA_N.get(), TAKEN_N.get());
    // the room for the worst case, every child a job of its own, before anything is written
    let room = COUNT.get() as usize + children <= CAP
        && index < HEADS
        && start + level.entries <= ARENA
        && zones < ZONES;
    let used = walk::admit(BUDGET_USED.get(), walk::specs_below(zone), walk::CAPACITY as u64);
    let (true, Some(used)) = (room, used) else {
        COUNTERS.left.fetch_add(1, Relaxed);
        return false;
    };
    BUDGET_USED.set(used);
    for (j, entry) in snap[..level.entries].iter().enumerate() {
        ARENA_E.set_at(start + j, *entry);
    }
    ARENA_N.set(start + level.entries);
    SNAPS.set_at(index, (start as u32, level.entries as u32, level.total, level.truncated));
    DUES.set_at(index, level.due);
    SNAPS_N.set(index + 1);
    SNAPPED.set(true);

    let slot = |i: usize| first + i * 8;
    for i in 0..AHEAD.min(children) {
        walk::ask_child(walk::child_at(slot(i)), bank);
    }
    let mut from = 0;
    let mut here = [0u64; 3];
    for i in 0..children {
        if i + AHEAD < children {
            walk::ask_child(walk::child_at(slot(i + AHEAD)), bank);
        }
        let child = walk::child_at(slot(i));
        let flags = walk::child_flags(child, level.due);
        if let Some(why) = walk::beside(child, bank, flags).filter(|why| *why != 2 || mode != ANIMATED) {
            if from != i {
                push(slot(from), i - from, index);
            }
            here[why] += 1;
            res.propagate(child, bank, flags);
            push(child, 0, index);
            from = i + 1;
        } else if i + 1 - from == SPAN {
            push(slot(from), SPAN, index);
            from = i + 1;
        }
    }
    if from != children {
        push(slot(from), children - from, index);
    }
    TAKEN.set_at(zones, (zone, COUNT.get() - 1));
    TAKEN_N.set(zones + 1);
    COUNTERS.zones.fetch_add(1, Relaxed);
    for (sum, n) in COUNTERS.here.iter().zip(here) {
        if n != 0 {
            sum.fetch_add(n, Relaxed);
        }
    }
    true
}

/// Verify, at a zone's first deferred child with a snapshot of its own: X4's stacks hold what `level` read.
pub(super) fn check(found: &[SnapEntry], total: u64, truncated: u64) {
    let Some((entries, expected_total, expected_truncated)) = EXPECTED_AT.get() else { return };
    EXPECTED_AT.set(None);
    COUNTERS.checked.fetch_add(1, Relaxed);
    let same = entries == found.len()
        && total == expected_total
        && truncated == expected_truncated
        && found.iter().enumerate().all(|(i, entry)| *entry == EXPECTED.at(i));
    if !same {
        COUNTERS.wrong.fetch_add(1, Relaxed);
    }
}

/// Any thread of the pass: job `job`, `children` of a zone from the slot at `first`, `snap` its snapshot.
pub(super) fn run(walk: &mut Walk, first: usize, children: usize, job: u32, snap: u32) {
    walk.span(first, children, DUES.at(snap as usize), |ship, place| {
        let k = KEPT_N.fetch_add(1, AcqRel);
        if k >= KEPT {
            return false;
        }
        KEPT_KEY[k].store(u64::from(job) << 8 | place as u64, Relaxed);
        KEPT_SHIP[k].store(ship, Relaxed);
        true
    });
}

/// The children `walk` wrote so far, counted; `helps`: on a helper.
pub(super) fn flush(walk: &mut Walk, helps: bool) {
    if walk.local_children != 0 {
        COUNTERS.children[usize::from(!helps)].fetch_add(walk.local_children, Relaxed);
        walk.local_children = 0;
    }
}

/// A helper's share of a pass, timed while the pass took a zone.
pub(super) fn timed<R>(share: impl FnOnce() -> R) -> R {
    if !taken() {
        return share();
    }
    let start = os::performance_counter() as u64;
    let done = share();
    COUNTERS.helped.fetch_add((os::performance_counter() as u64).wrapping_sub(start), Relaxed);
    done
}

/// Frame thread, after the join: the players' ships in X4's order, then the end of each taken zone's body.
pub(super) fn finish(res: &Resolved) {
    if !taken() {
        return;
    }
    let slot = super::walk_tid_enter(os::thread_id());
    guard::finally(|| end(res), || super::walk_tid_leave(slot));
}

/// The work of `finish`.
fn end(res: &Resolved) {
    let (bank, now) = PASS.get();
    let kept = KEPT_N.load(Acquire).min(KEPT);
    let mut order = [(0u64, 0usize); KEPT];
    for (k, place) in order[..kept].iter_mut().enumerate() {
        *place = (KEPT_KEY[k].load(Relaxed), KEPT_SHIP[k].load(Relaxed));
    }
    order[..kept].sort_unstable();
    COUNTERS.kept.fetch_add(kept as u64, Relaxed);
    let mut walk = Walk::for_pass(bank, now, res);
    for (key, ship) in order[..kept].iter().copied() {
        let job = (key >> 8) as u32;
        let snap = JOBS.at(job as usize).1;
        walk.load(job, snap, SNAPS.at(snap as usize), |k| ARENA_E.at(k));
        walk.empties_from(1 + (key & 0xff) as u32);
        walk.child(ship, DUES.at(snap as usize));
    }
    flush(&mut walk, false);
    for i in 0..TAKEN_N.get() {
        let (zone, job) = TAKEN.at(i);
        walk.close(zone, job);
    }
    TAKEN_N.set(0);
}

/// Fields view_* (none while the switch is off).
pub(crate) fn fields(row: &mut Row<'_>) {
    let mode = mode();
    if mode == 0 {
        return;
    }
    let c = &COUNTERS;
    row.uint("view", mode);
    if mode == VERIFY {
        row.u64("view_checked", c.checked.load(Relaxed));
        row.u64("view_wrong", c.wrong.load(Relaxed));
        return;
    }
    row.u64("view_zones", c.zones.load(Relaxed));
    row.u64("view_left", c.left.load(Relaxed));
    row.u64("view_helped", c.children[0].load(Relaxed));
    row.u64("view_helped_ns", step_breakdown::qpc_to_ns(c.helped.load(Relaxed), step_breakdown::qpc_freq()));
    row.u64("view_own", c.children[1].load(Relaxed));
    row.key("view_here");
    for (i, n) in c.here.iter().enumerate() {
        if i != 0 {
            row.append_text(":");
        }
        row.append_u64(n.load(Relaxed));
    }
    row.u64("view_kept", c.kept.load(Relaxed));
}

#[cfg(test)]
mod tests;
