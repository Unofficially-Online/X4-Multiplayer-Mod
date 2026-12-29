//! What the C unit sees of pilot stock while its codec and its verdict are Rust (tools/dev/rust_shell.py):
//! pstk_encode, pstk_decode, pstk_fnv, pstk_listed, pstk_verdict, pstk_verdict_slot and pstk_slot_record_ok,
//! the held inputs, the pick, the capture's event list, the stall mark, the focus rule, the local keys, the
//! held settings, the receipt part and the status row under their C names (their state too); the neighbours'
//! C they read (the issued tick, the status row's counters, the tick being captured, pilot_early, pilot_foot
//! and the foot slots, the UI replay's families, scan mode, SETA, the long-range scan, the cutscene's and the
//! cover's keys, pilot_aim, pilot_native's mode and base, the guarded sample read, the response curve, the
//! settings' names, the receipt's state, pilot_death, the other modules' receipt and status
//! parts and switches, the session's stop). The rest of the state, the other parts and the Lua methods stay C
//! in both builds (c_shared.h, c_kept_*.h, c_kept_lua.h).
use core::ffi::{c_char, c_int, c_uint};

use crate::win_ffi::c_long;
use x4::c::*;
use x4::{Address, CText, Ordering};

use super::event_record::{merge_look, record_event};
use super::focus_check::{engages, focused, is_fire, takes};
use super::held_release::{hold, release_due, release_record};
use super::keys_note::{local_keys_text, local_note};
use super::pick_replay::{fire2_held, pick_replay};
use super::receipt_write::frame_text;
use super::record_encode::{decode, encode, encoded_length, fnv, head_ok};
use super::settings_hold::{one_way_bits, settings_after_ui, settings_hold, settings_poke, settings_using};
use super::stall_mark::hitch_mark;
use super::state::STATE;
use super::status_row::status;
use super::types::{
    ACTION_STOP, BYTES_MAX, DOMAIN, EVENT, EVENTS_MAX, Event, FLAG_ACTIVE, FLAG_AIM, FLAG_CURSOR, FLAG_FIRE,
    FLAG_FIRE2, FLAG_HITCH, FLAG_PICK, FLAG_VIEW, FLAGS_KNOWN, FLY_BOOST_TOGGLE, FLY_KNOWN, FLY_MENU_STOPS,
    FLY_NO_AVOID, FLY_NO_ROLL, FLY_SHIFT, HEAD, HELD, HITCH_MS, KEY_AIM_ASSIST, KEY_AUTO_ROLL, KIND_ACTION,
    KIND_RANGE, KIND_SPACE, KIND_STATE, LOCAL, LOCAL_KEYS, Local, LocalKey, PICK, PICK_EVENTS_MAX, PickState,
    REFUSE, REPLAY, REPLAY_RANGE_COUNT, REPLAY_STATE_COUNT, RING, Record, SETA_REASONS, STEER_ASSIST,
    STEER_MANUAL, SlotFrame, Staged, VERSION,
};
use super::verdict_decide::{ACTION_SETA, listed, slot_record_ok, verdict, verdict_slot};

/// pilot_inputs' PILOT_SLOTS: player slots 1..N.
pub const PILOT_SLOTS: usize = 8;
/// The held states' table width, C's name (PSTK_REPLAY_STATES).
pub const PSTK_REPLAY_STATES: usize = REPLAY_STATE_COUNT;
/// The held ranges' table width, C's name (PSTK_REPLAY_RANGES).
pub const PSTK_REPLAY_RANGES: usize = REPLAY_RANGE_COUNT;
/// The staging rings' length, C's name (PSTK_RING).
pub const PSTK_RING: usize = RING;
/// The local keys' ring length, C's name (PSTK_LOCAL_KEYS).
pub const PSTK_LOCAL_KEYS: usize = LOCAL_KEYS;
/// pilot_foot's id class: a walking id that rides the record (PFOOT_WALK_ID).
pub const FOOT_WALK_ID: c_uint = 1;
/// pilot_foot's id class: mouselook, split at the local dispatch (PFOOT_SPLIT_ID).
pub const FOOT_SPLIT_ID: c_uint = 2;
/// pilot_foot's id class: refused everywhere (PFOOT_REFUSE_ID).
pub const FOOT_REFUSE_ID: c_uint = 3;
/// X4's GET_UP action (PFOOT_GET_UP).
pub const FOOT_GET_UP: u32 = 0x115;
/// GET_UP's value low byte for a slot 2..N's click on its own seat (PFOOT_SEAT_CLICK).
pub const FOOT_SEAT_CLICK: u32 = 1;
/// X4's FIRST_PERSON input context, a SPACE event's id on foot (PFOOT_CONTEXT).
pub const FOOT_CONTEXT: u32 = 0xd;
/// The UI replay's soft target family (UIREP_FAMILY_TARGET).
pub const FAMILY_TARGET: c_uint = 2;
/// The UI replay's dock family (UIREP_FAMILY_DOCK).
pub const FAMILY_DOCK: c_uint = 16;
/// The UI replay's weapon family (UIREP_FAMILY_WEAPONS).
pub const FAMILY_WEAPONS: c_uint = 32;
/// The UI replay's autopilot family (UIREP_FAMILY_AUTOPILOT).
pub const FAMILY_AUTOPILOT: c_uint = 8;
/// The UI replay's travel family (UIREP_FAMILY_TRAVEL).
pub const FAMILY_TRAVEL: c_uint = 1;
/// The UI replay's missile family (UIREP_FAMILY_MISSILES).
pub const FAMILY_MISSILES: c_uint = 64;
/// The UI replay's flight family (UIREP_FAMILY_FLIGHT).
pub const FAMILY_FLIGHT: c_uint = 512;
/// The UI replay's order queue family (UIREP_FAMILY_QUEUE).
pub const FAMILY_QUEUE: c_uint = 128;

