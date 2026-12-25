//! C's navigation octree modes, ring entries and wire limits.
use super::x4_needs::BOUNDS_BYTES;

/// No octree interception.
pub const OFF: i32 = 0;
/// Watch builds without delaying them.
pub const OBSERVE: i32 = 1;
/// Drain builds at the join.
pub const SYNC: i32 = 2;
/// Show records after a fixed tick delay.
pub const DEADLINE: i32 = 3;
/// Show records when every playing client reports them ready.
pub const AGREED: i32 = 4;
/// Longest permitted deadline delay, in ticks.
pub const MAX_DELAY: u32 = 3600;
/// Maximum number of clients represented by a wire admission.
pub const CLIENTS: u32 = 8;
/// Number of pilot slots in the presence mask.
pub const PILOTS: u32 = 8;
/// Bytes in a report before hexadecimal encoding.
pub const REPORT_BYTES: usize = 20;
/// An object without a portable key.
pub const KEY_NONE: u32 = 2;
/// Number of published octree rows retained.
pub const SHOWN_ROWS: u64 = 8192;
/// Number of C slots in the publication ring.
pub const NOCT_RING: usize = SHOWN_ROWS as usize;
/// Number of per-frame lookup rows retained.
pub const LOOK_ROWS: u64 = 16384;

/// A published octree, copied from the ring under the octree lock.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Shown {
    /// Publication tick.
    pub tick: u64,
    /// Runtime object ID.
    pub id: u64,
    /// Time spent building, in microseconds.
    pub micros: u64,
    /// Deadline or assignment tick, according to mode.
    pub due: u64,
    /// Assigned agreement index.
    pub index: u64,
    /// Content hash, zero for a build without local content.
    pub content: u64,
    /// Number of cells.
    pub cells: u64,
    /// Low bit of the request key.
    pub flag: u8,
    /// Built during a join or inline.
    pub joined: u8,
    /// Built from the captured inputs.
    pub snapshot: u8,
    /// Tail bytes in the publication ring.
    pub pad: [u8; 5],
}
x4::plain_struct!(Shown { tick, id, micros, due, index, content, cells, flag, joined, snapshot, pad });

/// A lookup or invalidation counted over one frame.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Lookup {
    /// Frame tick.
    pub tick: u64,
    /// Runtime object ID.
    pub id: u64,
    /// Number of identical observations.
    pub count: u32,
    /// Index in the site's C name table.
    pub site: u8,
    /// Octree request flag.
    pub flag: u8,
    /// Whether the caller requested a build.
    pub ask: u8,
    /// Result code displayed by the lookup row.
    pub result: u8,
}

x4::plain_struct!(Lookup { tick, id, count, site, flag, ask, result });

/// Capacity of the open-addressed request table.
pub const NOCT_RECORDS: usize = 65536;
/// Maximum octrees held back from lookups.
pub const NOCT_HIDDEN: usize = 4096;
/// Recent invalidations retained for builds in flight.
pub const NOCT_INVALS: usize = 4096;
/// Maximum requests opened between joins.
pub const NOCT_FRESH: usize = 8192;
/// Maximum missing octrees marked by hot join.
pub const NOCT_JOIN_MARKS: usize = 4096;
/// Maximum distinct lookups in one frame.
pub const NOCT_LOOK_FRAME: usize = 512;
/// Ring size, also used in the C array declaration.
pub const NOCT_LOOK_RING: usize = LOOK_ROWS as usize;
/// A request without a deadline.
pub const NEVER: u64 = u64::MAX;
/// The gate tick's wait for the builds a join needs, in milliseconds (the gate passes it to noct_join).
/// 180 s covers large megastation tick-0 deadline drains while staying below the relay's 200 s load drop.
pub const JOIN_MS: u32 = 180_000;
/// The gate's stop reason when a site, a pinned block or the slot 1 entry changed or a join timed out (136 is
/// the engine refresh module's).
pub const STOP_REASON: u32 = 137;
/// An empty request slot.
pub const FREE: u8 = 0;
/// A request awaiting a build.
pub const REQUESTED: u8 = 1;
/// A completed, hidden build.
pub const BUILT: u8 = 2;
/// The build reused an existing octree.
pub const NOOP: u8 = 3;

/// A request and its build, modified under the octree lock.
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct Record {
    /// Twice the runtime ID plus the request flag.
    pub key: u64,
    /// Visibility deadline, or NEVER.
    pub due: u64,
    /// Distinguishes successive requests for the same key.
    pub generation: u64,
    /// Build duration.
    pub micros: u64,
    /// One plus the agreement index, zero before assignment.
    pub index: u64,
    /// Frame in which this request opened.
    pub opened: u64,
    /// Content hash.
    pub content: u64,
    /// Number of cells in the result.
    pub cells: u64,
    /// Address of the result in the cache.
    pub octree: x4::Address,
    /// Current request state.
    pub state: u8,
    /// Whether the join built it inline.
    pub inlined: u8,
    /// Whether the builder used a snapshot.
    pub snapshot: u8,
    /// Cleared along with the record on insertion and deletion.
    pub pad: [u8; 5],
}
x4::plain_struct!(Record {
    key,
    due,
    generation,
    micros,
    index,
    opened,
    content,
    cells,
    octree,
    state,
    inlined,
    snapshot,
    pad
});

