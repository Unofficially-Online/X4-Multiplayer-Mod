//! Path transforms' constants, modes, outcomes, sites and records (C: determinism/navigation/path_transforms/types.h).
use x4::data::{
    big_fight_behaviour, chase_behaviour, dock_behaviour, dock_path_behaviour, dock_path_behaviour_base,
    navigation_agent, spline_calculator, steering_flight_control_model, undock_path_behaviour,
};
use x4::facts::{Site, SiteKind};
use x4::{Address, AtomicI64, Cell};

/// Links a live chain is followed at most.
pub const DEPTH: usize = 32;
/// Sites redirected: five pathing calls, the route calculator's two calls, the Steering step's two dock calls,
/// the dock/undock SteeringBehaviours' five calls, BigFightBehaviour's call, ChaseBehaviour's call,
/// AvoidanceCacheRefresh's three FrameTransform (`0x3df3f0`) calls, and TargetPoint::GetTransformInSpace's call.
pub const SITES: usize = 20;
/// The route calculator's first call; it and the next are on the calculator's thread, outside any pass.
pub const SITE_ROUTE: u32 = 5;
/// The first dock site; sites from here on are the Steering step's, SteeringBehaviours', AvoidanceCacheRefresh's,
/// and TargetPoint::GetTransformInSpace's.
pub const SITE_DOCK: u32 = 7;
/// First AvoidanceCacheRefresh site (16..18: `avoid_fast`, `avoid_agent`, `avoid_neighbor`).
pub const SITE_AVOID: u32 = 16;
/// The formation call, whose calls of the window's ticks are rows.
pub const SITE_FORMATION: u32 = 4;
/// Inline published-parent walk hops replaced with live `[comp+0x70]` in non-observe modes:
/// 0..3 AvoidanceCacheRefresh (`0xeaf660`), 4..6 SplineCalculator::Run (`0xec0cb0`).
pub const AVOID_WALKS: usize = 7;
/// Bytes of each inline walk hop patch.
pub const AVOID_WALK_BYTES: usize = 12;

/// One inline published-parent walk hop patch in AvoidanceCacheRefresh or SplineCalculator::Run.
pub struct AvoidWalkPatch {
    /// 9.00 canonical RVA of `shl reg, 7; mov dst, [idx+base+0xe0]`.
    pub rva: u32,
    /// X4's original 12 bytes.
    pub original: [u8; AVOID_WALK_BYTES],
    /// Patched 12 bytes (`mov dst, [base+0x70]; nop8`).
    pub patched: [u8; AVOID_WALK_BYTES],
}

/// Inline published-parent walk hops: AvoidanceCacheRefresh (4) + SplineCalculator::Run (3).
pub const AVOID_WALK_PATCHES: [AvoidWalkPatch; AVOID_WALKS] = [
    AvoidWalkPatch {
        rva: 0x00ea_fc2b,
        original: [0x48, 0xc1, 0xe7, 0x07, 0x4a, 0x8b, 0xbc, 0x2f, 0xe0, 0x00, 0x00, 0x00],
        patched: [0x49, 0x8b, 0x7d, 0x70, 0x0f, 0x1f, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00],
    },
    AvoidWalkPatch {
        rva: 0x00ea_fc6b,
        original: [0x48, 0xc1, 0xe0, 0x07, 0x48, 0x8b, 0xbc, 0x38, 0xe0, 0x00, 0x00, 0x00],
        patched: [0x48, 0x8b, 0x7f, 0x70, 0x0f, 0x1f, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00],
    },
    AvoidWalkPatch {
        rva: 0x00ea_fe12,
        original: [0x48, 0xc1, 0xe3, 0x07, 0x48, 0x8b, 0x9c, 0x0b, 0xe0, 0x00, 0x00, 0x00],
        patched: [0x48, 0x8b, 0x59, 0x70, 0x0f, 0x1f, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00],
    },
    AvoidWalkPatch {
        rva: 0x00ea_fe53,
        original: [0x48, 0xc1, 0xe0, 0x07, 0x48, 0x8b, 0x9c, 0x18, 0xe0, 0x00, 0x00, 0x00],
        patched: [0x48, 0x8b, 0x5b, 0x70, 0x0f, 0x1f, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00],
    },
    AvoidWalkPatch {
        rva: 0x00ec_0ef2,
        original: [0x48, 0xc1, 0xe0, 0x07, 0x48, 0x8b, 0x9c, 0x18, 0xe0, 0x00, 0x00, 0x00],
        patched: [0x48, 0x8b, 0x5b, 0x70, 0x0f, 0x1f, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00],
    },
    AvoidWalkPatch {
        rva: 0x00ec_12e2,
        original: [0x48, 0xc1, 0xe0, 0x07, 0x4a, 0x8b, 0x9c, 0x28, 0xe0, 0x00, 0x00, 0x00],
        patched: [0x49, 0x8b, 0x5d, 0x70, 0x0f, 0x1f, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00],
    },
    AvoidWalkPatch {
        rva: 0x00ec_1322,
        original: [0x48, 0xc1, 0xe0, 0x07, 0x48, 0x8b, 0x9c, 0x18, 0xe0, 0x00, 0x00, 0x00],
        patched: [0x48, 0x8b, 0x5b, 0x70, 0x0f, 0x1f, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00],
    },
];

