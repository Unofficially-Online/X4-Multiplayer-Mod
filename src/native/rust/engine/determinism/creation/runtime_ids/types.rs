//! The runtime IDs' numbers of our own, their modes and routes, and the records C sees.
use x4::c::{Opaque, c_char};
use x4::data::{id_registry, universe_id, universe_id_map};
use x4::{CText, Cell};

/// Runtime IDs off: nothing armed.
pub const MODE_OFF: i32 = 0;
/// Observe: rows only, the list untouched.
pub const MODE_OBSERVE: i32 = 1;
/// Set: the agreed head, nothing recycles.
pub const MODE_SET: i32 = 2;

/// The shared list: what every client allocates alike.
pub const ROUTE_SHARED: u32 = 0;
/// The ui list (the map's block 31): this client's own interface.
pub const ROUTE_UI: u32 = 1;
/// The view list (the map's block 30): this client's own view.
pub const ROUTE_VIEW: u32 = 2;
/// The number of routes.
pub const ROUTE_COUNT: usize = 3;

/// The stop reason of a failed seal or boundary.
pub const STOP_REASON: u32 = 130;
/// The agreed head when the session names none.
pub const DEFAULT_BASE: u32 = 0x10000;
/// The highest agreed head the arm accepts.
pub const BASE_MAX: u32 = 0x80000;
/// The last slot of block 0 (1-based).
pub const BLOCK_LAST: u32 = id_registry::proposed::UNIVERSE_ID_BLOCK_SLOTS;
/// The head entering this block stops the gate.
pub const BLOCK_LIMIT: u32 = 29;
/// The block of the ui list.
pub const LOCAL_UI_BLOCK: u32 = 31;
/// The block of the view list.
pub const LOCAL_VIEW_BLOCK: u32 = 30;
/// A local list with fewer free slots than this allocates from the shared one (and the gate stops).
pub const LOCAL_MIN: u32 = 1024;
/// The block of a hot joiner's load list (session/join/join_ids.h).
pub const JOIN_BLOCK: u32 = 29;

/// The caller table's entries (a power of two; C's diagnostic builds may take more).
pub const CALLERS: usize = 2048;
/// Slots for new caller keys after the main table fills.
pub const CALLERS_LATE: usize = 256;
/// The X4 return addresses a caller entry keeps, innermost first.
pub const FRAMES: usize = 8;
/// The deepest stack an allocation walks, the gate's own frames counted.
pub const STACK: usize = x4::stack::WINDOW_WHOLE;
/// It was this many, and a deeper one lost its outer end (`frames_read::DEEP`).
pub const STACK_BEFORE: usize = 62;
/// The buckets of the saved map's fold.
pub const BUCKETS: usize = 48;
/// The bytes of a cue or AI script name with its NUL.
pub const CUE: usize = 96;
/// A name this long or longer is not a name.
pub const CUE_SANE: u64 = 512;
/// The removal rows' ring.
pub const REMOVE_RING: usize = 1024;
/// The distinct caller keys a tick's row counts by name.
pub const ROW_KEYS: usize = 32;
/// The tick rows' ring.
pub const ROW_RING: usize = 1024;
/// The first and last keys a tick's row keeps.
pub const ROW_ENDS: usize = 4;
/// The joiner's pending physics body owners.
pub const BODY_PENDING: usize = 64;

/// A runtime ID's slot (1-based) from its low bits.
pub const SLOT_MASK: u32 = universe_id::INDEX_MASK;
/// A slot's block: (slot - 1) >> BLOCK_SHIFT.
pub const BLOCK_SHIFT: u32 = id_registry::proposed::UNIVERSE_ID_BLOCK_SHIFT;
/// The 16-bit generation of a slot.
pub const GENERATION_MASK: u32 = universe_id_map::GENERATION_MASK;
/// A runtime ID's generation sits above its slot bits.
pub const GENERATION_SHIFT: u32 = universe_id_map::proposed::GENERATION_SHIFT;
/// The map's block pointers.
pub const BLOCK_COUNT: u32 = universe_id_map::proposed::BLOCK_COUNT;

