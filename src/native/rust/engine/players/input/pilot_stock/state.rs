//! The module's state (C's pstk_* statics under their C names in c_api.rs: pilot_native's arm clears them,
//! pilot_join copies the rings and tables whole, the kept C parts, the neighbours and the tests read and
//! write them; the held settings' values are Rust's own). C keeps three
//! (players/input/pilot_stock/c_shared.h): X4's functions (pstk_fn, which pilot_native's pins fill), the
//! scope slot (pilot_foot declares it too) and the tick being captured (pstk_build, the capture's). Owner:
//! the replay in path_release, the capture in the Lua step, the dispatch on the frame thread; the arm before
//! the first tick.
use core::ffi::{c_int, c_uint};

use x4::{AtomicI32, AtomicI64, CText, Cell};

use super::c_api::PILOT_SLOTS;
use super::types::{
    HELD, LOCAL_KEYS, Local, LocalKey, PickState, REPLAY_RANGE_COUNT, REPLAY_STATE_COUNT, RING, SlotFrame,
    Staged,
};

/// The ported parts' state.
#[repr(C, align(16))]
pub struct State {
    /// Each slot's last replayed value of every replayable state id (pstk_held_states).
    pub held_states: Cell<[[u32; REPLAY_STATE_COUNT]; PILOT_SLOTS]>,
    /// Each slot's last replayed value of every replayable range id (pstk_held_ranges).
    pub held_ranges: Cell<[[u32; REPLAY_RANGE_COUNT]; PILOT_SLOTS]>,
    /// Each slot's camera pick of the replayed tick (pstk_picks; pilot_bomb reads it).
    pub picks: Cell<[PickState; PILOT_SLOTS]>,
    /// Release records made (Interlocked; pstk_releases).
    pub releases: AtomicI64,
    /// Events in them (Interlocked; pstk_released_events).
    pub released_events: AtomicI64,
    /// The wall time of this client's last capture (pstk_capture_ms; the tests set it).
    pub capture_ms: Cell<u64>,
    /// The wall time of this client's last save (pstk_hold_ms; session/join writes it).
    pub hold_ms: Cell<u64>,
    /// Stall marks made (Interlocked; pstk_hitches).
    pub hitches: AtomicI64,
    /// The tests' focus: 1 focused, -1 not, 0 the real window (pstk_focus_forced).
    pub focus_forced: Cell<c_int>,
    /// Keys that counted although Windows does not name our window.
    pub front_other: AtomicI64,
    /// Ranges (sticks) that did.
    pub front_ranges: AtomicI64,
    /// The last local keys, a ring (pstk_local_keys).
    pub local_keys: Cell<[LocalKey; LOCAL_KEYS]>,
    /// Local keys noted (pstk_local_key_count).
    pub local_key_count: Cell<u64>,
    /// Local ranges run (Interlocked; pstk_local_ranges).
    pub local_ranges: AtomicI64,
    /// Scripted local presses (Interlocked; pstk_local_pressed; the scripted part counts them).
    pub local_pressed: AtomicI64,
    /// The session's value of each held setting, noted at the first hold (pstk_held_values; the first bytes).
    pub held_values: Cell<[[u8; 8]; HELD]>,
    /// The values are noted (pstk_held_set; pilot_native's arm and the tests clear it).
    pub held_set: Cell<c_int>,
    /// Values put back (Interlocked; pstk_held_back).
    pub held_back: AtomicI64,
    /// The name of the last one put back (pstk_held_last; "-" before any).
    pub held_last: Cell<CText>,
    /// This client records its own slot's input (pstk_capturing).
    pub capturing: Cell<c_int>,
    /// 1: the slot flown through the canonical player (pstk_slot).
    pub slot: Cell<c_uint>,
    /// The slot this client records, 1 in slot-1 mode (pstk_capture_slot).
    pub capture_slot: Cell<c_uint>,
    /// Bit s-1: slot s is flown through the stock path (pstk_slot_mask).
    pub slot_mask: Cell<c_uint>,
    /// 1 while the gate's frame replays this step's records (Interlocked; pstk_replay_phase).
    pub replay_phase: AtomicI32,
    /// This client's cursor steering outputs of the frame (pstk_cursor_live).
    pub cursor_live: Cell<[f32; 3]>,
    /// `cursor_live` holds a frame's values (pstk_cursor_live_set).
    pub cursor_live_set: Cell<c_int>,
    /// This client's last SPACE state, -1 unknown (pstk_local_active).
    pub local_active: Cell<c_int>,
    /// The tests' cursor steering for the next record (pstk_cursor_script).
    pub cursor_script: Cell<[f32; 3]>,
    /// `cursor_script` is set (test only: gate.pilot_stock_cursor; pstk_cursor_scripted).
    pub cursor_scripted: Cell<c_int>,
    /// Each slot's staged records by apply tick % RING (pstk_ring).
    pub ring: Cell<[[Staged; RING]; PILOT_SLOTS]>,
    /// Slots 2..N: this tick's record, replayed in the slot's scope (pstk_slot_frames).
    pub slot_frames: Cell<[SlotFrame; PILOT_SLOTS]>,
    /// This client's captured records by capture tick % RING (pstk_locals).
    pub locals: Cell<[Local; RING]>,
    /// The replayed cursor steering of this tick (pstk_cursor_replay).
    pub cursor_replay: Cell<[f32; 3]>,
    /// The tick of `cursor_replay` (pstk_cursor_tick).
    pub cursor_tick: Cell<u64>,
    /// The first captured tick (pstk_capture_start).
    pub capture_start: Cell<u64>,
    /// The first apply tick staged (pstk_first_apply).
    pub first_apply: Cell<u64>,
    /// The tick of the last replayed frame (pstk_frame_tick).
    pub frame_tick: Cell<u64>,
    /// Slot 1's record's FNV-1a 64 of that frame (pstk_frame_hash).
    pub frame_hash: Cell<u64>,
    /// The control options' hash in the receipt (pstk_settings).
    pub settings: Cell<u64>,
    /// Slot 1's events of that frame (pstk_frame_events).
    pub frame_events: Cell<c_uint>,
    /// 1: slot 1 holds its flight controls (pstk_flight).
    pub flight: Cell<c_uint>,
    /// A SPACE edge set `flight` (pstk_flight_known).
    pub flight_known: Cell<c_uint>,
    /// The status row's counter (Interlocked; pstk_recorded).
    pub recorded: AtomicI64,
    /// The status row's counter (Interlocked; pstk_dropped).
    pub dropped: AtomicI64,
    /// The status row's counter (Interlocked; pstk_replayed).
    pub replayed: AtomicI64,
    /// The status row's counter (Interlocked; pstk_records).
    pub records: AtomicI64,
    /// The status row's counter (Interlocked; pstk_staged_count).
    pub staged_count: AtomicI64,
    /// The status row's counter (Interlocked; pstk_space_local).
    pub space_local: AtomicI64,
    /// The status row's counter (Interlocked; pstk_space_replayed).
    pub space_replayed: AtomicI64,
    /// The status row's counter (Interlocked; pstk_cursor_calls).
    pub cursor_calls: AtomicI64,
    /// The status row's counter (Interlocked; pstk_injected).
    pub injected: AtomicI64,
    /// The status row's counter (Interlocked; pstk_overflows).
    pub overflows: AtomicI64,
    /// The status row's counter (Interlocked; pstk_max_events).
    pub max_events: AtomicI64,
    /// The status row's counter (Interlocked; pstk_unfocused).
    pub unfocused: AtomicI64,
    /// The status row's counter (Interlocked; pstk_cursor_unfocused).
    pub cursor_unfocused: AtomicI64,
    /// The status row's counter (Interlocked; pstk_aim_unfocused).
    pub aim_unfocused: AtomicI64,
    /// The status row's counter (Interlocked; pstk_local_unfocused).
    pub local_unfocused: AtomicI64,
    /// Quiet proposal ticks that preserved events for the next record.
    pub quiet_kept: AtomicI64,
    /// The trigger of the record applied at each slot's last tick (pstk_fire_tick).
    pub fire_tick: Cell<[u64; PILOT_SLOTS]>,
    /// Each slot's primary trigger held (pstk_fire_on).
    pub fire_on: Cell<[u8; PILOT_SLOTS]>,
    /// Each slot's secondary trigger held (pstk_fire2_on).
    pub fire2_on: Cell<[u8; PILOT_SLOTS]>,
    /// A scripted secondary trigger for runs without people (pstk_fire2_scripted).
    pub fire2_scripted: Cell<c_int>,
    /// The replayed aim sample of this tick (pstk_aim_replay).
    pub aim_replay: Cell<[f32; 3]>,
    /// Its steering byte (pstk_aim_steer_replay).
    pub aim_steer_replay: Cell<u8>,
    /// The sample is valid (pstk_aim_valid_replay).
    pub aim_valid_replay: Cell<c_int>,
    /// The aim vtable slot is ours (pstk_aim_installed).
    pub aim_installed: Cell<c_int>,
    /// The tick of `aim_replay` (pstk_aim_tick).
    pub aim_tick: Cell<u64>,
    /// The aim assist words and "shoot at the cursor" are each player's own (pstk_own_options).
    pub own_options: Cell<c_int>,
    /// The aim hook acts (Interlocked; pstk_aim_on).
    pub aim_on: AtomicI32,
    /// The aim hook's counter (Interlocked; pstk_aim_calls).
    pub aim_calls: AtomicI64,
    /// The aim hook's counter (Interlocked; pstk_aim_replaced).
    pub aim_replaced: AtomicI64,
    /// The aim hook's counter (Interlocked; pstk_aim_neutral).
    pub aim_neutral: AtomicI64,
    /// The aim hook's counter (Interlocked; pstk_aim_samples).
    pub aim_samples: AtomicI64,
    /// The aim hook's counter (Interlocked; pstk_aim_sample_failures).
    pub aim_sample_failures: AtomicI64,
    /// The aim hook's counter (Interlocked; pstk_aim_foreign).
    pub aim_foreign: AtomicI64,
    /// The aim hook's counter (Interlocked; pstk_aim_scoped).
    pub aim_scoped: AtomicI64,
}

