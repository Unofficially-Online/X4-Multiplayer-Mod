//! The module's limits, kinds and records (C's field_scan/types.h): a capsule, a group's space and a thread's
//! context, laid out as C's (the tests and the kept C part read them by their C names).
use x4::c::Opaque;
use x4::data::random;
use x4::{Address, Cell};

/// Up to this many capsules every candidate is tested against each; more: the grid (C's FSC_EXACT).
pub const EXACT: usize = 6;
/// Capsules of one fill at most (C's FSC_SHAPES_MAX).
pub const SHAPES_MAX: usize = 16384;
/// Including boundaries of one region at most (C's FSC_INCLUDED).
pub const INCLUDED: usize = 64;
/// The region's own group and one per tube (C's FSC_GROUPS).
pub const GROUPS: usize = 33;
/// Bits of a draw's grid cell (C's FSC_GRID_BITS).
pub const GRID_BITS: u32 = 6;
/// Grid cells per draw: a row of the grid is one 64-bit word (C's FSC_GRID).
pub const GRID: usize = 64;
/// Rows of the grid marked by boxes for one fill at most; past that row by row (C's FSC_MARKS).
pub const MARKS: u32 = 200_000;
/// A fill of this many candidates is marked row by row from the start (C's FSC_FINE_MIN).
pub const FINE_MIN: u32 = 4096;
/// Thread contexts (C's FSC_CTXS).
pub const CONTEXTS: usize = 16;
/// A fill's first candidates after its anchor: compared, none skipped (C's FSC_AUDIT).
pub const AUDIT: u32 = 16;
/// A fill of fewer candidates is left alone (C's FSC_MIN).
pub const MIN_CANDIDATES: u32 = 64;
/// The shift from a u32 draw to its grid cell (C's `32u - FSC_GRID_BITS`).
pub const CELL_SHIFT: u32 = 32 - GRID_BITS;
/// One u32 draw as a fraction of 2^31 (C's `1.0 / 2147483648.0`).
pub const DRAW_UNIT: f64 = 1.0 / 2_147_483_648.0;
/// The density X4 counts as inside (C's 0.0001f; 0xee9320's comiss).
pub const DENSITY_MIN: f32 = 0.0001;

/// What the module does (C's fsc_mode: FSC_OFF / FSC_CHECK / FSC_SKIP; any int is kept).
pub mod mode {
    /// Nothing (C's FSC_OFF).
    pub const OFF: i32 = 0;
    /// Candidates compared, none skipped (C's FSC_CHECK).
    pub const CHECK: i32 = 1;
    /// Candidates certainly outside skipped (C's FSC_SKIP).
    pub const SKIP: i32 = 2;
}

/// The first difference from X4 (C's fsc_fault values).
pub mod fault {
    /// The loop's frame is not the one this was written for (C's FSC_FAULT_FRAME).
    pub const FRAME: i32 = 1;
    /// X4's chain state differs from the gate's (C's FSC_FAULT_CHAIN).
    pub const CHAIN: i32 = 2;
    /// X4's candidate index differs (C's FSC_FAULT_COUNTER).
    pub const COUNTER: i32 = 3;
    /// X4's answer differs from the gate's verdict (C's FSC_FAULT_VERDICT).
    pub const VERDICT: i32 = 4;
    /// X4's position differs beyond the margin (C's FSC_FAULT_POSITION).
    pub const POSITION: i32 = 5;
    /// Kinds of fault (C's FSC_FAULTS).
    pub const KINDS: i32 = 6;
}

/// Why a fill has no skip (C's FSC_WHY_*).
pub mod why {
    /// Another reason (C's FSC_WHY_OTHER).
    pub const OTHER: u32 = 0;
    /// The field's functions are not known ones (C's FSC_WHY_FIELD).
    pub const FIELD: u32 = 1;
    /// The grid is marked all over (C's FSC_WHY_FULL).
    pub const FULL: u32 = 2;
    /// Reasons (C's FSC_WHYS).
    pub const KINDS: usize = 3;
}

