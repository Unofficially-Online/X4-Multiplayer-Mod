//! The gate boundary: classify the frame's creations, retire the gone, resolve parents first and give IDs (C's
//! world_created/resolve.h).
use core::sync::atomic::AtomicUsize;

use x4::sync::SrwLock;
use x4::{Address, AtomicI32, Cell, Ordering, gate, image, mem};

use super::c_api::{self, Finder};
use super::ids_compute::{fold, key_at, make_id};
use super::live_find::{
    find_id, find_runtime, find_runtime_position, is_by_place, live_add, live_remove, map_slot, tick_of,
};
use super::reads_guard::{connection_of, macro_of, read_address, read_u64};
use super::state::STATE;
use super::types::{
    CLASS_CACHE, COMPONENT_CLASS, Candidate, ClassEntry, KIND_COMPONENT, KIND_EXCLUDED, KIND_OTHER, LOG,
    MACRO_NAME, MapSlot, ORPHAN, PENDING, ROW_ASSIGN, ROW_FOREIGN, ROW_RETIRE, RowRecord, SALTS, SWEEP_BATCH,
    THREAD_MAIN, THREAD_MOVEWORKER, TICK_LIMIT,
};
use crate::determinism::creation::named_numbers;

/// A failure: the stage named, counted; the gate stops (C's created_fail, answering 0).
pub fn fail(stage: x4::CText) -> bool {
    STATE.stage.set(stage);
    c_api::failures_bump();
    false
}

/// The kind of a vtable's objects, cached (C's created_classify).
pub fn classify(vtable: usize) -> u32 {
    let mut slot = super::ids_compute::home(vtable as u64, CLASS_CACHE);
    for _ in 0..CLASS_CACHE {
        let entry = STATE.classes.at(slot);
        if entry.vtable == vtable {
            return entry.kind;
        }
        if entry.vtable == 0 {
            break;
        }
        slot = (slot + 1) & (CLASS_CACHE - 1);
    }
    let mut kind = KIND_OTHER;
    if let Some(words) = c_api::class_words(vtable).filter(|words| c_api::class_has(words, COMPONENT_CLASS)) {
        kind = KIND_COMPONENT;
        for class in c_api::excluded_classes() {
            if c_api::class_has(&words, class) {
                kind = KIND_EXCLUDED;
                break;
            }
        }
    }
    if STATE.classes.at(slot).vtable == 0 {
        STATE.classes.set_at(slot, ClassEntry { vtable, kind, pad: [0; 4] });
    }
    kind
}

/// The vtable's RVA as the type of its objects; u32::MAX outside the image (C's CREATED_TYPE_OF).
pub fn type_of(vtable: usize) -> u32 {
    let rva = image::rva900_of(Address::new(vtable));
    if vtable >= image::address(0).value() && rva < x4::data::image::rva::END as usize {
        rva as u32
    } else {
        u32::MAX
    }
}

/// The object `runtime` names, when it is present and still carries that ID (C's created_present).
pub fn present(finder: &Finder, runtime: u64) -> (bool, Address) {
    let object = finder.find(runtime);
    let ok = !object.is_null() && read_u64(object.offset(8)) == Some(runtime);
    (ok, object)
}

/// Append a row to the ring when rows are armed (C's created_row).
#[allow(clippy::too_many_arguments)]
pub fn row(
    kind: u32,
    tick: u32,
    id: u64,
    parent: u64,
    r#type: u32,
    ordinal: u32,
    thread: u32,
    object: Address,
) {
    let Some(ring) = STATE.ring.get() else {
        return;
    };
    if STATE.rows_armed.load(Ordering::SeqCst) == 0 {
        return;
    }
    let index = STATE.row_cursor.load(Ordering::SeqCst);
    let number = if kind == ROW_ASSIGN && !object.is_null() { read_u64(object.offset(8)) } else { None };
    let number = number.unwrap_or(0);
    let mut record = RowRecord {
        id,
        parent,
        number,
        kind,
        tick,
        r#type,
        ordinal,
        thread,
        r#macro: [0; MACRO_NAME],
        pad: [0; 4],
    };
    let mut ignored = 0;
    if !object.is_null() && macro_of(object, &mut record.r#macro, &mut ignored) < 0 {
        record.r#macro[..2].copy_from_slice(b"?\0");
    }
    ring.set_at((index as u64 % LOG as u64) as usize, record);
    STATE.row_cursor.store(index + 1, Ordering::SeqCst);
}

