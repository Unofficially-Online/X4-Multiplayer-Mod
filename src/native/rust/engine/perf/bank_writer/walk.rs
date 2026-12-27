//! Our walk of X4's view cache build below the deferral depth: U::Component::BuildCache (9.00 0x3d4a80) in Rust,
//! instruction for instruction (prologue, due flags, truncation, child loop with PropagateCacheFlags, attachments,
//! epilogue of the component's own specification timers), with X4's global stacks replaced by a per-walk state: the
//! inherited part is a SNAPSHOT taken where X4 would have called the subtree (values: flags, class, truncated, due),
//! the part pushed inside the subtree is read live (those lists belong to components of this subtree only).
//! Truncation marks are kept in the walk (X4's +0xc byte is never written by us). Shared writes of the epilogue
//! (SubCacheSpecCountUp on the ancestors, freeing an emptied list) are queued for the frame thread after the join.
//! Card: RESHAPE\inventory\own\bank-writer-card.md.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::{Address, image, tls};

use super::x4_needs as n;

/// Function signature of X4's `U::Component::PropagateCacheFlags(component, bank, &flags)`.
type PcfFn = extern "C" fn(usize, u32, usize);
/// Function signature of X4's `ChildBlockIterBegin(container, out) -> out`.
type IterBeginFn = extern "C" fn(usize, usize) -> usize;

/// One inherited specification entry, frozen at the deferral.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SnapEntry {
    /// Its flags (+4).
    pub flags: u32,
    /// Its class (+8).
    pub class: u32,
    /// Truncated at the deferral.
    pub trunc: bool,
    /// Due at the deferral (time + interval <= now).
    pub due: bool,
}

impl SnapEntry {
    /// An empty slot.
    pub const EMPTY: Self = Self { flags: 0, class: 0, trunc: false, due: false };
}

/// Inherited entries a single job can hold (a deferral with more runs X4's call in place).
pub(super) const SNAP_MAX: usize = 64;
/// Truncation marks a walk can hold.
const MARKS: usize = 128;
/// X4's MAX_CACHE_SPECIFICATIONS.
const LISTS: usize = 99;
/// Minimum direct view-cache children for a deferred subtree to be scheduled in the heavy (LPT-first) bucket.
const HEAVY_CHILD_THRESHOLD: usize = 8;

/// Entries both after-join queues hold (ancestor count-downs, emptied lists). A pass defers a subtree only while the
/// specifications below the deferred subtrees fit (`admit`): a removal queues at most one count-down and empties at
/// most one list, so neither queue can fill; a subtree past the budget runs X4's own body in place.
pub(super) const CAPACITY: usize = 1 << 20;
/// Ancestor chains to count down after the join (SubCacheSpecCountUp(parent, 1) of a removal).
const QUEUE: usize = CAPACITY;
/// The queued parents.
static SUB_QUEUE: [AtomicUsize; QUEUE] = [const { AtomicUsize::new(0) }; QUEUE];
/// Next free queue slot.
static SUB_N: AtomicUsize = AtomicUsize::new(0);
/// Removals that found the queue full (the ancestors' counts stay one too high).
pub(super) static SUB_LOST: AtomicU64 = AtomicU64::new(0);
/// Lists emptied in a pass that the frame thread frees after the join, in X4's serial order.
const FREES: usize = CAPACITY;
/// The queued lists' order keys: the job's index (X4's walk order of the deferred calls) high, the walk's own count low.
static FREE_KEY: [AtomicU64; FREES] = [const { AtomicU64::new(0) }; FREES];
/// The queued lists.
static FREE_LIST: [AtomicUsize; FREES] = [const { AtomicUsize::new(0) }; FREES];
/// Next free slot of the free queue.
static FREE_N: AtomicUsize = AtomicUsize::new(0);
/// Lists emptied in a job and left allocated (the free queue was full, or the frame thread's allocator was not set up):
/// 0 by construction (`admit`); a non-zero value is a broken bound.
pub(super) static LEAKED: AtomicU64 = AtomicU64::new(0);
/// Lists emptied in a job and freed after the join as X4 frees them.
pub(super) static FREED: AtomicU64 = AtomicU64::new(0);
/// Walk limits hit (marks, lists): the result may differ from X4's.
pub(super) static LIMITS: AtomicU64 = AtomicU64::new(0);
/// PropagateCacheFlags calls made by walks (both sites).
pub(super) static CALLS: AtomicU64 = AtomicU64::new(0);
/// BuildCache bodies walked (entries past the gate).
pub(super) static BODIES: AtomicU64 = AtomicU64::new(0);

/// A plain read of X4 memory at `at`.
#[inline(always)]
pub(super) fn ld<T: x4::mem::Plain>(at: usize) -> T {
    Address::new(at).load_plain::<T>()
}

/// A plain write of X4 memory at `at`.
#[inline(always)]
pub(super) fn st<T: x4::mem::Plain>(at: usize, value: T) {
    Address::new(at).store_plain::<T>(value)
}

/// All 18 X4 addresses resolved once per image base (eliminates hundreds of millions of `image::address` FFI calls).
#[derive(Clone, Copy)]
pub(super) struct Resolved {
    /// Image base these addresses were resolved against (`0` = unresolved).
    pub base: usize,
    /// `U::Component::PropagateCacheFlags`.
    pub propagate_cache_flags: usize,
    /// `ChildBlockIterBegin`.
    pub child_block_iter_begin: usize,
    /// `g_BuildCacheTruncStackDepth`.
    pub trunc_stack_depth: usize,
    /// `g_BuildCacheSpecEntryTotal`.
    pub spec_entry_total: usize,
    /// `g_BuildCacheSpecStackDepth`.
    pub spec_stack_depth: usize,
    /// `g_BuildCacheSpecStack`.
    pub spec_stack: usize,
    /// `g_BuildCacheTruncStack`.
    pub trunc_stack: usize,
    /// `g_CacheFlagsNone`.
    pub cache_flags_none: usize,
    /// `g_CacheFlagsAll`.
    pub cache_flags_all: usize,
    /// `SMem` sized free.
    pub smem_free: usize,
    /// Native free.
    pub native_free: usize,
    /// `Component::GetLocalTransform`.
    pub component_local_transform: usize,
    /// `Positional::GetLocalTransform`.
    pub positional_local_transform: usize,
    /// Pose-safe movement controller slot-6 functions.
    pub pose_safe_controllers: [usize; 2],
    /// `PlayerController::vfunc34`.
    pub player_controller_slot34: usize,
    /// `BuildCache`'s two direct `PropagateCacheFlags` call sites.
    pub pcf_sites: [usize; 2],
}

impl Resolved {
    /// Unresolved placeholder for static initialization.
    pub const EMPTY: Self = Self {
        base: 0,
        propagate_cache_flags: 0,
        child_block_iter_begin: 0,
        trunc_stack_depth: 0,
        spec_entry_total: 0,
        spec_stack_depth: 0,
        spec_stack: 0,
        trunc_stack: 0,
        cache_flags_none: 0,
        cache_flags_all: 0,
        smem_free: 0,
        native_free: 0,
        component_local_transform: 0,
        positional_local_transform: 0,
        pose_safe_controllers: [0; 2],
        player_controller_slot34: 0,
        pcf_sites: [0; 2],
    };

    /// Resolve every RVA once for the current `base` (caller verified `rvas_mapped()`).
    pub(super) fn load(base: usize) -> Self {
        let a = |rva: u32| image::address(rva).value();
        Self {
            base,
            propagate_cache_flags: a(n::PROPAGATE_CACHE_FLAGS),
            child_block_iter_begin: a(n::CHILD_BLOCK_ITER_BEGIN),
            trunc_stack_depth: a(n::TRUNC_STACK_DEPTH),
            spec_entry_total: a(n::SPEC_ENTRY_TOTAL),
            spec_stack_depth: a(n::SPEC_STACK_DEPTH),
            spec_stack: a(n::SPEC_STACK),
            trunc_stack: a(n::TRUNC_STACK),
            cache_flags_none: a(n::CACHE_FLAGS_NONE),
            cache_flags_all: a(n::CACHE_FLAGS_ALL),
            smem_free: a(n::SMEM_FREE),
            native_free: a(n::NATIVE_FREE),
            component_local_transform: a(n::COMPONENT_LOCAL_TRANSFORM),
            positional_local_transform: a(n::POSITIONAL_LOCAL_TRANSFORM),
            pose_safe_controllers: n::POSE_SAFE_CONTROLLERS.map(a),
            player_controller_slot34: a(n::PLAYER_CONTROLLER_SLOT34),
            pcf_sites: n::PCF_SITES.map(a),
        }
    }

