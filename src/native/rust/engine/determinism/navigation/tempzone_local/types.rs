//! Temporary zones local's own numbers: the callers, the finders, the stubs' page layout, X4's two functions' types.
use core::ffi::c_void;

/// Bytes of the stubs' page (C's TZL_PAGE).
pub const PAGE_BYTES: usize = 0x1000;
/// CreateTempZone's stub: `jmp [rip]` to the create hook (C's TZL_CREATE_STUB).
pub const CREATE_STUB: u32 = 0x00;
/// CreateTempZone's trampoline: its first two instructions, then on in X4 (C's TZL_CREATE_TRAMPOLINE).
pub const CREATE_TRAMPOLINE: u32 = 0x20;
/// The stamp's stub: `mov rdx,rdi` (FindZoneAt's slot), then `jmp [rip]` to the stamp hook (C's TZL_STAMP_STUB).
pub const STAMP_STUB: u32 = 0x40;
/// The stamp's trampoline: its first instruction, then on in X4 (C's TZL_STAMP_TRAMPOLINE).
pub const STAMP_TRAMPOLINE: u32 = 0x60;
/// The page's bytes filled with int3 before the stubs are written (C's memset 0xcc over 0x80).
pub const STUBS_BYTES: u32 = 0x80;
/// Bytes of CreateTempZone's entry kept on the trampoline (`mov r11,rsp; mov [r11+8],rbx`).
pub const CREATE_HEAD_BYTES: usize = 7;
/// Bytes of the stamp's entry kept on the trampoline (`mov [rsp+0x18],rbx`).
pub const STAMP_HEAD_BYTES: usize = 5;
/// Bytes of the stamp stub's own first instruction (`mov rdx,rdi`).
pub const STAMP_STUB_HEAD_BYTES: usize = 3;
/// Bytes of FindZoneAt's slot load and stamp load the pins compare.
pub const FIND_BYTES: usize = 3;
/// Bytes of `jmp rel32`, what each entry becomes.
pub const JUMP_BYTES: usize = 5;
/// How far inside a rel32's reach the page must lie from GetZoneAt and the stamp (C's 0x1000000 margin).
pub const REACH_MARGIN: i64 = 0x100_0000;
/// The stack window of the runtime IDs' rules (runtime_ids' RID_STACK).
pub const FRAMES: usize = crate::determinism::creation::runtime_ids::types::STACK;

x4::c_enum! {
    /// Who called CreateTempZone, by its return address (C's TZL_SITE_*).
    pub Caller: u32 {
        /// GetZoneAt (the map's and the interact menu's course plotting).
        ZONE_AT = 0,
        /// The map's order display.
        MAP = 1,
        /// The galaxy route search.
        ROUTE = 2,
        /// The map's build plot placement.
        PLOT = 3,
        /// Any other caller.
        OTHER = 4,
        /// The mission objective route's find-or-create.
        OBJECTIVE = 5,
        /// The find-or-create of a zone at a place.
        FINDMAKE = 6
    }
}

/// How many callers the counters keep (C's TZL_SITES).
pub const CALLERS: usize = 7;

x4::c_enum! {
    /// Who called FindZoneAt under a stamp (C's TZL_FINDER_*).
    pub Finder: u32 {
        /// Another caller.
        OTHER = 0,
        /// GetZoneAt.
        ZONE_AT = 1,
        /// The find-or-create.
        FINDMAKE = 2
    }
}

/// How many finders the counters keep (C's TZL_FINDERS).
pub const FINDERS: usize = 3;

/// X4's CreateTempZone(sector, &zone, pose), or a test's stand-in (C's tzl_create_fn).
pub type CreateFn = extern "C" fn(*mut c_void, *mut i64, *const c_void) -> *mut i64;
/// X4's zone stamp(zone), or a test's stand-in (C's tzl_stamp_fn).
pub type StampFn = extern "C" fn(*mut c_void) -> u64;
/// A test's answer to "is the caller this client's own" (C's tzl_local_test).
pub type LocalFn = extern "C" fn() -> i32;

/// What a hooked call does next: X4's own function, or our answer.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Call X4's function (or the test's) and hand on its answer.
    X4,
    /// Answer ourselves: the zone pointer for a create, 0 for a stamp.
    Own,
}
