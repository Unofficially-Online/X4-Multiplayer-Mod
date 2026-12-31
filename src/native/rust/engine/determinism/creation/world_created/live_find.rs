//! The live table: a dense array plus two linear-probe indexes (by runtime ID, by created ID), at most half full;
//! the portable lookups and the per-frame maps (C's world_created/ids.h, "The live table").
use x4::Ordering;

use super::ids_compute::home;
use super::state::{Index, Map, STATE};
use super::types::{
    BATCH_MAP, CREATED_BIT, HASH_MASK, INDEX, Live, MAP_SCRAMBLE, MapSlot, PLACE_TICK, TICK_LIMIT, TICK_SHIFT,
};

/// Which key an index holds.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum By {
    /// The runtime ID (C's by_id 0).
    Runtime,
    /// The created ID (C's by_id 1).
    Id,
}

impl By {
    /// C's `by_id` argument.
    pub fn from_c(by_id: i32) -> By {
        if by_id != 0 { By::Id } else { By::Runtime }
    }

    /// The index this key lives in.
    pub fn index(self) -> Index {
        match self {
            By::Runtime => STATE.by_runtime.get(),
            By::Id => STATE.by_id.get(),
        }
        .expect("created index")
    }
}

/// The live table (C dereferences it).
fn live() -> x4::OwnTable<Live, { super::types::LIVE }> {
    STATE.live.get().expect("created_live")
}

/// The key of a live entry for index `by`.
#[inline]
fn entry_key(entry: Live, by: By) -> u64 {
    match by {
        By::Runtime => entry.runtime,
        By::Id => entry.created,
    }
}

/// The slot of `key` in `index`: where it is, or the empty slot that ends its probe (C's created_index_slot).
pub fn index_slot(index: Index, by: By, key: u64) -> u32 {
    let mut slot = home(key, INDEX);
    let mut pos = index.at(slot);
    if pos == 0 {
        return slot as u32;
    }
    let live = live();
    loop {
        if entry_key(live.at(pos as usize - 1), by) == key {
            return slot as u32;
        }
        slot = (slot + 1) & (INDEX - 1);
        pos = index.at(slot);
        if pos == 0 {
            return slot as u32;
        }
    }
}

/// Probe `index` once and return the matching live entry directly when present.
#[inline]
fn find_entry(index: Index, by: By, key: u64) -> Option<Live> {
    let mut slot = home(key, INDEX);
    let mut pos = index.at(slot);
    if pos == 0 {
        return None;
    }
    let live = live();
    loop {
        let entry = live.at(pos as usize - 1);
        if entry_key(entry, by) == key {
            return Some(entry);
        }
        slot = (slot + 1) & (INDEX - 1);
        pos = index.at(slot);
        if pos == 0 {
            return None;
        }
    }
}

/// Empty `hole` and shift the probe chain after it back (C's created_index_erase).
pub fn index_erase(index: Index, by: By, hole: u32) {
    let mut hole = hole as usize;
    let mut next = (hole + 1) & (INDEX - 1);
    let mut pos = index.at(next);
    if pos == 0 {
        index.set_at(hole, 0);
        return;
    }
    let live = live();
    while pos != 0 {
        let entry_home = home(entry_key(live.at(pos as usize - 1), by), INDEX);
        // Shift back unless the entry's home lies cyclically in (hole, next].
        if (next.wrapping_sub(entry_home) & (INDEX - 1)) >= (next.wrapping_sub(hole) & (INDEX - 1)) {
            index.set_at(hole, pos);
            hole = next;
        }
        next = (next + 1) & (INDEX - 1);
        pos = index.at(next);
    }
    index.set_at(hole, 0);
}

/// The created ID of a live runtime ID, 0 when none or before the tables exist (C's created_find_runtime).
pub fn find_runtime(runtime: u64) -> u64 {
    if runtime == 0 || STATE.live_count.get() == 0 {
        return 0;
    }
    let Some(index) = STATE.by_runtime.get() else {
        return 0;
    };
    find_entry(index, By::Runtime, runtime).map_or(0, |entry| entry.created)
}