    /// BuildCache's two PropagateCacheFlags call sites hold X4's direct `0xe8 rel32` call (plain L1 read, zero FFI).
    #[inline]
    pub(super) fn sites_plain(&self) -> bool {
        let target = self.propagate_cache_flags;
        target != 0
            && self.pcf_sites.iter().all(|&site| {
                site != 0
                    && ld::<u8>(site) == 0xe8
                    && (site as i64 + 5 + i64::from(ld::<i32>(site + 1))) as usize == target
            })
    }

    /// X4's gate of a BuildCache body from the global counters (false: X4 returns at once).
    #[inline(always)]
    pub(super) fn gate_open(&self, c: usize) -> bool {
        ld::<u64>(self.spec_entry_total) != ld::<u64>(self.trunc_stack_depth)
            || ld::<i32>(c + n::SPECS_BELOW) != 0
    }

    /// A key of X4's stacks at a deferral (siblings share one snapshot).
    #[inline]
    pub(super) fn stack_key(&self) -> u64 {
        let depth = ld::<u64>(self.spec_stack_depth) as usize;
        let tdepth = ld::<u64>(self.trunc_stack_depth) as usize;
        let stack = self.spec_stack;
        let tstack = self.trunc_stack;
        let mut h = 0xcbf2_9ce4_8422_2325u64 ^ (depth as u64) ^ ((tdepth as u64) << 32);
        for i in 0..depth.min(LISTS) {
            h = (h ^ ld::<u64>(stack + i * 8)).wrapping_mul(0x100_0000_01b3);
        }
        for i in 0..tdepth.min(LISTS) {
            h = (h ^ ld::<u64>(tstack + i * 8)).wrapping_mul(0x100_0000_01b3);
        }
        h
    }

    /// Mode 1's deferral: the snapshot of X4's global stacks at this call (None: too many entries).
    #[allow(clippy::wrong_self_convention)] // from the globals this map names
    pub(super) fn from_globals(
        &self,
        now: f64,
        out: &mut [SnapEntry; SNAP_MAX],
    ) -> Option<(usize, u64, u64)> {
        let depth = ld::<u64>(self.spec_stack_depth) as usize;
        let stack = self.spec_stack;
        let mut k = 0;
        for level in 0..depth.min(LISTS) {
            let (data, count) = entries(ld::<usize>(stack + level * 8));
            for i in 0..count {
                let e = data + i * n::ENTRY_SIZE;
                *out.get_mut(k)? = SnapEntry {
                    flags: ld::<u32>(e + n::ENTRY_FLAGS),
                    class: ld::<u32>(e + n::ENTRY_CLASS),
                    trunc: ld::<u8>(e + n::ENTRY_TRUNC) != 0,
                    due: now >= ld::<f64>(e + n::ENTRY_INTERVAL) + ld::<f64>(e + n::ENTRY_LAST),
                };
                k += 1;
            }
        }
        let total = ld::<u64>(self.spec_entry_total);
        let tcount = ld::<u64>(self.trunc_stack_depth);
        Some((k, total, tcount))
    }

    /// What X4's body of `c` has ready when it begins its child loop (X4's stacks stay as they are): the inherited
    /// entries and `c`'s own, with the marks `c` sets. None: too many entries.
    pub(super) fn level(&self, c: usize, now: f64, out: &mut [SnapEntry; SNAP_MAX]) -> Option<Level> {
        let (mut k, mut total, mut truncated) = self.from_globals(now, out)?;
        let list = ld::<usize>(c + n::SPEC_LIST);
        if list != 0 {
            let (data, count) = entries(list);
            for i in 0..count {
                let e = data + i * n::ENTRY_SIZE;
                *out.get_mut(k)? = SnapEntry {
                    flags: ld::<u32>(e + n::ENTRY_FLAGS),
                    class: ld::<u32>(e + n::ENTRY_CLASS),
                    trunc: ld::<u8>(e + n::ENTRY_TRUNC) != 0,
                    due: now >= ld::<f64>(e + n::ENTRY_INTERVAL) + ld::<f64>(e + n::ENTRY_LAST),
                };
                k += 1;
            }
            total += count as u64;
        }
        let mut due = ld::<u32>(self.cache_flags_none);
        if truncated < total {
            for e in out[..k].iter_mut().filter(|e| !e.trunc) {
                if e.class != n::CLASS_NEVER_TRUNCATES && is_class(c, e.class) {
                    e.trunc = true;
                    truncated += 1;
                }
                if e.due {
                    due |= e.flags;
                }
            }
        }
        Some(Level { entries: k, total, truncated, due })
    }

    /// X4's PropagateCacheFlags(component, bank, &flags) as its child loop calls it, on the frame thread.
    pub(super) fn propagate(&self, component: usize, bank: u32, flags: u32) {
        if let Some(pcf) = Address::new(self.propagate_cache_flags).as_c_fn::<PcfFn>() {
            let mut word = u64::from(flags);
            pcf(component, bank, &mut word as *mut u64 as usize);
        }
    }

    /// Construct `PoseKnown` from the cached addresses and live `pose_guard` hook status (zero FFI).
    #[inline]
    pub(super) fn pose_known(&self) -> PoseKnown {
        PoseKnown {
            component: self.component_local_transform,
            positional: self.positional_local_transform,
            safe: self.pose_safe_controllers,
            player34: self.player_controller_slot34,
            hooked: crate::perf::pose_guard::installed(),
        }
    }
}

/// What a component's body hands to every child.
pub(super) struct Level {
    /// The entries on the stack.
    pub entries: usize,
    /// X4's g_BuildCacheSpecEntryTotal below the component.
    pub total: u64,
    /// X4's g_BuildCacheTruncStackDepth below it.
    pub truncated: u64,
    /// The due flags each child is propagated with.
    pub due: u32,
}

/// The children of `c` in bank `bank`'s view: the first slot and how many.
#[inline]
pub(super) fn children(c: usize, bank: u32) -> (usize, usize) {
    let vector = c + n::VIEW_CHILDREN + bank as usize * n::VIEW_BANK_STRIDE;
    let (begin, end) = (ld::<usize>(vector), ld::<usize>(vector + 8));
    (begin, end.saturating_sub(begin) >> 3)
}

/// The child in the slot at `at`.
#[inline(always)]
pub(super) fn child_at(at: usize) -> usize {
    ld::<usize>(at)
}

/// The lines `releases` reads of a child, asked for.
#[inline]
pub(super) fn ask_child(child: usize, bank: u32) {
    let view = child + n::VIEW_CACHE + bank as usize * n::VIEW_BANK_STRIDE;
    for at in [child + n::PENDING_FLAGS, child + n::PARENT, view, view + n::VIEW_DIRTY] {
        x4::mem::prefetch(Address::new(at));
    }
}

/// The flags X4's child loop propagates `child` with.
#[inline(always)]
pub(super) fn child_flags(child: usize, due: u32) -> u32 {
    due | ld::<u32>(child + n::PENDING_FLAGS)
}

/// What X4's PropagateCacheFlags of `child` may do beside its pose: drop the reference to a former parent (0) or to
/// former children (1), which can end an object and give its runtime ID back; or ask its animations (2). None: it
/// writes the child's own entry only.
#[inline]
pub(super) fn beside(child: usize, bank: u32, flags: u32) -> Option<usize> {
    let view = child + n::VIEW_CACHE + bank as usize * n::VIEW_BANK_STRIDE;
    let asked = flags & ld::<u32>(view + n::VIEW_DIRTY);
    if asked & n::DIRTY_PARENT != 0 {
        let former = ld::<usize>(view);
        if former != 0 && former != ld::<usize>(child + n::PARENT) {
            return Some(0);
        }
    }
    if asked & n::DIRTY_CHILDREN != 0 {
        return Some(1);
    }
    let animated = ld::<u32>(view + n::VIEW_DIRTY) & n::DIRTY_ANIMATED != 0;
    (flags & n::DIRTY_ATTACHED != 0 && animated).then_some(2)
}

/// A specification list's entries (begin, count): inline when the capacity is 4, else behind the first word.
#[inline(always)]
pub(super) fn entries(list: usize) -> (usize, usize) {
    let data = if ld::<u64>(list + n::LIST_CAPACITY) == 4 { list } else { ld::<usize>(list) };
    (data, ld::<u64>(list + n::LIST_COUNT) as usize)
}

/// X4's IsClass (vtable slot 573) of a component.
#[inline(always)]
fn is_class(component: usize, class: u32) -> bool {
    type IsClass = extern "C" fn(usize, u32) -> u8;
    let vtable = ld::<usize>(component);
    let f = ld::<usize>(vtable + n::IS_CLASS_SLOT * 8);
    match Address::new(f).as_c_fn::<IsClass>() {
        Some(call) => call(component, class) != 0,
        None => false,
    }
}