/// The kind of function that made a fill's class unknown (C's FSC_ODD_*).
pub mod odd {
    /// A boundary's "contains" (C's FSC_ODD_CONTAINS).
    pub const CONTAINS: usize = 0;
    /// A boundary's shape test (C's FSC_ODD_SHAPE).
    pub const SHAPE: usize = 1;
    /// A tube's group test (C's FSC_ODD_GROUP).
    pub const GROUP: usize = 2;
    /// A tube piece's shape test (C's FSC_ODD_PIECE).
    pub const PIECE: usize = 3;
    /// A refused field's offset function (C's FSC_ODD_OFFSET).
    pub const OFFSET: usize = 4;
    /// A refused field's "near the arrival" function (C's FSC_ODD_NEAR).
    pub const NEAR: usize = 5;
    /// Kinds (C's FSC_ODDS).
    pub const KINDS: usize = 6;
}

/// A boundary as the scan classifies it (C's FSC_B_*).
pub mod boundary {
    /// Another class (C's FSC_B_OTHER).
    pub const OTHER: i32 = 0;
    /// One sphere or capsule shape (C's FSC_B_SHAPE).
    pub const SHAPE: i32 = 1;
    /// A box (C's FSC_B_BOX).
    pub const BOX: i32 = 2;
    /// A spline tube with its group of capsules (C's FSC_B_TUBE).
    pub const TUBE: i32 = 3;
}

/// X4's random chain one step on: `s * A + C` rotated right by 30 (C's fsc_step).
pub fn chain_step(s: u64) -> u64 {
    let s = s.wrapping_mul(random::proposed::PCG_MULTIPLIER).wrapping_add(random::proposed::PCG_INCREMENT);
    s.rotate_right(30)
}

/// A capsule in its group's space (C's fsc_shape_t; a row of the thread's heap list).
#[repr(C)]
pub struct Shape {
    /// The axis' start a.
    pub a: Cell<[f64; 3]>,
    /// b - a.
    pub d: Cell<[f64; 3]>,
    /// |b - a|^2.
    pub dd: Cell<f64>,
    /// The radius with its margin, squared.
    pub r2: Cell<f64>,
    /// The radius (with its margin once the fill is built).
    pub reach: Cell<f64>,
    /// Per draw: the u32 value below which the candidate is certainly outside.
    pub lo: Cell<[u32; 3]>,
    /// Per draw: the u32 value above which the candidate is certainly outside.
    pub hi: Cell<[u32; 3]>,
    /// Its group (an index of the context's groups).
    pub group: Cell<u32>,
    /// A candidate's (x - a) . d: what it is at draws 0, 0, 0, then per unit of the u32 draws 1, 2, 3 (from the anchor).
    pub along: Cell<[f64; 4]>,
    /// The least and the greatest (x - a) . d between the shape's flat ends, each moved out by its margin.
    pub ends: Cell<[f64; 2]>,
}
x4::cell_struct!(Shape { a, d, dd, r2, reach, lo, hi, group, along, ends });

/// A group's space: a region position p is `m p + b` in it (C's fsc_group_t).
#[repr(C)]
pub struct Group {
    /// The rotation part.
    pub m: Cell<[[f64; 3]; 3]>,
    /// The move part.
    pub b: Cell<[f64; 3]>,
    /// The largest |entry| of the rotation, at least 1.
    pub scale: Cell<f64>,
    /// The size of its own move.
    pub size: Cell<f64>,
    /// The largest extent of its capsules.
    pub extent: Cell<f64>,
    /// The position's margin in this group.
    pub eps: Cell<f64>,
    /// The group-space move of one unit of draw 1, 2, 3.
    pub col: Cell<[[f64; 3]; 3]>,
    /// The group-space position of draws 0, 0, 0 (from the anchor).
    pub base: Cell<[f64; 3]>,
    /// Draw k of a group-space point x is w[k] . (x - base).
    pub w: Cell<[[f64; 3]; 3]>,
    /// |w[k]|.
    pub wn: Cell<[f64; 3]>,
    /// 1 when w is known (the cell is neither flat nor sheared).
    pub boxed: Cell<i32>,
}
x4::cell_struct!(Group { m, b, scale, size, extent, eps, col, base, w, wn, boxed });