/// The row of the live `object`, which got the ID `id` in this step (`live_find::name`) and lies in what has the ID `parent`.
pub(crate) fn says(object: Address, id: u64, parent: u64) {
    let kind = read_address(object).map_or(u32::MAX, |vtable| type_of(vtable.value()));
    row(ROW_ASSIGN, gate::tick() as u32, id, parent, kind, 0, THREAD_MOVEWORKER, object);
}

/// Capacity of each bank in the per-frame removed runtime-ID queue.
const REMOVED_CAP: usize = 8192;
/// Maximum distinct live creations retired per frame before falling back to a full sweep.
const REMOVED_DEAD_MAX: usize = 64;

/// Double-buffered queue of runtime IDs removed from X4's UniverseIDMap since the last gate boundary.
struct RemovedQueue {
    /// Guards appends from any thread and O(1) bank swaps at the gate boundary.
    lock: SrwLock,
    /// 1 while live frame recording is active and removals are tracked.
    armed: AtomicI32,
    /// 1 when the next live boundary must run a full sweep (after seal, external live_add, or fallback).
    full_sweep: AtomicI32,
    /// Bank index (0 or 1) currently accepting removals.
    active: Cell<usize>,
    /// Entries stored in `banks[active]`.
    count: Cell<u32>,
    /// True when `banks[active]` ran out of room before the boundary drained it.
    overflow: Cell<bool>,
    /// The two fixed-size banks (swapped under `lock`, drained lock-free on the main thread).
    banks: [Cell<[u64; REMOVED_CAP]>; 2],
}

/// The one per-frame removal queue fed by `runtime_ids::remove_apply`.
static REMOVED: RemovedQueue = RemovedQueue {
    lock: SrwLock::new(),
    armed: AtomicI32::new(0),
    full_sweep: AtomicI32::new(1),
    active: Cell::new(0),
    count: Cell::new(0),
    overflow: Cell::new(false),
    banks: [Cell::new([0; REMOVED_CAP]), Cell::new([0; REMOVED_CAP])],
};

/// Note a runtime ID removed from X4's UniverseIDMap so the next boundary retires it in O(1).
#[inline]
pub fn note_remove(runtime: u64) {
    if REMOVED.armed.load(Ordering::Acquire) == 0 || runtime == 0 {
        return;
    }
    REMOVED.lock.with_exclusive(|| {
        if REMOVED.armed.load(Ordering::Relaxed) == 0 {
            return;
        }
        let count = REMOVED.count.get() as usize;
        if count < REMOVED_CAP {
            REMOVED.banks[REMOVED.active.get()].set_at(count, runtime);
            REMOVED.count.set(count as u32 + 1);
        } else {
            REMOVED.overflow.set(true);
        }
    });
}

/// Clear and arm removal tracking at session begin; the first boundary still runs one full sweep.
pub fn removed_arm() {
    REMOVED.lock.with_exclusive(|| {
        REMOVED.count.set(0);
        REMOVED.overflow.set(false);
        REMOVED.full_sweep.store(1, Ordering::SeqCst);
        REMOVED.armed.store(1, Ordering::SeqCst);
    });
}

/// Stop tracking removals when a session ends.
pub fn removed_disarm() {
    REMOVED.armed.store(0, Ordering::SeqCst);
}

