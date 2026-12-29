//! What the C unit sees of pilot join while C code still reads it (tools/dev/rust_shell.py); the neighbours' C it
//! reads and writes (pilot_slots, pilot_inputs, pilot_stock, pilot_native, world_created, runtime_ids, the join
//! core, pilot_join_modules' m5); and the byte views of C buffers and tables the module encodes as hex.
use x4::c::*;
use x4::{Address, CText};

use super::state::STATE;
use super::types::{
    BLOCK_MAX_BYTES, CREATED_MARK, FOOT_AT_POST, FOOT_DOCKED, FOOT_WALKING, IDS_MAX, OFD_MAX, OFD_MEMORY,
    OFD_MEMORY_ADD, OFD_NODE_EXPIRY, OFD_NODE_ID, OFD_NODE_LEFT, OFD_NODE_PARENT, OFD_NODE_RIGHT, OFD_TREE,
    OFD_TREE_COUNT, OFD_TREE_LEFTMOST, OFD_TREE_ROOT, OfdEntry, PCTL_WORDS, PILOT_RING_ENTRIES, PilotStaged,
    RECORD_BYTES, SLOTS, STEP_CONSTRUCT, STEP_SEAT, STEPS, STOCK_BYTES_MAX, STOCK_RING_ENTRIES, SlotReceived,
    StockStaged,
};
use super::{
    lua_export, park_arm, players_decode, players_encode, pointers_encode, resume_apply, status_write,
    tables_decode, tables_encode, words_apply,
};

// ---- Byte views of C memory and of the module's own records (the hex text carries raw bytes) ----

/// Slot k's store in pilot_slots (pslots[k].store, VPL_BLOCK_MAX bytes).
pub fn store_of(k: u32) -> &'static mut [u8] {
    slice_mut(slot_store(k).as_c(), BLOCK_MAX_BYTES)
}

/// Slot k's first store in pilot_slots (pslots[k].first, VPL_BLOCK_MAX bytes).
pub fn first_of(k: u32) -> &'static mut [u8] {
    slice_mut(slot_first(k).as_c(), BLOCK_MAX_BYTES)
}

/// A neighbour's table that travels as blob `b` (frames .. view_tick): its bytes, C's `{data, size}`.
pub fn neighbour_blob_of(b: u32) -> &'static mut [u8] {
    slice_mut(neighbour_blob(b).as_c(), neighbour_blob_bytes(b))
}

/// The bytes of our stock ring entry [k][i] (pjoin_pstk_ring[k][i], padding included).
pub fn stock_entry_bytes(k: usize, i: usize) -> &'static mut [u8] {
    assert!(k < SLOTS && i < STOCK_RING_ENTRIES, "pjoin_pstk_ring index");
    let entry = STATE.stock_ring.as_ptr().cast::<StockStaged>().wrapping_add(k * STOCK_RING_ENTRIES + i);
    slice_mut(entry.cast::<u8>(), size_of::<StockStaged>())
}

/// The bytes of our pilot ring entry [i] (pjoin_pilot_ring[i], padding included).
pub fn pilot_entry_bytes(i: usize) -> &'static mut [u8] {
    assert!(i < PILOT_RING_ENTRIES, "pjoin_pilot_ring index");
    let entry = STATE.pilot_ring.as_ptr().cast::<PilotStaged>().wrapping_add(i);
    slice_mut(entry.cast::<u8>(), size_of::<PilotStaged>())
}

/// The bytes of slot k's first `count` packed OFD_MEMORY entries (pjoin_ofd[k]).
pub fn ofd_bytes(k: usize, count: usize) -> &'static [u8] {
    assert!(k <= SLOTS && count <= OFD_MAX, "pjoin_ofd index");
    let entry = STATE.ofd.as_ptr().cast::<OfdEntry>().wrapping_add(k * OFD_MAX);
    slice(entry.cast::<u8>(), count * size_of::<OfdEntry>())
}