impl Group {
    /// All zero (C's static storage).
    pub const fn empty() -> Group {
        Group {
            m: Cell::new([[0.0; 3]; 3]),
            b: Cell::new([0.0; 3]),
            scale: Cell::new(0.0),
            size: Cell::new(0.0),
            extent: Cell::new(0.0),
            eps: Cell::new(0.0),
            col: Cell::new([[0.0; 3]; 3]),
            base: Cell::new([0.0; 3]),
            w: Cell::new([[0.0; 3]; 3]),
            wn: Cell::new([0.0; 3]),
            boxed: Cell::new(0),
        }
    }

    /// Every field zero (C's memset).
    pub fn clear(&self) {
        self.m.set([[0.0; 3]; 3]);
        self.b.set([0.0; 3]);
        self.scale.set(0.0);
        self.size.set(0.0);
        self.extent.set(0.0);
        self.eps.set(0.0);
        self.col.set([[0.0; 3]; 3]);
        self.base.set([0.0; 3]);
        self.w.set([[0.0; 3]; 3]);
        self.wn.set([0.0; 3]);
        self.boxed.set(0);
    }
}

/// Bytes of the loop frame's rows kept to know a fill (C's frame[0x90]).
pub const FRAME_KEY_BYTES: usize = 0x90;
/// Bytes of the cell's centre kept (C's origin[16]).
pub const ORIGIN_KEY_BYTES: usize = 16;
/// Bytes of the first draw's half extent kept (C's ext_z[4]).
pub const EXTENT_KEY_BYTES: usize = 4;