/// pilot_early is armed: a record may end with its ledger.
pub fn pilot_early() -> bool {
    pilot_early_c() != 0
}

/// Slot 1 on foot is armed (pilot_foot).
pub fn foot_armed() -> bool {
    foot_armed_c() != 0
}

/// Slots 2..N on foot are armed (pilot_foot_slots).
pub fn foot_slots_armed() -> bool {
    foot_slots_armed_c() != 0
}

/// The cutscene's keys ride the record (md_fullscreen).
pub fn mfs_key_replayed(kind: c_uint, id: c_int) -> bool {
    mfs_key_replayed_c(kind, id) != 0
}

/// The cover and stance keys ride the record (cover_slots).
pub fn pcov_key_replayed(kind: c_uint, id: c_int) -> bool {
    pcov_key_replayed_c(kind, id) != 0
}

/// The scan mode is armed (scan_mode).
pub fn scan_mode_armed() -> bool {
    scan_mode_armed_c() != 0
}

/// The gate steps X4's per-frame scan progress (scan_mode).
pub fn scan_on() -> bool {
    scan_on_c() != 0
}

/// SETA for every slot is armed (session/seta).
pub fn seta_armed() -> bool {
    seta_armed_c() != 0
}

/// The long-range scan for every slot is armed (scan_long).
pub fn scan_long_armed() -> bool {
    scan_long_armed_c() != 0
}

/// The comm key starts the talk through the UI replay (ui_compslot, its conversation family).
pub fn comm_on() -> bool {
    comm_on_c() != 0
}

/// The teleport keys go the way of the map menu's Teleport (ui_compslot, its claimed TeleportPlayerTo).
pub fn go_on() -> bool {
    go_on_c() != 0
}

/// The wing keys send their order through the UI replay (ui_compslot, its events family).
pub fn wing_on() -> bool {
    wing_on_c() != 0
}

/// Slots 2..N aim with pilot_aim.
pub fn aim_armed() -> bool {
    aim_armed_c() != 0
}

/// pilot_inputs' input delay in ticks.
pub fn delay() -> u32 {
    delay_c()
}

/// Player slot `slot` dropped at proposal tick `tick` (pilot_inputs' presence).
pub fn slot_dropped(slot: u32, tick: u64) -> bool {
    slot_dropped_c(slot, tick) != 0
}

/// The first proposal tick of the slot in table row `row` without its own row (pilot_drop_from).
pub fn drop_from(row: usize) -> u64 {
    drop_from_c(c_uint::try_from(row).expect("row"))
}

/// Player slot `slot` is absent (pilot_inputs' presence).
pub fn slot_absent(slot: u32) -> bool {
    slot_absent_c(slot) != 0
}

/// The last tick of the slot in table row `row` (pilot_until).
pub fn until(row: usize) -> u64 {
    until_c(c_uint::try_from(row).expect("row"))
}

/// The first tick of the slot in table row `row` (pilot_from).
pub fn from(row: usize) -> u64 {
    from_c(c_uint::try_from(row).expect("row"))
}

/// Pilot fire is armed.
pub fn fire_armed() -> bool {
    fire_armed_c() != 0
}

/// The UI replay's scripted secondary trigger for runs without people (pstk_fire2_scripted).
pub fn fire2_scripted() -> bool {
    STATE.fire2_scripted.get() != 0
}

/// pilot_native is live (C's pnat_is_live()).
pub fn native_live() -> bool {
    native_live_c() != 0
}

/// pilot_native is live in stock mode (C's `pnat_is_live() && pnat_mode == PNAT_MODE_STOCK`).
pub fn stock_live() -> bool {
    stock_live_c() != 0
}

/// A pointer at `at` into `value` by the gate's guarded sample read (core/gate.c); false when unreadable.
pub fn sample_address(at: Address, value: &mut Address) -> bool {
    sample_read_address(at, value) != 0
}

/// One byte at `at` into `value` by the guarded sample read; false when unreadable.
pub fn sample_byte(at: Address, value: &mut u8) -> bool {
    sample_read_byte(at, value) != 0
}

/// The first `bytes` (8 at most) at `at` into `value` by the guarded sample read (one read, as C's); false
/// when unreadable (then `value` may be partly written).
pub fn sample_bytes(at: Address, value: &mut [u8; 8], bytes: usize) -> bool {
    assert!(bytes <= value.len(), "sample_bytes: bytes");
    sample_read_bytes(at, value, c_uint::try_from(bytes).expect("sample_bytes: bytes")) != 0
}

/// The name of held setting `i` (C's pstk_held_names, which the tests read).
pub fn held_name(i: usize) -> CText {
    held_name_c(c_uint::try_from(i).expect("held_name: i"))
}

/// X4's response curve evaluator is known (pilot_native's pins found it).
pub fn curve_known() -> bool {
    curve_known_c() != 0
}

/// X4's response curve whose points are at `points`, at `x` (pilot_native's pinned evaluator).
pub fn curve(points: Address, x: f32) -> f32 {
    curve_c(points, x)
}

/// pilot_foot's receipt part (slot 1 on foot) into `out`; its length, 0 when it does not fit.
pub fn foot_frame_text(out: &mut [u8]) -> c_int {
    foot_frame_text_c(out.as_mut_ptr().cast::<c_char>(), out.len())
}

/// pilot_foot_slots' receipt part (slots 2..N on foot) into `out`; its length, 0 when it does not fit.
pub fn foot_slots_frame_text(out: &mut [u8]) -> c_int {
    foot_slots_frame_text_c(out.as_mut_ptr().cast::<c_char>(), out.len())
}

