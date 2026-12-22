//! The kept-pass table's record and limits (C's hash_kept_t and HASH_KEPT_* in core/gate/state.h).
use core::ffi::CStr;

use x4::Address;
use x4::c::{c_char, c_int, c_uint};
use crate::win_ffi::c_ulong;

/// Slots of the kept-pass table (a power of two).
pub const HASH_KEPT_SLOTS: usize = 4096;
/// Slots a lookup or an insert probes from the address's own slot.
pub const HASH_KEPT_PROBES: u32 = 32;
/// The longest pin whose bytes are kept.
pub const HASH_KEPT_BYTES: u32 = 1 << 20;
/// The kept copies' bytes in all (no copy is kept past it).
pub const HASH_KEPT_TOTAL: u64 = 32 << 20;

/// The 9.00 RVA of the frame call's pinned 24 bytes (C's literal in verify).
pub const CALL_PIN_RVA: u32 = 0x12ae9c7;
/// The frame call's pin (C's CALL_SHA).
pub const CALL_PIN_SHA: &CStr = c"119ee2003ab898668e3e485723f196ff83e43d99b3e8f26f1394c59b24541d26";
/// The 9.00 RVA of FrameTick (C's TICK_RVA; its 32 bytes are pinned).
pub const TICK_RVA: u32 = 0xfa2d70;
/// FrameTick's pin (C's TICK_SHA).
pub const TICK_PIN_SHA: &CStr = c"238662a6fc129b269aec1dbf9fff25fe1aa80138c8fc3be6f996dd65921f30e7";

/// One kept pass: a pin that hashed to `expected` over `length` bytes at `data`, with a copy of those bytes.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct HashKept {
    /// Where the pin's bytes were (the caller's pointer, compared as an address only).
    pub data: Address,
    /// The copy on the C heap (null: an empty slot).
    pub bytes: Address,
    /// The pin's length in bytes.
    pub length: u32,
    /// The expected SHA-256 in hex and its 0.
    pub expected: [c_char; 65],
    /// C's padding to the record's 8-byte alignment.
    pub pad: [u8; 3],
}
x4::plain_struct!(HashKept { data, bytes, length, expected, pad });

impl HashKept {
    /// An empty slot (C's zero-initialized table).
    pub const ZERO: Self =
        Self { data: Address::NULL, bytes: Address::NULL, length: 0, expected: [0; 65], pad: [0; 3] };
}

/// The heavy checks' turn indices (C's CHECK_TURN_* in core/gate.c; check_turn(k) in the import texts).
pub mod turn {
    use x4::c::c_int;

    /// The turn of the sector inits' owned-sites check (SINIT_OWNED_DUE).
    pub const SINIT: c_int = 0;
    /// The turn of tz_check (its module's code check).
    pub const TZ: c_int = 1;
    /// The turn of view_check (its module's code check).
    pub const VIEW: c_int = 2;
    /// The turn of mt_check (its module's code check).
    pub const MT: c_int = 3;
    /// The turn of rc_check (its module's code check).
    pub const RC: c_int = 4;
    /// The turn of xrcp_check (its module's code check).
    pub const XRCP: c_int = 5;
    /// The turn of oc_check (its module's code check).
    pub const OC: c_int = 6;
    /// The turn of the find-order check (sorder_check).
    pub const SORDER: c_int = 7;
    /// The turn of noct_check (its module's code check).
    pub const NOCT: c_int = 8;
    /// The turn of nmesh_check (its module's code check).
    pub const NMESH: c_int = 9;
    /// The number of turns the checks are spread over (a test's bound).
    pub const COUNT: c_int = 10;
}

/// An access violation (Windows' EXCEPTION_ACCESS_VIOLATION): a guarded read's fault.
pub const EXCEPTION_ACCESS_VIOLATION: u32 = 0xc000_0005;
/// A guard page touched (Windows' EXCEPTION_GUARD_PAGE): a guarded read's fault.
pub const EXCEPTION_GUARD_PAGE: u32 = 0x8000_0001;

/// gate.release's record (C's released_session): a finished copy's buffers are let go once; a repeated call
/// reports what that release freed.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ReleasedSession {
    /// 1 once the buffers were let go.
    pub done: c_int,
    /// C's padding before the 8-byte field.
    pub pad: [u8; 4],
    /// The bytes the release freed.
    pub bytes: i64,
    /// The buffers the release freed.
    pub buffers: c_uint,
    /// C's padding to the record's 8-byte alignment.
    pub tail: [u8; 4],
}
x4::plain_struct!(ReleasedSession { done, pad, bytes, buffers, tail });

impl ReleasedSession {
    /// Nothing released yet (C's zero-initialized record).
    pub const ZERO: Self = Self { done: 0, pad: [0; 4], bytes: 0, buffers: 0, tail: [0; 4] };
}