/// One job thread at a time where a player's pose map can be reached: X4's pose at a time of the player's controller
/// inserts into the controller's own map and clears it without a lock, so two job threads asking at once broke its
/// node pool (u3bwv44s: access violation inside it, first writer pass; a component whose controller looks at the
/// player asked the player's pose). With pose_guard's entry hook in place, only the pose function itself is locked
/// (pose_guard's asks) and a whole PropagateCacheFlags call only for a component whose own controller is a player's
/// (`player_owned`: its other pose readers touch the same map); without the hook, every call that MAY reach it
/// (`pose_risk`, own-9's guard). PropagateCacheFlags calls made under the lock:
pub(super) static POSE_LOCKED: AtomicU64 = AtomicU64::new(0);
/// Calls made under the same lock for a component that turns a part by its ship's flight (`Walk::turns_a_part`).
pub(super) static ALIGNED: AtomicU64 = AtomicU64::new(0);

/// The functions `pose_risk` and `player_owned` tell apart (absolute addresses in this X4).
#[derive(Clone, Copy)]
pub(super) struct PoseKnown {
    /// Component::GetLocalTransform.
    pub component: usize,
    /// Positional::GetLocalTransform.
    pub positional: usize,
    /// Controller transforms that read only their own controller.
    pub safe: [usize; 2],
    /// PlayerController's slot 34 (a pose-map reader; never routed, so slot k's vtable copies keep it).
    pub player34: usize,
    /// pose_guard's entry hook is in place.
    pub hooked: bool,
}

/// With the hook: is the component's own movement controller a player's? `local` = its slot 648, `slot34` = its
/// controller's slot 34 (0 = no controller, or not asked because `local` is not Positional's).
#[cfg(test)]
#[inline(always)]
pub(super) fn player_owned(local: usize, slot34: usize, k: &PoseKnown) -> bool {
    local == k.positional && slot34 != 0 && slot34 == k.player34
}

/// The guard of a live component's call: `player_owned` with the hook, else `pose_risk`.
#[cfg(test)]
#[inline]
fn guard_of(component: usize, k: &PoseKnown) -> bool {
    if !k.hooked {
        return pose_risk_of(component, k);
    }
    let local = ld::<usize>(ld::<usize>(component) + n::LOCAL_TRANSFORM_SLOT * 8);
    let mut slot34 = 0;
    if local == k.positional {
        let c = ld::<usize>(component + n::MOVEMENT_CONTROLLER);
        if c != 0 {
            slot34 = ld::<usize>(ld::<usize>(c) + n::CONTROLLER_SLOT34 * 8);
        }
    }
    player_owned(local, slot34, k)
}

/// May X4's PropagateCacheFlags of a component reach another object's pose? Unknown functions count as a risk.
/// `local`: its local transform function (slot 648); `controller`: its movement controller's (slot 6; 0 = none).
#[cfg(test)]
#[inline(always)]
pub(super) fn pose_risk(local: usize, controller: usize, k: &PoseKnown) -> bool {
    // (the doc, continued) `controller` is also 0 when not asked because `local` is not Positional's.
    if local == k.component {
        return false;
    }
    if local != k.positional {
        return true;
    }
    controller != 0 && !k.safe.contains(&controller)
}

/// `pose_risk` of a live component.
#[cfg(test)]
#[inline]
fn pose_risk_of(component: usize, k: &PoseKnown) -> bool {
    let local = ld::<usize>(ld::<usize>(component) + n::LOCAL_TRANSFORM_SLOT * 8);
    let mut controller = 0;
    if local == k.positional {
        let c = ld::<usize>(component + n::MOVEMENT_CONTROLLER);
        if c != 0 {
            controller = ld::<usize>(ld::<usize>(c) + n::CONTROLLER_TRANSFORM_SLOT * 8);
        }
    }
    pose_risk(local, controller, k)
}

/// A truncation mark of the walk.
#[derive(Clone, Copy)]
enum Mark {
    /// An inherited entry (index into the snapshot copy).
    Snap(usize),
    /// A live entry of a list pushed inside the subtree.
    Live(usize),
}

/// Direct-mapped per-`Walk` component vtable cache slots (power of two; eliminates `.rdata` slot-648 chases).
const VT_CACHE_SLOTS: usize = 8;
/// Direct-mapped per-`Walk` controller vtable cache slots (power of two; eliminates `.rdata` slot-34 chases).
const CTRL_CACHE_SLOTS: usize = 4;

/// Reusable per-thread walk scratch across every deferred subtree a thread drains in one pass.
pub(super) struct Walk {
    /// The view bank the walk builds (X4's `bank` argument).
    bank: u32,
    /// The game time the entries are due against (X4's `now` argument).
    now: f64,
    /// A copy of the spec entries inherited from above the deferral depth.
    snap: [SnapEntry; SNAP_MAX],
    /// Used length of `snap`.
    nsnap: usize,
    /// Number of non-truncated entries currently in `snap[..nsnap]` (0 skips the `snap` loop completely).
    snap_active: usize,
    /// Snapshot index currently loaded into `snap` (`u32::MAX` = none).
    last_snap: u32,
    /// True if a walk limit hit left `snap` potentially mutated (forces reload on next job).
    snap_dirty: bool,
    /// The spec lists pushed inside the subtree (the walk's own stack).
    lists: [usize; LISTS],
    /// Used length of `lists`.
    nlists: usize,
    /// The truncation marks set inside the subtree, in order.
    marks: [Mark; MARKS],
    /// Used length of `marks`.
    nmarks: usize,
    /// Number of `Mark::Live` entries currently in `marks[..nmarks]` (0 skips linear scan in `marked`).
    nlive_marks: usize,
    /// Entries on the stack (X4's g_BuildCacheSpecEntryTotal).
    total: u64,
    /// Truncation marks set (X4's g_BuildCacheTruncStackDepth).
    tcount: u64,
    /// For `pose_risk` (the walk's calls).
    known: PoseKnown,
    /// Cached `PropagateCacheFlags` function pointer (resolved once per drain).
    pcf_fn: Option<PcfFn>,
    /// Cached `ChildBlockIterBegin` function pointer (resolved once per drain).
    iter_begin_fn: Option<IterBeginFn>,
    /// Cached `g_CacheFlagsNone` address (still needed by `epilogue` if cleared).
    cache_flags_none: usize,
    /// Cached constant value of `*g_CacheFlagsNone` (loaded once per drain instead of 68M times).
    cache_flags_none_val: u32,
    /// Cached `g_CacheFlagsAll` address.
    cache_flags_all: usize,
    /// Per-walk L1 cache of `(component_vtable -> local_transform_fn)` (0 = empty slot).
    vt_cache: [(usize, usize); VT_CACHE_SLOTS],
    /// Per-walk L1 cache of `(controller_vtable -> is_player34_or_risk)` (0 = empty slot).
    ctrl_cache: [(usize, bool); CTRL_CACHE_SLOTS],
    /// The job's original X4 deferral index in the pass (preserves exact serial free order).
    job: u32,
    /// Lists this walk emptied so far (their order inside the job).
    emptied: u32,
    /// Thread-local bodies counter (flushed once per drain to eliminate cross-core atomic contention).
    local_bodies: u64,
    /// Thread-local `PropagateCacheFlags` calls counter (flushed once per drain).
    local_calls: u64,
    /// Thread-local limit hits counter (flushed once per drain).
    local_limits: u64,
    /// Thread-local pose-locked calls counter (flushed once per drain).
    local_pose_locked: u64,
    /// Thread-local calls under the lock for a component that turns a part by its ship's flight (flushed likewise).
    local_aligned: u64,
    /// Children of zones this walk wrote (taken by `zones::flush`).
    pub(super) local_children: u64,
}

impl Walk {
    /// Allocate one reusable walk state per thread per pass (eliminates per-job 3.6 KB stack zeroing and FFI).
    pub(super) fn for_pass(bank: u32, now: f64, res: &Resolved) -> Self {
        let cache_flags_none_val =
            if res.cache_flags_none != 0 { ld::<u32>(res.cache_flags_none) } else { 0 };
        Self {
            bank,
            now,
            snap: [SnapEntry::EMPTY; SNAP_MAX],
            nsnap: 0,
            snap_active: 0,
            last_snap: u32::MAX,
            snap_dirty: false,
            lists: [0; LISTS],
            nlists: 0,
            marks: [Mark::Snap(0); MARKS],
            nmarks: 0,
            nlive_marks: 0,
            total: 0,
            tcount: 0,
            known: res.pose_known(),
            pcf_fn: Address::new(res.propagate_cache_flags).as_c_fn::<PcfFn>(),
            iter_begin_fn: Address::new(res.child_block_iter_begin).as_c_fn::<IterBeginFn>(),
            cache_flags_none: res.cache_flags_none,
            cache_flags_none_val,
            cache_flags_all: res.cache_flags_all,
            vt_cache: [(0, 0); VT_CACHE_SLOTS],
            ctrl_cache: [(0, false); CTRL_CACHE_SLOTS],
            job: 0,
            emptied: 0,
            local_bodies: 0,
            local_calls: 0,
            local_limits: 0,
            local_pose_locked: 0,
            local_aligned: 0,
            local_children: 0,
        }
    }