impl Record {
    /// Live requests count until they become visible or are erased.
    pub fn live(self) -> bool {
        matches!(self.state, REQUESTED | BUILT | NOOP)
    }
}

/// A completed result that lookups cannot see yet, under the octree lock.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Hidden {
    /// Current result address.
    pub octree: x4::Address,
    /// Visibility deadline.
    pub due: u64,
    /// Request identity.
    pub key: u64,
}
x4::plain_struct!(Hidden { octree, due, key });

/// An invalidation recorded under the octree lock.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Invalidation {
    /// Object that lost a request.
    pub id: u64,
    /// Sequence number compared with the start of the build.
    pub serial: u64,
}
x4::plain_struct!(Invalidation { id, serial });

/// A completed octree available to native lookups.
pub const VISIBLE: u8 = 4;
/// Number of assigned indices retained until publication.
pub const NOCT_ORDER: usize = 65536;
/// Indices following the first incomplete one covered by a report.
pub const REPORT_BITS: usize = 128;
/// Bytes holding one report's completion bits (a plain number: the C view sizes its array by it).
pub const REPORT_FLAG_BYTES: usize = 16;
const _: () = assert!(REPORT_FLAG_BYTES * 8 == REPORT_BITS);
/// Size of the C slot table.
pub const GATE_CLIENTS_MAX: usize = CLIENTS as usize;

/// An assigned index, read and written under the octree lock.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Order {
    /// Runtime key and request flag.
    pub key: u64,
    /// Request generation at assignment.
    pub generation: u64,
    /// Tick assigned by the join.
    pub assigned: u64,
    /// Covered by all playing slots.
    pub agreed: u8,
    /// Published by the join.
    pub shown: u8,
    /// Alignment for the following index.
    pub pad: [u8; 6],
}
x4::plain_struct!(Order { key, generation, assigned, agreed, shown, pad });

/// Latest report accepted for one slot under the lock.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Report {
    /// First unfinished index.
    pub first: u64,
    /// Completion of subsequent indices, low bit first.
    pub bits: [u8; REPORT_FLAG_BYTES],
    /// Whether this slot has ever reported.
    pub seen: i32,
    /// Alignment for the next report.
    pub pad: [u8; 4],
}
x4::plain_struct!(Report { first, bits, seen, pad });

/// A portable request awaiting assignment.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Fresh {
    /// Native key including the request flag.
    pub key: u64,
    /// Portable object key.
    pub portable: u64,
    /// Generation of this request.
    pub generation: u64,
    /// Portable object class.
    pub class: u32,
}

/// Maximum number of snapshot keys in the open-addressed table.
pub const NOCT_SNAPS: usize = 16384;
/// Number of parts the join's scratch builder can collect without growing.
pub const SCRATCH_PARTS: usize = 65536;
/// A vector element, including the transform and the unused bytes preceding it.
pub type Part = [u8; x4::data::object_nav_octree_builder::proposed::PART_SIZE as usize];
/// Bytes written by the original collector and restored by the builder.
pub type Bounds = [u8; BOUNDS_BYTES];
const _: () = assert!(BOUNDS_BYTES == x4::data::object_nav_octree_builder::proposed::BOUNDS_SIZE as usize);
/// Unoccupied snapshot bucket.
pub const EMPTY: u8 = 0;
/// Waiting for the next join to sample the object.
pub const PENDING: u8 = 1;
/// Bounds and parts ready to replay.
pub const CAPTURED: u8 = 2;
/// No object was found at capture time.
pub const GONE: u8 = 3;

/// One collection shared by the join and every subsequent build of this request.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Snapshot {
    /// Runtime ID and the trigger-parts flag.
    pub key: u64,
    /// Join that captured the parts.
    pub tick: u64,
    /// C heap allocation owned by this slot until invalidation.
    pub parts: x4::Address,
    /// Number of parts in the allocation.
    pub count: u32,
    /// Empty, pending, captured or gone.
    pub state: u8,
    /// The collector's bounding box.
    pub bounds: [u8; BOUNDS_BYTES],
    /// Tail bytes cleared together with the snapshot.
    pub pad: [u8; 3],
}
x4::plain_struct!(Snapshot { key, tick, parts, count, state, bounds, pad });

impl Snapshot {
    /// A zeroed bucket, with no allocation.
    pub const CLEAR: Self = Self {
        key: 0,
        tick: 0,
        parts: x4::Address::NULL,
        count: 0,
        state: EMPTY,
        bounds: [0; size_of::<Bounds>()],
        pad: [0; 3],
    };
}