/// One filling thread's context (C's fsc_ctx_t): only its owner thread writes it; the status sums its counters.
#[repr(C)]
pub struct Context {
    /// The owner thread's ID (0: free; taken by compare-and-swap).
    pub owner: core::sync::atomic::AtomicI32,
    /// The loop frame of the fill this is of.
    pub body: Cell<Address>,
    /// The fill's region.
    pub region: Cell<Address>,
    /// The fill's field.
    pub field: Cell<Address>,
    /// The fill's number of candidates.
    pub count: Cell<u32>,
    /// The frame's rows at the fill's start.
    pub frame: Cell<[u8; FRAME_KEY_BYTES]>,
    /// The cell's centre at the fill's start.
    pub origin: Cell<[u8; ORIGIN_KEY_BYTES]>,
    /// The first draw's half extent at the fill's start.
    pub ext_z: Cell<[u8; EXTENT_KEY_BYTES]>,
    /// 1 once a fill was seen.
    pub have: Cell<i32>,
    /// 1 when the fill's geometry is known.
    pub usable: Cell<i32>,
    /// 1 when X4 leaves candidates near the arrival out (its index may jump).
    pub prefilter: Cell<i32>,
    /// 1 when the fill uses the grid.
    pub gridded: Cell<i32>,
    /// Capsules of the fill.
    pub shapes: Cell<u32>,
    /// Groups of the fill.
    pub groups: Cell<u32>,
    /// Capsules the heap list holds room for.
    pub room: Cell<u32>,
    /// The heap list of capsules (C's fsc_shape_t *; grown by the kept C part).
    pub shape: Cell<Opaque>,
    /// The groups' spaces.
    pub group: [Group; GROUPS],
    /// Few capsules: draw 1's low bound per capsule.
    pub lo0: Cell<[u32; EXACT]>,
    /// Few capsules: draw 1's high bound per capsule.
    pub hi0: Cell<[u32; EXACT]>,
    /// The position's move per unit of draw 1, 2, 3.
    pub step: Cell<[[f64; 3]; 3]>,
    /// The position's margin.
    pub eps: Cell<f64>,
    /// Draw 1's cells with any mark.
    pub slab: Cell<u64>,
    /// [draw 1's cell][draw 2's cell] bit draw 3's cell: a capsule may reach it.
    pub grid: Cell<[[u64; GRID]; GRID]>,
    /// The candidate X4 was last seen at, or the one handed back.
    pub counter: Cell<u32>,
    /// That candidate's chain state.
    pub state: Cell<u64>,
    /// 1 once the anchor is taken.
    pub anchored: Cell<i32>,
    /// Candidates compared since the anchor.
    pub audited: Cell<u32>,
    /// The anchor's draws.
    pub f0: Cell<[f64; 3]>,
    /// X4's position for the anchor.
    pub point0: Cell<[f64; 3]>,
    /// The largest position difference so far.
    pub worst: Cell<f64>,
    /// 1 while a scan's result is pending.
    pub predicted: Cell<i32>,
    /// Where the last scan stopped.
    pub stop: Cell<u32>,
    /// The chain state before that candidate.
    pub stop_state: Cell<u64>,
    /// Density calls seen.
    pub calls: Cell<u64>,
    /// Calls of fills too small.
    pub small: Cell<u64>,
    /// Calls of fills without a skip.
    pub idle: Cell<u64>,
    /// Candidates X4 rejected.
    pub rejected: Cell<u64>,
    /// Scans run.
    pub scans: Cell<u64>,
    /// Candidates skipped.
    pub skipped: Cell<u64>,
    /// Hand-backs to X4.
    pub handed: Cell<u64>,
    /// The longest hand-back.
    pub longest: Cell<u64>,
    /// Candidates compared.
    pub checked: Cell<u64>,
    /// Of those, certainly outside.
    pub would_skip: Cell<u64>,
    /// The largest position difference in millionths of the margin.
    pub position_ppm: Cell<u64>,
    /// Candidates compared on a grid.
    pub grid_checked: Cell<u64>,
    /// Of those, certainly outside.
    pub grid_would_skip: Cell<u64>,
    /// 1 when this fill's grid was marked row by row.
    pub fine: Cell<i32>,
    /// Candidates compared on such grids.
    pub fine_checked: Cell<u64>,
    /// Of those, certainly outside.
    pub fine_would_skip: Cell<u64>,
    /// Why this fill has no skip (why::*).
    pub why: Cell<u32>,
    /// Candidates of fills without a skip, by reason.
    pub idle_by: Cell<[u64; why::KINDS]>,
    /// Of those, the ones X4 sent on (rejected).
    pub idle_out: Cell<[u64; why::KINDS]>,
}
x4::cell_struct!(Context {
    owner,
    body,
    region,
    field,
    count,
    frame,
    origin,
    ext_z,
    have,
    usable,
    prefilter,
    gridded,
    shapes,
    groups,
    room,
    shape,
    group,
    lo0,
    hi0,
    step,
    eps,
    slab,
    grid,
    counter,
    state,
    anchored,
    audited,
    f0,
    point0,
    worst,
    predicted,
    stop,
    stop_state,
    calls,
    small,
    idle,
    rejected,
    scans,
    skipped,
    handed,
    longest,
    checked,
    would_skip,
    position_ppm,
    grid_checked,
    grid_would_skip,
    fine,
    fine_checked,
    fine_would_skip,
    why,
    idle_by,
    idle_out
});