    /// Resolve a component's slot-648 `local_transform` through this walk's 8-entry L1 vtable cache.
    #[inline(always)]
    fn cached_local_transform(&mut self, vtable: usize) -> usize {
        let slot = (vtable >> 4) & (VT_CACHE_SLOTS - 1);
        let (k, v) = self.vt_cache[slot];
        if k == vtable {
            return v;
        }
        let local = ld::<usize>(vtable + n::LOCAL_TRANSFORM_SLOT * 8);
        self.vt_cache[slot] = (vtable, local);
        local
    }

    /// Fast cached equivalent of `guard_of(component, &self.known)` using per-walk vtable caches.
    #[inline(always)]
    fn needs_pose_guard(&mut self, component: usize) -> bool {
        let vtable = ld::<usize>(component);
        let local = self.cached_local_transform(vtable);
        if self.known.hooked {
            if local != self.known.positional {
                return false;
            }
            let c = ld::<usize>(component + n::MOVEMENT_CONTROLLER);
            if c == 0 {
                return false;
            }
            let cvt = ld::<usize>(c);
            let cslot = (cvt >> 4) & (CTRL_CACHE_SLOTS - 1);
            let (ck, cv) = self.ctrl_cache[cslot];
            if ck == cvt {
                return cv;
            }
            let is_player = ld::<usize>(cvt + n::CONTROLLER_SLOT34 * 8) == self.known.player34;
            self.ctrl_cache[cslot] = (cvt, is_player);
            is_player
        } else {
            if local == self.known.component {
                return false;
            }
            if local != self.known.positional {
                return true;
            }
            let c = ld::<usize>(component + n::MOVEMENT_CONTROLLER);
            if c == 0 {
                return false;
            }
            let cvt = ld::<usize>(c);
            let cslot = (cvt >> 4) & (CTRL_CACHE_SLOTS - 1);
            let (ck, cv) = self.ctrl_cache[cslot];
            if ck == cvt {
                return cv;
            }
            let ctrl_fn = ld::<usize>(cvt + n::CONTROLLER_TRANSFORM_SLOT * 8);
            let risky = ctrl_fn != 0 && !self.known.safe.contains(&ctrl_fn);
            self.ctrl_cache[cslot] = (cvt, risky);
            risky
        }
    }

    /// X4's pass over the parts of `component` (`flags` and its dirty bits ask for them) may turn one by its ship's
    /// flight, nearly every engine does: 0x757620 keeps the numbers of ONE ship and time for the whole game, and
    /// 0x75e6f0 makes a block per model at its first use and frees the one it finds. Neither has a lock: X4's walk is
    /// one thread, ours are several.
    #[inline(always)]
    fn turns_a_part(&mut self, component: usize, flags: u32) -> bool {
        let view = component + n::VIEW_CACHE + self.bank as usize * n::VIEW_BANK_STRIDE;
        if flags & n::DIRTY_ATTACHED == 0
            || ld::<u32>(view + n::VIEW_DIRTY) & n::DIRTY_ANIMATED == 0
            || self.cached_local_transform(ld::<usize>(component)) != self.known.positional
            || ld::<usize>(component + n::ANIMATIONS) == 0
        {
            return false;
        }
        let model = ld::<usize>(component + n::MACRO);
        let defaults = if model == 0 { 0 } else { ld::<usize>(model + n::MACRO_DEFAULTS) };
        defaults != 0 && ld::<usize>(defaults + n::DEFAULTS_ALIGNED_PART) != 0
    }

    /// `load`, then the job's subtree.
    #[cfg(test)]
    #[inline]
    pub(super) fn run_job(
        &mut self,
        component: usize,
        job: u32,
        snap_idx: u32,
        start: usize,
        len: usize,
        total: u64,
        tcount: u64,
        read_entry: impl Fn(usize) -> SnapEntry,
    ) {
        self.load(job, snap_idx, (start as u32, len as u32, total, tcount), read_entry);
        self.build(component);
    }

    /// Prepare this reusable walk for deferred job `job` with snapshot `snap_idx` (skips copying `snap` on sibling reuse).
    /// The snapshot: its first entry, its length, the two depths.
    #[inline]
    pub(super) fn load(
        &mut self,
        job: u32,
        snap_idx: u32,
        (start, len, total, tcount): (u32, u32, u64, u64),
        read_entry: impl Fn(usize) -> SnapEntry,
    ) {
        let (start, clamped) = (start as usize, (len as usize).min(SNAP_MAX));
        if snap_idx != self.last_snap || self.snap_dirty {
            let mut active = 0usize;
            for j in 0..clamped {
                let entry = read_entry(start + j);
                self.snap[j] = entry;
                active += usize::from(!entry.trunc);
            }
            self.nsnap = clamped;
            self.snap_active = active;
            self.last_snap = snap_idx;
            self.snap_dirty = false;
        }
        self.nlists = 0;
        self.nmarks = 0;
        self.nlive_marks = 0;
        self.total = total;
        self.tcount = tcount;
        self.job = job;
        self.emptied = 0;
    }

    /// A zone's `count` children from the slot at `first`, as X4's child loop: each propagated, then its subtree.
    /// `keep` takes a child whose pose is a player's (true: it is written after the join).
    pub(super) fn span(&mut self, first: usize, count: usize, due: u32, keep: impl Fn(usize, usize) -> bool) {
        for i in 0..count {
            let child = child_at(first + i * 8);
            ask_child(child, self.bank);
            x4::mem::prefetch(Address::new(child));
            x4::mem::prefetch(Address::new(child + n::MOVEMENT_CONTROLLER));
        }
        for i in 0..count {
            let child = child_at(first + i * 8);
            if self.needs_pose_guard(child) && keep(child, i) {
                continue;
            }
            self.child(child, due);
        }
    }

    /// One child as X4's child loop handles it.
    #[inline]
    pub(super) fn child(&mut self, child: usize, due: u32) {
        let flags = child_flags(child, due);
        if flags != 0 {
            self.call(child, flags, 1);
        }
        self.local_children += 1;
        self.build(child);
    }

    /// The end of a zone's body, after its children: its attachments and its own entries. The lists it empties are
    /// freed after those of job `job`.
    pub(super) fn close(&mut self, zone: usize, job: u32) {
        self.job = job;
        self.emptied = 1 << 31;
        self.attachments(zone);
        let list = ld::<usize>(zone + n::SPEC_LIST);
        if list != 0 {
            self.epilogue(zone, list);
        }
    }

    /// The lists emptied from here on are freed after the first `place` million of the job's.
    pub(super) fn empties_from(&mut self, place: u32) {
        self.emptied = place << 20;
    }

    /// Flush accumulated thread-local counters into the shared telemetry atomics once at the end of `drain()`.
    pub(super) fn flush_stats(&mut self) {
        if self.local_bodies != 0 {
            BODIES.fetch_add(self.local_bodies, Relaxed);
            self.local_bodies = 0;
        }
        if self.local_calls != 0 {
            CALLS.fetch_add(self.local_calls, Relaxed);
            self.local_calls = 0;
        }
        if self.local_limits != 0 {
            LIMITS.fetch_add(self.local_limits, Relaxed);
            self.local_limits = 0;
        }
        if self.local_pose_locked != 0 {
            POSE_LOCKED.fetch_add(self.local_pose_locked, Relaxed);
            self.local_pose_locked = 0;
        }
        if self.local_aligned != 0 {
            ALIGNED.fetch_add(self.local_aligned, Relaxed);
            self.local_aligned = 0;
        }
    }

    /// The live entry is truncated (X4's byte or our mark).
    #[inline(always)]
    fn marked(&self, entry: usize) -> bool {
        if ld::<u8>(entry + n::ENTRY_TRUNC) != 0 {
            return true;
        }
        self.nlive_marks != 0
            && self.marks[..self.nmarks].iter().any(|m| matches!(m, Mark::Live(e) if *e == entry))
    }