/// The 0-based position of `runtime` in the live table, or None when absent.
pub fn find_runtime_position(runtime: u64) -> Option<u32> {
    if runtime == 0 || STATE.live_count.get() == 0 {
        return None;
    }
    let index = STATE.by_runtime.get()?;
    let mut slot = home(runtime, INDEX);
    let mut pos = index.at(slot);
    if pos == 0 {
        return None;
    }
    let live = live();
    loop {
        if live.at(pos as usize - 1).runtime == runtime {
            return Some(pos - 1);
        }
        slot = (slot + 1) & (INDEX - 1);
        pos = index.at(slot);
        if pos == 0 {
            return None;
        }
    }
}

/// The runtime ID of a live created ID, 0 when none (C's created_find_id).
pub fn find_id(id: u64) -> u64 {
    if id == 0 || STATE.live_count.get() == 0 {
        return 0;
    }
    let Some(index) = STATE.by_id.get() else {
        return 0;
    };
    find_entry(index, By::Id, id).map_or(0, |entry| entry.runtime)
}

/// Add a live identity; false when the table is full or either key is present (C's created_live_add).
pub fn live_add(runtime: u64, id: u64, tick: u32) -> bool {
    let count = STATE.live_count.get();
    if count as usize >= super::types::LIVE {
        return false;
    }
    let by_runtime = By::Runtime.index();
    let by_id = By::Id.index();
    let a = index_slot(by_runtime, By::Runtime, runtime) as usize;
    let b = index_slot(by_id, By::Id, id) as usize;
    if by_runtime.at(a) != 0 || by_id.at(b) != 0 {
        return false;
    }
    live().set_at(count as usize, Live { runtime, created: id, tick, captured: 0 });
    let count = count + 1;
    STATE.live_count.set(count);
    by_runtime.set_at(a, count);
    by_id.set_at(b, count);
    if count > STATE.peak.get() {
        STATE.peak.set(count);
    }
    true
}

/// Remove the live entry at `position`; the last entry moves into its place (C's created_live_remove).
pub fn live_remove(position: u32) {
    let live = live();
    let by_runtime = By::Runtime.index();
    let by_id = By::Id.index();
    let entry = live.at(position as usize);
    index_erase(by_runtime, By::Runtime, index_slot(by_runtime, By::Runtime, entry.runtime));
    index_erase(by_id, By::Id, index_slot(by_id, By::Id, entry.created));
    let last = STATE.live_count.get() - 1;
    STATE.live_count.set(last);
    if position == last {
        return;
    }
    let moved = live.at(last as usize);
    live.set_at(position as usize, moved);
    by_runtime.set_at(index_slot(by_runtime, By::Runtime, moved.runtime) as usize, position + 1);
    by_id.set_at(index_slot(by_id, By::Id, moved.created) as usize, position + 1);
}

/// Whether the module is armed (C's created_enabled).
#[inline]
pub fn enabled() -> bool {
    STATE.armed.load(Ordering::SeqCst) != 0
}

/// Run `body` while holding `STATE.lock` shared (lets `PATH_PARALLEL::PHASE_KEYS` read `world_created` lock-free across all workers).
pub(crate) fn read_guard<R>(body: impl FnOnce() -> R) -> R {
    STATE.lock.with_shared(body)
}

/// Lock-free lookup of a live runtime ID's created ID when the caller already holds `read_guard()`.
#[inline]
pub(crate) fn find_runtime_unlocked(runtime: u64) -> u64 {
    if runtime == 0 || !enabled() {
        return 0;
    }
    find_runtime(runtime)
}

/// The created ID of a runtime ID, for captures and Lua; 0 when off or unknown (C's created_lookup).
pub fn lookup(runtime: u64) -> u64 {
    if runtime == 0 || !enabled() {
        return 0;
    }
    STATE.lock.with_shared(|| find_runtime(runtime))
}

/// The runtime ID of a created ID; 0 when off, not a created ID or unknown (C's created_runtime_of).
pub fn runtime_of(id: u64) -> u64 {
    if id & CREATED_BIT == 0 || !enabled() {
        return 0;
    }
    STATE.lock.with_shared(|| find_id(id))
}