/// SETA's receipt part (session/seta) into `out`; its length, 0 without one, -1 when it does not fit.
pub fn seta_frame_text(out: &mut [u8]) -> c_int {
    seta_frame_text_c(out.as_mut_ptr().cast::<c_char>(), out.len())
}

/// pilot_death is armed.
pub fn death_armed() -> bool {
    death_armed_c() != 0
}

/// This client records its own slot's input (pstk_capturing).
pub fn capturing() -> bool {
    STATE.capturing.get() != 0
}

/// pilot_slots is armed (pslot_armed).
pub fn slots_armed() -> bool {
    slots_armed_c() != 0
}

/// pilot_present is armed (pres_armed).
pub fn present_armed() -> bool {
    present_armed_c() != 0
}

/// pilot_foot_body is armed (pfbody_armed).
pub fn foot_body_armed() -> bool {
    foot_body_armed_c() != 0
}

/// pilot_teleport is armed (ptele_armed).
pub fn teleport_armed() -> bool {
    teleport_armed_c() != 0
}

/// Each player's own flight options for the status row into `out` (pstk_fly_status).
pub fn fly_status(out: &mut [u8]) -> c_int {
    fly_status_c(out.as_mut_ptr().cast::<c_char>(), out.len())
}

/// pilot_stock_view's status fields into `out` (pview_status).
pub fn view_status(out: &mut [u8]) -> c_int {
    view_status_c(out.as_mut_ptr().cast::<c_char>(), out.len())
}

/// pilot_slots' status fields into `out` (pslot_status).
pub fn slots_status(out: &mut [u8]) -> c_int {
    slots_status_c(out.as_mut_ptr().cast::<c_char>(), out.len())
}

/// pilot_present's status fields into `out` (pres_status).
pub fn present_status(out: &mut [u8]) -> c_int {
    present_status_c(out.as_mut_ptr().cast::<c_char>(), out.len())
}

/// pilot_death's status fields into `out` (pdeath_status).
pub fn death_status(out: &mut [u8]) -> c_int {
    death_status_c(out.as_mut_ptr().cast::<c_char>(), out.len())
}

/// pilot_foot's status fields into `out` (pfoot_status).
pub fn foot_status(out: &mut [u8]) -> c_int {
    foot_status_c(out.as_mut_ptr().cast::<c_char>(), out.len())
}

/// Optional ground and door fields return zero when the remaining row is too small.
pub fn ground_status(out: &mut [u8]) -> c_int {
    ground_status_c(out.as_mut_ptr().cast::<c_char>(), out.len())
}

/// The nearest door trigger for each player in the current window.
pub fn door_status(out: &mut [u8]) -> c_int {
    door_status_c(out.as_mut_ptr().cast::<c_char>(), out.len())
}

/// pilot_foot_body's status fields into `out` (pfbody_status).
pub fn foot_body_status(out: &mut [u8]) -> c_int {
    foot_body_status_c(out.as_mut_ptr().cast::<c_char>(), out.len())
}

/// pilot_foot_slots' status fields into `out` (pfslot_status).
pub fn foot_slots_status(out: &mut [u8]) -> c_int {
    foot_slots_status_c(out.as_mut_ptr().cast::<c_char>(), out.len())
}

/// pilot_teleport's status fields into `out` (ptele_status).
pub fn teleport_status(out: &mut [u8]) -> c_int {
    teleport_status_c(out.as_mut_ptr().cast::<c_char>(), out.len())
}

/// The tick of the last replayed frame (pstk_frame_tick).
pub fn frame_tick() -> u64 {
    STATE.frame_tick.get()
}

/// Slot 1's events of that frame (pstk_frame_events).
pub fn frame_events() -> c_uint {
    STATE.frame_events.get()
}

/// Slot 1's record's FNV-1a 64 of that frame (pstk_frame_hash).
pub fn frame_hash() -> u64 {
    STATE.frame_hash.get()
}

/// 1: slot 1 holds its flight controls (pstk_flight).
pub fn flight() -> c_uint {
    STATE.flight.get()
}

/// The control options' hash in the receipt (pstk_settings).
pub fn receipt_settings() -> u64 {
    STATE.settings.get()
}

/// Bit s-1: slot s is a stock slot (pstk_slot_mask).
pub fn slot_mask() -> c_uint {
    STATE.slot_mask.get()
}

/// The slot this client records (pstk_capture_slot).
pub fn capture_slot() -> c_uint {
    STATE.capture_slot.get()
}

/// 1: the slot flown through the canonical player (pstk_slot).
pub fn stock_slot() -> c_uint {
    STATE.slot.get()
}

/// A SPACE edge set slot 1's flight (pstk_flight_known).
pub fn flight_known() -> c_uint {
    STATE.flight_known.get()
}

/// The first captured tick (pstk_capture_start).
pub fn capture_start() -> u64 {
    STATE.capture_start.get()
}

/// The first apply tick staged (pstk_first_apply).
pub fn first_apply() -> u64 {
    STATE.first_apply.get()
}

/// The aim vtable slot is ours (pstk_aim_installed).
pub fn aim_installed() -> c_int {
    STATE.aim_installed.get()
}

/// Slot frame `i`'s tick (pstk_slot_frames[i].tick).
pub fn slot_frame_tick(i: c_uint) -> u64 {
    STATE.slot_frames.at(usize::try_from(i).expect("slot frame")).tick
}

/// Slot frame `i`'s count (pstk_slot_frames[i].r.count).
pub fn slot_frame_count(i: c_uint) -> c_uint {
    STATE.slot_frames.at(usize::try_from(i).expect("slot frame")).r.count
}