/// The 9.00 RVA of the frame call's 8-byte word (C's WORD_RVA; swap_word).
pub const WORD_RVA: u32 = 0x12ae9d0;
/// The 9.00 RVA of FrameTick's movie-capture branch (2 bytes; swap_dt_branch).
pub const DT_BRANCH_RVA: u32 = 0xfa3302;
/// The branch as the game has it (`jz +8`).
pub const DT_BRANCH_GAME: u16 = 0x0874;
/// The branch made a nop (`xchg ax, ax`): FrameTick then takes the dt word.
pub const DT_BRANCH_NOP: u16 = 0x9066;
/// The 9.00 RVA of FrameTick's fixed dt word (a double).
pub const DT_WORD_RVA: u32 = 0x6adfc60;
/// The 9.00 RVA of X4's own guard byte before the dt word (set: the fixed dt is X4's, never installed).
pub const DT_GUARD_RVA: u32 = 0x6adfc58;
/// The 9.00 RVA of the pathing release's 16-byte word (C's literal in swap_path and the owned sites).
pub const PATH_WORD_RVA: u32 = 0xef4610;
/// The 9.00 RVA of the view cache's 'current' slot index (a u32; gate.view_slots).
pub const VIEW_CURRENT_RVA: u32 = 0x38f4ee0;
/// The 9.00 RVA of the view cache's 'published' slot index (a u32; gate.view_slots).
pub const VIEW_PUBLISHED_RVA: u32 = 0x38f4eb4;
/// C's INVALID_SOCKET (`~0` as a SOCKET): no relay socket.
pub const INVALID_SOCKET: u64 = u64::MAX;
/// The 9.00 RVA of FrameTick's pinned dt code.
pub const DT_PIN_RVA: u32 = 0xfa32d2;
/// The pinned dt code's length in bytes.
pub const DT_PIN_LENGTH: u32 = 58;
/// The dt code's pin (C's literal in install_dt).
pub const DT_PIN_SHA: &CStr = c"a5bc59769a92153bec1c80192aa0d71459768e85442c9c5b8d2c72536701bfd7";

/// The bound from the gate's start to the end of the save load, in ms (C's BOOT_LIMIT_MS; the portable wire
/// has its own).
pub const BOOT_LIMIT_MS: u64 = 600_000;
/// The pathing pass's thread classes (C's PATH_THREAD_*): none.
pub const PATH_THREAD_NONE: u32 = 0;
/// X4's MoveWorker (the gate's UI thread).
pub const PATH_THREAD_MOVEWORKER: u32 = 1;
/// The main thread.
pub const PATH_THREAD_MAIN: u32 = 2;
/// A batch job of an open pass.
pub const PATH_THREAD_PASS: u32 = 3;
/// Any other thread.
pub const PATH_THREAD_OTHER: u32 = 4;
/// The phases the midstep frames keep a period and a unit for (C's RMID_PHASES).
pub const RMID_PHASES: usize = 4;
/// A drawn frame's cost before any was measured, in us (C's RMID_COST_US).
pub const RMID_COST_US: u64 = 3000;
/// The margin a render-only frame keeps to the next step, in us (C's RF_MARGIN_US).
pub const RF_MARGIN_US: u64 = 1000;
/// The message that ends the thread's loop.
pub const WM_QUIT: u32 = 0x12;
/// A window asked to close.
pub const WM_CLOSE: u32 = 0x10;
/// A window menu command (the taskbar's Close: SC_CLOSE).
pub const WM_SYSCOMMAND: u32 = 0x112;
/// The window menu's Close (the low four bits are the system's).
pub const SC_CLOSE: u64 = 0xf060;
/// The left button pressed on a window's frame.
pub const WM_NCLBUTTONDOWN: u32 = 0xa1;
/// The left button let go on a window's frame.
pub const WM_NCLBUTTONUP: u32 = 0xa2;
/// The frame's close button (the hit-test code in wParam).
pub const HTCLOSE: u64 = 20;
/// A key pressed with Alt held.
pub const WM_SYSKEYDOWN: u32 = 0x104;
/// A key let go with Alt held.
pub const WM_SYSKEYUP: u32 = 0x105;
/// The F4 key.
pub const VK_F4: u64 = 0x73;
/// lParam's context bit: Alt was down.
pub const KEY_ALT_DOWN: i64 = 1 << 29;
/// The largest read_local that takes the guarded copy instead of ReadProcessMemory (C's READ_LOCAL_FAST_MAX).
pub const READ_LOCAL_FAST_MAX: usize = 4096;
/// The 9.00 image's span the original-byte view takes when the image has no section headers (a test's).
pub const FP_VIEW_IMAGE_SPAN: u32 = 0x6fa9000;
/// GetModuleHandleExW's flag: the module is found by an address inside it.
pub const MODULE_FROM_ADDRESS: c_ulong = 4;
/// GetModuleHandleExW's flag: the module stays loaded until the process ends.
pub const MODULE_PIN: c_ulong = 1;
/// The 9.00 RVA of the frame call (C's CALL_RVA: the thunk page lies within its rel32 reach).
pub const CALL_RVA: u32 = 0x12ae9d2;
/// The 9.00 RVA of X4's global table pointer (C's TABLE_RVA; its word at +0x130 is set while a game loads).
pub const TABLE_RVA: u32 = 0x6cf1570;
/// The thunk page's size (C's THUNK_PAGE_SIZE, x4/thunk_page.h).
pub const THUNK_PAGE_SIZE: usize = 4096;
/// VirtualAlloc's MEM_COMMIT.
pub const MEM_COMMIT: c_ulong = 0x1000;
/// VirtualAlloc's MEM_RESERVE.
pub const MEM_RESERVE: c_ulong = 0x2000;
/// VirtualAlloc's MEM_RESERVE | MEM_COMMIT: the thunk page's allocation.
pub const MEM_COMMIT_RESERVE: c_ulong = MEM_COMMIT | MEM_RESERVE;
/// VirtualFree's MEM_RELEASE.
pub const MEM_RELEASE: c_ulong = 0x8000;
/// Windows' PAGE_READWRITE.
pub const PAGE_READWRITE: c_ulong = 0x04;
/// Windows' PAGE_EXECUTE_READ.
pub const PAGE_EXECUTE_READ: c_ulong = 0x20;
/// IsProcessorFeaturePresent's PF_COMPARE_EXCHANGE128 (the pathing release's 16-byte swap needs it).
pub const PF_COMPARE_EXCHANGE128: c_ulong = 14;
/// gate.boot's reserved bit of the removed solver observer (still checked as before).
pub const SOLVER_OPTION: u64 = 1 << 50;
/// gate.boot's bit of the registry's map-data module (C's REGISTRY_MD_BIT).
pub const REGISTRY_MD_BIT: u64 = 1 << 51;
/// gate.boot's bit of the request traces (C's REQUEST_OPTION).
pub const REQUEST_OPTION: u64 = 1 << 52;

