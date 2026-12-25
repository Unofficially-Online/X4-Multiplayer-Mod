//! What the C unit sees of join IDs while C code still reads it (tools/dev/rust_shell.py), and what it takes from
//! the runtime IDs' C names (X4's ID map: counts, link words, used bits, generations; the load list's counts; the
//! replay's list). The hooks, the per-thread state, placing, the replay's allocations, the cues, arm and restore
//! stay C (join_ids/c_*.h).
use crate::win_ffi::{c_long, c_ulong};
use x4::c::*;
use x4::{Address, CText, Row};

use super::state::{REPLAY_MAX, STATE};
use super::{replay_end, replay_start, skip_to, write_status};

/// The map's free-list head and free count (C's rid_counts(map).head and .free, read once).
pub fn counts_of(map: Address) -> (u32, u32) {
    let (mut head, mut free) = (0, 0);
    counts_raw(map, &mut head, &mut free);
    (head, free)
}

/// A slot's link word (C's rid_slot); null when the slot's block does not exist.
pub fn slot_word(map: Address, slot: u32) -> Address {
    slot_word_raw(map, slot)
}

/// Whether a slot is in use (C's rid_slot_used; a slot without a block counts as used).
pub fn slot_used(map: Address, slot: u32) -> bool {
    slot_used_raw(map, slot) != 0
}

/// A slot's generation (C's rid_slot_generation).
pub fn slot_generation(map: Address, slot: u32) -> u32 {
    slot_generation_raw(map, slot)
}

/// Sets a slot's generation (C's rid_slot_set_generation).
pub fn slot_set_generation(map: Address, slot: u32, generation: u32) {
    slot_set_generation_raw(map, slot, generation);
}

/// The blocks a join with recycling took over (C's join_ids_recycle_blocks); 0 without recycling.
pub fn recycle_blocks() -> u32 {
    recycle_blocks_raw()
}

/// Which of the named slots is free on the session as well, if one is (C's join_ids_spare).
pub fn spare_of(map: Address, ids: &[u64]) -> Option<usize> {
    usize::try_from(spare_raw(map, ids.as_ptr(), ids.len() as c_uint)).ok()?.checked_sub(1)
}

/// The load list's allocations so far (C's join_ids_list.allocs).
pub fn load_list_allocs() -> u64 {
    load_list_allocs_raw()
}

/// The load list's free slots (C's join_ids_list.free).
pub fn load_list_free() -> u32 {
    load_list_free_raw()
}

/// X4's runtime ID map (C's rid_map()); null before the game made it.
pub fn map_of_ids() -> Address {
    map_raw()
}

/// Whether runtime IDs run in set mode (C's `rid_mode == RID_SET`).
pub fn mode_is_set() -> bool {
    mode_is_set_raw() != 0
}

/// The replay's list (C's join_ids_replay_list) zeroed, then its head, tail and free count set.
pub fn replay_list_set(head: u32, tail: u32, free: u32) {
    replay_list_clear_raw();
    replay_list_head_raw(head);
    replay_list_tail_raw(tail);
    replay_list_free_raw(free);
}

/// The replay's list zeroed (C's memset of join_ids_replay_list).
pub fn replay_list_clear() {
    replay_list_clear_raw();
}

/// join_ids_replay for C: a NULL list or more than REPLAY_MAX IDs is refused (None) before the list is looked at.
fn replay_c(ids: *const u64, n: c_uint) -> c_int {
    let count = n as usize;
    let named = if ids.is_null() || count > REPLAY_MAX { None } else { Some(refer_slice(ids, count)) };
    flag(replay_start(named))
}

/// join_ids_skip for C: 1, or 0 with the reason in `*why` (written only then, as C).
fn skip_c(map: Address, want: u32, why: *mut *const c_char) -> c_int {
    match skip_to(map, want) {
        Ok(()) => 1,
        Err(reason) => {
            assert!(!why.is_null(), "join_ids_skip why"); // C writes through it unchecked
            put(why, CText::of(reason).as_ptr());
            0
        }
    }
}

x4::c_api! {
    module "session/join/join_ids" prefix x4jids;
    state {
        join_ids_stage: CText = STATE.stage;
        join_ids_nodes: Volatile<i64> = STATE.nodes;
        join_ids_conns: Volatile<i64> = STATE.conns;
        join_ids_noid: Volatile<i64> = STATE.noid;
        join_ids_placed: Volatile<i64> = STATE.placed;
        join_ids_refused: Volatile<i64> = STATE.refused;
        join_ids_equal: Volatile<i64> = STATE.equal;
        join_ids_other: Volatile<i64> = STATE.other;
        join_ids_appended: Volatile<i64> = STATE.appended;
        join_ids_skipped: Volatile<i64> = STATE.skipped;
        join_ids_replay_on: Volatile<c_long> = STATE.replay_on;
        join_ids_replay_thread: c_ulong = STATE.replay_thread;
        join_ids_replay_ids: [u64; 256] = STATE.replay_ids;
        join_ids_replay_got: [u64; 256] = STATE.replay_got;
        join_ids_replay_n: c_uint = STATE.replay_n;
        join_ids_replay_done: c_uint = STATE.replay_done;
        join_ids_replay_other: c_uint = STATE.replay_other;
        join_ids_replay_wrong: c_uint = STATE.replay_wrong;
        join_ids_replays: Volatile<i64> = STATE.replays;
        join_ids_replay_failures: Volatile<i64> = STATE.replay_failures;
    }
    functions {
        fn join_ids_skip(map: Address, want: u32, why: *mut *const c_char) -> c_int = skip_c(map, want, why);
        fn join_ids_status(out: *mut c_char, capacity: usize) -> c_int = write_status(Row::begin_c(out, capacity));
        fn join_ids_replay(ids: *const u64, n: c_uint) -> c_int = replay_c(ids, n);
        fn join_ids_replay_end() -> c_int = flag(replay_end());
    }
    imports {
        fn counts_raw(map: Address, head: &mut u32, free: &mut u32) =
            "({ const rid_counts_t c_ = rid_counts(map); *head = c_.head; *free = c_.free; })";
        fn slot_word_raw(map: Address, slot: u32) -> Address = "(unsigned char *)rid_slot(map, slot)";
        fn slot_used_raw(map: Address, slot: u32) -> c_int = "rid_slot_used(map, slot)";
        fn slot_generation_raw(map: Address, slot: u32) -> u32 = "rid_slot_generation(map, slot)";
        fn slot_set_generation_raw(map: Address, slot: u32, generation: u32) =
            "rid_slot_set_generation(map, slot, generation)";
        fn recycle_blocks_raw() -> u32 = "join_ids_recycle_blocks";
        fn spare_raw(map: Address, ids: *const u64, n: c_uint) -> c_int = "join_ids_spare(map, ids, n)";
        fn load_list_allocs_raw() -> u64 = "join_ids_list.allocs";
        fn load_list_free_raw() -> u32 = "join_ids_list.free";
        fn map_raw() -> Address = "rid_map()";
        fn mode_is_set_raw() -> c_int = "rid_mode == RID_SET";
        fn replay_list_head_raw(slot: u32) = "join_ids_replay_list.head = slot";
        fn replay_list_tail_raw(slot: u32) = "join_ids_replay_list.tail = slot";
        fn replay_list_free_raw(count: u32) = "join_ids_replay_list.free = count";
        fn replay_list_clear_raw() = "memset(&join_ids_replay_list, 0, sizeof(join_ids_replay_list))";
    }
    c_includes {
        "session/join/join_ids/c_kept_place.h";
        "session/join/join_ids/c_kept_arm.h";
    }
}