/// Slot frame `i`'s hash (pstk_slot_frames[i].hash).
pub fn slot_frame_hash(i: c_uint) -> u64 {
    STATE.slot_frames.at(usize::try_from(i).expect("slot frame")).hash
}

/// Slot frame `i`'s flight (pstk_slot_frames[i].flight).
pub fn slot_frame_flight(i: c_uint) -> c_uint {
    STATE.slot_frames.at(usize::try_from(i).expect("slot frame")).flight
}

/// The counter pstk_recorded (C's volatile read).
pub fn recorded() -> i64 {
    STATE.recorded.load(Ordering::Relaxed)
}

/// The counter pstk_dropped (C's volatile read).
pub fn dropped() -> i64 {
    STATE.dropped.load(Ordering::Relaxed)
}

/// The counter pstk_replayed (C's volatile read).
pub fn replayed() -> i64 {
    STATE.replayed.load(Ordering::Relaxed)
}

/// The counter pstk_records (C's volatile read).
pub fn records() -> i64 {
    STATE.records.load(Ordering::Relaxed)
}

/// The counter pstk_staged_count (C's volatile read).
pub fn staged_count() -> i64 {
    STATE.staged_count.load(Ordering::Relaxed)
}

/// The counter pstk_space_local (C's volatile read).
pub fn space_local() -> i64 {
    STATE.space_local.load(Ordering::Relaxed)
}

/// The counter pstk_space_replayed (C's volatile read).
pub fn space_replayed() -> i64 {
    STATE.space_replayed.load(Ordering::Relaxed)
}

/// The counter pstk_cursor_calls (C's volatile read).
pub fn cursor_calls() -> i64 {
    STATE.cursor_calls.load(Ordering::Relaxed)
}

/// The counter pstk_injected (C's volatile read).
pub fn injected() -> i64 {
    STATE.injected.load(Ordering::Relaxed)
}

/// The counter pstk_unfocused (C's volatile read).
pub fn unfocused() -> i64 {
    STATE.unfocused.load(Ordering::Relaxed)
}

/// The counter pstk_overflows (C's volatile read).
pub fn overflows() -> i64 {
    STATE.overflows.load(Ordering::Relaxed)
}

/// The counter pstk_max_events (C's volatile read).
pub fn max_events() -> i64 {
    STATE.max_events.load(Ordering::Relaxed)
}

/// The counter pstk_aim_calls (C's volatile read).
pub fn aim_calls() -> i64 {
    STATE.aim_calls.load(Ordering::Relaxed)
}

/// The counter pstk_aim_replaced (C's volatile read).
pub fn aim_replaced() -> i64 {
    STATE.aim_replaced.load(Ordering::Relaxed)
}

/// The counter pstk_aim_neutral (C's volatile read).
pub fn aim_neutral() -> i64 {
    STATE.aim_neutral.load(Ordering::Relaxed)
}

/// The counter pstk_aim_samples (C's volatile read).
pub fn aim_samples() -> i64 {
    STATE.aim_samples.load(Ordering::Relaxed)
}

/// The counter pstk_aim_sample_failures (C's volatile read).
pub fn aim_sample_failures() -> i64 {
    STATE.aim_sample_failures.load(Ordering::Relaxed)
}

/// The counter pstk_aim_foreign (C's volatile read).
pub fn aim_foreign() -> i64 {
    STATE.aim_foreign.load(Ordering::Relaxed)
}

/// The counter pstk_cursor_unfocused (C's volatile read).
pub fn cursor_unfocused() -> i64 {
    STATE.cursor_unfocused.load(Ordering::Relaxed)
}

/// The counter pstk_aim_unfocused (C's volatile read).
pub fn aim_unfocused() -> i64 {
    STATE.aim_unfocused.load(Ordering::Relaxed)
}

/// The counter pstk_local_unfocused (C's volatile read).
pub fn local_unfocused() -> i64 {
    STATE.local_unfocused.load(Ordering::Relaxed)
}

/// C's `pstk_max_events = events` (a plain store).
pub fn max_events_set(events: i64) {
    STATE.max_events.store(events, Ordering::Relaxed);
}

/// C's `InterlockedIncrement64(&pstk_overflows)`.
pub fn count_overflow() {
    STATE.overflows.fetch_add(1, Ordering::SeqCst);
}

/// C's `InterlockedIncrement64(&pstk_recorded)`.
pub fn count_recorded() {
    STATE.recorded.fetch_add(1, Ordering::SeqCst);
}

/// pstk_frame_text for C: `capacity` bytes at `out`.
fn frame_text_c(out: *mut c_char, capacity: usize) -> c_int {
    assert!(!out.is_null() || capacity == 0, "pstk_frame_text: out");
    frame_text(slice_mut(out.cast::<u8>(), capacity))
}

/// pstk_status for C: `capacity` bytes at `out`.
fn status_c(out: *mut c_char, capacity: usize) -> c_int {
    assert!(!out.is_null() || capacity == 0, "pstk_status: out");
    status(slice_mut(out.cast::<u8>(), capacity))
}

/// pstk_release_record for C: C writes the record first (a NULL faults).
fn release_record_c(slot: c_uint, r: *mut Record) -> c_uint {
    assert!(!r.is_null(), "pstk_release_record: r");
    release_record(slot, &mut slice_mut(r, 1)[0])
}

/// pstk_local_keys_text for C: `capacity` bytes at `out` (C writes nothing at a capacity of 0).
fn local_keys_text_c(out: *mut c_char, capacity: usize) {
    assert!(!out.is_null() || capacity == 0, "pstk_local_keys_text: out");
    local_keys_text(slice_mut(out.cast::<u8>(), capacity));
}