impl Context {
    /// All zero (C's static storage).
    pub const fn empty() -> Context {
        Context {
            owner: core::sync::atomic::AtomicI32::new(0),
            body: Cell::new(Address::NULL),
            region: Cell::new(Address::NULL),
            field: Cell::new(Address::NULL),
            count: Cell::new(0),
            frame: Cell::new([0; FRAME_KEY_BYTES]),
            origin: Cell::new([0; ORIGIN_KEY_BYTES]),
            ext_z: Cell::new([0; EXTENT_KEY_BYTES]),
            have: Cell::new(0),
            usable: Cell::new(0),
            prefilter: Cell::new(0),
            gridded: Cell::new(0),
            shapes: Cell::new(0),
            groups: Cell::new(0),
            room: Cell::new(0),
            shape: Cell::new(Opaque::NULL),
            group: [const { Group::empty() }; GROUPS],
            lo0: Cell::new([0; EXACT]),
            hi0: Cell::new([0; EXACT]),
            step: Cell::new([[0.0; 3]; 3]),
            eps: Cell::new(0.0),
            slab: Cell::new(0),
            grid: Cell::new([[0; GRID]; GRID]),
            counter: Cell::new(0),
            state: Cell::new(0),
            anchored: Cell::new(0),
            audited: Cell::new(0),
            f0: Cell::new([0.0; 3]),
            point0: Cell::new([0.0; 3]),
            worst: Cell::new(0.0),
            predicted: Cell::new(0),
            stop: Cell::new(0),
            stop_state: Cell::new(0),
            calls: Cell::new(0),
            small: Cell::new(0),
            idle: Cell::new(0),
            rejected: Cell::new(0),
            scans: Cell::new(0),
            skipped: Cell::new(0),
            handed: Cell::new(0),
            longest: Cell::new(0),
            checked: Cell::new(0),
            would_skip: Cell::new(0),
            position_ppm: Cell::new(0),
            grid_checked: Cell::new(0),
            grid_would_skip: Cell::new(0),
            fine: Cell::new(0),
            fine_checked: Cell::new(0),
            fine_would_skip: Cell::new(0),
            why: Cell::new(0),
            idle_by: Cell::new([0; why::KINDS]),
            idle_out: Cell::new([0; why::KINDS]),
        }
    }

    /// Every field zero, the owner too (C's memset of the context; padding is never read).
    pub fn clear(&self) {
        self.owner.store(0, core::sync::atomic::Ordering::Relaxed);
        self.body.set(Address::NULL);
        self.region.set(Address::NULL);
        self.field.set(Address::NULL);
        self.count.set(0);
        self.frame.set([0; FRAME_KEY_BYTES]);
        self.origin.set([0; ORIGIN_KEY_BYTES]);
        self.ext_z.set([0; EXTENT_KEY_BYTES]);
        self.have.set(0);
        self.usable.set(0);
        self.prefilter.set(0);
        self.gridded.set(0);
        self.shapes.set(0);
        self.groups.set(0);
        self.room.set(0);
        self.shape.set(Opaque::NULL);
        for group in &self.group {
            group.clear();
        }
        self.lo0.set([0; EXACT]);
        self.hi0.set([0; EXACT]);
        self.step.set([[0.0; 3]; 3]);
        self.eps.set(0.0);
        self.slab.set(0);
        self.grid_clear();
        self.clear_scan();
    }

    /// Every row of the grid zero (C's memset of grid).
    pub fn grid_clear(&self) {
        for z in 0..GRID {
            for y in 0..GRID {
                self.grid.set_at2(z, y, 0);
            }
        }
    }

    /// The fields after the grid zero (the rest of C's memset of the context).
    fn clear_scan(&self) {
        self.counter.set(0);
        self.state.set(0);
        self.anchored.set(0);
        self.audited.set(0);
        self.f0.set([0.0; 3]);
        self.point0.set([0.0; 3]);
        self.worst.set(0.0);
        self.predicted.set(0);
        self.stop.set(0);
        self.stop_state.set(0);
        for counter in [
            &self.calls,
            &self.small,
            &self.idle,
            &self.rejected,
            &self.scans,
            &self.skipped,
            &self.handed,
            &self.longest,
            &self.checked,
            &self.would_skip,
            &self.position_ppm,
            &self.grid_checked,
            &self.grid_would_skip,
        ] {
            counter.set(0);
        }
        self.fine.set(0);
        self.fine_checked.set(0);
        self.fine_would_skip.set(0);
        self.why.set(0);
        self.idle_by.set([0; why::KINDS]);
        self.idle_out.set([0; why::KINDS]);
    }
}