/// AvoidanceCacheRefresh fast-path `call 0x3df3f0` (`0xeafa98`).
static AVOID_FAST_SITE: Site = Site::new(0x00ea_fa98, &[], None, 0x003d_f3f0, SiteKind::Call, 0);
/// AvoidanceCacheRefresh rebuild agent-neighbor `call 0x3df3f0` (`0xeb0193`).
static AVOID_AGENT_SITE: Site = Site::new(0x00eb_0193, &[], None, 0x003d_f3f0, SiteKind::Call, 0);
/// AvoidanceCacheRefresh rebuild non-agent Gravidar neighbor `call 0x3df3f0` (`0xeb0247`).
static AVOID_NEIGHBOR_SITE: Site = Site::new(0x00eb_0247, &[], None, 0x003d_f3f0, SiteKind::Call, 0);
/// TargetPoint::GetTransformInSpace `call 0x3dde10` (`0xa30e32`, called by PathPass & SteeringFlightControlModel).
static TARGET_POINT_SITE: Site = Site::new(0x00a3_0e32, &[], None, 0x003d_de10, SiteKind::Call, 0);
/// Rows kept in the ring.
pub const RING: usize = 4096;
/// Rows written in one tick at most.
pub const ROWS_PER_TICK: i64 = 256;
/// The gate stop asked for on a failure or a changed site (179 is the fp redirect's).
pub const STOP_REASON: u32 = 180;
/// Ships the dock gate table holds (a power of two).
pub const GATES: usize = 16384;
/// Ticks without an update after which a ship is forgotten, and the sweep's period.
pub const GATE_FORGET: u64 = 600;
/// Bytes of the stubs' page.
pub const PAGE_BYTES: usize = 0x1000;
/// Bytes from one stub to the next on the page.
pub const STUB_STRIDE: u32 = 0x10;
/// Bytes of the stubs together (C's `0x10u * PTF_SITES`).
pub const STUBS_BYTES: u32 = STUB_STRIDE * SITES as u32;
/// Margin a site's displacement to the page keeps from the rel32 limits (C's 0x10000).
pub const REACH_MARGIN: i64 = 0x10000;
/// Ticks a row window spans at most.
pub const WINDOW_TICKS: u64 = 600;
/// Return addresses a window row keeps.
pub const CHAIN_FRAMES: usize = 8;
/// Return addresses a window row looks at.
pub const CHAIN_LOOK: usize = 24;
/// Floats of a transform matrix.
pub const MATRIX: usize = 16;
/// Bytes of a dock row's inputs (its `native` floats).
pub const INPUT_BYTES: usize = 64;
/// Bytes of a dock gate row's entry tuple.
pub const TUPLE_BYTES: usize = 32;
/// A transform matrix as X4 lays it out (position, then three axes, each four floats).
pub type Matrix = [f32; MATRIX];
/// The identity transform the sibling compose starts b's chain from.
pub const IDENTITY: Matrix = [0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

x4::c_enum! {
    /// What the sites do (native_gate_path_transforms).
    pub Mode: i32 {
        /// Not armed.
        OFF = 0,
        /// The default: composed results replace X4's view-cache results.
        SIM = 1,
        /// Both are computed and compared; X4's result stays.
        OBSERVE = 2,
        /// As 'sim', and spans of spaces and siblings composed too (an experiment).
        ALL = 3,
        /// As 'all', and calls outside a joined pass composed too, at the thread's game time (an experiment).
        ALL_OUTSIDE = 4,
    }
}

x4::c_enum! {
    /// What one call did (outcome= of dock and window rows).
    pub Outcome: u32 {
        /// Not on a pathing job in a joined pass: X4's call.
        OUTSIDE = 0,
        /// A flagged, empty or self call: X4's call.
        TRIVIAL = 1,
        /// A link with a NavigationController: X4's call.
        NAV = 2,
        /// b is not a live ancestor of a: X4's call.
        NOT_ANCESTOR = 3,
        /// Spaces only in 'sim': X4's call.
        SPACES = 4,
        /// A composition failed: X4's call, the stage set.
        FAILURE = 5,
        /// Compared ('observe'): X4's result.
        OBSERVE = 6,
        /// The composed result replaced X4's.
        DIVERTED = 7,
    }
}

/// The outcome names of rows, by outcome.
pub const OUTCOME_NAMES: [&str; 8] =
    ["outside", "trivial", "nav", "not_ancestor", "spaces", "failure", "observe", "diverted"];

/// What kind of row a ring row is (its `dock` field).
pub mod row_kind {
    /// A row of a call.
    pub const CALL: u32 = 0;
    /// A dock row: `native` holds the range test's inputs.
    pub const DOCK: u32 = 1;
    /// A row of a call that names the stepping ship (the dock rows' option).
    pub const WITH_SHIP: u32 = 2;
    /// A dock gate row: `native` holds the entry tuple and the counts.
    pub const DOCK_GATE: u32 = 3;
}

/// One redirected call: the fact of its `call rel32`, its name in rows, and whether it targets `0x3df3f0`.
pub struct SiteCall {
    /// The call instruction (its rel32 follows the opcode).
    pub site: &'static Site,
    /// Its name in rows and the status.
    pub name: &'static str,
    /// True when the site calls 6-arg FrameTransform (`0x3df3f0`) rather than 4-arg GetWorldTransform (`0x3dde10`).
    pub is_frame: bool,
}

/// The sixteen redirected calls, in C's order (ptf_sites).
pub const SITE_CALLS: [SiteCall; SITES] = [
    SiteCall {
        site: &navigation_agent::proposed::site::PATHING_HIERARCHY_WALK_CALL_NEXT,
        name: "walk",
        is_frame: false,
    },
    SiteCall {
        site: &navigation_agent::proposed::site::PATHING_HIERARCHY_WALK_CALL_END,
        name: "walk_end",
        is_frame: false,
    },
    SiteCall { site: &navigation_agent::site::POINT_SPACE_TRANSFORM_CALL, name: "point_space", is_frame: false },
    SiteCall {
        site: &navigation_agent::proposed::site::FN_E93FD0_CALL_AGENT_SPACE,
        name: "agent_space",
        is_frame: false,
    },
    SiteCall { site: &navigation_agent::proposed::site::WINGMAN_TARGET_CALL, name: "formation", is_frame: false },
    SiteCall { site: &spline_calculator::proposed::site::RUN_TRANSFORM_CALL_SITE, name: "route", is_frame: false },
    SiteCall {
        site: &spline_calculator::proposed::site::RUN_TRANSFORM_CALL_SITE_2,
        name: "route_obstacle",
        is_frame: false,
    },
    SiteCall {
        site: &steering_flight_control_model::proposed::site::DOCK_POINT_CALL,
        name: "dock_point",
        is_frame: false,
    },
    SiteCall {
        site: &steering_flight_control_model::proposed::site::DOCK_FRAME_CALL,
        name: "dock_frame",
        is_frame: false,
    },
    SiteCall { site: &dock_path_behaviour_base::site::DOCK_PATH_BASE_CALL, name: "dock_path_base", is_frame: false },
    SiteCall { site: &dock_path_behaviour::site::DOCK_PATH_CALL, name: "dock_path", is_frame: false },
    SiteCall { site: &undock_path_behaviour::site::UNDOCK_PATH_CALL, name: "undock_path", is_frame: false },
    SiteCall { site: &dock_behaviour::site::DOCK_SETUP_CALL, name: "dock_setup", is_frame: false },
    SiteCall { site: &dock_behaviour::site::DOCK_STEP_CALL, name: "dock_step", is_frame: false },
    SiteCall { site: &big_fight_behaviour::site::BIG_FIGHT_CALL, name: "big_fight", is_frame: false },
    SiteCall { site: &chase_behaviour::site::CHASE_CALL, name: "chase", is_frame: true },
    SiteCall { site: &AVOID_FAST_SITE, name: "avoid_fast", is_frame: true },
    SiteCall { site: &AVOID_AGENT_SITE, name: "avoid_agent", is_frame: true },
    SiteCall { site: &AVOID_NEIGHBOR_SITE, name: "avoid_neighbor", is_frame: true },
    SiteCall { site: &TARGET_POINT_SITE, name: "target_point", is_frame: false },
];

/// One call of a site as X4 made it: GetWorldTransform-like (a, out, b, flag); `out` is 16 floats.
#[derive(Clone, Copy)]
pub struct Call {
    /// Which site (index into SITE_CALLS).
    pub site: u32,
    /// The component whose transform is asked.
    pub a: Address,
    /// The 16 floats X4 passed: the input and the result.
    pub out: Address,
    /// The frame it is asked in.
    pub b: Address,
    /// X4's flag argument (a low byte set: a call this module leaves alone).
    pub flag: u64,
}

/// A portable reference (C's ptf_ref_t): the key of a component or of its nearest keyed ancestor, its class, the
/// links walked (0xff: none found).
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct PortableRef {
    /// The portable key, 0 none.
    pub key: u64,
    /// World identity's class of the key.
    pub klass: u32,
    /// Links walked up to the keyed one.
    pub depth: u32,
}
x4::plain_struct!(PortableRef { key, klass, depth });

/// A row of the ring (C's ptf_row_t), written field by field; `ready` is the row's index + 1 once written.
#[repr(C)]
pub struct RowCells {
    /// The row's index + 1 when complete, 0 while being written.
    pub ready: AtomicI64,
    /// The tick it was written in.
    pub tick: Cell<u64>,
    /// The site (index into SITE_CALLS).
    pub site: Cell<u32>,
    /// The mode at the time.
    pub mode: Cell<u32>,
    /// 1 when the composed result differed from X4's.
    pub differs: Cell<u32>,
    /// 1 when the chain held an object.
    pub object: Cell<u32>,
    /// a's portable reference.
    pub a: Cell<PortableRef>,
    /// b's portable reference.
    pub b: Cell<PortableRef>,
    /// The object's portable reference.
    pub obj: Cell<PortableRef>,
    /// The object's controller vtable RVA; in dock and window rows the thread class.
    pub ctrl_vt: Cell<u32>,
    /// The pass time (bits shown in the row).
    pub time: Cell<f64>,
    /// The composed result.
    pub sim: Cell<Matrix>,
    /// X4's result; dock rows: the inputs; window rows: the return chain; gate rows: tuple and counts.
    pub native: Cell<Matrix>,
    /// A window or dock row's outcome + 1; 0 other rows.
    pub win: Cell<u32>,
    /// The stepping ship's reference (dock rows' option).
    pub ship: Cell<PortableRef>,
    /// The row kind (row_kind).
    pub dock: Cell<u32>,
}
x4::cell_struct!(RowCells {
    ready,
    tick,
    site,
    mode,
    differs,
    object,
    a,
    b,
    obj,
    ctrl_vt,
    time,
    sim,
    native,
    win,
    ship,
    dock
});

const _: () = assert!(size_of::<RowCells>() == 256);

/// A ship of the dock gate table (C's ptf_gate_t): its runtime ID, last update's tick, its full and cheap
/// updates, the last entry tuple. Under the gate lock.
#[repr(C)]
pub struct GateCells {
    /// The ship, NULL: a free entry.
    pub ship: Cell<Address>,
    /// Its runtime ID.
    pub id: Cell<u64>,
    /// The tick of its last update.
    pub seen: Cell<u64>,
    /// Its full updates.
    pub full: Cell<u64>,
    /// Its cheap updates.
    pub cheap: Cell<u64>,
    /// The last entry tuple.
    pub tuple: Cell<[u8; TUPLE_BYTES]>,
}
x4::cell_struct!(GateCells { ship, id, seen, full, cheap, tuple });

const _: () = assert!(size_of::<GateCells>() == 72);