/// pstk_encode for C: the record C points at into `out` (C writes no more than the record's length).
fn encode_c(r: *const Record, out: *mut u8) -> c_uint {
    let r = refer(r).expect("pstk_encode: r");
    let n = encode(r, slice_mut(out, encoded_length(r)));
    c_uint::try_from(n).expect("pstk_encode: length")
}

/// pstk_decode for C: `length` bytes at `input` into the record C points at. C reads `input` only from a length
/// of the head on (a NULL there faults) and writes the record only past the head's checks (a NULL there faults).
fn decode_c(input: *const u8, length: c_uint, r: *mut Record) -> c_int {
    let length = usize::try_from(length).expect("pstk_decode: length");
    assert!(!input.is_null() || length < HEAD, "pstk_decode: input");
    let input = slice(input, length);
    if r.is_null() {
        assert!(!head_ok(input), "pstk_decode: r");
        return 0;
    }
    flag(decode(input, &mut slice_mut(r, 1)[0]))
}

/// pstk_fnv for C: `n` bytes at `b` (C reads them: a NULL with bytes faults).
fn fnv_c(b: *const u8, n: usize, h: u64) -> u64 {
    assert!(!b.is_null() || n == 0, "pstk_fnv: b");
    fnv(slice(b, n), h)
}

/// pstk_listed for C: a C id list by pointer and count (a NULL list with a count faults, as C's first read).
fn listed_c(list: *const u16, count: c_uint, id: c_int) -> c_int {
    assert!(!list.is_null() || count == 0, "pstk_listed: list");
    flag(listed(slice(list, usize::try_from(count).expect("pstk_listed: count")), id))
}