    /// Record a truncation mark (counted in `tcount`; a full table is a limit hit).
    #[inline]
    fn mark(&mut self, m: Mark) {
        if self.nmarks < MARKS {
            self.marks[self.nmarks] = m;
            self.nmarks += 1;
            if matches!(m, Mark::Live(_)) {
                self.nlive_marks += 1;
            }
        } else {
            self.local_limits += 1;
            self.snap_dirty = true;
        }
        self.tcount += 1;
    }

    /// X4's PropagateCacheFlags(component) from site 1 (children, `flags`) or 2 (attachments, all flags), under the
    /// pose lock when the component may reach a player's pose or turns a part by its ship's flight.
    #[inline]
    fn call(&mut self, component: usize, flags: u32, site: u8) {
        self.local_calls += 1;
        let Some(pcf) = self.pcf_fn else { return };
        let bank = self.bank;
        let all_addr = self.cache_flags_all;
        let run = || {
            if site == 1 {
                let mut word = u64::from(flags);
                pcf(component, bank, &mut word as *mut u64 as usize);
            } else {
                pcf(component, bank, all_addr);
            }
        };
        let asked = if site == 1 { flags } else { ld::<u32>(all_addr) };
        if self.needs_pose_guard(component) {
            self.local_pose_locked += 1;
            crate::perf::pose_guard::locked(run);
        } else if self.turns_a_part(component, asked) {
            self.local_aligned += 1;
            crate::perf::pose_guard::locked(run);
        } else {
            run();
        }
    }

    /// X4's BuildCache(component, bank, now) for `c` and its subtree.
    pub(super) fn build(&mut self, c: usize) {
        if self.total == self.tcount && ld::<i32>(c + n::SPECS_BELOW) == 0 {
            return;
        }
        self.local_bodies += 1;
        let list = ld::<usize>(c + n::SPEC_LIST);
        let mut list_count = 0u64;
        if list != 0 {
            if self.nsnap / 4 + self.nlists >= LISTS {
                self.local_limits += 1;
                return;
            }
            list_count = entries(list).1 as u64;
            self.lists[self.nlists] = list;
            self.nlists += 1;
            self.total += list_count;
        }
        let marks0 = self.nmarks;
        let nlive0 = self.nlive_marks;
        let tcount0 = self.tcount;
        let mut acc = self.cache_flags_none_val;
        if self.tcount < self.total {
            if self.snap_active != 0 {
                for i in 0..self.nsnap {
                    let e = self.snap[i];
                    if e.trunc {
                        continue;
                    }
                    if e.class != n::CLASS_NEVER_TRUNCATES && is_class(c, e.class) {
                        self.snap[i].trunc = true;
                        self.snap_active -= 1;
                        self.mark(Mark::Snap(i));
                    }
                    if acc | e.flags != acc && e.due {
                        acc |= e.flags;
                    }
                }
            }
            for li in 0..self.nlists {
                let (data, count) = entries(self.lists[li]);
                for i in 0..count {
                    let e = data + i * n::ENTRY_SIZE;
                    if self.marked(e) {
                        continue;
                    }
                    let class = ld::<u32>(e + n::ENTRY_CLASS);
                    if class != n::CLASS_NEVER_TRUNCATES && is_class(c, class) {
                        self.mark(Mark::Live(e));
                    }
                    let flags = ld::<u32>(e + n::ENTRY_FLAGS);
                    if acc | flags != acc
                        && self.now >= ld::<f64>(e + n::ENTRY_INTERVAL) + ld::<f64>(e + n::ENTRY_LAST)
                    {
                        acc |= flags;
                    }
                }
            }
        }
        let vector = c + n::VIEW_CHILDREN + self.bank as usize * n::VIEW_BANK_STRIDE;
        let (begin, end) = (ld::<usize>(vector), ld::<usize>(vector + 8));
        let mut p = begin;
        let all_truncated = self.total == self.tcount;
        while p != end {
            if p + 4 * 8 < end {
                let ahead = ld::<usize>(p + 4 * 8);
                x4::mem::prefetch(Address::new(ahead + n::PENDING_FLAGS));
            }
            let child = ld::<usize>(p);
            let flags = acc | ld::<u32>(child + n::PENDING_FLAGS);
            if flags != 0 {
                self.call(child, flags, 1);
            }
            // Inline leaf-gate check (`SPECS_BELOW` +0x1e8 shares the same cache line as `PENDING_FLAGS` +0x1e0).
            if !all_truncated || ld::<i32>(child + n::SPECS_BELOW) != 0 {
                self.build(child);
            }
            p += 8;
        }
        if self.nmarks != marks0 {
            for m in &self.marks[marks0..self.nmarks] {
                if let Mark::Snap(i) = *m {
                    self.snap[i].trunc = false;
                    self.snap_active += 1;
                }
            }
            self.nmarks = marks0;
            self.nlive_marks = nlive0;
            self.tcount = tcount0;
        }
        self.attachments(c);
        if list != 0 {
            self.total -= list_count;
            self.nlists -= 1;
            self.epilogue(c, list);
        }
    }

    /// The attachments (+0xa0) each get PropagateCacheFlags(all flags), in X4's bucket order.
    fn attachments(&mut self, c: usize) {
        let container = ld::<usize>(c + n::ATTACHMENTS);
        if container == 0 {
            return;
        }
        let Some(begin) = self.iter_begin_fn else { return };
        let mut out = [0u64; 3];
        let it = begin(container, out.as_mut_ptr() as usize);
        let (mut bucket, last, mut idx) = (ld::<usize>(it), ld::<usize>(it + 8), ld::<u32>(it + 16) as usize);
        let len = |b: usize| (ld::<usize>(b + 8).wrapping_sub(ld::<usize>(b))) >> 3;
        while bucket != 0 {
            let element = if idx < len(bucket) { ld::<usize>(ld::<usize>(bucket) + idx * 8) } else { 0 };
            if element != 0 {
                self.call(element, 0, 2);
            }
            loop {
                idx += 1;
                if idx >= len(bucket) {
                    loop {
                        if bucket >= last {
                            bucket = 0;
                            break;
                        }
                        bucket += 0x20;
                        if ld::<usize>(bucket) != ld::<usize>(bucket + 8) {
                            break;
                        }
                    }
                    idx = 0;
                }
                if bucket == 0 || ld::<usize>(ld::<usize>(bucket) + idx * 8) != 0 {
                    break;
                }
            }
        }
    }

    /// The component's own entries after its subtree: timer restart, countdown, one-shot removal.
    fn epilogue(&mut self, c: usize, list: usize) {
        let mut i = 0;
        loop {
            let (data, count) = entries(list);
            if i >= count {
                return;
            }
            let e = data + i * n::ENTRY_SIZE;
            let interval = ld::<f64>(e + n::ENTRY_INTERVAL);
            let mut last = ld::<f64>(e + n::ENTRY_LAST);
            // Not later than now, or not comparable (NaN): restart from now, as X4 does.
            if (interval + last).partial_cmp(&self.now) != Some(core::cmp::Ordering::Greater) {
                last = self.now;
            }
            if interval >= 0.0 {
                self.write_entry(e, last, interval);
                i += 1;
                continue;
            }
            if interval < -0.5 || interval.is_nan() {
                self.write_entry(e, last, interval + 0.5);
                i += 1;
                continue;
            }
            // One-shot entry: removed (X4 erases it and counts it off the ancestors).
            st::<f64>(e + n::ENTRY_LAST, last);
            st::<i32>(c + n::SPECS_BELOW, ld::<i32>(c + n::SPECS_BELOW).wrapping_sub(1));
            let parent = ld::<usize>(c + n::PARENT);
            if parent != 0 {
                let k = SUB_N.fetch_add(1, Relaxed);
                if k < QUEUE {
                    SUB_QUEUE[k].store(parent, Relaxed);
                } else {
                    SUB_LOST.fetch_add(1, Relaxed);
                }
            }
            if ld::<i32>(e) == n::KIND_CLEARS_PENDING {
                st::<u32>(c + n::PENDING_FLAGS, ld::<u32>(self.cache_flags_none));
            }
            for j in i..count - 1 {
                let to = data + j * n::ENTRY_SIZE;
                st::<[u64; 4]>(to, ld::<[u64; 4]>(to + n::ENTRY_SIZE));
            }
            st::<u64>(list + n::LIST_COUNT, (count - 1) as u64);
            if count == 1 {
                // X4 frees the list here; the walk queues it and the frame thread frees it after the join, in
                // X4's order (the component no longer names it, so nothing reads it until then).
                let k = FREE_N.fetch_add(1, Relaxed);
                if k < FREES {
                    FREE_KEY[k].store((u64::from(self.job) << 32) | u64::from(self.emptied), Relaxed);
                    FREE_LIST[k].store(list, Relaxed);
                } else {
                    LEAKED.fetch_add(1, Relaxed);
                }
                self.emptied = self.emptied.wrapping_add(1);
                st::<usize>(c + n::SPEC_LIST, 0);
                return;
            }
        }
    }

