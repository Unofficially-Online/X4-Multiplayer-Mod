//! The gate's shared state. Each hub has one address under its C name. The frame and UI paths keep
//! the C twin's ownership rules, with atomic counters for interlocked operations and a lock around
//! the pin cache. The C twin in core/gate/state.h supplies the same names when Rust is off.
use core::ffi::{c_char, c_int, c_uint};
use core::sync::atomic::{AtomicI32, AtomicI64};

use x4::c::Opaque;
use crate::win_ffi::c_ulong;
use x4::crypto::Sha256Algorithm;
use x4::sync::SrwLock;
use x4::{Address, CText, Cell};

use super::types::{GateStats, HASH_KEPT_SLOTS, HashKept, ReleasedSession};
use crate::core::net::wire::{BLOB_ROW_BYTES, CLIENTS_MAX};

/// The Rust parts' state behind C getters (C's file-scope variables that are not hubs, in C's order).
#[repr(C, align(16))]
pub struct State {
    /// The kept-pass table's lock (C's hash_kept_lock, SRWLOCK_INIT).
    pub hash_kept_lock: SrwLock,
    /// gate.sha256's SHA-256 provider, opened on the first digest and kept for the process (None before).
    pub digest_alg: Cell<Option<Sha256Algorithm>>,
}

/// The one state.
pub static STATE: State = State { hash_kept_lock: SrwLock::new(), digest_alg: Cell::new(None) };

/// The hex text of the zero input word (C's "00000000" with its 0).
const ZERO_WORD: [c_char; 9] = [48, 48, 48, 48, 48, 48, 48, 48, 0];

/// The number of turns over which the heavier checks are spread at startup.
pub const DEFAULT_CHECK_TURNS: c_uint = 16;

/// The blob texts of every client (GATE_CLIENTS_MAX).
const BLOB_CLIENTS: usize = CLIENTS_MAX as usize;

