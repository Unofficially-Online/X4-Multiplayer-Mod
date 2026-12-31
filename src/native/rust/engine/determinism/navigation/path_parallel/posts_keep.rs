//! Pathing's own event posts kept until the pass's join (X4MP_PIPE_PATH, perf/pipe_path; from own path 4 of
//! 18 Dec, where they were the cause of the split in a fight). Pathing's post helper ends in a tail jump to
//! PostEventDeferred, X4's live command queue; that jump is ours while late_commands is armed. Inside an agent
//! update of a kept pass the post is kept per task: {source, its runtime ID, event, time}. At the join (frame
//! thread, the pass's token returned, before the late lists) the kept posts are made in the splice's order (keyed:
//! by key, then task; within a task in post order) through X4's post: the source found again by its runtime ID,
//! else the event let go as X4 lets go an event of a gone source. Anywhere else the jump goes on to X4's post at
//! once. opk_kept = opk_posted + opk_gone + what is still kept; opk_full 0.
//! X4MP_OWN_POSTS=0 leaves the jump X4's (opk_refused=off): the control for writes_probe.
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::data::{event_source, universe_id, universe_id_map};
use x4::hook::Code;
use x4::patch::{self, Stub};
use x4::{Address, Cell, Row, ThreadLocal, image, mem};

use super::state::STATE;
use super::tables_make::id;

/// Kept posts per pass; a post past this goes to X4's queue at once (counted: opk_full).
const KEEP_MAX: usize = 1024;
/// The task word of a thread outside a kept agent update.
const NO_TASK: u32 = u32::MAX;
/// The stub page's size (one jump to `post`).
const STUB_SIZE: usize = 4096;
/// Pathing's post helper (9.00 RVA).
const HELPER: u32 = 0xe9_23d0;
/// Its bytes.
const HELPER_SIZE: usize = 0x59;
/// Its tail jump's place in it.
const TAIL_AT: usize = 0x54;
/// The tail jump's bytes (`e9`, rel32).
const TAIL_SIZE: usize = 5;
/// The helper's SHA-256 on X4 9.00 (611726) and on the hotfix 634655 (the thread-block offset and the jump differ).
const HELPER_SHA: [&core::ffi::CStr; 2] = [
    c"f6cba9498d34dde9703ba8eca40e9ac0e7917f15083e09a290dc33cc50b93d0d",
    c"95f58c1f057faa3ad0d8014ccc2b36c876758ca8cb9bec794a36bc74dc5bf53f",
];
/// The event's word that X4's post fills with the source's link (the drop clears it first, as X4's does).
const EVENT_SOURCE_LINK: usize = 0x10;

/// PostEventDeferred(source, event, time).
type PostFn = extern "C" fn(usize, usize, f64);
/// The registry's find (map, runtime ID, flags) -> the object or 0.
type FindFn = extern "C" fn(usize, u64, u32) -> usize;
/// An event's deleting destructor (vtable slot 0): (event, 1).
type DeleteFn = extern "C" fn(usize, u32) -> usize;

/// The tail jump's bytes: X4's and ours (read and made at the first arm).
static TAIL: Cell<Option<[[u8; TAIL_SIZE]; 2]>> = Cell::new(None);
/// The stub page near the site (retained across sessions, never freed under a running post).
static STUB: Cell<Option<Stub<STUB_SIZE>>> = Cell::new(None);
/// The site holds our jump.
static INSTALLED: AtomicBool = AtomicBool::new(false);
/// This thread's kept task: its index while an agent update of a deferred pass runs, else NO_TASK.
static TASK: ThreadLocal<u32> = ThreadLocal::new(NO_TASK);
/// Slots handed out this pass (may pass KEEP_MAX: those posts went to X4 at once).
static TAKEN: AtomicU32 = AtomicU32::new(0);
/// Kept: the source object.
static SOURCE: [AtomicU64; KEEP_MAX] = [const { AtomicU64::new(0) }; KEEP_MAX];
/// Kept: the source's runtime ID, read at the post.
static SOURCE_ID: [AtomicU64; KEEP_MAX] = [const { AtomicU64::new(0) }; KEEP_MAX];
/// Kept: the event object.
static EVENT: [AtomicU64; KEEP_MAX] = [const { AtomicU64::new(0) }; KEEP_MAX];
/// Kept: the time's bits.
static TIME: [AtomicU64; KEEP_MAX] = [const { AtomicU64::new(0) }; KEEP_MAX];
/// Kept: the splice rank of the task (keyed: its key - 1; unkeyed: 0).
static RANK: [AtomicU64; KEEP_MAX] = [const { AtomicU64::new(0) }; KEEP_MAX];
/// Kept: the task index (high half) and the slot (low half): the order inside one rank.
static SPOT: [AtomicU64; KEEP_MAX] = [const { AtomicU64::new(0) }; KEEP_MAX];
/// Posts kept, since the arm.
static KEPT: AtomicU64 = AtomicU64::new(0);
/// Kept posts made at a join.
static POSTED: AtomicU64 = AtomicU64::new(0);
/// Kept posts let go at a join (the source gone).
static GONE: AtomicU64 = AtomicU64::new(0);
/// Posts past KEEP_MAX (made at once, the race's way).
static FULL: AtomicU64 = AtomicU64::new(0);
/// Joins that made at least one kept post.
static STEPS: AtomicU64 = AtomicU64::new(0);
/// Why the arm refused (a short word; empty when installed or not asked).
static REFUSED: Cell<&'static str> = Cell::new("");