    /// The entry's timer as X4's epilogue writes it.
    #[inline(always)]
    fn write_entry(&mut self, e: usize, last: f64, interval: f64) {
        st::<f64>(e + n::ENTRY_LAST, last);
        st::<f64>(e + n::ENTRY_INTERVAL, interval);
    }
}

impl Drop for Walk {
    /// Flush any remaining thread-local telemetry counters when this per-drain walk exits.
    fn drop(&mut self) {
        self.flush_stats();
    }
}

/// Frame thread, after the join: free the emptied lists as X4's epilogue does (grown storage, then the list), in X4's
/// serial order (job, then walk order): the same frees in the same order on every client.
pub(super) fn free_queued(res: &Resolved) {
    // SMem's free takes the size rounded up to 0x40 and alignment 0x40; without the frame thread's allocator set up
    // nothing is freed.
    let k = FREE_N.swap(0, Relaxed).min(FREES);
    if k == 0 {
        return;
    }
    sort_pairs(&FREE_KEY[..k], &FREE_LIST[..k]);
    let block = tls::x4_block();
    let ready = !block.is_null() && block.offset(n::TLS_ALLOCATOR_READY).load_plain::<u8>() != 0;
    type SizedFree = extern "C" fn(usize, usize, u32);
    type Free = extern "C" fn(usize);
    let sized = Address::new(res.smem_free).as_c_fn::<SizedFree>();
    let free = Address::new(res.native_free).as_c_fn::<Free>();
    let (Some(sized), Some(free), true) = (sized, free, ready) else {
        LEAKED.fetch_add(k as u64, Relaxed);
        return;
    };
    for slot in &FREE_LIST[..k] {
        let list = slot.load(Relaxed);
        let capacity = ld::<u64>(list + n::LIST_CAPACITY) as usize;
        if capacity != 4 {
            sized(ld::<usize>(list), (capacity * n::ENTRY_SIZE + 0x3f) & !0x3f, 0x40);
        }
        free(list);
    }
    FREED.fetch_add(k as u64, Relaxed);
}

/// The deferral's budget: Some(used + below) while the subtree's removals (at most `below`, one count-down and one
/// emptied list each) still fit the queues' `capacity`; None: X4's body runs it in place (a negative count too).
#[inline(always)]
pub(super) fn admit(used: u64, below: i32, capacity: u64) -> Option<u64> {
    let below = u64::try_from(below).ok()?;
    let total = used.checked_add(below)?;
    (total <= capacity).then_some(total)
}

/// Sorts the first queue's keys ascending and moves the second's values with them, in place (a heap sort: the queues
/// are statics too large for a copy on the frame thread's stack; equal keys never occur, so stability is moot).
fn sort_pairs(keys: &[AtomicU64], values: &[AtomicUsize]) {
    let swap = |a: usize, b: usize| {
        let (ka, kb) = (keys[a].load(Relaxed), keys[b].load(Relaxed));
        keys[a].store(kb, Relaxed);
        keys[b].store(ka, Relaxed);
        let (va, vb) = (values[a].load(Relaxed), values[b].load(Relaxed));
        values[a].store(vb, Relaxed);
        values[b].store(va, Relaxed);
    };
    let sift = |mut root: usize, end: usize| loop {
        let mut child = 2 * root + 1;
        if child >= end {
            break;
        }
        if child + 1 < end && keys[child + 1].load(Relaxed) > keys[child].load(Relaxed) {
            child += 1;
        }
        if keys[root].load(Relaxed) >= keys[child].load(Relaxed) {
            break;
        }
        swap(root, child);
        root = child;
    };
    let n = keys.len().min(values.len());
    for root in (0..n / 2).rev() {
        sift(root, n);
    }
    for end in (1..n).rev() {
        swap(0, end);
        sift(0, end);
    }
}

/// Frame thread, after the join: the queued ancestor count-downs (X4's SubCacheSpecCountUp(parent, 1)).
pub(super) fn apply_queued() {
    let k = SUB_N.swap(0, Relaxed).min(QUEUE);
    for slot in &SUB_QUEUE[..k] {
        let mut c = slot.load(Relaxed);
        while c != 0 {
            st::<i32>(c + n::SPECS_BELOW, ld::<i32>(c + n::SPECS_BELOW).wrapping_sub(1));
            c = ld::<usize>(c + n::PARENT);
        }
    }
}

/// X4's count of the specifications in the subtree of `c` (its own lists and every descendant's).
#[inline(always)]
pub(super) fn specs_below(c: usize) -> i32 {
    ld::<i32>(c + n::SPECS_BELOW)
}

