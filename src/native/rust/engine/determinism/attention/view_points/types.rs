//! The module's modes, records and sizes (the C module's types.h, which C keeps for its tests and neighbours).
use x4::Component;
use x4::data::{attention, attention_level, component};

/// View points kept: one per pilot slot.
pub const POINTS_MAX: usize = 8;
/// Attention levels counted per step (X4's levels 0..11).
pub const LEVELS: usize = component::proposed::ATTENTION_LEVELS as usize;
/// The lowest level a view point gives itself: X4's own level for the ship its player sits in.
pub const POINT_FLOOR: i32 = attention_level::proposed::NEARBY as i32;
/// Parents looked at for an object's zone or sector.
pub const CLASS_SEARCH_DEPTH: usize = 16;
/// Parents followed when a chain of levels is recomputed.
pub const CHAIN_DEPTH: usize = 17;
/// Neighbouring zones asked at one latch at most.
pub const NEIGHBOURS_MAX: usize = 512;

/// Phantom players at most.
pub const PHANTOMS_MAX: usize = 16;
/// Stops of one phantom player's route at most.
pub const ROUTE_STOPS_MAX: usize = 8;

/// Diagnostic rows kept in the ring.
pub const ROWS_KEPT: usize = 8192;
/// Return addresses kept per row above the trigger.
pub const ROW_CHAIN: usize = 4;
/// Objects remembered with their last level (a power of two).
pub const OBJECTS_REMEMBERED: usize = 262_144;
/// Trigger and caller pairs counted.
pub const CALLER_PAIRS: usize = 24;

/// Known trigger call sites (camera handlers first, then cutscene shots).
pub const TRIGGERS: usize = attention::TRIGGER_RETURNS.len();
/// Return addresses the UI filter looks at.
pub const UI_STACK_FRAMES: usize = 62;
/// Client-local scopes counted, NONE included.
pub const UI_SCOPES: usize = 7;

/// Bytes of our page: the hook's word, the universe word, the shadow universe record.
pub const PAGE_SIZE: usize = 0x10000;
/// Offset of the word holding the hook X4's compute_attention call goes through.
pub const PAGE_HOOK: usize = 0x0;
/// Offset of the word the rewritten universe loads read.
pub const PAGE_UNIVERSE: usize = 0x8;
/// Our page: the second hook's address, read by the rewritten call of slot 688.
pub const PAGE_ACTIVE: usize = 0x10;
/// Offset of the shadow universe record.
pub const PAGE_SHADOW: usize = 0x1000;
/// Bytes of the shadow universe record.
pub const SHADOW_SIZE: usize = x4::data::universe::STANDIN_SIZE as usize;
/// Bytes of the ConnectTo stub's page.
pub const STUB_SIZE: usize = 0x1000;
/// The universe loads we redirect.
pub const LOAD_SITES: usize = attention::site::UNIVERSE_LOAD_SITES.len();
/// X4 functions that hold our sites and must be the ones studied (ConnectTo apart).
pub const NEEDED_FUNCTIONS: usize = 12;
/// Bytes of the pin check's copy: fits the largest needed function.
pub const PIN_COPY_SIZE: usize = 1280;

x4::c_enum! {
    /// What the module does with attention (native_gate_view_points).
    pub Mode: i32 {
        /// Not armed: X4's own levels.
        OFF = 0,
        /// The levels come from the view points.
        PLAYERS = 1,
        /// Both are computed, X4's own is kept; differences are counted.
        OBSERVE = 2,
    }
}

x4::c_enum! {
    /// What a filter does with the evaluations it recognises (native_gate_view_triggers, native_gate_view_ui).
    pub FilterMode: i32 {
        /// The filter is off.
        OFF = 0,
        /// They are answered with the object's current level.
        BLOCK = 1,
        /// They are only counted.
        OBSERVE = 2,
    }
}

x4::c_enum! {
    /// The client-local scope the frame thread is in (the UI filter's answer).
    pub UiScope: u32 {
        /// None: the simulation's own work.
        NONE = 0,
        /// A presentation scope is open.
        PRESENT = 1,
        /// A call this client makes alone for its own view.
        VIEW = 2,
        /// The stock dispatch of a presentation id.
        DISPATCH = 3,
        /// GameRender's Move.
        RENDER = 4,
        /// The UI controller's Move.
        SLOT6 = 5,
        /// A camera event.
        CAMERA = 6,
    }
}

x4::c_enum! {
    /// Where the view point comes from without pilot slots (native_gate_view_points_source).
    pub SourceMode: i32 {
        /// X4's local player object.
        PLAYER = 0,
        /// The ship or station the player object occupies.
        SHIP = 1,
    }
}