/// One kept post as the join reads it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) struct Kept {
    /// The source object.
    source: usize,
    /// Its runtime ID.
    id: u64,
    /// The event object.
    event: usize,
    /// The time's bits.
    time: u64,
    /// The splice rank.
    rank: u64,
    /// Task index << 32 | slot.
    spot: u64,
}

impl Kept {
    /// A post of a pass on one thread (perf/traffic_early): the source, its runtime ID, the event and the time's bits;
    /// `slot`, its place in the order they were posted.
    pub(crate) fn new([source, id, event, time]: [u64; 4], slot: usize) -> Self {
        Self { source: source as usize, id, event: event as usize, time, rank: 0, spot: slot as u64 }
    }
}

/// The splice's order: rank, then task, then post order (slot); a total order (slots differ).
fn order(kept: &mut [Kept]) {
    kept.sort_unstable_by_key(|k| (k.rank, k.spot));
}

/// The kept posts made in order: `find` gives the object of a runtime ID (0: none); the found source posts,
/// any other is dropped. Returns (posted, gone).
fn settle(
    kept: &mut [Kept],
    find: impl Fn(u64) -> usize,
    mut post: impl FnMut(&Kept),
    mut discard: impl FnMut(usize),
) -> (u64, u64) {
    order(kept);
    let (mut posted, mut gone) = (0u64, 0u64);
    for k in kept.iter() {
        if k.source != 0 && find(k.id) == k.source {
            post(k);
            posted += 1;
        } else {
            if k.event != 0 {
                discard(k.event);
            }
            gone += 1;
        }
    }
    (posted, gone)
}

/// The splice rank of task `task` (update_replay's rank_order: keyed by id - 1, unkeyed all equal).
pub(super) fn rank_of(task: u32) -> u64 {
    if STATE.now.get() != 0 { id(task).wrapping_sub(1) } else { 0 }
}

/// A post's source by its runtime ID (0: none).
pub(crate) fn source_id(source: usize) -> u64 {
    if source == 0 {
        return 0;
    }
    Address::new(source).offset(event_source::proposed::ID).load_plain::<u64>()
}

/// Keep one post in the next slot; false when the slots are full.
fn keep(task: u32, rank: u64, source: usize, event: usize, time: f64) -> bool {
    let slot = TAKEN.fetch_add(1, AcqRel) as usize;
    if slot >= KEEP_MAX {
        FULL.fetch_add(1, Relaxed);
        return false;
    }
    let id = source_id(source);
    SOURCE[slot].store(source as u64, Relaxed);
    SOURCE_ID[slot].store(id, Relaxed);
    EVENT[slot].store(event as u64, Relaxed);
    TIME[slot].store(time.to_bits(), Relaxed);
    RANK[slot].store(rank, Relaxed);
    SPOT[slot].store((u64::from(task) << 32) | slot as u64, Release);
    KEPT.fetch_add(1, Relaxed);
    true
}

/// X4's post, as the tail jump would have made it.
pub(crate) fn x4_post(source: usize, event: usize, time: f64) {
    event_source::function::POST_EVENT_DEFERRED.as_c_fn::<PostFn>()(source, event, time)
}

/// The tail jump's new target (any thread; rcx, rdx and xmm2 as X4 passes them): kept inside a kept update,
/// else X4's post at once.
extern "C" fn post(source: usize, event: usize, time: f64) {
    let task = TASK.get();
    if task == NO_TASK || !keep(task, rank_of(task), source, event, time) {
        x4_post(source, event, time);
    }
}

/// Before an agent update of the pass (its worker thread): its posts are kept while the pass is.
pub(super) fn enter(task: u32) {
    if INSTALLED.load(Acquire) && super::late_commands::selected() {
        TASK.set(task);
    }
}