/// Heuristic for LPT scheduling: true when `c` has specs below it or at least `HEAVY_CHILD_THRESHOLD` direct view children.
#[inline(always)]
pub(super) fn is_heavy(c: usize, bank: u32, below: i32) -> bool {
    if below > 0 {
        return true;
    }
    let vector = c + n::VIEW_CHILDREN + bank as usize * n::VIEW_BANK_STRIDE;
    let (begin, end) = (ld::<usize>(vector), ld::<usize>(vector + 8));
    end > begin && (end - begin) >= HEAVY_CHILD_THRESHOLD * 8
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;

    /// Known pose facts of the tests.
    const K: PoseKnown =
        PoseKnown { component: 0x10, positional: 0x20, safe: [0x30, 0x40], player34: 0x70, hooked: true };

    /// Only a player's controller (slot 34 = PlayerController's) counts as player-owned.
    #[test]
    fn player_owned_only_a_players_controller() {
        // A positional whose controller's slot 34 is PlayerController's: a player's ship.
        assert!(player_owned(0x20, 0x70, &K));
        // Any other controller (a NavigationController, one looking at the player, a shoot controller): the hook
        // guards their pose asks, the call itself runs free.
        assert!(!player_owned(0x20, 0x30, &K));
        assert!(!player_owned(0x20, 0x50, &K));
        // No controller, the base transform, or another class's local transform (slot 34 not read).
        assert!(!player_owned(0x20, 0, &K));
        assert!(!player_owned(0x10, 0, &K));
        assert!(!player_owned(0x60, 0x70, &K));
    }

    /// The known transform functions are no risk unless they lead to a player's controller.
    #[test]
    fn pose_risk_known_paths() {
        // The base transform asks no controller.
        assert!(!pose_risk(0x10, 0, &K));
        // A positional without a controller, or with a controller that reads only itself.
        assert!(!pose_risk(0x20, 0, &K));
        assert!(!pose_risk(0x20, 0x30, &K));
        assert!(!pose_risk(0x20, 0x40, &K));
    }

    /// An unknown transform function is a risk.
    #[test]
    fn pose_risk_unknown_is_a_risk() {
        // The player's controller, one looking at the player, a routed copy: any other slot 6.
        assert!(pose_risk(0x20, 0x50, &K));
        // A class with its own local transform (a highway, ...).
        assert!(pose_risk(0x60, 0, &K));
        assert!(pose_risk(0x60, 0x30, &K));
    }

    /// 5,000 one-shot lists through a 1024 queue (bkL's after-load pass in small): the queue never overflows and
    /// every list is freed, by the queue or by X4's own body in place.
    #[test]
    fn overflow_hands_back_and_loses_none() {
        // The budget defers subtrees while their specifications fit; every other subtree runs X4's own body in place
        // (X4 frees its lists at once).
        let q: u64 = 1024;
        // Subtrees of 1..=9 one-shot lists each (each list holds one specification), 5,000 lists in all.
        let (mut used, mut queued, mut in_place, mut handed) = (0u64, 0u64, 0u64, 0u64);
        let (mut left, mut s) = (5000i32, 0i32);
        while left > 0 {
            let size = (s % 9 + 1).min(left);
            left -= size;
            s += 1;
            match admit(used, size, q) {
                Some(total) => {
                    used = total;
                    // The walk empties `size` lists: each takes one queue slot.
                    queued += size as u64;
                    assert!(queued <= q, "the queue overflowed");
                }
                None => {
                    in_place += size as u64;
                    handed += 1;
                }
            }
        }
        assert_eq!(queued + in_place, 5000);
        assert!(queued <= q && queued > q - 9);
        assert!(handed > 0);
        // A negative count is never trusted; an exact fit is admitted; one past is not.
        assert_eq!(admit(0, -1, q), None);
        assert_eq!(admit(1000, 24, q), Some(q));
        assert_eq!(admit(1000, 25, q), None);
        assert_eq!(admit(u64::MAX, 1, u64::MAX), None);
    }

    /// The queued lists are freed in key order (job high, walk count low) whatever order the job threads queued
    /// them in, the lists moving with their keys.
    #[test]
    fn queued_lists_sort_by_key() {
        let n = 5000usize;
        let keys = [const { AtomicU64::new(0) }; 5000];
        let lists = [const { AtomicUsize::new(0) }; 5000];
        // A scrambled order: job j = i % 37, walk count = i / 37; the list's value encodes its key.
        let mut perm = [0usize; 5000];
        for (i, p) in perm.iter_mut().enumerate() {
            *p = i;
        }
        let mut x = 0x2545_f491u64;
        for i in (1..n).rev() {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            perm.swap(i, (x % (i as u64 + 1)) as usize);
        }
        for (slot, &i) in perm.iter().enumerate() {
            let key = (((i % 37) as u64) << 32) | (i / 37) as u64;
            keys[slot].store(key, Relaxed);
            lists[slot].store(key as usize ^ 0x5a5a, Relaxed);
        }
        sort_pairs(&keys, &lists);
        let mut previous = None;
        for (k, l) in keys.iter().zip(lists.iter()) {
            let key = k.load(Relaxed);
            assert_eq!(l.load(Relaxed), key as usize ^ 0x5a5a);
            assert!(previous < Some(key));
            previous = Some(key);
        }
        assert_eq!(previous, Some((36u64 << 32) | ((n as u64 - 1 - 36) / 37)));
        sort_pairs(&keys[..0], &lists[..0]);
        sort_pairs(&keys[..1], &lists[..1]);
    }

    /// Mock `PropagateCacheFlags` counting invocations and accumulating flags for determinism verification.
    static MOCK_PCF_CALLS: AtomicU64 = AtomicU64::new(0);
    /// Mock `PropagateCacheFlags` flags hash for bit-identical verification.
    static MOCK_PCF_HASH: AtomicU64 = AtomicU64::new(0);

    /// Mock `PropagateCacheFlags(component, bank, &flags)` callback.
    extern "C" fn mock_pcf(component: usize, bank: u32, flags_ptr: usize) {
        let flags = ld::<u32>(flags_ptr);
        MOCK_PCF_CALLS.fetch_add(1, Relaxed);
        MOCK_PCF_HASH.fetch_xor(
            (component as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ u64::from(flags) ^ u64::from(bank),
            Relaxed,
        );
    }

    /// Microbenchmark `Walk::build` on a realistic 5,000-component view tree (80% leaves + vtable pose guard).
    #[test]
    fn ws_b_bench_bank_writer_walk_5k() {
        extern crate std;
        use std::vec;
        use std::vec::Vec;
        use x4::os;

        // Fake vtables: 4 component classes (3 positional, 1 base) + 2 controller vtables (non-player).
        let mut comp_vts: Vec<[usize; 660]> = vec![[0usize; 660]; 4];
        let mut ctrl_vts: Vec<[usize; 40]> = vec![[0usize; 40]; 2];
        let mut ctrls: Vec<[usize; 4]> = vec![[0usize; 4]; 2];
        let pos_fn = 0x14074_61c0usize;
        let base_fn = 0x1403d_b640usize;
        let player34_fn = 0x140d9_8e50usize;
        for (i, vt) in comp_vts.iter_mut().enumerate() {
            vt[n::LOCAL_TRANSFORM_SLOT] = if i == 0 { base_fn } else { pos_fn };
        }
        ctrl_vts[0][n::CONTROLLER_SLOT34] = 0x14011_1111;
        ctrl_vts[1][n::CONTROLLER_SLOT34] = 0x14022_2222;
        ctrls[0][0] = ctrl_vts[0].as_ptr() as usize;
        ctrls[1][0] = ctrl_vts[1].as_ptr() as usize;

        // Build 500 subtrees x 10 children = 5,500 components (500 roots + 5,000 leaves).
        let n_roots = 500usize;
        let children_per_root = 10usize;
        let total_comps = n_roots * (1 + children_per_root);
        let comps: Vec<[u8; 0x220]> = vec![[0u8; 0x220]; total_comps];
        let mut child_vecs: Vec<[usize; 10]> = vec![[0usize; 10]; n_roots];

        let comp_base = comps.as_ptr() as usize;
        for r in 0..n_roots {
            let root_idx = r * (1 + children_per_root);
            let root_addr = comp_base + root_idx * 0x220;
            st::<usize>(root_addr, comp_vts[r & 3].as_ptr() as usize);
            st::<usize>(root_addr + n::MOVEMENT_CONTROLLER, ctrls[r & 1].as_ptr() as usize);
            st::<i32>(root_addr + n::SPECS_BELOW, 1);
            for c in 0..children_per_root {
                let cidx = root_idx + 1 + c;
                let caddr = comp_base + cidx * 0x220;
                st::<usize>(caddr, comp_vts[(r + c) & 3].as_ptr() as usize);
                st::<usize>(caddr + n::MOVEMENT_CONTROLLER, ctrls[(r + c) & 1].as_ptr() as usize);
                st::<u32>(caddr + n::PENDING_FLAGS, if (c & 1) == 0 { 0x3 } else { 0 });
                st::<i32>(caddr + n::SPECS_BELOW, 0);
                child_vecs[r][c] = caddr;
            }
            let v_begin = child_vecs[r].as_ptr() as usize;
            let v_end = v_begin + children_per_root * 8;
            st::<usize>(root_addr + n::VIEW_CHILDREN, v_begin);
            st::<usize>(root_addr + n::VIEW_CHILDREN + 8, v_end);
        }

        let cache_none: u32 = 0;
        let cache_all: u32 = 0xffff;
        let mut res = Resolved::EMPTY;
        res.propagate_cache_flags = mock_pcf as *const () as usize;
        res.cache_flags_none = &cache_none as *const u32 as usize;
        res.cache_flags_all = &cache_all as *const u32 as usize;
        res.component_local_transform = base_fn;
        res.positional_local_transform = pos_fn;
        res.player_controller_slot34 = player34_fn;

        // 4 truncated snap entries simulating realistic inherited specs that truncated above DEFER_DEPTH.
        let snap = [
            SnapEntry { flags: 1, class: n::CLASS_NEVER_TRUNCATES, trunc: true, due: false },
            SnapEntry { flags: 2, class: n::CLASS_NEVER_TRUNCATES, trunc: true, due: false },
            SnapEntry { flags: 4, class: n::CLASS_NEVER_TRUNCATES, trunc: true, due: false },
            SnapEntry { flags: 8, class: n::CLASS_NEVER_TRUNCATES, trunc: true, due: false },
        ];

        let mut walk = Walk::for_pass(0, 100.0, &res);
        walk.known.hooked = true;

        let freq = os::performance_frequency() as f64;
        let iters = 60usize;
        MOCK_PCF_CALLS.store(0, Relaxed);
        MOCK_PCF_HASH.store(0, Relaxed);
        // Warmup & capture deterministic reference count/hash.
        for r in 0..n_roots {
            let root_addr = comp_base + r * (1 + children_per_root) * 0x220;
            walk.run_job(root_addr, r as u32, 0, 0, snap.len(), 4, 4, |k| snap[k]);
        }
        let expected_calls = MOCK_PCF_CALLS.load(Relaxed);
        let expected_hash = MOCK_PCF_HASH.load(Relaxed);
        assert_eq!(expected_calls, (n_roots * (children_per_root / 2)) as u64);

        let t0 = os::performance_counter();
        for _ in 0..iters {
            MOCK_PCF_CALLS.store(0, Relaxed);
            MOCK_PCF_HASH.store(0, Relaxed);
            for r in 0..n_roots {
                let root_addr = comp_base + r * (1 + children_per_root) * 0x220;
                walk.run_job(root_addr, r as u32, 0, 0, snap.len(), 4, 4, |k| snap[k]);
            }
            assert_eq!(MOCK_PCF_CALLS.load(Relaxed), expected_calls);
            assert_eq!(MOCK_PCF_HASH.load(Relaxed), expected_hash);
        }
        let t1 = os::performance_counter();
        let ns = ((t1 - t0) as f64 * 1e9 / freq) / iters as f64;
        std::println!(
            "WS_B_BENCH bank_writer_walk_5k: {:.0}ns/pass ({:.1}ns/comp, calls={})",
            ns,
            ns / total_comps as f64,
            expected_calls,
        );
    }

    /// A component as `turns_a_part` reads it: class table, animations, model, the model's defaults.
    struct Turner {
        component: std::boxed::Box<[u64; 0x220 / 8]>,
        _behind:
            (std::boxed::Box<[usize; 660]>, std::boxed::Box<[usize; 4]>, std::boxed::Box<[usize; 0x270 / 8]>),
    }

    impl Turner {
        fn new(local: usize, part: usize) -> Self {
            let mut table = std::boxed::Box::new([0usize; 660]);
            table[n::LOCAL_TRANSFORM_SLOT] = local;
            let mut defaults = std::boxed::Box::new([0usize; 0x270 / 8]);
            defaults[n::DEFAULTS_ALIGNED_PART / 8] = part;
            let mut model = std::boxed::Box::new([0usize; 4]);
            model[n::MACRO_DEFAULTS / 8] = defaults.as_ptr() as usize;
            let mut component = std::boxed::Box::new([0u64; 0x220 / 8]);
            component[0] = table.as_ptr() as u64;
            component[n::MACRO / 8] = model.as_ptr() as u64;
            component[n::ANIMATIONS / 8] = 1;
            component[(n::VIEW_CACHE + n::VIEW_DIRTY) / 8] = u64::from(n::DIRTY_ATTACHED) << 32;
            Self { component, _behind: (table, model, defaults) }
        }

        fn at(&self) -> usize {
            self.component.as_ptr() as usize
        }
    }

    const POSITIONAL: usize = 0x1002;
    static INSIDE: AtomicU64 = AtomicU64::new(0);
    static MOST: AtomicU64 = AtomicU64::new(0);

    /// X4's call, 30 ms long: how many threads were in it at once.
    extern "C" fn slow_pcf(_: usize, _: u32, _: usize) {
        MOST.fetch_max(INSIDE.fetch_add(1, Relaxed) + 1, Relaxed);
        std::thread::sleep(core::time::Duration::from_millis(30));
        INSIDE.fetch_sub(1, Relaxed);
    }

    fn turner_walk(all: &u32) -> Walk {
        let mut res = Resolved::EMPTY;
        res.propagate_cache_flags = slow_pcf as *const () as usize;
        res.cache_flags_all = all as *const u32 as usize;
        res.positional_local_transform = POSITIONAL;
        let mut walk = Walk::for_pass(0, 1.0, &res);
        walk.known.hooked = true;
        walk
    }

    /// Four threads, each with its own walk, at one component: the most that were in X4's call at once, and the
    /// calls the walks counted as locked for a turning part.
    fn four_at_once(turner: &Turner) -> (u64, u64) {
        MOST.store(0, Relaxed);
        let (at, counted) = (turner.at(), AtomicU64::new(0));
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    let all = u32::MAX;
                    let mut walk = turner_walk(&all);
                    walk.call(at, n::DIRTY_ATTACHED, 1);
                    counted.fetch_add(walk.local_aligned, Relaxed);
                });
            }
        });
        (MOST.load(Relaxed), counted.load(Relaxed))
    }

    /// Two ships' engines on two threads shared X4's one store of a ship's flight numbers: a component that turns a
    /// part goes through X4's call alone, every other one as before.
    #[test]
    fn a_component_that_turns_a_part_goes_alone() {
        let all = u32::MAX;
        let mut walk = turner_walk(&all);
        let engine = Turner::new(POSITIONAL, 1);
        let plain = Turner::new(POSITIONAL, 0);
        let base = Turner::new(0x1001, 1);
        assert!(walk.turns_a_part(engine.at(), n::DIRTY_ATTACHED));
        assert!(!walk.turns_a_part(engine.at(), n::DIRTY_PARENT), "its parts were not asked for");
        assert!(!walk.turns_a_part(plain.at(), n::DIRTY_ATTACHED), "a model without such a part");
        assert!(!walk.turns_a_part(base.at(), n::DIRTY_ATTACHED), "no positional: X4 turns nothing");
        let still = Turner::new(POSITIONAL, 1);
        Address::new(still.at() + n::VIEW_CACHE + n::VIEW_DIRTY).store_plain::<u32>(0);
        assert!(!walk.turns_a_part(still.at(), u32::MAX), "nothing dirty");
        let stiff = Turner::new(POSITIONAL, 1);
        Address::new(stiff.at() + n::ANIMATIONS).store_plain::<usize>(0);
        assert!(!walk.turns_a_part(stiff.at(), u32::MAX), "no animations");
        let bare = Turner::new(POSITIONAL, 1);
        Address::new(bare.at() + n::MACRO).store_plain::<usize>(0);
        assert!(!walk.turns_a_part(bare.at(), u32::MAX), "no model");

        let (most, counted) = four_at_once(&plain);
        assert!(most > 1, "without the lock the threads are in X4's call together: {most}");
        assert_eq!(counted, 0);
        assert_eq!(four_at_once(&engine), (1, 4));
    }

    /// Prove cached `Walk::needs_pose_guard` matches reference `guard_of` bit-for-bit across hooked and unhooked
    /// modes, base/positional/custom vtables, and safe/player/unknown controllers.
    #[test]
    fn needs_pose_guard_matches_reference_guard_of() {
        extern crate std;
        use std::vec;

        let base_fn = 0x1001usize;
        let pos_fn = 0x1002usize;
        let custom_fn = 0x1003usize;
        let safe0_fn = 0x2001usize;
        let safe1_fn = 0x2002usize;
        let risky_fn = 0x2003usize;
        let player34_fn = 0x3001usize;
        let other34_fn = 0x3002usize;

        let mut vtables = vec![[0usize; 660]; 6];
        vtables[0][n::LOCAL_TRANSFORM_SLOT] = base_fn;
        vtables[1][n::LOCAL_TRANSFORM_SLOT] = pos_fn;
        vtables[2][n::LOCAL_TRANSFORM_SLOT] = custom_fn;
        vtables[3][n::LOCAL_TRANSFORM_SLOT] = base_fn;
        vtables[4][n::LOCAL_TRANSFORM_SLOT] = pos_fn;
        vtables[5][n::LOCAL_TRANSFORM_SLOT] = custom_fn;

        let mut ctrl_vts = vec![[0usize; 40]; 4];
        ctrl_vts[0][n::CONTROLLER_TRANSFORM_SLOT] = safe0_fn;
        ctrl_vts[0][n::CONTROLLER_SLOT34] = other34_fn;
        ctrl_vts[1][n::CONTROLLER_TRANSFORM_SLOT] = safe1_fn;
        ctrl_vts[1][n::CONTROLLER_SLOT34] = player34_fn;
        ctrl_vts[2][n::CONTROLLER_TRANSFORM_SLOT] = risky_fn;
        ctrl_vts[2][n::CONTROLLER_SLOT34] = other34_fn;
        ctrl_vts[3][n::CONTROLLER_TRANSFORM_SLOT] = risky_fn;
        ctrl_vts[3][n::CONTROLLER_SLOT34] = player34_fn;

        let mut ctrls = vec![[0usize; 4]; 4];
        for (i, c) in ctrls.iter_mut().enumerate() {
            c[0] = ctrl_vts[i].as_ptr() as usize;
        }

        let mut comps = vec![[0u8; 0x220]; 24];
        for (i, comp) in comps.iter_mut().enumerate() {
            let base = comp.as_ptr() as usize;
            let vt = vtables[i % vtables.len()].as_ptr() as usize;
            let ctrl = if i % 5 == 0 { 0usize } else { ctrls[i % ctrls.len()].as_ptr() as usize };
            Address::new(base).store_plain::<usize>(vt);
            Address::new(base + n::MOVEMENT_CONTROLLER).store_plain::<usize>(ctrl);
        }

        let cache_none: u32 = 0;
        let cache_all: u32 = 0xffff;
        let mut res = Resolved::EMPTY;
        res.cache_flags_none = &cache_none as *const u32 as usize;
        res.cache_flags_all = &cache_all as *const u32 as usize;
        res.component_local_transform = base_fn;
        res.positional_local_transform = pos_fn;
        res.pose_safe_controllers = [safe0_fn, safe1_fn];
        res.player_controller_slot34 = player34_fn;

        for hooked in [false, true] {
            let mut walk = Walk::for_pass(0, 1.0, &res);
            walk.known.hooked = hooked;
            // Run twice so both cold misses and warm L1 cache hits are checked.
            for pass in 0..2 {
                for (i, comp) in comps.iter().enumerate() {
                    let addr = comp.as_ptr() as usize;
                    assert_eq!(
                        walk.needs_pose_guard(addr),
                        guard_of(addr, &walk.known),
                        "mismatch hooked={hooked} pass={pass} comp={i}",
                    );
                }
            }
        }
    }
}