/// X4's AssignNewID in C's form: the object, its new runtime ID (C's created_assign_fn).
pub type AssignFn = extern "C" fn(Opaque) -> u64;
/// X4's Remove: the map, the ID; the low byte says whether it removed (C's rid_remove_fn).
pub type RemoveFn = extern "C" fn(Opaque, u64) -> u64;
/// SMem::Allocate(size, -, -, -, alignment).
pub type AllocateFn = extern "C" fn(usize, u64, u64, u64, u32) -> Opaque;

/// The map's counters (C's rid_counts_t).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Counts {
    /// Inserts ever.
    pub inserts: u64,
    /// Live slots.
    pub live: u32,
    /// Free slots on the list.
    pub free: u32,
    /// The free list's head (1-based).
    pub head: u32,
    /// The free list's tail.
    pub tail: u32,
    /// The highest generation.
    pub generation: u32,
    /// C's tail padding, zero as C's memset leaves it (callers compare the record bytewise).
    pub pad: u32,
}

/// The shared list's fields kept aside while a local list is in the map (C's rid_fields_t).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Fields {
    /// The head.
    pub head: u32,
    /// The tail.
    pub tail: u32,
    /// The free count.
    pub free: u32,
}

/// A local list in a block of the map's own (C's rid_local_t): written under X4's map lock.
#[repr(C)]
pub struct LocalList {
    /// Allocations from it.
    pub allocs: Cell<u64>,
    /// Removals back onto it.
    pub frees: Cell<u64>,
    /// Its head.
    pub head: Cell<u32>,
    /// Its tail.
    pub tail: Cell<u32>,
    /// Its free slots.
    pub free: Cell<u32>,
}
x4::cell_struct!(LocalList { allocs, frees, head, tail, free });

impl LocalList {
    /// An empty list.
    pub const fn new() -> Self {
        Self {
            allocs: Cell::new(0),
            frees: Cell::new(0),
            head: Cell::new(0),
            tail: Cell::new(0),
            free: Cell::new(0),
        }
    }

    /// Every field from `other` (C's memcpy of the record).
    pub fn copy_from(&self, other: &LocalList) {
        self.allocs.set(other.allocs.get());
        self.frees.set(other.frees.get());
        self.head.set(other.head.get());
        self.tail.set(other.tail.get());
        self.free.set(other.free.get());
    }
}

/// One caller table entry (C's rid_caller_t): written under the callers' lock.
#[repr(C)]
pub struct Caller {
    /// The key: phase, thread class, route, frames, cue.
    pub hash: Cell<u64>,
    /// Allocations with this key; 0 for an empty entry.
    pub count: Cell<u64>,
    /// The X4 return addresses, innermost first.
    pub frames: Cell<[u32; FRAMES]>,
    /// 0 load, 1 play.
    pub phase: Cell<u8>,
    /// The thread class.
    pub thread: Cell<u8>,
    /// The route.
    pub route: Cell<u8>,
    /// The cue or AI script name, NUL-terminated.
    pub cue: Cell<[c_char; CUE]>,
}
x4::cell_struct!(Caller { hash, count, frames, phase, thread, route, cue });

impl Caller {
    /// An empty entry.
    pub const fn new() -> Self {
        Self {
            hash: Cell::new(0),
            count: Cell::new(0),
            frames: Cell::new([0; FRAMES]),
            phase: Cell::new(0),
            thread: Cell::new(0),
            route: Cell::new(0),
            cue: Cell::new([0; CUE]),
        }
    }

    /// Every field from `other` (C's struct copy).
    pub fn copy_from(&self, other: &Caller) {
        self.hash.set(other.hash.get());
        self.count.set(other.count.get());
        self.frames.set(other.frames.get());
        self.phase.set(other.phase.get());
        self.thread.set(other.thread.get());
        self.route.set(other.route.get());
        self.cue.set(other.cue.get());
    }
}

/// One removal row (C's rid_remove_row_t).
#[repr(C)]
pub struct RemoveRecord {
    /// The tick the removal belongs to.
    pub tick: Cell<u64>,
    /// The removed object's saved ID.
    pub saved: Cell<u64>,
    /// Its place among the tick's removals.
    pub seq: Cell<u32>,
    /// The X4 frames found.
    pub count: Cell<u32>,
    /// The first X4 return addresses.
    pub frames: Cell<[u32; FRAMES]>,
    /// 0 ui, 1 main, 2 other.
    pub thread: Cell<u8>,
}
x4::cell_struct!(RemoveRecord { tick, saved, seq, count, frames, thread });