/// The object with the runtime ID `runtime`, which X4 has made in this step, has the ID `id` from now on, which another PC
/// gave its own one: what hangs on it has its IDs from there too (`frame_resolve::adopts`). False: no room, or one of the
/// two is in use.
pub(crate) fn adopt(runtime: u64, id: u64) -> bool {
    if runtime == 0 || id & CREATED_BIT == 0 || !enabled() {
        return false;
    }
    let is_new = STATE.lock.with_exclusive(|| {
        find_runtime(runtime) == 0
            && find_id(id) == 0
            && super::frame_resolve::adopts(id)
            && live_add(runtime, id, tick_of(id) as u32)
    });
    if is_new {
        super::c_api::generation_bump();
    }
    is_new
}

/// The ID of what X4 makes out of a place that says all of it, `word`, so that every PC makes the same there, each in a step
/// of its own.
pub(crate) const fn by_place(word: u64) -> u64 {
    CREATED_BIT | PLACE_TICK << TICK_SHIFT | word & HASH_MASK
}

/// `id` is one of those, or hangs on one.
pub(crate) const fn is_by_place(id: u64) -> bool {
    id & CREATED_BIT != 0 && tick_of(id) == PLACE_TICK
}

/// The object with the runtime ID `runtime`, which X4 has made in this step, has the ID `id` from now on (`by_place`). Any
/// number of them can come in one frame, for their IDs say themselves what `adopts` keeps. False: one of the two is in use, or
/// the table is full.
pub(crate) fn name(runtime: u64, id: u64) -> bool {
    if runtime == 0 || !is_by_place(id) || !enabled() {
        return false;
    }
    let is_new = STATE.lock.with_exclusive(|| {
        find_runtime(runtime) == 0 && find_id(id) == 0 && live_add(runtime, id, PLACE_TICK as u32)
    });
    if is_new {
        super::c_api::generation_bump();
    }
    is_new
}

/// What has the runtime ID `runtime` has no ID any more: it is in no world, though X4 may keep it.
pub(crate) fn lets_go(runtime: u64) {
    let is_gone = STATE.lock.with_exclusive(|| find_runtime_position(runtime).map(live_remove).is_some());
    if is_gone {
        super::c_api::generation_bump();
    }
}

/// The step in a created ID.
pub const fn tick_of(id: u64) -> u64 {
    id >> TICK_SHIFT & TICK_LIMIT
}

/// Find a unique live created runtime ID whose portable check (`lockstep::mix(created) as u32 | 1`) equals `check`.
/// Fails closed (`Nothing` / `Several`) unless exactly one such entry's object is `living` here: an ended object stays
/// in this table until X4 gives up its ID, which a PC's own open menu can delay.
pub(crate) fn find_by_portable_check(
    check: u32,
    living: impl Fn(u64) -> bool,
) -> crate::determinism::creation::world_identity::PortableFound {
    use crate::determinism::creation::world_identity::{PortableFound, PortableMatches};

    if check == 0 || !enabled() {
        return PortableFound::Nothing;
    }
    let met = STATE.lock.with_shared(|| {
        let mut met = PortableMatches::new();
        let count = STATE.live_count.get() as usize;
        if let Some(entries) = STATE.live.get() {
            for i in 0..count {
                let entry = entries.at(i);
                if entry.runtime != 0
                    && entry.created != 0
                    && (x4::lockstep::mix(entry.created) as u32 | 1) == check
                {
                    met.note(entry.runtime);
                }
            }
        }
        met
    });
    met.one_living(living)
}

/// The portable key of a runtime ID: the saved one, else the created one (C's world_identity_portable).
pub fn portable(runtime: u64) -> u64 {
    let saved = super::c_api::world_identity_lookup(runtime);
    if saved != 0 { saved } else { lookup(runtime) }
}

/// The slot of `key` in a per-frame map: its slot this stamp, or the first slot of another stamp (C's
/// created_map_slot).
pub fn map_slot(map: Map, key: u64) -> usize {
    let stamp = STATE.stamp.get();
    let mut slot = home(key ^ MAP_SCRAMBLE, BATCH_MAP);
    loop {
        let entry: MapSlot = map.at(slot);
        if entry.stamp != stamp || entry.key == key {
            return slot;
        }
        slot = (slot + 1) & (BATCH_MAP - 1);
    }
}