/// This thread is inside an agent update of a kept pass.
pub(crate) fn inside() -> bool {
    TASK.get() != NO_TASK
}

/// After the update, and in the group's cleanup however it ends.
pub(super) fn leave() {
    if TASK.get() != NO_TASK {
        TASK.set(NO_TASK);
    }
}

/// The slots taken this pass, read back (frame thread, no worker in an update).
fn take() -> ([Kept; KEEP_MAX], usize) {
    let n = (TAKEN.swap(0, AcqRel) as usize).min(KEEP_MAX);
    let mut kept = [Kept::default(); KEEP_MAX];
    for (slot, k) in kept.iter_mut().enumerate().take(n) {
        *k = Kept {
            spot: SPOT[slot].load(Acquire),
            source: SOURCE[slot].load(Relaxed) as usize,
            id: SOURCE_ID[slot].load(Relaxed),
            event: EVENT[slot].load(Relaxed) as usize,
            time: TIME[slot].load(Relaxed),
            rank: RANK[slot].load(Relaxed),
        };
    }
    (kept, n)
}

/// An event of a gone source let go as X4's post lets one go: its source link cleared, then deleted.
fn let_go(event: usize) {
    let at = Address::new(event);
    at.offset(EVENT_SOURCE_LINK).store_plain::<usize>(0);
    let table = Address::new(at.load_plain::<usize>());
    if let Some(delete) = Address::new(table.load_plain::<usize>()).as_c_fn::<DeleteFn>() {
        delete(event, 1);
    }
}

/// These posts made through X4's post in the splice's order (frame thread); (posted, let go).
pub(crate) fn make(kept: &mut [Kept]) -> (u64, u64) {
    let map = image::load_global(&universe_id::global::MAP).value();
    let find = universe_id_map::function::FIND.as_c_fn::<FindFn>();
    let flag = universe_id_map::proposed::FIND_COMPONENT_FLAG;
    settle(
        kept,
        |id| if map == 0 { 0 } else { find(map, id, flag) },
        |k| x4_post(k.source, k.event, f64::from_bits(k.time)),
        let_go,
    )
}

/// At a join (frame thread, the pass's token returned, before the late lists): the kept posts made in the
/// splice's order. Returns at once when nothing was kept.
pub(crate) fn joined() {
    if TAKEN.load(Acquire) == 0 {
        return;
    }
    let (mut kept, n) = take();
    let (posted, gone) = make(&mut kept[..n]);
    POSTED.fetch_add(posted, Relaxed);
    GONE.fetch_add(gone, Relaxed);
    STEPS.fetch_add(1, Relaxed);
}

/// Where the tail jump is in the running image.
fn tail() -> Address {
    image::address(HELPER).offset(TAIL_AT)
}

/// The helper is one of the two known ones and its jump goes to X4's post: X4's five bytes.
fn original() -> Option<[u8; TAIL_SIZE]> {
    if !image::mapped(HELPER) {
        return None;
    }
    let bytes = image::address(HELPER).read::<[u8; HELPER_SIZE]>()?;
    if !HELPER_SHA.iter().any(|sha| mem::hash_ok(&bytes, sha)) {
        return None;
    }
    let mut old = [0u8; TAIL_SIZE];
    old.copy_from_slice(&bytes[TAIL_AT..]);
    let post = image::address(event_source::function::POST_EVENT_DEFERRED.rva);
    (old == patch::jump_bytes(patch::rel32(tail(), post))).then_some(old)
}

/// The tail jump written: X4's to ours, or back.
fn swap(from: &[u8; TAIL_SIZE], to: &[u8; TAIL_SIZE]) -> bool {
    patch::swap_block(Address::new(image::base() as usize), HELPER + TAIL_AT as u32, from, to)
}

/// The stub page and both jumps, made once; the reason when refused.
fn prepare() -> Result<[[u8; TAIL_SIZE]; 2], &'static str> {
    if let Some(jumps) = TAIL.get() {
        return Ok(jumps);
    }
    let old = original().ok_or("pin")?;
    let reaches = |code: Code| i32::try_from(patch::rel32(tail(), code.address())).is_ok();
    let target = Code::of(post as extern "C" fn(usize, usize, f64));
    let anchor = &event_source::function::POST_EVENT_DEFERRED;
    let stub = STUB.get().or_else(|| Stub::<STUB_SIZE>::near(anchor, target, reaches)).ok_or("page")?;
    STUB.set(Some(stub));
    if !reaches(stub.code()) {
        return Err("reach");
    }
    let jumps = [old, patch::jump_bytes(patch::rel32(tail(), stub.code().address()))];
    TAIL.set(Some(jumps));
    Ok(jumps)
}