impl RemoveRecord {
    /// An empty row.
    pub const fn new() -> Self {
        Self {
            tick: Cell::new(0),
            saved: Cell::new(0),
            seq: Cell::new(0),
            count: Cell::new(0),
            frames: Cell::new([0; FRAMES]),
            thread: Cell::new(0),
        }
    }
}

/// One tick's shared allocations (C's rid_row_t).
#[repr(C)]
pub struct TickRow {
    /// The tick.
    pub tick: Cell<u64>,
    /// The next ID at its boundary.
    pub next: Cell<u64>,
    /// The keys mixed in order.
    pub seq: Cell<u64>,
    /// The keys' mixes summed.
    pub sum: Cell<u64>,
    /// Shared allocations.
    pub count: Cell<u32>,
    /// The first slot.
    pub first: Cell<u32>,
    /// The last slot.
    pub last: Cell<u32>,
    /// Distinct keys kept.
    pub keys: Cell<u32>,
    /// Allocations of keys past ROW_KEYS.
    pub other: Cell<u32>,
    /// Allocations per thread class.
    pub threads: Cell<[u32; 3]>,
    /// The distinct keys.
    pub key: Cell<[u32; ROW_KEYS]>,
    /// Each key's allocations.
    pub key_count: Cell<[u32; ROW_KEYS]>,
    /// The first ROW_ENDS keys.
    pub head: Cell<[u32; ROW_ENDS]>,
    /// The last ROW_ENDS keys (a ring).
    pub tail: Cell<[u32; ROW_ENDS]>,
}
x4::cell_struct!(TickRow {
    tick,
    next,
    seq,
    sum,
    count,
    first,
    last,
    keys,
    other,
    threads,
    key,
    key_count,
    head,
    tail
});

impl TickRow {
    /// An empty row.
    pub const fn new() -> Self {
        Self {
            tick: Cell::new(0),
            next: Cell::new(0),
            seq: Cell::new(0),
            sum: Cell::new(0),
            count: Cell::new(0),
            first: Cell::new(0),
            last: Cell::new(0),
            keys: Cell::new(0),
            other: Cell::new(0),
            threads: Cell::new([0; 3]),
            key: Cell::new([0; ROW_KEYS]),
            key_count: Cell::new([0; ROW_KEYS]),
            head: Cell::new([0; ROW_ENDS]),
            tail: Cell::new([0; ROW_ENDS]),
        }
    }

    /// Every field from `other` (C's struct copy).
    pub fn copy_from(&self, other: &TickRow) {
        self.tick.set(other.tick.get());
        self.next.set(other.next.get());
        self.seq.set(other.seq.get());
        self.sum.set(other.sum.get());
        self.count.set(other.count.get());
        self.first.set(other.first.get());
        self.last.set(other.last.get());
        self.keys.set(other.keys.get());
        self.other.set(other.other.get());
        self.threads.set(other.threads.get());
        self.key.set(other.key.get());
        self.key_count.set(other.key_count.get());
        self.head.set(other.head.get());
        self.tail.set(other.tail.get());
    }

    /// Every field zero (C's memset).
    pub fn clear(&self) {
        self.copy_from(&TickRow::new());
    }
}

/// A row of the site table: X4 return addresses lo..hi and their list (C's rid_site_t).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SiteRow {
    /// The first return address.
    pub lo: u32,
    /// The last return address.
    pub hi: u32,
    /// The function the call at lo calls (0 for a body range).
    pub target: u32,
    /// The list it routes to.
    pub route: u8,
    /// 1: a body skipped while the probe's frame runs (slot 6's move).
    pub ui_move: u8,
}

/// A routed body's pin, as C's tests read it (C's rid_body_t).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct BodyPin {
    /// Its 9.00 RVA.
    pub rva: u32,
    /// The pinned bytes.
    pub size: u32,
    /// Their SHA-256 in hex.
    pub sha: CText,
}