/// The bytes of slot k's first `count` received OFD_MEMORY entries (pjoin_ofd_rx[k]).
pub fn ofd_rx_bytes(k: usize, count: usize) -> &'static mut [u8] {
    assert!(k <= SLOTS && count <= OFD_MAX, "pjoin_ofd_rx index");
    let entry = STATE.ofd_received.as_ptr().cast::<OfdEntry>().wrapping_add(k * OFD_MAX);
    slice_mut(entry.cast::<u8>(), count * size_of::<OfdEntry>())
}

/// The rebuild's refusal text as C's `const char *` (pjoin_why_text).
pub fn why_text_ctext() -> CText {
    CText::from_c(STATE.why_text.as_ptr().cast::<c_char>())
}

/// join_ids_replay over slot k's first `n` received IDs, from the state itself as C passes `r->ids`.
pub fn ids_replay_of(k: usize, n: u32) -> c_int {
    assert!(k <= SLOTS, "pjoin_rx index");
    let record = STATE.received.as_ptr().cast::<SlotReceived>().wrapping_add(k);
    let ids = record.cast::<u8>().wrapping_add(core::mem::offset_of!(SlotReceived, ids)).cast::<u64>();
    ids_replay(ids, n)
}

/// join_package_line(name, out, sizeof out) into one of our buffers.
pub fn package_line_into(name: CText, out: &mut [u8]) -> c_int {
    package_line(name, out.as_mut_ptr().cast::<c_char>(), out.len())
}

/// pjoin_m5_put(out, capacity, n, t) over the caller's text buffer.
pub fn m5_put_at(out: &mut [u8], n: c_int, t: u64) -> c_int {
    m5_put(out.as_mut_ptr().cast::<c_char>(), out.len(), n, t)
}

/// pjoin_m5_get(name, length, value, chars): `name` and `value` are views of the pilot_state text.
pub fn m5_get_at(name: &[u8], value: &[u8]) -> c_int {
    m5_get(name.as_ptr().cast::<c_char>(), name.len(), value.as_ptr().cast::<c_char>(), value.len())
}

/// sscanf(text, "v2/m%x%n", mask, used); `text` runs to the C string's 0.
pub fn scan_mask_at(text: &[u8], mask: &mut c_uint, used: &mut c_int) -> c_int {
    scan_mask(text.as_ptr().cast::<c_char>(), mask, used)
}

/// sscanf(text, "|%u:%n", k, used).
pub fn scan_slot_at(text: &[u8], k: &mut c_uint, used: &mut c_int) -> c_int {
    scan_slot(text.as_ptr().cast::<c_char>(), k, used)
}

/// sscanf(text, step ? ",%x-%x%n" : "%x-%x%n", a, b, used).
pub fn scan_range_at(text: &[u8], step: c_uint, a: &mut c_uint, b: &mut c_uint, used: &mut c_int) -> c_int {
    scan_range(text.as_ptr().cast::<c_char>(), step, a, b, used)
}

/// sscanf(text, "%llx:%llx:%x%n", id, created, tick, used).
pub fn scan_id_at(
    text: &[u8],
    id: &mut u64,
    created: &mut u64,
    tick: &mut c_uint,
    used: &mut c_int,
) -> c_int {
    scan_id(text.as_ptr().cast::<c_char>(), id, created, tick, used)
}

/// sscanf(text, "v1/t%llx%n", t, used).
pub fn scan_tick_at(text: &[u8], t: &mut u64, used: &mut c_int) -> c_int {
    scan_tick(text.as_ptr().cast::<c_char>(), t, used)
}

/// sscanf(name, "sr%u_%u=", k, i).
pub fn scan_ring_name_at(name: &[u8], k: &mut c_uint, i: &mut c_uint) -> c_int {
    scan_ring_name(name.as_ptr().cast::<c_char>(), k, i)
}

/// sscanf(name, "pr%u=", i).
pub fn scan_pilot_name_at(name: &[u8], i: &mut c_uint) -> c_int {
    scan_pilot_name(name.as_ptr().cast::<c_char>(), i)
}

/// sscanf(name, "first%u=", k).
pub fn scan_first_name_at(name: &[u8], k: &mut c_uint) -> c_int {
    scan_first_name(name.as_ptr().cast::<c_char>(), k)
}