/// The one instance.
pub static STATE: State = State {
    held_states: Cell::new([[0; REPLAY_STATE_COUNT]; PILOT_SLOTS]),
    held_ranges: Cell::new([[0; REPLAY_RANGE_COUNT]; PILOT_SLOTS]),
    picks: Cell::new(
        [PickState { tick: 0, pick: 0, point: [0.0; 4], vector: [0.0; 4], distance: 0.0, pad: [0; 4] };
            PILOT_SLOTS],
    ),
    releases: AtomicI64::new(0),
    released_events: AtomicI64::new(0),
    capture_ms: Cell::new(0),
    hold_ms: Cell::new(0),
    hitches: AtomicI64::new(0),
    focus_forced: Cell::new(0),
    front_other: AtomicI64::new(0),
    front_ranges: AtomicI64::new(0),
    local_keys: Cell::new([LocalKey { tick: 0, id: 0, kind: 0, scripted: 0, pad: [0; 4] }; LOCAL_KEYS]),
    local_key_count: Cell::new(0),
    local_ranges: AtomicI64::new(0),
    local_pressed: AtomicI64::new(0),
    held_values: Cell::new([[0; 8]; HELD]),
    held_set: Cell::new(0),
    held_back: AtomicI64::new(0),
    held_last: Cell::new(CText::of(c"-")),
    capturing: Cell::new(0),
    slot: Cell::new(0),
    capture_slot: Cell::new(0),
    slot_mask: Cell::new(0),
    replay_phase: AtomicI32::new(0),
    cursor_live: Cell::new([0.0; 3]),
    cursor_live_set: Cell::new(0),
    local_active: Cell::new(-1),
    cursor_script: Cell::new([0.0; 3]),
    cursor_scripted: Cell::new(0),
    ring: Cell::new([[Staged::ZERO; RING]; PILOT_SLOTS]),
    slot_frames: Cell::new([SlotFrame::ZERO; PILOT_SLOTS]),
    locals: Cell::new([Local::ZERO; RING]),
    cursor_replay: Cell::new([0.0; 3]),
    cursor_tick: Cell::new(0),
    capture_start: Cell::new(0),
    first_apply: Cell::new(0),
    frame_tick: Cell::new(0),
    frame_hash: Cell::new(0),
    settings: Cell::new(0),
    frame_events: Cell::new(0),
    flight: Cell::new(0),
    flight_known: Cell::new(0),
    recorded: AtomicI64::new(0),
    dropped: AtomicI64::new(0),
    replayed: AtomicI64::new(0),
    records: AtomicI64::new(0),
    staged_count: AtomicI64::new(0),
    space_local: AtomicI64::new(0),
    space_replayed: AtomicI64::new(0),
    cursor_calls: AtomicI64::new(0),
    injected: AtomicI64::new(0),
    overflows: AtomicI64::new(0),
    max_events: AtomicI64::new(0),
    unfocused: AtomicI64::new(0),
    cursor_unfocused: AtomicI64::new(0),
    aim_unfocused: AtomicI64::new(0),
    local_unfocused: AtomicI64::new(0),
    quiet_kept: AtomicI64::new(0),
    fire_tick: Cell::new([0; PILOT_SLOTS]),
    fire_on: Cell::new([0; PILOT_SLOTS]),
    fire2_on: Cell::new([0; PILOT_SLOTS]),
    fire2_scripted: Cell::new(0),
    aim_replay: Cell::new([0.0; 3]),
    aim_steer_replay: Cell::new(0),
    aim_valid_replay: Cell::new(0),
    aim_installed: Cell::new(0),
    aim_tick: Cell::new(0),
    own_options: Cell::new(0),
    aim_on: AtomicI32::new(0),
    aim_calls: AtomicI64::new(0),
    aim_replaced: AtomicI64::new(0),
    aim_neutral: AtomicI64::new(0),
    aim_samples: AtomicI64::new(0),
    aim_sample_failures: AtomicI64::new(0),
    aim_foreign: AtomicI64::new(0),
    aim_scoped: AtomicI64::new(0),
};