/// Force the next live boundary to run one full sweep (e.g. after hot-join `created_live_add`).
pub fn request_full_sweep() {
    REMOVED.full_sweep.store(1, Ordering::SeqCst);
}

/// Swap the active removal bank under `REMOVED.lock` and return `(bank, count, overflow)`.
fn drain_removed() -> (usize, usize, bool) {
    REMOVED.lock.with_exclusive(|| {
        let bank = REMOVED.active.get();
        let count = REMOVED.count.get() as usize;
        let overflow = REMOVED.overflow.get();
        REMOVED.active.set(1 - bank);
        REMOVED.count.set(0);
        REMOVED.overflow.set(false);
        (bank, count, overflow)
    })
}

/// Retire the live entry at `position`: fold digest, log row, bump counter and swap-remove.
fn retire_at(tick: u64, position: u32) {
    let live = STATE.live.get().expect("created_live");
    let created = live.at(position as usize).created;
    fold(tick, created, 2);
    row(ROW_RETIRE, tick as u32, created, 0, 0, 0, 0, Address::new(0));
    STATE.retired.set(STATE.retired.get() + 1);
    live_remove(position);
}

/// Retire the live identities whose objects are gone; looked up a batch at a time, judged in table order.
fn sweep(tick: u64, finder: &Finder) {
    let mut live_count = STATE.live_count.get();
    if live_count == 0 {
        return;
    }
    let live = STATE.live.get().expect("created_live");
    let mut i = 0u32;
    while i < live_count {
        let n = ((live_count - i) as usize).min(SWEEP_BATCH);
        let mut objects = [Address::new(0); SWEEP_BATCH];
        let mut runtimes = [0u64; SWEEP_BATCH];
        for (j, (runtime_slot, object)) in runtimes.iter_mut().zip(objects.iter_mut()).enumerate().take(n) {
            let runtime = live.at(i as usize + j).runtime;
            *runtime_slot = runtime;
            *object = finder.find(runtime);
            if !object.is_null() {
                mem::prefetch(object.offset(8));
            }
        }
        let mut k = 0;
        while k < n {
            if objects[k].is_null() || read_u64(objects[k].offset(8)) != Some(runtimes[k]) {
                break;
            }
            k += 1;
        }
        i += k as u32;
        if k == n {
            continue;
        }
        retire_at(tick, i);
        live_count -= 1;
    }
}

/// Retire the `dead` live runtime IDs in the exact same order as `sweep` (minimum current index first).
fn retire_in_sweep_order(tick: u64, dead: &mut [u64], mut count: usize) {
    while count > 0 {
        let mut best_idx = 0usize;
        let mut best_pos = u32::MAX;
        for (j, &runtime) in dead[..count].iter().enumerate() {
            if let Some(pos) = find_runtime_position(runtime)
                && pos < best_pos
            {
                best_pos = pos;
                best_idx = j;
            }
        }
        if best_pos == u32::MAX {
            break;
        }
        retire_at(tick, best_pos);
        count -= 1;
        dead[best_idx] = dead[count];
    }
}

/// Event-driven O(1) sweep using runtime IDs recorded by `runtime_ids::remove_apply`, bit-identical to `sweep`.
fn sweep_removed(tick: u64, finder: &Finder, bank: usize, removed_count: usize) {
    if removed_count == 0 || STATE.live_count.get() == 0 {
        return;
    }
    let ids = &REMOVED.banks[bank];
    let mut dead = [0u64; REMOVED_DEAD_MAX];
    let mut dead_n = 0usize;
    for k in 0..removed_count {
        let runtime = ids.at(k);
        if find_runtime_position(runtime).is_none() || dead[..dead_n].contains(&runtime) {
            continue;
        }
        if present(finder, runtime).0 {
            continue;
        }
        if dead_n == REMOVED_DEAD_MAX {
            sweep(tick, finder);
            return;
        }
        dead[dead_n] = runtime;
        dead_n += 1;
    }
    if dead_n == 1
        && let Some(pos) = find_runtime_position(dead[0])
    {
        retire_at(tick, pos);
    } else if dead_n > 1 {
        retire_in_sweep_order(tick, &mut dead, dead_n);
    }
}