/// sscanf(name, "store%u=", k).
pub fn scan_store_name_at(name: &[u8], k: &mut c_uint) -> c_int {
    scan_store_name(name.as_ptr().cast::<c_char>(), k)
}

x4::c_api! {
    module "players/slots/pilot_join" prefix x4pjoin;
    state {
        pjoin_rx: [SlotReceived; 9] = STATE.received;
        pjoin_rx_mask: c_uint = STATE.received_mask;
        pjoin_rx_slots: c_uint = STATE.session_mask;
        pjoin_resume_why: CText = STATE.resume_why;
        pjoin_ships_adopted: c_uint = STATE.ships_adopted;
        pjoin_pstk_ring: [[StockStaged; 64]; 8] = STATE.stock_ring;
        pjoin_pilot_ring: [PilotStaged; 64] = STATE.pilot_ring;
        pjoin_tables_t: u64 = STATE.tables_tick;
        pjoin_store_rx: [[u8; 1536]; 9] = STATE.store_received;
        pjoin_first_rx: [[u8; 1536]; 9] = STATE.first_received;
        pjoin_store_rx_len: [c_uint; 9] = STATE.store_received_bytes;
        pjoin_first_rx_len: [c_uint; 9] = STATE.first_received_bytes;
        pjoin_ofd_rx: [[OfdEntry; 512]; 9] = STATE.ofd_received;
        pjoin_ofd_rx_count: [c_uint; 9] = STATE.ofd_received_count;
    }
    functions {
        fn pjoin_park_arm(tick: u64) -> c_int = park_arm::arm(tick);
        fn pjoin_state(out: *mut c_char, capacity: usize) -> c_int =
            players_encode::state(slice_mut(out.cast::<u8>(), capacity));
        fn pjoin_tables_state(out: *mut c_char, capacity: usize, t: u64) -> c_int =
            tables_encode::tables_state(slice_mut(out.cast::<u8>(), capacity), t);
        fn pjoin_status_text(out: *mut c_char, capacity: usize) -> c_int = row_length(out, capacity, status_write::status);
        fn pjoin_resume(tick: u64, controller: Address) -> c_int = resume_apply::resume(tick, controller);
        fn pjoin_parse_players(text: *const c_char) -> c_int = players_decode::parse(cstr(text));
        fn pjoin_tables_parse(text: *const c_char) -> c_int = tables_decode::parse(cstr(text));
        fn pjoin_stock_unpack() = tables_decode::stock_unpack();
        fn pjoin_seat_unpack(k: c_uint) = words_apply::seat_unpack(k);
        fn pjoin_pk_unpack(k: c_uint) = words_apply::pk_unpack(k);
        fn pjoin_ofd_unpack(k: c_uint) = words_apply::ofd_unpack(k);
        fn pjoin_attn_rebuilt(k: c_uint) = resume_apply::attn_rebuilt(k);
        fn pjoin_hex_raw(out: *mut c_char, capacity: usize, n: c_int, data: *const u8, size: usize) -> c_int =
            tables_encode::hex_raw(slice_mut(out.cast::<u8>(), capacity), n, slice(data, size));
        fn pjoin_hex_put(out: *mut c_char, capacity: usize, n: c_int, data: *const u8, size: usize) -> c_int =
            tables_encode::hex_put(slice_mut(out.cast::<u8>(), capacity), n, slice(data, size));
        fn pjoin_hex_get(hex: *const c_char, chars: usize, data: *mut u8, size: usize) -> c_int =
            flag(tables_decode::hex_get(slice(hex.cast::<u8>(), chars), slice_mut(data, size)));
        fn pjoin_store_pointers(store: *mut u8, length: c_uint, to_portable: c_int) -> c_int =
            flag(pointers_encode::store_pointers(slice_mut(store, length as usize), length, to_portable != 0));
    }
    lua {
        lua_pilot_join_park_at = lua_export::pilot_join_park_at;
        lua_pilot_players_state = lua_export::pilot_players_state;
        lua_pilot_join_state = lua_export::pilot_join_state;
        lua_pilot_join_in_window = lua_export::pilot_join_in_window;
        lua_pilot_join_slotk_quats = lua_export::pilot_join_slotk_quats;
        lua_pilot_join_slotk_words = lua_export::pilot_join_slotk_words;
        lua_pilot_dump = lua_export::pilot_dump;
        lua_pilot_join_status = lua_export::pilot_join_status;
    }
    imports {
        fn accept_ui() -> c_int = "accept_ui()";
        fn stats_active() -> c_int = "stats.active";
        fn issued() -> u64 = "stats.issued";
        fn pilot_armed() -> c_int = "pilot_armed";
        fn park_tick() -> u64 = "pjoin_park_tick";
        fn set_park_tick(tick: u64) = "(void)(pjoin_park_tick = tick)";
        fn last_park() -> u64 = "pjoin_last_park";
        fn parks() -> i64 = "pjoin_parks";
        fn in_window_diag() -> c_int = "pjoin_in_window_diag";
        fn set_in_window_diag(on: c_int) = "(void)(pjoin_in_window_diag = on)";
        fn slotk_quats() -> c_int = "pjoin_slotk_quats";
        fn set_slotk_quats(on: c_int) = "(void)(pjoin_slotk_quats = on)";
        fn slotk_mask() -> c_uint = "pjoin_slotk_mask";
        fn set_slotk_mask(mask: c_uint) = "(void)(pjoin_slotk_mask = mask)";
        fn adopted() -> c_uint = "pjoin_adopted";
        fn took(k: c_uint, step: c_uint, at: c_uint) -> u64 = "pjoin_took[k][step][at]";
        fn took_set(k: c_uint, step: c_uint, at: c_uint, id: u64) = "(void)(pjoin_took[k][step][at] = id)";
        fn created_enabled() -> c_int = "created_enabled()";
        fn created_lock_shared() = "AcquireSRWLockShared(&created_lock)";
        fn created_unlock_shared() = "ReleaseSRWLockShared(&created_lock)";
        fn created_lock_exclusive() = "AcquireSRWLockExclusive(&created_lock)";
        fn created_unlock_exclusive() = "ReleaseSRWLockExclusive(&created_lock)";
        fn created_index_present() -> c_int = "created_by_runtime != NULL";
        fn created_index_slot_of(runtime: u64) -> c_uint = "created_index_slot(created_by_runtime, 0, runtime)";
        fn created_position(slot: c_uint) -> u32 = "created_by_runtime[slot]";
        fn created_live_tick(position: u32) -> u32 = "created_live[position - 1u].tick";
        fn created_lookup(runtime: u64) -> u64 = "created_lookup(runtime)";
        fn created_find_runtime(runtime: u64) -> u64 = "created_find_runtime(runtime)";
        fn created_find_id(id: u64) -> u64 = "created_find_id(id)";
        fn created_live_add(runtime: u64, id: u64, tick: u32) -> c_int = "created_live_add(runtime, id, tick)";
        fn created_generation_bump() = "(void)InterlockedIncrement64(&world_created_generation)";
        fn created_runtime_of(id: u64) -> u64 = "created_runtime_of(id)";
        fn world_identity_portable(runtime: u64) -> u64 = "world_identity_portable(runtime)";
        fn pilot_reverse(saved: u64) -> u64 = "pilot_reverse(saved)";
        fn ids_replay(ids: *const u64, n: c_uint) -> c_int = "join_ids_replay(ids, n)";
        fn ids_replay_n() -> c_uint = "join_ids_replay_n";
        fn ids_replay_done() -> c_uint = "join_ids_replay_done";
        fn ids_replay_other() -> c_uint = "join_ids_replay_other";
        fn ids_replay_wrong() -> c_uint = "join_ids_replay_wrong";
        fn replay_got(i: c_uint) -> u64 = "pjoin_replay_got(i)";
        fn ids_replay_end() -> c_int = "join_ids_replay_end()";
        fn package_line(name: CText, out: *mut c_char, capacity: usize) -> c_int = "join_package_line(name, out, capacity)";
        fn tick_base() -> u64 = "join_tick_base()";
        fn code_hold(begin: c_int) = "join_code_hold(begin)";
        fn rebuild_attention(runtime: u64, created: u64) -> c_int = "join_attn_rebuilt(runtime, created)";
        fn pk_attn_on() -> c_int = "pjoin_pk_attn_on";
        fn pk_attn_count(index: u32) -> u64 = "pjoin_pk_attn_count[index]";
        fn slot_mask() -> c_uint = "pslot_mask";
        fn slot_player(k: c_uint) -> Address = "pslots[k].player";
        fn slot_controller(k: c_uint) -> Address = "pslots[k].controller";
        fn slot_store(k: c_uint) -> Address = "pslots[k].store";
        fn slot_first(k: c_uint) -> Address = "pslots[k].first";
        fn slot_store_release_pointers(k: c_uint) =
            "pslot_store_release_pointers(pslots[k].store, pslots[k].length)";
        fn slot_first_release_pointers(k: c_uint) =
            "pslot_store_release_pointers(pslots[k].first, pslots[k].first_length)";
        fn slot_length(k: c_uint) -> c_uint = "pslots[k].length";
        fn set_slot_length(k: c_uint, length: c_uint) = "(void)(pslots[k].length = length)";
        fn slot_first_length(k: c_uint) -> c_uint = "pslots[k].first_length";
        fn set_slot_first_length(k: c_uint, length: c_uint) = "(void)(pslots[k].first_length = length)";
        fn slot_at_post(k: c_uint) -> c_int = "pslots[k].at_post";
        fn slot_authority(k: c_uint) -> u8 = "pslots[k].authority";
        fn set_slot_authority(k: c_uint, value: u8) = "(void)(pslots[k].authority = value)";
        fn slot_assist(k: c_uint, i: c_uint) -> u8 = "pslots[k].assist[i]";
        fn set_slot_assist(k: c_uint, i: c_uint, value: u8) = "(void)(pslots[k].assist[i] = value)";
        fn slot_agent_mode(k: c_uint) -> u8 = "pslots[k].agent_mode";
        fn set_slot_agent_mode(k: c_uint, value: u8) = "(void)(pslots[k].agent_mode = value)";
        fn slot_no_highway(k: c_uint) -> u8 = "pslots[k].no_highway";
        fn set_slot_no_highway(k: c_uint, value: u8) = "(void)(pslots[k].no_highway = value)";
        fn slot_throttle_bits(k: c_uint) -> u32 = "({ uint32_t bits; memcpy(&bits, &pslots[k].throttle, 4); bits; })";
        fn set_slot_throttle_bits(k: c_uint, bits: u32) = "memcpy(&pslots[k].throttle, &bits, 4)";
        fn slot_p1() -> Address = "pslot_p1";
        fn set_slot_p1(player: Address) = "(void)(pslot_p1 = player)";
        fn slot_why() -> CText = "pslot_why";
        fn set_slot_stage(stage: CText) = "(void)(pslot_stage = stage)";
        fn set_slot_update_tick(tick: u64) = "(void)(pslot_update_tick = tick)";
        fn set_slot_adopt(on: c_int) = "(void)(pslot_adopt = on)";
        fn set_chair_hold(on: c_int) = "(void)(pchair_hold = on)";
        fn set_helm_hold(on: c_int) = "(void)(phelm_hold = on)";
        fn slot_start_posted(k: c_uint) -> c_int = "pslot_start_post[k][0] != 0";
        fn slot_first_stores() -> c_int = "pslot_first_stores";
        fn slot_construct(k: c_uint) -> c_int = "pslot_construct(k)";
        fn slot_seat(k: c_uint) -> c_int = "pslot_seat(k)";
        fn slot_enter(k: c_uint) -> c_int = "pslot_enter(k)";
        fn slot_leave(k: c_uint) -> c_int = "pslot_leave(k)";
        fn call_ofd_add(add: Address, memory: Address, id: u64, duration: f64) -> u8 =
            "((pjoin_ofd_add_fn)(void *)add)(memory, id, duration)";
        fn slot_hook_install() -> c_int = "pslot_hook_install()";
        fn slot_page() -> Address = "pslot_page";
        fn slot_page_alloc() -> Address = "(pslot_page = pslot_alloc_page())";
        fn controller_has_class(ship: Address) -> c_int = "pslot_controller_has(ship, PSLOT_CONTROLLER_CLASS, NULL)";
        fn region_count() -> c_uint = "(unsigned)VPL_REGION_COUNT";
        fn region_in_store(i: c_uint) -> c_int =
            "vpl_regions[i].base == VPL_BASE_IMAGE && (PSLOT_CLASSES >> vpl_regions[i].cls & 1u)";
        fn region_size(i: c_uint) -> c_uint = "vpl_regions[i].size";
        fn region_pointer(i: c_uint) -> c_int = "vpl_regions[i].pointer";
        fn death_find_set() -> c_int = "pdeath_find != NULL";
        fn death_find(runtime: u64) -> Address = "(unsigned char *)pdeath_find(pdeath_map, runtime, 4)";
        fn pilot_slot_resolved(i: c_uint) -> c_int = "pilot_slots[i].resolved != 0";
        fn pilot_slot_object(i: c_uint) -> Address = "(unsigned char *)pilot_slots[i].object";
        fn pilot_slot_agent(i: c_uint) -> Address = "(unsigned char *)pilot_slots[i].agent";
        fn pilot_slot_solver(i: c_uint) -> Address = "(unsigned char *)pilot_slots[i].solver";
        fn pilot_slot_count() -> c_uint = "pilot_slot_count";
        fn stock_slot() -> c_uint = "pstk_slot";
        fn stock_flight() -> u64 = "pstk_flight";
        fn set_stock_flight(v: u64) = "(void)(pstk_flight = (unsigned)v)";
        fn stock_flight_known() -> u64 = "pstk_flight_known";
        fn set_stock_flight_known(v: u64) = "(void)(pstk_flight_known = (unsigned)v)";
        fn stock_cursor_tick() -> u64 = "pstk_cursor_tick";
        fn set_stock_cursor_tick(v: u64) = "(void)(pstk_cursor_tick = v)";
        fn stock_frame_tick() -> u64 = "pstk_frame_tick";
        fn set_stock_frame_tick(v: u64) = "(void)(pstk_frame_tick = v)";
        fn stock_frame_hash() -> u64 = "pstk_frame_hash";
        fn set_stock_frame_hash(v: u64) = "(void)(pstk_frame_hash = v)";
        fn stock_aim_tick() -> u64 = "pstk_aim_tick";
        fn set_stock_aim_tick(v: u64) = "(void)(pstk_aim_tick = v)";
        fn stock_aim_steer() -> u8 = "pstk_aim_steer_replay";
        fn set_stock_aim_steer(v: u64) = "(void)(pstk_aim_steer_replay = (unsigned char)v)";
        fn stock_aim_valid() -> c_int = "pstk_aim_valid_replay";
        fn set_stock_aim_valid(v: c_int) = "(void)(pstk_aim_valid_replay = v)";
        fn stock_capture_start() -> u64 = "pstk_capture_start";
        fn set_stock_capture_start(v: u64) = "(void)(pstk_capture_start = v)";
        fn stock_first_apply() -> u64 = "pstk_first_apply";
        fn set_stock_first_apply(v: u64) = "(void)(pstk_first_apply = v)";
        fn neighbour_blob(b: c_uint) -> Address = "b == 1 ? (unsigned char *)pstk_slot_frames : b == 2 ? (unsigned char *)pstk_held_states : b == 3 ? (unsigned char *)pstk_held_ranges : b == 4 ? (unsigned char *)pstk_fire_tick : b == 5 ? (unsigned char *)pstk_fire_on : b == 6 ? (unsigned char *)pstk_fire2_on : b == 7 ? (unsigned char *)pstk_aim_replay : b == 8 ? (unsigned char *)pstk_cursor_replay : b == 9 ? (unsigned char *)(void *)pview_state : b == 10 ? (unsigned char *)pview_target_replay : b == 11 ? (unsigned char *)pview_target_tick : NULL";
        fn neighbour_blob_bytes(b: c_uint) -> usize = "b == 1 ? sizeof(pstk_slot_frames) : b == 2 ? sizeof(pstk_held_states) : b == 3 ? sizeof(pstk_held_ranges) : b == 4 ? sizeof(pstk_fire_tick) : b == 5 ? sizeof(pstk_fire_on) : b == 6 ? sizeof(pstk_fire2_on) : b == 7 ? sizeof(pstk_aim_replay) : b == 8 ? sizeof(pstk_cursor_replay) : b == 9 ? sizeof(pview_state) : b == 10 ? sizeof(pview_target_replay) : b == 11 ? sizeof(pview_target_tick) : 0";
        fn stock_ring_present(k: c_uint, i: c_uint) -> c_uint = "pstk_ring[k][i].present";
        fn stock_ring_tick(k: c_uint, i: c_uint) -> u64 = "pstk_ring[k][i].tick";
        fn stock_ring_entry(k: c_uint, i: c_uint) -> StockStaged = "pstk_ring[k][i]";
        fn set_stock_ring_entry(k: c_uint, i: c_uint, entry: &StockStaged) = "(void)(pstk_ring[k][i] = *entry)";
        fn pilot_ring_present(i: c_uint) -> c_uint = "pilot_ring[i].present";
        fn pilot_ring_tick(i: c_uint) -> u64 = "pilot_ring[i].tick";
        fn pilot_ring_entry(i: c_uint) -> PilotStaged = "pilot_ring[i]";
        fn set_pilot_ring_entry(i: c_uint, entry: &PilotStaged) = "(void)(pilot_ring[i] = *entry)";
        fn native_base() -> Address = "pnat_base";
        fn native_armed() -> c_int = "pnat_armed";
        fn native_controller() -> Address = "pnat_controller";
        fn set_native_stage(stage: CText) = "(void)(pnat_stage = stage)";
        fn native_install(controller: Address) -> c_int = "pnat_install(controller)";
        fn native_install_on_ship(ship: Address) -> c_int = "pnat_install_on(NULL, ship)";
        fn walking_start(tick: u64, controller: Address, ship: Address) -> c_int = "pfoot_walking_start(tick, controller, ship)";
        fn docked_start(tick: u64, controller: Address, ship: Address) -> c_int = "pfoot_docked_start(tick, controller, ship)";
        fn post_start(tick: u64, controller: Address, ship: Address) -> c_int = "pfoot_post_start(tick, controller, ship)";
        fn body_armed() -> c_int = "pfbody_armed";
        fn body_mask() -> c_uint = "pfbody_mask";
        fn set_body_mask(mask: c_uint) = "(void)(pfbody_mask = mask)";
        fn body_parked() -> c_int = "pfbody_parked";
        fn set_body_parked(on: c_int) = "(void)(pfbody_parked = on)";
        fn set_body_seated_since(tick: u64) = "(void)(pfbody_seated_since = tick)";
        fn body_back_clear() = "memset(pfbody_back, 0, sizeof(pfbody_back))";
        fn set_body_stage(stage: CText) = "(void)(pfbody_stage = stage)";
        fn body_kill_install() -> c_int = "pfbody_kill_install()";
        fn body_place_seat(k: c_uint) = "pfbody_place_seat(k)";
        fn pctl_offset(i: c_uint) -> u16 = "pjoin_pctl_offsets[i]";
        fn m5_put(out: *mut c_char, capacity: usize, n: c_int, t: u64) -> c_int = "pjoin_m5_put(out, capacity, n, t)";
        fn m5_reset() = "pjoin_m5_reset()";
        fn m5_get(name: *const c_char, length: usize, value: *const c_char, chars: usize) -> c_int = "pjoin_m5_get(name, length, value, chars)";
        fn m5_complete(t: u64) -> c_int = "pjoin_m5_complete(t)";
        fn m5_check() -> c_int = "pjoin_m5_check()";
        fn m5_adopt_ships() -> c_int = "pjoin_m5_adopt_ships()";
        fn m5_apply() = "pjoin_m5_apply()";
        fn m5_foot_state() -> u32 = "pjoin_m5_foot_state()";
        fn scan_mask(text: *const c_char, mask: &mut c_uint, used: &mut c_int) -> c_int = "sscanf(text, \"v2/m%x%n\", mask, used)";
        fn scan_slot(text: *const c_char, k: &mut c_uint, used: &mut c_int) -> c_int = "sscanf(text, \"|%u:%n\", k, used)";
        fn scan_range(text: *const c_char, step: c_uint, a: &mut c_uint, b: &mut c_uint, used: &mut c_int) -> c_int = "sscanf(text, step ? \",%x-%x%n\" : \"%x-%x%n\", a, b, used)";
        fn scan_id(text: *const c_char, id: &mut u64, created: &mut u64, tick: &mut c_uint, used: &mut c_int) -> c_int = "sscanf(text, \"%llx:%llx:%x%n\", (unsigned long long *)id, (unsigned long long *)created, tick, used)";
        fn scan_tick(text: *const c_char, t: &mut u64, used: &mut c_int) -> c_int = "sscanf(text, \"v1/t%llx%n\", (unsigned long long *)t, used)";
        fn scan_ring_name(name: *const c_char, k: &mut c_uint, i: &mut c_uint) -> c_int = "sscanf(name, \"sr%u_%u=\", k, i)";
        fn scan_pilot_name(name: *const c_char, i: &mut c_uint) -> c_int = "sscanf(name, \"pr%u=\", i)";
        fn scan_first_name(name: *const c_char, k: &mut c_uint) -> c_int = "sscanf(name, \"first%u=\", k)";
        fn scan_store_name(name: *const c_char, k: &mut c_uint) -> c_int = "sscanf(name, \"store%u=\", k)";
    }
    constants {
        PILOT_SLOTS = SLOTS;
        PSTK_RING = STOCK_RING_ENTRIES;
        PILOT_RING = PILOT_RING_ENTRIES;
        VPL_BLOCK_MAX = BLOCK_MAX_BYTES;
        PJOIN_STEPS = STEPS;
        PJOIN_CONSTRUCT = STEP_CONSTRUCT;
        PJOIN_SEAT = STEP_SEAT;
        PFOOT_POST = FOOT_AT_POST;
        PFOOT_WALKING = FOOT_WALKING;
        PFOOT_DOCKED = FOOT_DOCKED;
        PSTK_BYTES_MAX = STOCK_BYTES_MAX;
        PILOT_RECORD_BYTES = RECORD_BYTES;
        PJOIN_IDS_MAX = IDS_MAX;
        PJOIN_PCTL_WORDS = PCTL_WORDS;
        CREATED_BIT = CREATED_MARK;
        VPL_UNIVERSE = x4::data::universe::global::INSTANCE.rva;
        VPS_SINGLETON = x4::data::universe::PLAYER.offset;
        PJOIN_OFD_MEMORY = OFD_MEMORY;
        PJOIN_OFD_MEMORY_ADD = OFD_MEMORY_ADD;
        PJOIN_OFD_TREE = OFD_TREE;
        PJOIN_OFD_TREE_ROOT = OFD_TREE_ROOT;
        PJOIN_OFD_TREE_LEFTMOST = OFD_TREE_LEFTMOST;
        PJOIN_OFD_TREE_COUNT = OFD_TREE_COUNT;
        PJOIN_OFD_NODE_PARENT = OFD_NODE_PARENT;
        PJOIN_OFD_NODE_LEFT = OFD_NODE_LEFT;
        PJOIN_OFD_NODE_RIGHT = OFD_NODE_RIGHT;
        PJOIN_OFD_NODE_ID = OFD_NODE_ID;
        PJOIN_OFD_NODE_EXPIRY = OFD_NODE_EXPIRY;
        PJOIN_OFD_MAX = OFD_MAX;
    }
    layouts {
        type pjoin_slot_rx = SlotReceived { n: n, listed: listed, range: range, ids: ids, created: created, tick: tick };
        type pstk_staged = StockStaged { tick: tick, length: length, present: present, bytes: bytes };
        type pilot_staged = PilotStaged { tick: tick, present: present, bytes: bytes };
        type pjoin_ofd_entry = OfdEntry { id: id, expiry_bits: expiry_bits };
    }
}