/// The first dynamic ship's actor number (C's ACTOR_DYNAMIC_FIRST).
pub const ACTOR_DYNAMIC_FIRST: u32 = 15;
/// The actors the registry holds (C's ACTOR_CAPACITY).
pub const ACTOR_CAPACITY: u32 = 30;
/// A dock's shape records: two plus the extra roles (C's SHAPE_RECORDS).
pub const SHAPE_RECORDS: u32 = 17;
/// The seed bundle's schema (C's LOCKSTEP_RNG_SCHEMA).
pub const LOCKSTEP_RNG_SCHEMA: u32 = 2;
/// The pre-release timing points of a step, the last being the release (C's TRAVEL_PRE_PARTS).
pub const TRAVEL_PRE_PARTS: u32 = 7;
/// The post-join timing points, the last being the end (C's TRAVEL_POST_PARTS).
pub const TRAVEL_POST_PARTS: u32 = 6;

/// The gate's counters (C's gate_stats; gate.poll reads a copy).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct GateStats {
    /// Steps issued.
    pub issued: u64,
    /// Steps completed.
    pub completed: u64,
    /// Waits for a step.
    pub waits: u64,
    /// The tick of the last report.
    pub report_tick: u64,
    /// The game clock.
    pub game: f64,
    /// The real clock.
    pub real: f64,
    /// The last wait's game delta.
    pub wait_game_delta: f64,
    /// The largest dt error seen.
    pub max_dt_error: f64,
    /// 1 while the gate holds the frame.
    pub active: u32,
    /// The stop's reason.
    pub reason: u32,
    /// 1 when X4's code came back.
    pub restored: u32,
    /// This client's slot.
    pub slot: u32,
}
x4::plain_struct!(GateStats {
    issued,
    completed,
    waits,
    report_tick,
    game,
    real,
    wait_game_delta,
    max_dt_error,
    active,
    reason,
    restored,
    slot
});

impl GateStats {
    /// The counters before the start (C's zero-initialized stats).
    pub const ZERO: Self = Self {
        issued: 0,
        completed: 0,
        waits: 0,
        report_tick: 0,
        game: 0.0,
        real: 0.0,
        wait_game_delta: 0.0,
        max_dt_error: 0.0,
        active: 0,
        reason: 0,
        restored: 0,
        slot: 0,
    };
}
