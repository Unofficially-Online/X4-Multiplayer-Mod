//! Find order's limits, modes and records (C: determinism/scripts/find_order/types.h).

/// Candidates of one component find at most (C's FIND_ORDER_MAX).
pub const MAX: usize = 16384;
/// Nodes of one range tree at most (C's FIND_ORDER_SPACE_MAX).
pub const SPACE_MAX: usize = 4096;
/// Steps of one in-order successor at most (C's FIND_ORDER_SPACE_DEPTH; a red-black height of 4096 nodes is 24).
pub const SPACE_DEPTH: u32 = 128;
/// Entries of the per-tick scope table (C's FIND_ORDER_SCOPES).
pub const SCOPES: usize = 1024;
/// Rows the census ring keeps (C's FIND_ORDER_RING).
pub const RING: usize = 4096;
/// Portable keys one row lists at most (C's FIND_ORDER_IDS).
pub const IDS: usize = 32;
/// Bytes of a row's script name, its terminating 0 included.
pub const NAME_BYTES: usize = 64;
/// Thunk page slot of the component finds' store (C's FIND_ORDER_THUNK, a THUNK_JUMP to find_order_assign).
pub const THUNK: u32 = 4080;
/// Thunk page slot of the range finds' store (C's FIND_ORDER_SPACE_THUNK, a THUNK_JUMP to
/// find_order_space_assign).
pub const SPACE_THUNK: u32 = 48;
/// Probes of the scope table before an ordinal gives up (0).
pub const SCOPE_PROBES: u32 = 64;
/// Up to this many entries are ordered by insertion; more by the CRT's qsort.
pub const INSERTION_MAX: u32 = 32;
/// The native sequence hash's start ("X4LFINDO").
pub const NATIVE_SEED: u64 = 0x5834_4c46_494e_444f;
/// The set hash's weight of one entry without a portable key (the golden ratio's 64 bits).
pub const UNMAPPED_WEIGHT: u64 = 0x9e37_79b9_7f4a_7c15;
/// Bytes of a rel32 call instruction (E8 and its displacement).
pub const CALL_BYTES: usize = 5;
/// The opcode of a rel32 call.
pub const CALL_OPCODE: u8 = 0xe8;
/// The range tree node's right child, from the node (the store's in-order walk).
pub const NODE_RIGHT: usize = 0x10;
/// The range tree node's left child, from the node (the parent's left link is how the walk climbs).
pub const NODE_LEFT: usize = 8;

/// The modes (C's FIND_ORDER_OFF / _OBSERVE / _SORT).
pub mod mode {
    /// Not armed.
    pub const OFF: i32 = 0;
    /// Measured, never written.
    pub const OBSERVE: i32 = 1;
    /// The candidates rewritten in saved-ID order.
    pub const SORT: i32 = 2;
}

/// The two call sites (C's FIND_ORDER_SITE_COMPONENT / _SPACE), as rows name them.
pub mod site {
    /// The component finds' vector.
    pub const COMPONENT: u32 = 0;
    /// The range finds' tree.
    pub const SPACE: u32 = 1;
}

/// The portable key kinds of world_identity (C's WORLD_KEY_*; compared with C at start).
pub mod world_key {
    /// A saved ID.
    pub const SAVED: u32 = 0;
    /// A created ID.
    pub const CREATED: u32 = 1;
    /// No portable key.
    pub const NONE: u32 = 2;
}

/// One candidate of a call (C's find_order_entry): written and sorted by the UI thread only.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Entry {
    /// The portable key; 0 none.
    pub saved: u64,
    /// The component's runtime ID (deterministic fallback when unmapped; 0 for null/unreadable).
    pub runtime: u64,
    /// The candidate's X4 object pointer, as X4 listed it.
    pub pointer: usize,
    /// The candidate's place in X4's list, repeats left out.
    pub index: u32,
    /// The key's kind (world_key).
    pub klass: u32,
}

impl Entry {
    /// An empty entry (C's zeroed static).
    pub const ZERO: Entry = Entry { saved: 0, runtime: 0, pointer: 0, index: 0, klass: 0 };
}

/// One (tick, scope) of the ordinal table (C's find_order_scope_t; tests read it).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ScopeEntry {
    /// The tick it was claimed in.
    pub tick: u64,
    /// The script scope's key (0: no script frame).
    pub scope: u64,
    /// Calls of the scope in the tick.
    pub count: u32,
    /// 1 when claimed.
    pub used: u32,
}

impl ScopeEntry {
    /// An unused entry (C's memset).
    pub const ZERO: ScopeEntry = ScopeEntry { tick: 0, scope: 0, count: 0, used: 0 };
}

/// One census row: one measured call (C's find_order_row_t; tests read it).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FindRow {
    /// The gate tick of the call.
    pub tick: u64,
    /// The script scope's key.
    pub scope: u64,
    /// The call's ordinal in its (tick, scope); 0 when the scope table was full.
    pub ordinal: u64,
    /// The order-free hash of the portable keys.
    pub set: u64,
    /// The hash of the keys in X4's order.
    pub native: u64,
    /// The first keys in the order written.
    pub ids: [u64; IDS],
    /// Candidates X4 listed.
    pub raw: u32,
    /// Repeats left out.
    pub duplicates: u32,
    /// Candidates without a portable key.
    pub unmapped: u32,
    /// Candidates kept.
    pub count: u32,
    /// Candidates whose place changed.
    pub moved: u32,
    /// Keys in `ids`.
    pub shown: u32,
    /// The mode of the call.
    pub mode: u8,
    /// The site of the call (site::*).
    pub site: u8,
    /// The script's name, cut to 63 bytes, 0-filled.
    pub name: [u8; NAME_BYTES],
    /// C's tail padding, zero as C's memset leaves it.
    pub pad: [u8; 6],
}

impl FindRow {
    /// A zeroed row (C's memset).
    pub const ZERO: FindRow = FindRow {
        tick: 0,
        scope: 0,
        ordinal: 0,
        set: 0,
        native: 0,
        ids: [0; IDS],
        raw: 0,
        duplicates: 0,
        unmapped: 0,
        count: 0,
        moved: 0,
        shown: 0,
        mode: 0,
        site: 0,
        name: [0; NAME_BYTES],
        pad: [0; 6],
    };
}

/// One slot of the first-occurrence table: the pointer and the call stamp that claimed it.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Seen {
    /// The pointer seen.
    pub pointer: usize,
    /// The call's stamp when it was claimed (another stamp: free).
    pub stamp: u32,
}

impl Seen {
    /// A free slot (C's zeroed static).
    pub const ZERO: Seen = Seen { pointer: 0, stamp: 0 };
}

/// What one call measured (C's find_order_measure_t).
#[derive(Clone, Copy, Default)]
pub struct Measure {
    /// Candidates kept (repeats left out).
    pub count: u32,
    /// Repeats left out.
    pub duplicates: u32,
    /// Kept candidates without a portable key.
    pub unmapped: u32,
    /// Kept candidates with a created key.
    pub created: u32,
    /// Kept candidates whose place changed.
    pub moved: u32,
    /// The order-free hash of the keys.
    pub set: u64,
    /// The hash of the keys in X4's order.
    pub native: u64,
}