x4::c_api! {
    module "players/input/pilot_stock" prefix x4pstk;
    state {
        pstk_held_states: [[u32; PSTK_REPLAY_STATES]; PILOT_SLOTS] = STATE.held_states;
        pstk_held_ranges: [[u32; PSTK_REPLAY_RANGES]; PILOT_SLOTS] = STATE.held_ranges;
        pstk_picks: [PickState; PILOT_SLOTS] = STATE.picks;
        pstk_releases: Volatile<i64> = STATE.releases;
        pstk_released_events: Volatile<i64> = STATE.released_events;
        pstk_capture_ms: u64 = STATE.capture_ms;
        pstk_hold_ms: u64 = STATE.hold_ms;
        pstk_hitches: Volatile<i64> = STATE.hitches;
        pstk_focus_forced: c_int = STATE.focus_forced;
        pstk_local_keys: [LocalKey; PSTK_LOCAL_KEYS] = STATE.local_keys;
        pstk_local_key_count: u64 = STATE.local_key_count;
        pstk_local_ranges: Volatile<i64> = STATE.local_ranges;
        pstk_local_pressed: Volatile<i64> = STATE.local_pressed;
        pstk_held_set: c_int = STATE.held_set;
        pstk_held_back: Volatile<i64> = STATE.held_back;
        pstk_held_last: CText = STATE.held_last;
        pstk_capturing: c_int = STATE.capturing;
        pstk_slot: c_uint = STATE.slot;
        pstk_capture_slot: c_uint = STATE.capture_slot;
        pstk_slot_mask: c_uint = STATE.slot_mask;
        pstk_replay_phase: Volatile<c_long> = STATE.replay_phase;
        pstk_cursor_live: [f32; 3] = STATE.cursor_live;
        pstk_cursor_live_set: c_int = STATE.cursor_live_set;
        pstk_local_active: c_int = STATE.local_active;
        pstk_cursor_script: [f32; 3] = STATE.cursor_script;
        pstk_cursor_scripted: c_int = STATE.cursor_scripted;
        pstk_ring: [[Staged; PSTK_RING]; PILOT_SLOTS] = STATE.ring;
        pstk_slot_frames: [SlotFrame; PILOT_SLOTS] = STATE.slot_frames;
        pstk_locals: [Local; PSTK_RING] = STATE.locals;
        pstk_cursor_replay: [f32; 3] = STATE.cursor_replay;
        pstk_cursor_tick: u64 = STATE.cursor_tick;
        pstk_capture_start: u64 = STATE.capture_start;
        pstk_first_apply: u64 = STATE.first_apply;
        pstk_frame_tick: u64 = STATE.frame_tick;
        pstk_frame_hash: u64 = STATE.frame_hash;
        pstk_settings: u64 = STATE.settings;
        pstk_frame_events: c_uint = STATE.frame_events;
        pstk_flight: c_uint = STATE.flight;
        pstk_flight_known: c_uint = STATE.flight_known;
        pstk_recorded: Volatile<i64> = STATE.recorded;
        pstk_dropped: Volatile<i64> = STATE.dropped;
        pstk_replayed: Volatile<i64> = STATE.replayed;
        pstk_records: Volatile<i64> = STATE.records;
        pstk_staged_count: Volatile<i64> = STATE.staged_count;
        pstk_space_local: Volatile<i64> = STATE.space_local;
        pstk_space_replayed: Volatile<i64> = STATE.space_replayed;
        pstk_cursor_calls: Volatile<i64> = STATE.cursor_calls;
        pstk_injected: Volatile<i64> = STATE.injected;
        pstk_overflows: Volatile<i64> = STATE.overflows;
        pstk_max_events: Volatile<i64> = STATE.max_events;
        pstk_unfocused: Volatile<i64> = STATE.unfocused;
        pstk_cursor_unfocused: Volatile<i64> = STATE.cursor_unfocused;
        pstk_aim_unfocused: Volatile<i64> = STATE.aim_unfocused;
        pstk_local_unfocused: Volatile<i64> = STATE.local_unfocused;
        pstk_quiet_kept: Volatile<i64> = STATE.quiet_kept;
        pstk_fire_tick: [u64; PILOT_SLOTS] = STATE.fire_tick;
        pstk_fire_on: [u8; PILOT_SLOTS] = STATE.fire_on;
        pstk_fire2_on: [u8; PILOT_SLOTS] = STATE.fire2_on;
        pstk_fire2_scripted: c_int = STATE.fire2_scripted;
        pstk_aim_replay: [f32; 3] = STATE.aim_replay;
        pstk_aim_steer_replay: u8 = STATE.aim_steer_replay;
        pstk_aim_valid_replay: c_int = STATE.aim_valid_replay;
        pstk_aim_installed: c_int = STATE.aim_installed;
        pstk_aim_tick: u64 = STATE.aim_tick;
        pstk_own_options: c_int = STATE.own_options;
        pstk_aim_on: Volatile<c_long> = STATE.aim_on;
        pstk_aim_calls: Volatile<i64> = STATE.aim_calls;
        pstk_aim_replaced: Volatile<i64> = STATE.aim_replaced;
        pstk_aim_neutral: Volatile<i64> = STATE.aim_neutral;
        pstk_aim_samples: Volatile<i64> = STATE.aim_samples;
        pstk_aim_sample_failures: Volatile<i64> = STATE.aim_sample_failures;
        pstk_aim_foreign: Volatile<i64> = STATE.aim_foreign;
        pstk_aim_scoped: Volatile<i64> = STATE.aim_scoped;
    }
    functions {
        fn pstk_settings_hold(base: Address) = settings_hold(base);
        fn pstk_settings_after_ui() = settings_after_ui();
        fn pstk_settings_poke(i: c_uint) -> CText = settings_poke(i);
        fn pstk_settings_using(base: Address) -> u64 = settings_using(base);
        fn pstk_frame_text(out: *mut c_char, capacity: usize) -> c_int = frame_text_c(out, capacity);
        fn pstk_status(out: *mut c_char, capacity: usize) -> c_int = status_c(out, capacity);
        fn pstk_hitch_mark(now: u64) -> u8 = hitch_mark(now);
        fn pstk_one_way_bits(value: u32) -> u32 = one_way_bits(value);
        fn pflook_merge(id: c_uint, value: f32) -> c_int = merge_look(id, value);
        fn pstk_record_event(kind: c_uint, id: c_uint, value: u32) -> c_int =
            flag(record_event(kind, id, value));
        fn pstk_focused() -> c_int = flag(focused());
        fn pstk_takes(kind: c_uint) -> c_int = flag(takes(kind));
        fn pstk_is_fire(kind: c_uint, id: c_int) -> c_int = flag(is_fire(kind, id));
        fn pstk_engages(kind: c_uint, value: u32) -> c_int = flag(engages(kind, value));
        fn pstk_local_note(kind: c_uint, id: c_int, scripted: c_int) = local_note(kind, id, scripted != 0);
        fn pstk_local_keys_text(out: *mut c_char, capacity: usize) = local_keys_text_c(out, capacity);
        fn pstk_hold(slot: c_uint, x: *const Event) = hold(slot, refer(x).expect("pstk_hold: x"));
        fn pstk_release_record(slot: c_uint, r: *mut Record) -> c_uint = release_record_c(slot, r);
        fn pstk_pick_replay(slot: c_uint, tick: u64, r: *const Record) = pick_replay(slot, tick, refer(r));
        fn pstk_fire2_held() -> c_int = flag(fire2_held());
        fn pstk_release_due(slot: c_uint, tick: u64) -> c_int = flag(release_due(slot, tick));
        fn pstk_encode(r: *const Record, out: *mut u8) -> c_uint = encode_c(r, out);
        fn pstk_decode(input: *const u8, length: c_uint, r: *mut Record) -> c_int = decode_c(input, length, r);
        fn pstk_fnv(b: *const u8, n: usize, h: u64) -> u64 = fnv_c(b, n, h);
        fn pstk_listed(list: *const u16, count: c_uint, id: c_int) -> c_int = listed_c(list, count, id);
        fn pstk_verdict(kind: c_uint, id: c_int) -> c_uint = verdict(kind, id);
        fn pstk_verdict_slot(kind: c_uint, id: c_int, slot: c_uint) -> c_uint = verdict_slot(kind, id, slot);
        fn pstk_slot_record_ok(r: *const Record, slot: c_uint) -> c_int =
            flag(slot_record_ok(refer(r).expect("pstk_slot_record_ok: r"), slot));
    }
    imports {
        fn fire_armed_c() -> c_int = "pfire_armed != 0";
        fn fire_buttons() -> u8 = "pnat_fire_buttons()";
        fn issued_tick() -> u64 = "(uint64_t)stats.issued";
        fn delay_c() -> c_uint = "pilot_delay";
        fn slot_dropped_c(slot: c_uint, tick: u64) -> c_int = "pilot_slot_dropped(slot, tick)";
        fn drop_from_c(i: c_uint) -> u64 = "pilot_drop_from[i]";
        fn slot_absent_c(slot: c_uint) -> c_int = "pilot_slot_absent(slot)";
        fn until_c(i: c_uint) -> u64 = "pilot_until[i]";
        fn from_c(i: c_uint) -> u64 = "pilot_from[i]";
        fn pilot_early_c() -> c_int = "pilot_early != 0";
        fn foot_armed_c() -> c_int = "pfoot_armed != 0";
        fn foot_slots_armed_c() -> c_int = "pfslot_armed != 0";
        fn foot_id(kind: c_uint, id: c_int) -> c_uint = "pfoot_id(kind, id)";
        fn mfs_key_replayed_c(kind: c_uint, id: c_int) -> c_int = "mfs_key_replayed(kind, id)";
        fn pcov_key_replayed_c(kind: c_uint, id: c_int) -> c_int = "pcov_key_replayed(kind, id)";
        fn families() -> c_uint = "uirep_families";
        fn scan_mode_armed_c() -> c_int = "scm_armed != 0";
        fn scan_on_c() -> c_int = "scm_scan_on != 0";
        fn seta_armed_c() -> c_int = "seta_armed != 0";
        fn scan_long_armed_c() -> c_int = "scl_armed != 0";
        fn comm_on_c() -> c_int = "uics_comm_on()";
        fn go_on_c() -> c_int = "uics_go_on()";
        fn wing_on_c() -> c_int = "uics_wing_on()";
        fn aim_armed_c() -> c_int = "paim_armed != 0";
        fn native_live_c() -> c_int = "pnat_is_live()";
        fn stock_live_c() -> c_int = "pnat_is_live() && pnat_mode == PNAT_MODE_STOCK";
        fn native_base() -> Address = "pnat_base";
        fn sample_read_address(at: Address, value: &mut Address) -> c_int = "sample_read(at, value, 8)";
        fn sample_read_byte(at: Address, value: &mut u8) -> c_int = "sample_read(at, value, 1)";
        fn sample_read_bytes(at: Address, value: &mut [u8; 8], bytes: c_uint) -> c_int =
            "sample_read(at, value, bytes)";
        fn held_name_c(i: c_uint) -> CText = "pstk_held_names[i]";
        fn curve_known_c() -> c_int = "pstk_fn.curve != 0";
        fn curve_c(points: Address, x: f32) -> f32 = "pstk_fn.curve(points, x)";
        fn death_armed_c() -> c_int = "pdeath_armed != 0";
        fn death_dead() -> c_uint = "pdeath_dead";
        fn foot_frame_text_c(out: *mut c_char, capacity: usize) -> c_int = "pfoot_frame_text(out, capacity)";
        fn foot_slots_frame_text_c(out: *mut c_char, capacity: usize) -> c_int =
            "pfslot_frame_text(out, capacity)";
        fn seta_frame_text_c(out: *mut c_char, capacity: usize) -> c_int = "seta_frame_text(out, capacity)";
        fn build_count() -> c_uint = "pstk_build.count";
        fn build_count_set(count: c_uint) = "(void)(pstk_build.count = count)";
        fn build_event_kind(i: c_uint) -> u8 = "pstk_build.events[i].kind";
        fn build_event_id(i: c_uint) -> u16 = "pstk_build.events[i].id";
        fn build_event_value(i: c_uint) -> u32 = "pstk_build.events[i].value";
        fn build_event_kind_set(i: c_uint, kind: u8) = "(void)(pstk_build.events[i].kind = kind)";
        fn build_event_id_set(i: c_uint, id: u16) = "(void)(pstk_build.events[i].id = id)";
        fn build_event_value_set(i: c_uint, value: u32) = "(void)(pstk_build.events[i].value = value)";
        fn fail_overflow() = "pstk_async_fail(\"stock_overflow\")";
        fn menu_hold_on() -> c_int = "pstk_menu_hold_on";
        fn menu_holds() -> i64 = "pstk_menu_holds";
        // The keys X4 handed over, and the last one's tick, kind and id (c_kept_dispatch_run.h).
        fn keys_handed() -> i64 = "pstk_keys_handed";
        fn key_tick() -> u64 = "pstk_key_tick";
        fn key_kind() -> c_uint = "pstk_key_kind";
        fn key_id() -> c_int = "pstk_key_id";
        fn menu_hold_ends() -> i64 = "pstk_menu_hold_ends";
        fn axis_recorded() -> i64 = "pstk_axis_recorded";
        fn axis_zeroed() -> i64 = "pstk_axis_zeroed";
        fn cursor_own() -> i64 = "pstk_cursor_own";
        fn direct_kept() -> i64 = "pstk_direct_kept";
        fn direct_read() -> i64 = "pstk_direct_read";
        fn slots_armed_c() -> c_int = "pslot_armed != 0";
        fn present_armed_c() -> c_int = "pres_armed != 0";
        fn foot_body_armed_c() -> c_int = "pfbody_armed != 0";
        fn teleport_armed_c() -> c_int = "ptele_armed != 0";
        fn fly_status_c(out: *mut c_char, capacity: usize) -> c_int = "pstk_fly_status(out, capacity)";
        fn view_status_c(out: *mut c_char, capacity: usize) -> c_int = "pview_status(out, capacity)";
        fn slots_status_c(out: *mut c_char, capacity: usize) -> c_int = "pslot_status(out, capacity)";
        fn present_status_c(out: *mut c_char, capacity: usize) -> c_int = "pres_status(out, capacity)";
        fn death_status_c(out: *mut c_char, capacity: usize) -> c_int = "pdeath_status(out, capacity)";
        fn foot_status_c(out: *mut c_char, capacity: usize) -> c_int = "pfoot_status(out, capacity)";
        fn ground_status_c(out: *mut c_char, capacity: usize) -> c_int = "pfground_status(out, capacity)";
        fn door_status_c(out: *mut c_char, capacity: usize) -> c_int = "pfwhy_status(out, capacity)";
        fn foot_body_status_c(out: *mut c_char, capacity: usize) -> c_int = "pfbody_status(out, capacity)";
        fn foot_slots_status_c(out: *mut c_char, capacity: usize) -> c_int = "pfslot_status(out, capacity)";
        fn teleport_status_c(out: *mut c_char, capacity: usize) -> c_int = "ptele_status(out, capacity)";
    }
    constants {
        PILOT_SLOTS = PILOT_SLOTS;
        PSTK_REPLAY_STATES = REPLAY_STATE_COUNT;
        PSTK_REPLAY_RANGES = REPLAY_RANGE_COUNT;
        PSTK_VERSION = VERSION;
        PSTK_HEAD = HEAD;
        PSTK_EVENT = EVENT;
        PSTK_EVENTS_MAX = EVENTS_MAX;
        PSTK_BYTES_MAX = BYTES_MAX;
        PSTK_FLAG_ACTIVE = FLAG_ACTIVE;
        PSTK_FLAG_CURSOR = FLAG_CURSOR;
        PSTK_FLAG_AIM = FLAG_AIM;
        PSTK_FLAG_VIEW = FLAG_VIEW;
        PSTK_FLAG_FIRE = FLAG_FIRE;
        PSTK_FLAG_FIRE2 = FLAG_FIRE2;
        PSTK_FLAG_PICK = FLAG_PICK;
        PSTK_FLAG_HITCH = FLAG_HITCH;
        PSTK_FLAGS_KNOWN = FLAGS_KNOWN;
        PSTK_PICK = PICK;
        PSTK_PICK_EVENTS_MAX = PICK_EVENTS_MAX;
        PSTK_DOMAIN = DOMAIN;
        PSTK_ACTION_STOP = ACTION_STOP;
        PSTK_ACTION_SETA = ACTION_SETA;
        PSTK_SETA_REASONS = SETA_REASONS;
        PSTK_HITCH_MS = HITCH_MS;
        PSTK_LOCAL_KEYS = LOCAL_KEYS;
        PSTK_HELD = HELD;
        PSTK_ACTION = KIND_ACTION;
        PSTK_STATE = KIND_STATE;
        PSTK_RANGE = KIND_RANGE;
        PSTK_SPACE = KIND_SPACE;
        PSTK_LOCAL = LOCAL;
        PSTK_REPLAY = REPLAY;
        PSTK_REFUSE = REFUSE;
        PAIM_STEER_MANUAL = STEER_MANUAL;
        PAIM_STEER_ASSIST = STEER_ASSIST;
        PSTK_FLY_SHIFT = FLY_SHIFT;
        PSTK_FLY_NO_ROLL = FLY_NO_ROLL;
        PSTK_FLY_NO_AVOID = FLY_NO_AVOID;
        PSTK_FLY_BOOST_TOGGLE = FLY_BOOST_TOGGLE;
        PSTK_FLY_MENU_STOPS = FLY_MENU_STOPS;
        PSTK_FLY_KNOWN = FLY_KNOWN;
        PSTK_KEY_AUTO_ROLL = KEY_AUTO_ROLL;
        PSTK_KEY_AIM_ASSIST = KEY_AIM_ASSIST;
        PFOOT_WALK_ID = FOOT_WALK_ID;
        PFOOT_SPLIT_ID = FOOT_SPLIT_ID;
        PFOOT_REFUSE_ID = FOOT_REFUSE_ID;
        PFOOT_GET_UP = FOOT_GET_UP;
        PFOOT_SEAT_CLICK = FOOT_SEAT_CLICK;
        PFOOT_CONTEXT = FOOT_CONTEXT;
        UIREP_FAMILY_TARGET = FAMILY_TARGET;
        UIREP_FAMILY_DOCK = FAMILY_DOCK;
        UIREP_FAMILY_WEAPONS = FAMILY_WEAPONS;
        UIREP_FAMILY_AUTOPILOT = FAMILY_AUTOPILOT;
        UIREP_FAMILY_TRAVEL = FAMILY_TRAVEL;
        UIREP_FAMILY_MISSILES = FAMILY_MISSILES;
        UIREP_FAMILY_QUEUE = FAMILY_QUEUE;
        UIREP_FAMILY_FLIGHT = FAMILY_FLIGHT;
    }
    layouts {
        type pstk_event = Event { kind: kind, id: id, value: value };
        type pstk_local_key = LocalKey { tick: tick, id: id, kind: kind, scripted: scripted };
        type pstk_staged = Staged { tick: tick, length: length, present: present, bytes: bytes };
        type pstk_local = Local { capture: capture, apply: apply, length: length, used: used, bytes: bytes };
        type pstk_slot_frame = SlotFrame { tick: tick, hash: hash, r: r, flight: flight,
                                           flight_known: flight_known };
        type pstk_pick_state = PickState { tick: tick, pick: pick, point: point, vector: vector, distance: distance };
        type pstk_record = Record { flags: flags, capture16: capture16, cursor: cursor, aim: aim, steer: steer,
                                    view: view, fov: fov, target: target, count: count, events: events, pick: pick,
                                    pick_point: pick_point, pick_vector: pick_vector,
                                    pick_distance: pick_distance, has_ledger: has_ledger, fly: fly,
                                    ledger: ledger };
    }
    c_includes {
        "players/input/pilot_stock/c_kept_verdict.h";
        "players/input/pilot_stock/c_kept_handlers.h";
        "players/input/pilot_stock/c_kept_aim_sample.h";
        "players/input/pilot_stock/c_kept_flight.h";
        "players/input/pilot_stock/c_kept_capture.h";
        "players/input/pilot_stock/c_kept_item_keys.h";
        "players/input/pilot_stock/c_kept_dispatch.h";
        "players/input/pilot_stock/c_kept_dispatch_run.h";
        "players/input/pilot_stock/c_kept_space.h";
        "players/input/pilot_stock/c_kept_cursor_aim.h";
        "players/input/pilot_stock/c_kept_scripted.h";
        "players/input/pilot_stock/c_kept_replay.h";
    }
}
