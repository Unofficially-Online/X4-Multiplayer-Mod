//! The replay: objects the join save leaves out (the slots' virtual players) are rebuilt after the admission with
//! the session's IDs. Under X4's map lock the n named slots, free here and of the session's, are relinked as the
//! replay's private list; the calling thread's next n shared allocations take them in order (the kept C
//! join_ids_assign_replay counts them into the state); the end says whether exactly those n were taken.
use x4::data::{id_registry, universe_id};
use x4::sync::X4Lock;
use x4::{Address, Ordering};

use super::c_api::{
    map_of_ids, mode_is_set, recycle_blocks, replay_list_clear, replay_list_set, slot_generation,
    slot_set_generation, slot_used, slot_word, spare_of,
};
use super::state::{REPLAY_MAX, STATE};

/// The last slot of the map's first block, and how many a block has (C's RID_BLOCK_LAST).
const LAST_OF_BLOCK: u32 = id_registry::proposed::UNIVERSE_ID_BLOCK_SLOTS;

/// A runtime ID's slot (C's `(uint32_t)id & 0x1ffffff`).
fn slot_of(id: u64) -> u32 {
    (id as u32) & universe_id::INDEX_MASK
}

/// Whether an ID has bits above the generation (C's `id >> 41`).
fn has_high_bits(id: u64) -> bool {
    id >> universe_id::proposed::BITS != 0
}

/// A runtime ID's generation (C's `(uint32_t)(id >> 25)`).
fn generation_of(id: u64) -> u32 {
    (id >> universe_id::proposed::GENERATION_SHIFT) as u32
}

/// Why a named ID can not be replayed (C's numbers).
#[derive(Clone, Copy)]
enum Unfit {
    /// No such slot of the shared list.
    NoSlot = 1,
    /// In use here.
    InUse,
    /// Free, of another generation.
    Age,
    /// Named twice.
    Twice,
    /// Free on the session as well: no object of it can have this ID.
    Free,
}

/// The first ID that can not be taken and why (0 0: none), for the refusal's text (C's join_ids_replay_got[0], [1]).
fn told(unfit: Option<(u64, Unfit)>) {
    let (id, why) = unfit.map_or((0, 0), |(id, why)| (id, why as u64));
    STATE.replay_got.set_at(0, id);
    STATE.replay_got.set_at(1, why);
}

/// C's join_ids_replay: sets up the replay of `ids` for this thread; false when refused (None: a NULL list or more
/// than REPLAY_MAX IDs; a replay on, no IDs, runtime IDs not in set mode, no map, an ID that can not be taken).
pub fn replay_start(ids: Option<&[u64]>) -> bool {
    if STATE.replay_on.load(Ordering::SeqCst) != 0 {
        return false;
    }
    told(None);
    let Some(ids) = ids else { return false };
    if ids.is_empty() || ids.len() > REPLAY_MAX || !mode_is_set() {
        return false;
    }
    let map = map_of_ids();
    if map.is_null() {
        return false;
    }
    X4Lock::at(map.offset(id_registry::proposed::LOCK)).plain(|| {
        let unfit = unfit(map, ids);
        told(unfit);
        let ok = unfit.is_none();
        if ok {
            list_take(map, ids);
            STATE.replays.fetch_add(1, Ordering::SeqCst);
        } else {
            STATE.replay_failures.fetch_add(1, Ordering::SeqCst);
        }
        ok
    })
}

/// The first of `ids` that can not be taken, and why. Without recycling every ID below the shared head was handed out
/// once, by the session. With it the head can be any slot, and a slot the load did not place has no age here yet; the
/// free ones are the session's, taken over at the admission.
fn unfit(map: Address, ids: &[u64]) -> Option<(u64, Unfit)> {
    let head = map.offset(id_registry::proposed::HEAD).load_plain::<u32>();
    let blocks = recycle_blocks();
    let end = match (head, blocks) {
        (0, _) => 0,
        (_, 0) => head,
        _ => blocks * LAST_OF_BLOCK + 1,
    };
    let of_one = |i: usize| {
        let (id, slot) = (ids[i], slot_of(ids[i]));
        if slot == 0 || has_high_bits(id) || slot >= end || slot_word(map, slot).is_null() {
            Some(Unfit::NoSlot)
        } else if slot_used(map, slot) {
            Some(Unfit::InUse)
        } else if blocks == 0 && slot_generation(map, slot) != generation_of(id) {
            Some(Unfit::Age)
        } else {
            ids[..i].iter().any(|&earlier| slot_of(earlier) == slot).then_some(Unfit::Twice)
        }
    };
    let own = (0..ids.len()).find_map(|i| of_one(i).map(|why| (ids[i], why)));
    own.or_else(|| {
        let found = if blocks == 0 { None } else { spare_of(map, ids) };
        found.map(|i| (ids[i], Unfit::Free))
    })
}

/// The named slots relinked in order as the replay's list (prev | next << 32 words), the IDs kept, the counters
/// reset, this thread recorded, and the replay on (C's order).
fn list_take(map: Address, ids: &[u64]) {
    let n = ids.len();
    let recycles = recycle_blocks() != 0;
    for (i, &id) in ids.iter().enumerate() {
        if recycles {
            slot_set_generation(map, slot_of(id), generation_of(id));
        }
        let prev = if i > 0 { slot_of(ids[i - 1]) } else { 0 };
        let next = if i + 1 < n { slot_of(ids[i + 1]) } else { 0 };
        slot_word(map, slot_of(id)).store_plain::<u64>(u64::from(prev) | (u64::from(next) << 32));
        STATE.replay_ids.set_at(i, id);
    }
    replay_list_set(slot_of(ids[0]), slot_of(ids[n - 1]), n as u32);
    STATE.replay_n.set(n as u32);
    STATE.replay_done.set(0);
    STATE.replay_other.set(0);
    STATE.replay_wrong.set(0);
    STATE.replay_thread.set(x4::os::thread_id());
    STATE.replay_on.swap(1, Ordering::SeqCst);
}

/// C's join_ids_replay_end: false when no replay was on; else whether exactly the n named IDs were taken and nothing
/// else (a miss counts as a failure); the list is cleared and the thread forgotten.
pub fn replay_end() -> bool {
    if STATE.replay_on.swap(0, Ordering::SeqCst) == 0 {
        return false;
    }
    let ok = STATE.replay_done.get() == STATE.replay_n.get()
        && STATE.replay_other.get() == 0
        && STATE.replay_wrong.get() == 0;
    if !ok {
        STATE.replay_failures.fetch_add(1, Ordering::SeqCst);
    }
    replay_list_clear();
    STATE.replay_thread.set(0);
    ok
}