x4::c_enum! {
    /// Where the latched view points came from at the last latch.
    pub LatchSource: u32 {
        /// Nothing latched yet.
        NONE = 0,
        /// The pilot slots.
        SLOTS = 1,
        /// X4's local player object.
        PLAYER = 2,
        /// The ship the player object occupies.
        SHIP = 3,
    }
}

/// Every pilot slot counts (bit k-1 = slot k).
pub const MASK_ALL: u32 = (1 << POINTS_MAX) - 1;

/// One diagnostic row: an object whose level changed (C's view_row_t).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ChangeRow {
    /// The step it changed in.
    pub tick: u64,
    /// The object's portable key.
    pub key: u64,
    /// The RVA of its vtable: which compute_attention ran.
    pub vtable: u32,
    /// The first return address above SetAttention: who asked.
    pub trigger: u32,
    /// The next return addresses above the trigger.
    pub chain: [u32; ROW_CHAIN],
    /// The level the view points gave.
    pub level: i32,
    /// X4's own level in 'observe' (-1: not computed).
    pub camera: i32,
    /// The key's class.
    pub klass: u8,
}

impl ChangeRow {
    /// An empty row (C's memset 0).
    pub const EMPTY: Self =
        Self { tick: 0, key: 0, vtable: 0, trigger: 0, chain: [0; ROW_CHAIN], level: 0, camera: 0, klass: 0 };
}

/// An object remembered with its last levels (C's view_row_seen_t).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SeenObject {
    /// The object (None: a free entry).
    pub object: Option<Component>,
    /// Its last level.
    pub level: i32,
    /// Its last camera level.
    pub camera: i32,
}

impl SeenObject {
    /// A free entry.
    pub const EMPTY: Self = Self { object: None, level: 0, camera: 0 };
}

/// A trigger and its own caller, counted (C's view_caller_t).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct CallerPair {
    /// The trigger's return address.
    pub trigger: u32,
    /// Its caller's return address.
    pub caller: u32,
    /// Evaluations it asked for.
    pub count: u64,
}

impl CallerPair {
    /// An unused pair.
    pub const EMPTY: Self = Self { trigger: 0, caller: 0, count: 0 };
}

/// One phantom player's route of saved IDs (C's view_extra_route_t).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Route {
    /// The stops' saved IDs.
    pub saved: [u64; ROUTE_STOPS_MAX],
    /// Their runtime IDs, found once.
    pub runtime: [u64; ROUTE_STOPS_MAX],
    /// Stops in use.
    pub stops: u32,
}

impl Route {
    /// An empty route.
    pub const EMPTY: Self = Self { saved: [0; ROUTE_STOPS_MAX], runtime: [0; ROUTE_STOPS_MAX], stops: 0 };
}

/// One latch's view points while they are taken, before they replace the latched set (C's view_latch_set).
#[derive(Clone, Copy)]
pub struct LatchSet {
    /// The view points in order.
    pub points: [Option<Component>; POINTS_MAX],
    /// Their runtime IDs.
    pub ids: [u64; POINTS_MAX],
    /// Each point's pilot slot.
    pub slots: [u8; POINTS_MAX],
    /// Points taken.
    pub count: u32,
    /// Where they came from.
    pub source: LatchSource,
    /// Dead slots' spacesuits among them.
    pub suits: u32,
    /// Players in a container outside the zone of their own ship.
    pub followed: u32,
    /// The slots nobody is at (bit k-1 = slot k).
    pub nobody: u32,
    /// Each point's zone.
    pub zones: [Option<Component>; POINTS_MAX],
    /// Their runtime IDs.
    pub zone_ids: [u64; POINTS_MAX],
    /// The zone a point left for another sector, or none.
    pub left: [Option<Component>; POINTS_MAX],
    /// The zone a point came into since the last latch, or none.
    pub entered: [Option<Component>; POINTS_MAX],
    /// Where each view is worked out for itself: the points that are as they were at the last latch, bit place,
    pub stay: u32,
    /// and the places those had then.
    pub stood: u32,
}

impl LatchSet {
    /// An empty set (C clears all but the points and IDs, which nothing reads past the count).
    pub const EMPTY: Self = Self {
        points: [None; POINTS_MAX],
        ids: [0; POINTS_MAX],
        slots: [0; POINTS_MAX],
        count: 0,
        source: LatchSource::NONE,
        suits: 0,
        followed: 0,
        nobody: 0,
        zones: [None; POINTS_MAX],
        zone_ids: [0; POINTS_MAX],
        left: [None; POINTS_MAX],
        entered: [None; POINTS_MAX],
        stay: 0,
        stood: 0,
    };
}
