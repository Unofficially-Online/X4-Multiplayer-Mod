//! UI lazy's constants (C's ui_lazy/types.h; c_api.rs compares each with its C macro at start) and the callers
//! table's entry.
use x4::Cell;

/// The lazy updates (UL_TARGETS).
pub const TARGETS: usize = 12;
/// Image return addresses kept per call (UL_CHAIN).
pub const CHAIN: usize = 6;
/// The number of observations that fit in the shared ring.
pub const RING: usize = 16_384;

/// The writer publishes the index after populating the other fields.
#[repr(C)]
pub struct Observation {
    /// Published ring index, read with an interlocked operation.
    pub ready: x4::AtomicI64,
    /// Tick of this query.
    pub tick: Cell<u64>,
    /// Portable container key.
    pub key: Cell<u64>,
    /// First argument word.
    pub a1: Cell<u64>,
    /// Second argument word.
    pub a2: Cell<u64>,
    /// State at the start of the query.
    pub state: Cell<u64>,
    /// Image-relative return addresses, innermost first.
    pub chain: Cell<[u32; CHAIN]>,
    /// Index into the lazy update target list.
    pub target: Cell<u8>,
    /// Saved, created or unclassified container.
    pub klass: Cell<u8>,
    /// Whether the update was suppressed.
    pub blocked: Cell<u8>,
    /// Whether the query originated in the UI.
    pub lua: Cell<u8>,
    /// Whether the query ran on another thread.
    pub other: Cell<u8>,
}

/// Entries of the callers table, a power of two (UL_CALLERS).
pub const CALLERS: usize = 1024;
/// The longest row window in ticks (ul_window).
pub const WINDOW_MAX_TICKS: u64 = 600;
/// The arming answer for a decision not armed (UL_OFF).
pub const MODE_OFF: i32 = 0;
/// Count UI queries and run them (UL_OBSERVE).
pub const MODE_OBSERVE: i32 = 1;
/// Skip UI queries (UL_BLOCK).
pub const MODE_BLOCK: i32 = 2;
/// Skip UI queries and seed the simulation's calls per container (UL_KEY).
pub const MODE_KEY: i32 = 3;
/// The cargo update (UL_CARGO).
pub const TARGET_CARGO: u32 = 0;
/// The trade offer update (UL_TRADE).
pub const TARGET_TRADE: u32 = 1;
/// The builds update (UL_BUILD).
pub const TARGET_BUILD: u32 = 3;
/// The map's refresh of a shown ship (UL_MAP).
pub const TARGET_MAP: u32 = 4;
/// A waiting build's note of the second since when it lacks each ware (UL_NOTE).
pub const TARGET_NOTE: u32 = 5;
/// The table of the wares a container needs (UL_NEED).
pub const TARGET_NEED: u32 = 6;
/// The money a container's production needs (UL_MONEY).
pub const TARGET_MONEY: u32 = 7;
/// A ship's orders behind one whose trade is gone (UL_ORDERS).
pub const TARGET_ORDERS: u32 = 8;
/// The amount of one ware reserved at a container (UL_RESERVED).
pub const TARGET_RESERVED: u32 = 9;
/// The amounts of all wares reserved at a container (UL_RESERVED_ALL).
pub const TARGET_RESERVED_ALL: u32 = 10;
/// A container's cargo behind its orders and reservations (UL_CARGO_AFTER).
pub const TARGET_CARGO_AFTER: u32 = 11;
/// The boot phase of admitted frames (C's `boot_phase == 3`).
pub const BOOT_PHASE_FRAMES: i32 = 3;
/// The status row's mode names, by mode (ul_status).
pub const MODE_NAMES: [&str; 4] = ["off", "observe", "block", "key"];
/// UI_LAZY_CALLERS's one letter per target: cargo, trade, units, build, map, note, wares needed,
/// money for production, a ship's trade orders, one ware reserved, all wares reserved, cargo after the orders
/// (ul_callers_text).
pub const TARGET_LETTERS: &[u8; TARGETS] = b"ctubmnwporsa";
/// The first multiplier of the callers table's hash (C's hex 9e3779b1: the golden ratio's 32 bits).
pub const HASH_FIRST: u32 = 2_654_435_761;
/// The second multiplier of the callers table's hash (C's hex 85ebca6b: murmur3's mix constant).
pub const HASH_SECOND: u32 = 2_246_822_507;

/// One call site of the simulation's lazy updates (C's ul_caller_t; tests read the table).
#[repr(C)]
pub struct Caller {
    /// The call's image return address.
    pub c0: Cell<u32>,
    /// The return address above it.
    pub c1: Cell<u32>,
    /// Calls counted.
    pub count: Cell<u32>,
    /// The lazy update (UL_CARGO ..).
    pub target: Cell<u8>,
    /// 1 once the entry holds a site.
    pub used: Cell<u8>,
}
x4::cell_struct!(Caller { c0, c1, count, target, used });

/// An empty callers entry (the zeroed table).
#[allow(clippy::declare_interior_mutable_const)]
pub const NO_CALLER: Caller = Caller {
    c0: Cell::new(0),
    c1: Cell::new(0),
    count: Cell::new(0),
    target: Cell::new(0),
    used: Cell::new(0),
};

/// A copy of one callers entry, for the sorted text (C's `static ul_caller_t sorted[]`).
#[derive(Clone, Copy, Default)]
pub struct Site {
    /// The call's image return address.
    pub c0: u32,
    /// The return address above it.
    pub c1: u32,
    /// Calls counted.
    pub count: u32,
    /// The lazy update.
    pub target: u8,
}

/// An empty sorted entry.
pub const NO_SITE: Site = Site { c0: 0, c1: 0, count: 0, target: 0 };

/// The low byte of a forced update's flag argument (C masks the argument to its low byte).
pub const FORCE_BYTE: u64 = 255;

/// Our page's size: one page, protected and flushed whole (C's 4 KiB).
pub const PAGE_BYTES: usize = 4096;