/// One `x4::hub!` per static, under its C name, in core/gate/state.h's order.
macro_rules! hubs {
    ($( $(#[$doc:meta])* $name:ident : $ty:ty = $init:expr => $c:literal ; )*) => {
        $( x4::hub! { $(#[$doc])* pub static $name: $ty = $init => $c; } )*
    };
}

hubs! {
    // ---- the frame call's addresses and pins; the counters gate.poll copies; the image and the thunk ----
    /// The gate's counters (gate.poll copies them): steps issued and completed, clocks, the stop.
    STATS: Cell<GateStats> = Cell::new(GateStats::ZERO) => "stats";
    /// X4's image base (null before the start).
    IMAGE: Cell<Address> = Cell::new(Address::NULL) => "image";
    /// The frame call's thunk page.
    THUNK: Cell<Address> = Cell::new(Address::NULL) => "thunk";

    // ---- the frame call's word, the relay link, the wire ----
    /// The frame call's word as X4 had it.
    ORIGINAL_WORD: Cell<u64> = Cell::new(0) => "original_word";
    /// The word that calls the thunk.
    PATCHED_WORD: Cell<u64> = Cell::new(0) => "patched_word";
    /// The relay link (C's SOCKET; INVALID_SOCKET while closed).
    CONNECTION: Cell<usize> = Cell::new(usize::MAX) => "connection";
    /// The session's secret in hex and its 0.
    SECRET: Cell<[c_char; 33]> = Cell::new([0; 33]) => "secret";
    /// The declared state's digest in hex and its 0.
    DIGEST: Cell<[c_char; 65]> = Cell::new([0; 65]) => "digest";
    /// This client's input word in hex.
    PROPOSAL: Cell<[c_char; 9]> = Cell::new(ZERO_WORD) => "proposal";
    /// Both clients' input words of the pair protocol.
    INPUTS: Cell<[[c_char; 9]; 2]> = Cell::new([ZERO_WORD; 2]) => "inputs";
    /// The wire's protocol: 2 (two clients) by default; 3 (gate.wire) carries blobs for more.
    WIRE_VERSION: Cell<c_uint> = Cell::new(2) => "wire_version";
    /// The clients of the session.
    WIRE_CLIENTS: Cell<c_uint> = Cell::new(2) => "wire_clients";
    /// Protocol 4 (core/net/lookahead.h): a permit window of k ticks over protocol 3 (gate.lookahead).
    WIRE_LOOKAHEAD: Cell<c_uint> = Cell::new(0) => "wire_lookahead";
    /// This client's blob in hex.
    BLOB_PROPOSAL: Cell<[c_char; BLOB_ROW_BYTES]> = Cell::new([0; BLOB_ROW_BYTES]) => "blob_proposal";
    /// The blob staged for the tick blob_staged_tick.
    BLOB_STAGED: Cell<[c_char; BLOB_ROW_BYTES]> = Cell::new([0; BLOB_ROW_BYTES]) => "blob_staged";
    /// Every client's blob of the running tick.
    BLOB_INPUTS: Cell<[[c_char; BLOB_ROW_BYTES]; BLOB_CLIENTS]> =
        Cell::new([[0; BLOB_ROW_BYTES]; BLOB_CLIENTS]) => "blob_inputs";
    /// The tick of the staged blob.
    BLOB_STAGED_TICK: Cell<u64> = Cell::new(0) => "blob_staged_tick";
    /// 1 while a blob is staged.
    BLOB_STAGED_SET: Cell<c_int> = Cell::new(0) => "blob_staged_set";
    /// X4's UI thread (C's DWORD).
    UI_THREAD: Cell<c_ulong> = Cell::new(0) => "ui_thread";
    /// X4's main thread (C's DWORD).
    MAIN_THREAD: Cell<c_ulong> = Cell::new(0) => "main_thread";
    /// A step's permit timeout.
    TIMEOUT_MS: Cell<c_uint> = Cell::new(0) => "timeout_ms";
    /// The first permit's timeout (the common load may outlast a normal one); 0 keeps the normal timeout.
    FIRST_WAIT_MS: Cell<c_uint> = Cell::new(0) => "first_wait_ms";
    /// 1 while the frame call is patched.
    INSTALLED: Cell<c_int> = Cell::new(0) => "installed";
    /// 1 once the gate started (a second start is refused).
    USED: Cell<c_int> = Cell::new(0) => "used";

    // ---- check turns ----
    /// gate.check_stride: measurement only.
    GATE_CHECK_STRIDE: Cell<c_uint> = Cell::new(1) => "gate_check_stride";
    /// The heavy checks' turn length (GATE_CHECK_TURNS).
    GATE_CHECK_TURNS: Cell<c_uint> = Cell::new(DEFAULT_CHECK_TURNS) => "gate_check_turns";
    /// Gate ticks with checks (also before the first step and in render-only frames).
    GATE_CHECK_CALLS: Cell<u64> = Cell::new(0) => "gate_check_calls";

    // ---- the serial pathing pass ----
    /// The game clock at the last step.
    PREVIOUS_GAME: Cell<f64> = Cell::new(0.0) => "previous_game";
    /// The pathing pass's call word as X4 had it (16 bytes).
    PATH_ORIGINAL: Cell<u128> = Cell::new(0) => "path_original";
    /// The word that calls the pass's thunk.
    PATH_PATCHED: Cell<u128> = Cell::new(0) => "path_patched";
    /// 1 while the pathing pass's call is patched.
    PATH_INSTALLED: Cell<c_int> = Cell::new(0) => "path_installed";
    /// 1 when its bytes came back.
    PATH_RESTORED: Cell<c_int> = Cell::new(0) => "path_restored";
    /// Passes joined.
    PATH_JOINS: Cell<u64> = Cell::new(0) => "path_joins";
    /// The pass's options.
    PATH_OPTIONS: Cell<c_uint> = Cell::new(0) => "path_options";
    /// Seeds handed out.
    RNG_SEEDS: Cell<u64> = Cell::new(0) => "rng_seeds";
    /// Open from a pass's release to its join: another thread running then is one of its batch jobs (Interlocked).
    PATH_PASS_OPEN: AtomicI32 = AtomicI32::new(0) => "path_pass_open";

    // ---- the snapshot boot ----
    /// The boot owns the fixed dt itself; never with the older fixed-tick DLL.
    BOOT_MODE: Cell<c_int> = Cell::new(0) => "boot_mode";
    /// 0 menu, 1 load requested, 2 loading seen, 3 first live frame admitted.
    BOOT_PHASE: Cell<c_int> = Cell::new(0) => "boot_phase";
    /// 1 when the boot adopted a running session.
    BOOT_ADOPTED: Cell<c_int> = Cell::new(0) => "boot_adopted";
    /// 1 while the fixed dt is written.
    DT_INSTALLED: Cell<c_int> = Cell::new(0) => "dt_installed";
    /// 1 when X4's dt came back.
    DT_RESTORED: Cell<c_int> = Cell::new(0) => "dt_restored";
    /// X4's dt's bits before ours.
    SAVED_DT_BITS: Cell<u64> = Cell::new(0) => "saved_dt_bits";
    /// The fixed dt's bits.
    FIXED_DT_BITS: Cell<u64> = Cell::new(0) => "fixed_dt_bits";
    /// GetTickCount64 at the boot's start.
    BOOT_STARTED: Cell<u64> = Cell::new(0) => "boot_started";
    /// The boot's options.
    BOOT_OPTIONS: Cell<u64> = Cell::new(0) => "boot_options";
    /// The relay's port.
    REMOTE_PORT: Cell<c_uint> = Cell::new(0) => "remote_port";
    /// The relay's address in network order: loopback unless native_gate_relay_host set one before the start.
    RELAY_ADDRESS: Cell<u32> = Cell::new(0) => "relay_address";

    // ---- render-only and midstep frames (presentation/render) ----
    /// 1 while a render-only frame runs (Interlocked).
    RF_FRAME_OPEN: AtomicI32 = AtomicI32::new(0) => "rf_frame_open";
    /// 1 while the MoveWorker draws a midstep frame (Interlocked).
    RMID_OPEN: AtomicI32 = AtomicI32::new(0) => "rmid_open";
    /// The steps' period, a moving mean (QPC units; the main thread writes it).
    RMID_PERIOD: AtomicI64 = AtomicI64::new(0) => "rmid_period";
    /// The display clock's step unit under 'even' pacing; 0 none.
    RMID_UNIT: AtomicI64 = AtomicI64::new(0) => "rmid_unit";
    /// The same for the gap after the running step; 0: rmid_unit.
    RMID_UNIT_GAP: AtomicI64 = AtomicI64::new(0) => "rmid_unit_gap";
    /// The last second's mean step period; 0 until it has enough.
    RMID_WINDOW_MEAN_US: AtomicI64 = AtomicI64::new(0) => "rmid_window_mean_us";
    /// The midstep's fraction of the step.
    RMID_S: Cell<f64> = Cell::new(0.0) => "rmid_s";
    /// The QPC time of the last midstep present.
    RMID_PRESENT: Cell<i64> = Cell::new(0) => "rmid_present";
    /// 1 while the midstep frames are installed.
    RMID_INSTALLED: Cell<c_int> = Cell::new(0) => "rmid_installed";

    // ---- pins: the kept passes (core/gate/pins.h) ----
    /// A pin that passed keeps the bytes it hashed; only passes are kept, never replaced (under hash_kept_lock).
    HASH_KEPT_TABLE: Cell<[HashKept; HASH_KEPT_SLOTS]> = Cell::new([HashKept::ZERO; HASH_KEPT_SLOTS])
        => "hash_kept_table";
    /// Pin checks (Interlocked).
    HASH_CALLS: AtomicI64 = AtomicI64::new(0) => "hash_calls";
    /// Checks answered by a kept pass.
    HASH_KEPT_HITS: AtomicI64 = AtomicI64::new(0) => "hash_kept_hits";
    /// Checks that hashed.
    HASH_HASHED: AtomicI64 = AtomicI64::new(0) => "hash_hashed";
    /// Passes not kept: the table or its bytes were full.
    HASH_KEPT_FULL: AtomicI64 = AtomicI64::new(0) => "hash_kept_full";
    /// Bytes kept (under hash_kept_lock).
    HASH_KEPT_BYTES: Cell<u64> = Cell::new(0) => "hash_kept_bytes";
    /// Cut 3 (X4MP_PIN_STRIDE, pins_stride): the pin stride of the frame's checks now (0: every pin in full).
    PIN_STRIDE: Cell<c_uint> = Cell::new(0) => "pin_stride";
    /// Full pin checks under the stride.
    PIN_STRIDE_FULL: AtomicI64 = AtomicI64::new(0) => "pin_stride_full";
    /// Pin calls answered from an earlier full pass.
    PIN_STRIDE_SKIPPED: AtomicI64 = AtomicI64::new(0) => "pin_stride_skipped";
    /// The most calls of one pin from one of its full checks to the next (never above the stride).
    PIN_STRIDE_GAP: AtomicI64 = AtomicI64::new(0) => "pin_stride_gap";

    // ---- reads and play mode ----
    /// gate.read_local_fast.
    READ_LOCAL_FAST: Cell<c_int> = Cell::new(0) => "read_local_fast";
    /// native_gate_play_mode (on in real games): no observer sample tables; keys, digests and captures stay.
    GATE_PLAY_MODE: Cell<c_int> = Cell::new(0) => "gate_play_mode";

    // ---- the original-byte view (core/gate/view.h) ----
    /// The image the view reads (C's volatile pointer).
    FP_VIEW_IMAGE: Cell<Address> = Cell::new(Address::NULL) => "fp_view_image";
    /// The view's first byte.
    FP_VIEW_LO: Cell<Address> = Cell::new(Address::NULL) => "fp_view_lo";
    /// Past the view's last byte.
    FP_VIEW_HI: Cell<Address> = Cell::new(Address::NULL) => "fp_view_hi";

    // ---- the sites the gate owns, the frame, gate.actor ----
    /// Recorded at stop reason 3.
    GATE_UNOWNED_DETAIL: Cell<CText> = Cell::new(CText::NULL) => "gate_unowned_detail";
    /// Passes released natively in boot phases 0-2 (loading frames).
    PATH_BOOT_PASSES: Cell<[u64; 3]> = Cell::new([0; 3]) => "path_boot_passes";
    /// Tests; None runs X4's lookup.
    ACTOR_FIND_OVERRIDE: Cell<Option<unsafe extern "C" fn(Opaque, u64, c_uint) -> Opaque>> = Cell::new(None)
        => "actor_find_override";

    // ---- core/gate.c's own: the module pin, faults left to guarded reads, the released session ----
    /// 1 once this DLL is pinned for the process (the step watch and exception handlers outlive its Lua state).
    GATE_MODULE_PINNED: AtomicI32 = AtomicI32::new(0) => "gate_module_pinned";
    /// Faults inside a guarded read that the crash note left to the read's handler.
    CRASH_NOTE_GUARDED_COUNT: AtomicI32 = AtomicI32::new(0) => "crash_note_guarded_count";
    /// gate.release's record: done once, with what it freed.
    RELEASED_SESSION: Cell<ReleasedSession> = Cell::new(ReleasedSession::ZERO) => "released_session";
}