/// Context shared by one thread's build, creation and existing-root lookup callbacks.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Context {
    /// Request being built.
    pub key: u64,
    /// Generation that was live at build entry.
    pub generation: u64,
    /// Invalidation serial against which creation checks for staleness.
    pub serial: u64,
    /// Invalidation serial saved when the worker took a request.
    pub pop_serial: u64,
    /// Whether the build started with a record.
    pub has: i32,
    /// The creation and root lookup hooks should observe this context.
    pub valid: i32,
    /// The creation hook returned an octree.
    pub built: i32,
    /// Alignment of the following pointer.
    pub pad: [u8; 4],
    /// Root-keyed result on a build that needed no new octree.
    pub existing: x4::Address,
}
x4::plain_struct!(Context { key, generation, serial, pop_serial, has, valid, built, pad, existing });

/// The output held no octree.
pub const MISS: u32 = 0;
/// A hidden result was given back to the cache.
pub const HIDDEN: u32 = 1;
/// A visible result was returned.
pub const FOUND: u32 = 2;
/// An invalidation erased a record.
pub const INVALIDATED: u32 = 3;
/// Per-thread input buffer for guarded cell reads.
pub const CHUNK_BYTES: usize = 4096;

/// Number of the joiner's native requests retained for the first join.
pub const NOCT_JOIN_WAITS: usize = 1024;
/// What the walk over the models' octrees at a join counts (models_leave).
pub const NOCT_LEAVE_COUNTS: usize = 7;

/// Saver's unshown assignment, keyed by the joiner's own runtime ID during adoption.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Assignment {
    /// Absolute index in the agreement stream.
    pub index: u64,
    /// Runtime object identity on the current side.
    pub id: u64,
    /// Join tick at assignment.
    pub assigned: u64,
    /// Trigger-parts variant.
    pub flag: u8,
    /// All required clients have covered it.
    pub agreed: u8,
    /// Already visible despite a lower unshown index.
    pub shown: u8,
    /// This index still has a current record.
    pub live: u8,
    /// Zero-filled tail of the exported entry.
    pub pad: [u8; 4],
}
x4::plain_struct!(Assignment { index, id, assigned, flag, agreed, shown, live, pad });

/// A hidden key with its deadline, or a visible key with deadline zero.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct JoinKey {
    /// Locally resolved identity.
    pub id: u64,
    /// Visibility deadline.
    pub due: u64,
    /// Trigger-parts variant.
    pub flag: u8,
    /// Zero-filled tail of the exported key.
    pub pad: [u8; 7],
}
x4::plain_struct!(JoinKey { id, due, flag, pad });

impl JoinKey {
    /// Split a local key into the fields used at admission.
    pub fn new(key: u64, due: u64) -> Self {
        Self { id: key >> 1, due, flag: (key & 1) as u8, pad: [0; 7] }
    }

    /// Combine the remapped object and its trigger-parts variant.
    pub fn key(self) -> u64 {
        self.id.wrapping_mul(2) | u64::from(self.flag & 1)
    }
}

/// Maximum number of inline builds selected in one pass.
pub const DUE_MAX: usize = 1024;

/// A candidate for a main-thread build, revalidated after taking the cache lock.
#[derive(Clone, Copy)]
pub struct Candidate {
    /// Object and trigger-parts flag.
    pub key: u64,
    /// Generation observed while scanning for work.
    pub generation: u64,
}

/// All intercepted calls and tail jumps.
pub const SITES: usize = 19;
/// The worker uses both pops and the build call in every mode.
pub const BASE_SITES: usize = 3;
/// One page shared by the call stubs.
pub const STUB_BYTES: usize = 4096;
/// Largest function copied for hashing.
pub const PIN_BYTES: usize = 3072;
/// Delay stored by a mode without a per-request deadline.
pub const DEFAULT_DELAY: u32 = 30;
/// Take a request.
pub const POP: u8 = 0;
/// Build a popped request.
pub const BUILD: u8 = 1;
/// Make an octree from a builder.
pub const MAKE: u8 = 2;
/// Queue an octree.
pub const REQUEST: u8 = 3;
/// Invalidate the object's octrees.
pub const INVALIDATE: u8 = 4;
/// Retrieve a cached result.
pub const GET: u8 = 5;
/// Find the existing octree for a root.
pub const EXISTING: u8 = 6;
/// Ask where a moving part of a collected component is.
pub const POSE: u8 = 7;
/// Ask where a collected child stands in the object.
pub const PLACE: u8 = 8;

/// One call or tail jump, in the coordinates of the base build.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Redirect {
    /// Address of the instruction.
    pub rva: u32,
    /// Address of the original callee.
    pub target: u32,
    /// Call or jump opcode.
    pub op: u8,
    /// Stub operation selected for this site.
    pub kind: u8,
    /// Trailing alignment of the C record.
    pub pad: [u8; 2],
}
x4::plain_struct!(Redirect { rva, target, op, kind, pad });