/// The parent's ID of a candidate: Some when resolved, None while the parent waits in this frame (C's
/// created_parent). In a sector with an owner the sector names it, not the zone it lies in; and the ship somebody left in it,
/// where that is known (`bailed`), or a mission's script let it fall out of (`let_fall`).
fn parent_of(c: &Candidate) -> Option<u64> {
    if c.parent_runtime == 0 {
        return Some(without_place(c, 0));
    }
    if let Some(ship) = crate::perf::sector_owner::bailed::left(c.runtime) {
        return Some(ship);
    }
    if let Some(ship) = crate::perf::sector_owner::let_fall::named_by(c.object, c.runtime) {
        return Some(ship);
    }
    if let Some(sector) = crate::perf::sector_owner::local::named_by(c.object, c.runtime) {
        return Some(sector);
    }
    if c.parent_runtime != u64::MAX {
        let mut id = c_api::world_identity_lookup(c.parent_runtime);
        if id == 0 {
            id = find_runtime(c.parent_runtime);
        }
        if id != 0 {
            return Some(id);
        }
        let parents = STATE.parents.get().expect("created_parents");
        let slot: MapSlot = parents.at(map_slot(parents, c.parent_runtime));
        let candidates = STATE.candidates.get().expect("created_candidates");
        if slot.stamp == STATE.stamp.get() && candidates.at(slot.value as usize).assigned == 0 {
            return None;
        }
    }
    STATE.orphans.set(STATE.orphans.get() + 1);
    Some(without_place(c, ORPHAN))
}

/// Rows of names without a place in which this PC's own things of this frame would have stood (`without_place`): the first
/// `OWN_COUNT`. One more is not noted, which only a counter misses.
static OWN_ROWS: [Cell<u64>; 64] = [const { Cell::new(0) }; 64];
/// See `OWN_ROWS`.
static OWN_COUNT: AtomicUsize = AtomicUsize::new(0);