/// At path_parallel's arm, after late_commands::arm: the tail jump ours while late_commands is armed. False when it
/// could not be (the switch is refused then); X4MP_OWN_POSTS=0 leaves it X4's on purpose.
pub(crate) fn arm() -> bool {
    for counter in [&KEPT, &POSTED, &GONE, &FULL, &STEPS] {
        counter.store(0, Relaxed);
    }
    REFUSED.set("");
    if INSTALLED.load(Acquire) || !super::late_commands::armed() {
        return true;
    }
    let mut value = [0; 4];
    if crate::perf::switches::setting(c"X4MP_OWN_POSTS", &mut value) == 1 && value[0] == b'0' {
        REFUSED.set("off");
        return true;
    }
    let jumps = match prepare() {
        Ok(jumps) => jumps,
        Err(why) => {
            REFUSED.set(why);
            return false;
        }
    };
    TAKEN.store(0, Release);
    if !swap(&jumps[0], &jumps[1]) {
        REFUSED.set("site");
        return false;
    }
    INSTALLED.store(true, Release);
    true
}

/// Not installed, or the jump still ours (the tick check).
pub(crate) fn owned() -> bool {
    !INSTALLED.load(Acquire)
        || TAIL.get().is_some_and(|jumps| tail().load_plain::<[u8; TAIL_SIZE]>() == jumps[1])
}

/// At the stop, after the due join was settled: X4's jump back, then what is still kept made now.
pub(crate) fn restore() -> bool {
    if !INSTALLED.load(Acquire) {
        return true;
    }
    let back = TAIL.get().is_some_and(|jumps| swap(&jumps[1], &jumps[0]));
    if back {
        INSTALLED.store(false, Release);
    }
    joined();
    back
}

/// The opk_* fields (only while late_commands is armed).
pub(crate) fn status(row: &mut Row<'_>) {
    if !super::late_commands::armed() {
        return;
    }
    row.uint("opk_on", u32::from(INSTALLED.load(Acquire)));
    let refused = REFUSED.get();
    if !refused.is_empty() {
        row.text("opk_refused", refused);
    }
    row.u64("opk_kept", KEPT.load(Relaxed));
    row.u64("opk_posted", POSTED.load(Relaxed));
    row.u64("opk_gone", GONE.load(Relaxed));
    row.u64("opk_full", FULL.load(Relaxed));
    row.u64("opk_steps", STEPS.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use super::{Kept, settle};

    /// One kept post for the tests.
    fn kept(rank: u64, task: u64, slot: u64, source: usize, id: u64) -> Kept {
        Kept { source, id, event: source + 0x1000, time: 0, rank, spot: (task << 32) | slot }
    }

    /// Posts from interleaved workers come out in splice order (rank, task, post order); a gone source's event
    /// and one whose ID now names another object are let go, never posted.
    #[test]
    fn kept_posts_in_splice_order() {
        let mut list = [
            kept(5, 2, 0, 0x50, 1),
            kept(3, 7, 1, 0x30, 2),
            kept(5, 1, 2, 0x10, 3),
            kept(3, 7, 3, 0x31, 4),
            kept(5, 2, 4, 0x51, 5),
            kept(0, 9, 5, 0x90, 6),
        ];
        let find = |id: u64| match id {
            6 => 0,
            4 => 0x99,
            _ => [0, 0x50, 0x30, 0x10, 0, 0x51][id as usize],
        };
        let mut posted = [0usize; 8];
        let mut n = 0;
        let mut dropped = [0usize; 8];
        let mut d = 0;
        let (p, g) = settle(
            &mut list,
            find,
            |k| {
                posted[n] = k.source;
                n += 1;
            },
            |e| {
                dropped[d] = e;
                d += 1;
            },
        );
        assert_eq!((p, g), (4, 2));
        assert_eq!(&posted[..n], &[0x30, 0x10, 0x50, 0x51]);
        assert_eq!(&dropped[..d], &[0x1090, 0x1031]);
    }

    /// A post with no source is let go (its event only when there is one), never posted.
    #[test]
    fn sourceless_post_is_let_go() {
        let mut list =
            [Kept { source: 0, id: 0, event: 0, time: 0, rank: 0, spot: 0 }, kept(0, 0, 1, 0x20, 7)];
        let mut posts = 0;
        let mut drops = 0;
        let (p, g) = settle(&mut list, |_| 0x20, |_| posts += 1, |_| drops += 1);
        assert_eq!((p, g, posts, drops), (1, 1, 1, 0));
    }
}