/// What stands for the parent of `c`, which has none or one without an ID: `plain`, but for what this PC alone made
/// (`local::named_apart`).
fn without_place(c: &Candidate, plain: u64) -> u64 {
    let row = key_at(plain, c.r#type, c.r#macro, c.slot);
    let count = OWN_COUNT.load(Ordering::Relaxed);
    if let Some(apart) = crate::perf::sector_owner::local::named_apart(c.object, c.runtime) {
        if let Some(free) = OWN_ROWS.get(count) {
            free.set(row);
            OWN_COUNT.store(count + 1, Ordering::Relaxed);
        }
        return apart;
    }
    if OWN_ROWS[..count].iter().any(|own| own.get() == row) {
        crate::perf::sector_owner::local::spares();
    }
    plain
}

/// IDs of other PCs that one frame can take over.
const ADOPTS: usize = 256;
/// Those this frame has taken over (`live_find::adopt`): the first `ADOPTED_COUNT`.
static ADOPTED: [Cell<u64>; ADOPTS] = [const { Cell::new(0) }; ADOPTS];
/// See `ADOPTED`.
static ADOPTED_COUNT: AtomicUsize = AtomicUsize::new(0);

/// This frame takes over the ID `id`. False: no room.
pub(super) fn adopts(id: u64) -> bool {
    let count = ADOPTED_COUNT.load(Ordering::SeqCst);
    let Some(free) = ADOPTED.get(count) else {
        return false;
    };
    free.set(id);
    ADOPTED_COUNT.store(count + 1, Ordering::SeqCst);
    true
}

/// The step in the ID of `c`, which hangs on what has the ID `parent`: this one, `tick`. But when that ID is another PC's,
/// or that hangs in this frame on something with such an ID, it is the one in `parent`: there all of it was made in one
/// step. Without an ID taken over it is always `tick`. What hangs on something named by its place is named so, too, whenever it
/// is made.
fn step_for(tick: u64, c: &Candidate, parent: u64) -> u64 {
    if is_by_place(parent) {
        return tick_of(parent);
    }
    let count = ADOPTED_COUNT.load(Ordering::SeqCst);
    if count == 0 {
        return tick;
    }
    let parents = STATE.parents.get().expect("created_parents");
    let slot: MapSlot = parents.at(map_slot(parents, c.parent_runtime));
    let candidates = STATE.candidates.get().expect("created_candidates");
    let is_new = || slot.stamp == STATE.stamp.get() && candidates.at(slot.value as usize).created == parent;
    if ADOPTED[..count].iter().any(|own| own.get() == parent) || is_new() { tick_of(parent) } else { tick }
}

/// Give candidate `position` its ID under `parent`: the key's next ordinal, the first free salt (C's created_give).
fn give(tick: u64, position: usize, parent: u64) -> bool {
    let candidates = STATE.candidates.get().expect("created_candidates");
    let mut c = candidates.at(position);
    let the_key = key_at(parent, c.r#type, c.r#macro, c.slot);
    let ordinals = STATE.ordinals.get().expect("created_ordinals");
    let at = map_slot(ordinals, the_key);
    let mut slot = ordinals.at(at);
    if slot.stamp != STATE.stamp.get() {
        slot = MapSlot { key: the_key, value: 0, stamp: STATE.stamp.get() };
    }
    let ordinal = slot.value;
    slot.value += 1;
    ordinals.set_at(at, slot);
    let step = step_for(tick, &c, parent);
    for salt in 0..SALTS {
        let id = make_id(step, the_key, ordinal, salt);
        if find_id(id) != 0 {
            STATE.rehash.set(STATE.rehash.get() + 1);
            continue;
        }
        if !live_add(c.runtime, id, step as u32) {
            return fail(x4::CText::of(c"live_full"));
        }
        named_numbers::named(id, c.runtime);
        c.created = id;
        c.assigned = 1;
        candidates.set_at(position, c);
        STATE.assigned.set(STATE.assigned.get() + 1);
        STATE.last_assigned.set(STATE.last_assigned.get() + 1);
        fold(tick, id, parent ^ (u64::from(c.r#type) << 32) ^ u64::from(ordinal));
        crate::perf::sector_owner::local::has_name(c.runtime, id);
        row(
            ROW_ASSIGN,
            tick as u32,
            id,
            parent,
            c.r#type,
            ordinal,
            THREAD_MOVEWORKER,
            Address::new(c.object),
        );
        return true;
    }
    fail(x4::CText::of(c"collision"))
}

/// Judge one note: Some(the candidate) for a MoveWorker's new Component, None after counting why not.
fn candidate_of(tick: u64, runtime: u64, thread: u32, finder: &Finder) -> Option<Candidate> {
    let (ok, object) = present(finder, runtime);
    let vtable = if ok { read_address(object) } else { None };
    let Some(vtable) = vtable else {
        STATE.transient.set(STATE.transient.get() + 1);
        return None;
    };
    let vtable = vtable.value();
    let kind = classify(vtable);
    if kind == KIND_OTHER {
        STATE.other.set(STATE.other.get() + 1);
        return None;
    }
    if kind == KIND_EXCLUDED {
        STATE.excluded.set(STATE.excluded.get() + 1);
        return None;
    }
    if c_api::world_identity_lookup(runtime) != 0 {
        STATE.imported.set(STATE.imported.get() + 1);
        return None;
    }
    if find_runtime(runtime) != 0 {
        STATE.duplicate.set(STATE.duplicate.get() + 1);
        return None;
    }
    let r#type = type_of(vtable);
    if thread != THREAD_MOVEWORKER {
        if thread == THREAD_MAIN {
            STATE.foreign_main.set(STATE.foreign_main.get() + 1);
        } else {
            STATE.foreign_other.set(STATE.foreign_other.get() + 1);
        }
        row(ROW_FOREIGN, tick as u32, 0, 0, r#type, 0, thread, object);
        return None;
    }
    let mut c = Candidate {
        runtime,
        parent_runtime: 0,
        created: 0,
        r#macro: 0,
        slot: connection_of(object),
        object: object.value(),
        r#type,
        assigned: 0,
    };
    if c.slot != 0 {
        STATE.connected.set(STATE.connected.get() + 1);
    }
    let mut name = [0u8; MACRO_NAME];
    if macro_of(object, &mut name, &mut c.r#macro) < 0 {
        STATE.macro_unknown.set(STATE.macro_unknown.get() + 1);
    }
    match read_address(object.offset(x4::data::component::PARENT.offset)) {
        None => c.parent_runtime = u64::MAX,
        Some(parent) if !parent.is_null() => {
            c.parent_runtime = read_u64(parent.offset(8)).filter(|id| *id != 0).unwrap_or(u64::MAX);
        }
        Some(_) => {}
    }
    // Whether it is in its ship's bay or still in the store below goes by who sees the ship, and so by the PC.
    if let Some(ship) = crate::perf::sector_owner::laid_out::launched_from(c.object, runtime) {
        (c.parent_runtime, c.slot) = (ship, 0);
    }
    Some(c)
}

/// Resolve a batch of notes: candidates in note order, then IDs parents first, then the orphans of parent cycles;
/// false on a failure (C's created_resolve).
pub fn resolve(tick: u64, count: usize, note: impl Fn(usize) -> (u64, u32), finder: &Finder) -> bool {
    STATE.last_assigned.set(0);
    OWN_COUNT.store(0, Ordering::Relaxed);
    if count == 0 {
        return true;
    }
    let mut stamp = STATE.stamp.get().wrapping_add(1);
    if stamp == 0 {
        let empty = MapSlot { key: 0, value: 0, stamp: 0 };
        STATE.parents.get().expect("created_parents").with_mut(|map| map.fill(empty));
        STATE.ordinals.get().expect("created_ordinals").with_mut(|map| map.fill(empty));
        stamp = 1;
    }
    STATE.stamp.set(stamp);
    let candidates = STATE.candidates.get().expect("created_candidates");
    let parents = STATE.parents.get().expect("created_parents");
    let mut n = 0usize;
    for i in 0..count {
        let (runtime, thread) = note(i);
        let Some(c) = candidate_of(tick, runtime, thread, finder) else {
            continue;
        };
        if n == PENDING {
            return fail(x4::CText::of(c"kept_full"));
        }
        candidates.set_at(n, c);
        let at = map_slot(parents, runtime);
        if parents.at(at).stamp == stamp {
            STATE.duplicate.set(STATE.duplicate.get() + 1);
            continue;
        }
        parents.set_at(at, MapSlot { key: runtime, value: n as u32, stamp });
        n += 1;
    }
    if n == 0 {
        return true;
    }
    // Parents first, then creation order: every ordinal depends on the MoveWorker's order and the parent links only.
    let mut remaining = n;
    let mut first = 0usize;
    let mut progress = true;
    while progress && remaining != 0 {
        progress = false;
        let mut next_first = n;
        for i in first..n {
            let c = candidates.at(i);
            if c.assigned != 0 {
                continue;
            }
            let Some(parent) = parent_of(&c) else {
                if next_first == n {
                    next_first = i;
                }
                continue;
            };
            if !give(tick, i, parent) {
                return false;
            }
            remaining -= 1;
            progress = true;
        }
        first = next_first;
    }
    if remaining != 0 {
        for i in first..n {
            if candidates.at(i).assigned == 0 {
                // A parent cycle: not a tree.
                STATE.orphans.set(STATE.orphans.get() + 1);
                if !give(tick, i, ORPHAN) {
                    return false;
                }
            }
        }
    }
    true
}

/// Whether X4's UniverseIDMap::Remove hook is active on the real map so event-driven sweeping is complete.
fn remove_tracking_active() -> bool {
    let rid = &crate::determinism::creation::runtime_ids::STATE;
    rid.installed.get() != 0 && rid.remove_native.get().is_none()
}

/// Core gate boundary: take pending notes, run `run_sweep`, resolve new notes, and bump generation on changes.
fn frame_core(tick: u64, finder: Option<&Finder>, event_driven: bool) -> bool {
    if STATE.recording.load(Ordering::SeqCst) == 0 {
        return true;
    }
    if c_api::failures_now() != 0 {
        return false;
    }
    if tick > TICK_LIMIT {
        return fail(x4::CText::of(c"tick_range"));
    }
    let Some(finder) = finder else {
        return fail(x4::CText::of(c"map"));
    };
    let (batch, count) = STATE.pending_lock.with_exclusive(|| {
        let count = STATE.pending_count.get();
        if count == 0 {
            return (None, 0);
        }
        let batch = STATE.pending.get();
        STATE.pending.set(STATE.batch.get());
        STATE.batch.set(batch);
        let room = STATE.pending_room.get();
        STATE.pending_room.set(STATE.batch_room.get());
        STATE.batch_room.set(room);
        STATE.pending_count.set(0);
        (batch, count)
    });
    if count > STATE.most.get() {
        STATE.most.set(count);
        STATE.most_tick.set(tick);
    }
    if STATE.pending_overflow.load(Ordering::SeqCst) != 0 {
        return fail(x4::CText::of(c"pending_overflow"));
    }
    let (removed_bank, removed_count, need_full_sweep) = if event_driven {
        let (bank, rcount, overflow) = drain_removed();
        let tracked = remove_tracking_active() && REMOVED.armed.load(Ordering::Acquire) != 0;
        let requested = REMOVED.full_sweep.swap(0, Ordering::SeqCst) != 0;
        if !tracked {
            REMOVED.full_sweep.store(1, Ordering::SeqCst);
        }
        (bank, rcount, !tracked || overflow || requested)
    } else {
        (0, 0, true)
    };
    let live_empty = STATE.live_count.get() == 0;
    let skip_sweep = live_empty || (!need_full_sweep && removed_count == 0);
    let ok = if count == 0 && skip_sweep {
        STATE.last_assigned.set(0);
        true
    } else {
        let rows = batch.as_ref().map(|batch| batch.rows(count as usize));
        assert!(rows.is_some() || count == 0, "created_batch");
        let note = |i: usize| rows.map_or((0, 0), |rows| (rows[i].runtime.get(), rows[i].thread.get()));
        STATE.lock.with_exclusive(|| {
            let changes = STATE.assigned.get() + STATE.retired.get();
            if !skip_sweep {
                if need_full_sweep {
                    sweep(tick, finder);
                } else {
                    sweep_removed(tick, finder, removed_bank, removed_count);
                }
            }
            let ok = if count == 0 {
                STATE.last_assigned.set(0);
                true
            } else {
                resolve(tick, count as usize, note, finder)
            };
            ADOPTED_COUNT.store(0, Ordering::SeqCst);
            // Consumers that cache lookups (world_identity_generation) revalidate.
            if STATE.assigned.get() + STATE.retired.get() != changes {
                c_api::generation_bump();
            }
            ok
        })
    };
    // It asks for the new objects' keys, which takes the lock: not before it is free.
    if ok && let Some(made) = STATE.candidates.get() {
        let made = (0..STATE.last_assigned.get() as usize).map(|i| made.at(i).runtime);
        crate::perf::sector_owner::told::made(made);
    }
    STATE.frames.set(STATE.frames.get() + 1);
    STATE.last_tick.set(tick);
    if ok {
        STATE.stage.set(x4::CText::of(c"frame"));
    }
    ok
}

/// The gate boundary with a caller-supplied finder (C's created_frame_with; always runs full sweep for tests).
pub fn frame_with(tick: u64, finder: Option<&Finder>) -> bool {
    frame_core(tick, finder, false)
}

/// The gate boundary on X4's live UniverseIDMap (C's created_frame; uses O(1) event-driven sweep when tracked).
pub fn frame_live(tick: u64, finder: Option<&Finder>) -> bool {
    frame_core(tick, finder, true)
}

#[cfg(test)]
mod tests {
    /// Simulate full linear `sweep` swap-removal order on `live` given the `dead` runtime IDs.
    fn simulate_full_sweep(live: &mut [u64], dead: &[u64]) -> ([u64; 16], usize, usize) {
        let mut count = live.len();
        let mut retired = [0u64; 16];
        let mut retired_n = 0usize;
        let mut i = 0usize;
        while i < count {
            if dead.contains(&live[i]) {
                retired[retired_n] = live[i];
                retired_n += 1;
                count -= 1;
                live[i] = live[count];
            } else {
                i += 1;
            }
        }
        (retired, retired_n, count)
    }

    /// Simulate event-driven minimum-current-index retirement order on `live` given `dead` in arbitrary order.
    fn simulate_min_index_sweep(live: &mut [u64], dead_in: &[u64]) -> ([u64; 16], usize, usize) {
        let mut count = live.len();
        let mut dead = [0u64; 16];
        let mut dead_n = 0usize;
        for &rt in dead_in {
            if live[..count].contains(&rt) && !dead[..dead_n].contains(&rt) {
                dead[dead_n] = rt;
                dead_n += 1;
            }
        }
        let mut retired = [0u64; 16];
        let mut retired_n = 0usize;
        while dead_n > 0 {
            let mut best_idx = 0usize;
            let mut best_pos = usize::MAX;
            for (j, &rt) in dead[..dead_n].iter().enumerate() {
                if let Some(pos) = live[..count].iter().position(|&x| x == rt)
                    && pos < best_pos
                {
                    best_pos = pos;
                    best_idx = j;
                }
            }
            retired[retired_n] = live[best_pos];
            retired_n += 1;
            count -= 1;
            live[best_pos] = live[count];
            dead_n -= 1;
            dead[best_idx] = dead[dead_n];
        }
        (retired, retired_n, count)
    }

    /// Verify minimum-current-index retirement matches full swap-remove sweep identically, including tail collisions.
    #[test]
    fn event_driven_retirement_matches_full_sweep_order() {
        let cases: &[(&[u64], &[u64])] = &[
            (&[10, 20, 30, 40, 50], &[50, 20]),
            (&[10, 20, 30, 40, 50, 60], &[60, 40, 20, 60]),
            (&[1, 2, 3, 4, 5, 6, 7], &[7, 6, 1, 2, 5, 999]),
            (&[1, 2, 3, 4], &[1, 2, 3, 4]),
            (&[1, 2, 3, 4], &[]),
        ];
        for &(initial, dead) in cases {
            let mut a = [0u64; 16];
            let mut b = [0u64; 16];
            let n = initial.len();
            a[..n].copy_from_slice(initial);
            b[..n].copy_from_slice(initial);
            let (ra, rna, la) = simulate_full_sweep(&mut a[..n], dead);
            let (rb, rnb, lb) = simulate_min_index_sweep(&mut b[..n], dead);
            assert_eq!((rna, la), (rnb, lb));
            assert_eq!(&ra[..rna], &rb[..rnb]);
            assert_eq!(&a[..la], &b[..lb]);
        }
    }
}
