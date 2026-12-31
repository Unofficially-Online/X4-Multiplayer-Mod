//! Region camera's numbers the Rust parts use: the page layout and the groups (region_camera/types.h), compared
//! with C's macros at every test program's start (c_api.rs `constants`); and the two records of the fill and
//! store passes the shells define for C (c_api.rs `layouts`; the shell generator reads this folder's top files).
use core::ffi::{c_char, c_uint, c_void};

use x4::c::Opaque;

/// Stand-ins: one per view point (view_points' VIEW_MAX).
pub const STANDINS: usize = 8;

/// The stand-in cutscene manager on our page (C's RC_MANAGER); its camera at +CAMERA_IN_MANAGER.
pub const MANAGER: usize = 0x100;
/// The second stand-in manager (C's RC_MANAGER2): view point 2's camera at +CAMERA_IN_MANAGER.
pub const MANAGER2: usize = 0x200;
/// The shadow universe (C's RC_SHADOW): the view point at +PLAYER_IN_UNIVERSE, the stand-in camera at
/// +CAMERA_IN_UNIVERSE.
pub const SHADOW: usize = 0x400;

/// Where X4's cutscene manager holds its camera (mirrored on our page).
pub const CAMERA_IN_MANAGER: usize = 0xb0;
/// Where X4's universe holds the player (mirrored on our page).
pub const PLAYER_IN_UNIVERSE: usize = 0x230;
/// Where X4's universe holds the camera (mirrored on our page).
pub const CAMERA_IN_UNIVERSE: usize = 0x3d0;

/// View point 1's stand-in camera pair on our page (C's RC_CAMERAS).
pub const CAMERAS: usize = 0x1000;
/// The effect deferral rows kept (C's RC_EFFECT_ROW_RING).
pub const EFFECT_ROWS: usize = 65536;
/// The stub of the effect camera (C's RC_EFFECT_CAMERA_CALL).
pub const EFFECT_CAMERA_CALL: u32 = 56;

/// A stand-in camera's two view banks, this far apart (C's RC_BANK).
pub const BANK: usize = 0x2b0;
/// A stand-in camera's size: the second of a pair follows the first (C's RC_CAMERA_SIZE).
pub const CAMERA_SIZE: usize = 0x1000;

/// The object a policy site's thunk reads (C's RC_OBJ_*).
pub mod object {
    /// No object: a site without a thunk (C's RC_OBJ_NONE).
    pub const NONE: u32 = 0;
    /// r12: a component (C's RC_OBJ_R12).
    pub const R12: u32 = 1;
    /// r12: a mass traffic object, asked through its zone (C's RC_OBJ_R12_TRAFFIC).
    pub const R12_TRAFFIC: u32 = 2;
    /// rdi: a component (C's RC_OBJ_RDI).
    pub const RDI: u32 = 3;
}

/// The global a site's load reads (C's RC_SLOT_*): the policy's sites read the manager or g_Universe.
pub mod slot {
    /// First cutscene manager slot.
    pub const MANAGER: u32 = 0;
    /// Second cutscene manager slot.
    pub const MANAGER2: u32 = 2;
    /// Shadow settings slot for effect distance.
    pub const SETTINGS: u32 = 3;
    /// g_Universe: the pick answers the stand-in's shadow universe (C's RC_SLOT_UNIVERSE).
    pub const UNIVERSE: u32 = 1;
}

/// The written sites (C's RC_SITES).
pub const SITES: usize = 26;
/// The room of one policy thunk on the stub page (C's RC_THUNK_SIZE).
pub const THUNK_SIZE: usize = 0xa0;

/// The redirected calls the policy's traffic hooks stand in for (C's rc_calls indices RC_*_CALL).
pub mod call {
    /// The pass's zone test of a component against the camera (C's RC_ZONE_TEST_CALL).
    pub const ZONE_TEST: u32 = 12;
    /// The lane builder's camera in the frame zone (C's RC_LANE_CAMERA_CALL).
    pub const LANE_CAMERA: u32 = 13;
    /// A traffic object switched on, from the pass (C's RC_ACTIVATE_CALL; the two updates follow it).
    pub const ACTIVATE: u32 = 14;
    /// The lane build's objects with cached waypoints (C's RC_COLLECT_CALL).
    pub const COLLECT: u32 = 17;
    /// First of sixteen Mass Traffic simulation 0x3dde10 calls (UpdateObject, MemberGetPlace, BuildLanes; C's RC_TRAFFIC_REL_CALL).
    pub const TRAFFIC_REL: u32 = 75;
    /// First of five BuildLanes 0x8b04f0 waypoint filter calls (0x8aff80, 0x8b38b0 x2, 0x8b4140 x2; C's RC_MT_WP_FILTER_CALL).
    pub const MT_WP_FILTER: u32 = 91;
    /// First of three BuildLanes 0x8b38b0 0x966d90 waypoint map emplace calls (C's RC_MT_WP_EMPLACE_CALL).
    pub const MT_WP_EMPLACE: u32 = 96;
    /// The 0x3dde10 call of the repair drones' behaviour: where on the ship the part to be mended is (C's RC_REPAIR_BOX_CALL).
    pub const REPAIR_BOX: u32 = 103;
    /// First of the 0x3dde10 calls of X4's scripts: where a place lies in another space (C's RC_PLACE_CALL).
    pub const PLACE: u32 = 107;
    /// How many of them there are (C's RC_PLACE_CALLS; script_place_resolve.rs says which is which).
    pub const PLACES: u32 = 33;
    /// First of three calls of 0x7d3030, a docked ship's place for a trade's traffic (C's RC_TRADE_PLACE_CALL).
    pub const TRADE_PLACE: u32 = 104;
}

/// Camera mode using the latched views (C's RC_VIEW).
pub const VIEW_MODE: i32 = 1;
/// The fixed camera distance while the effects group is held or installed (RC_EFFECT_DISTANCE).
pub const EFFECT_DISTANCE: f32 = 0.5;

/// Indices in the armed and installed group masks and the group name table.
pub mod group {
    /// Effect rows group (RC_EFFECT_ROWS).
    pub const EFFECT_ROWS: u32 = 4;
    /// Highway speed group (RC_HIGHWAY_SPEED).
    pub const HIGHWAY_SPEED: u32 = 14;
    /// Traffic views group (RC_TRAFFIC_VIEWS).
    pub const TRAFFIC_VIEWS: u32 = 18;
    /// Field scan group (RC_FIELD_SCAN).
    pub const FIELD_SCAN: u32 = 24;
    /// Quiet cells group (RC_QUIET_CELLS).
    pub const QUIET_CELLS: u32 = 25;
    /// Fields group (RC_FIELDS).
    pub const FIELDS: u32 = 1;
    /// Highway group (RC_HIGHWAY).
    pub const HIGHWAY: u32 = 5;
    /// Scenes group (RC_SCENES).
    pub const SCENES: u32 = 6;
    /// Policy group (RC_POLICY).
    pub const POLICY: u32 = 8;
    /// Shape refresh group (RC_SHAPE_REFRESH).
    pub const SHAPE_REFRESH: u32 = 9;
    /// Sound group (RC_SOUND).
    pub const SOUND: u32 = 15;
    /// View scenes group (RC_VIEW_SCENES).
    pub const VIEW_SCENES: u32 = 16;
    /// Traffic pass group (RC_TRAFFIC_PASS).
    pub const TRAFFIC_PASS: u32 = 20;
    /// Field stores group (RC_FIELD_STORES).
    pub const FIELD_STORES: u32 = 21;
    /// Region sim group (RC_REGION_SIM).
    pub const REGION_SIM: u32 = 22;
    /// Effect views group (RC_EFFECT_VIEWS).
    pub const EFFECT_VIEWS: u32 = 23;
    /// The region pass's sites (C's RC_REGION).
    pub const REGION: u32 = 0;
    /// The mass traffic pass's sites (C's RC_TRAFFIC).
    pub const TRAFFIC: u32 = 2;
    /// SetParent's context call, which runs in both passes (C's RC_CONTEXT).
    pub const CONTEXT: u32 = 7;
    /// Camera distance for effects (C's RC_EFFECTS).
    pub const EFFECTS: u32 = 3;
    /// Region field filling for the active views (C's RC_FIELD_FILL).
    pub const FIELD_FILL: u32 = 17;
    /// Early and late traffic rows (C's RC_TRAFFIC_ROWS).
    pub const TRAFFIC_ROWS: u32 = 19;
    /// Number of group names in the status row (C's RC_GROUPS).
    pub const COUNT: u32 = 26;
}

/// Links kept per view point in the pose copy, and walked per chain when asked (C's RC_POSE_DEPTH; deeper chains
/// are cut silently, as in C).
pub const POSE_DEPTH: usize = 17;

/// Stub of 0xeea8a0's Sector ask (C's RC_RSIM_SECTOR_CALL).
pub const RSIM_SECTOR_CALL: u32 = 57;
/// Stub of 0xeea8a0's Cluster ask (C's RC_RSIM_CLUSTER_CALL).
pub const RSIM_CLUSTER_CALL: u32 = 58;
/// Stub of 0xeea8a0's position ask (C's RC_RSIM_POSITION_CALL).
pub const RSIM_POSITION_CALL: u32 = 59;
/// Stub of EffectField::vfunc10's distance ask (C's RC_RSIM_EFFECT_CALL).
pub const RSIM_EFFECT_CALL: u32 = 67;

/// Stub of Body_UpdateShape's refresh call 0xbffb7 (C's RC_SHAPE_UPDATE_CALL).
pub const SHAPE_UPDATE_CALL: u32 = 18;
/// Stub of the refresh interval call 0xc2dac (C's RC_SHAPE_INTERVAL_CALL).
pub const SHAPE_INTERVAL_CALL: u32 = 19;
/// Stub of a sound's FloatState draw 0x14eefdf; the next one (40) is its choice 0x14eeee5 (C's RC_SOUND_CALL).
pub const SOUND_CALL: u32 = 39;
/// Slots of the aligned object keys' table (insert-only; C's RC_SHAPE_KEYS).
pub const SHAPE_KEYS: usize = 262_144;
/// The refresh interval's random word domain, "SHAPEDUE" (C's RC_SHAPE_RNG_DOMAIN).
pub const SHAPE_RNG_DOMAIN: u64 = 0x5348_4150_4544_5545;
/// Stub of ShipExtraSmall::vfunc876's soft target getter 0x7e5346 -> 0x9fcd70 (C's RC_XS_TARGET_CALL).
pub const XS_TARGET_CALL: u32 = 35;
/// Stub of vfunc876's IsExternalViewActive 0x7e5412 -> 0x9fc0e0 (C's RC_XS_EXTERNAL_CALL).
pub const XS_EXTERNAL_CALL: u32 = 20;
/// Stub of vfunc876's GetCachedDistanceSqToCamera 0x7e541e -> 0x3e40a0 (C's RC_XS_DISTANCE_CALL).
pub const XS_DISTANCE_CALL: u32 = 21;
/// Stub of vfunc876's GetCachedDistanceSqTo 0x7e5391 -> 0x3e1d00 from X4's player; the next one (100) is 0x7e5404, from
/// the ship he steers from elsewhere (C's RC_XS_PLAYER_CALL).
pub const XS_PLAYER_CALL: u32 = 99;
/// The camera probe's first stub (the Crystal pass's distance 0x73f6a3; C's RC_PROBE_CALL); sites follow it.
pub const PROBE_CALL: u32 = 22;
/// The camera probe's sites, stubs PROBE_CALL.. (C's RC_PROBE_SITES).
pub const PROBE_SITES: usize = 13;
/// Stub of Highway::vfunc674's GetOffset 0x5f4d7a; 37 and 38 are the spline parameter's setter calls 0x5f4fee and
/// 0x9fe3fd (C's RC_HWROW_CALL).
pub const HWROW_CALL: u32 = 36;
/// Rows the highway rows' ring keeps (C's RC_HWROW_RING).
pub const HWROW_RING: usize = 65536;
/// Stub of the refresh's resource area call 0xee6d32 (0x78a690; C's RC_FILL_AREA_CALL).
pub const FILL_AREA_CALL: u32 = 42;
/// Stub of the render pass's refresh call 0xeeb98a (0xee6a80; C's RC_FILL_REFRESH_CALL).
pub const FILL_REFRESH_CALL: u32 = 43;
/// Stub of ResourceObjectField::vfunc18's FloatState call 0xedfa93 (0x14ddc90; C's RC_FILL_YIELD_CALL).
pub const FILL_YIELD_CALL: u32 = 71;
/// Stub of 0xeeee60's ResourceObjectField area activation call 0xeef06b (0xedd610; C's RC_AREA_ACTIVATE_CALL).
pub const AREA_ACTIVATE_CALL: u32 = 72;
/// Stub of 0xedd610's Loop 1 unspawned record FloatState call 0xedd6a0 (0x14ddc90; C's RC_AREA_REC_PROB_CALL).
pub const AREA_REC_PROB_CALL: u32 = 73;
/// Stub of 0xedd610's Loop 2 spawned object FloatState call 0xedd8a8 (0x14ddc90; C's RC_AREA_OBJ_PROB_CALL).
pub const AREA_OBJ_PROB_CALL: u32 = 74;
/// The resource area's random word domain (C's RC_FILL_AREA_DOMAIN).
pub const FILL_AREA_DOMAIN: u64 = 0x5834_4c46_4152_4541;
/// field_fill's random word domain of a frame (C's RC_FILL_DOMAIN).
pub const FILL_DOMAIN: u64 = 0x5834_4c46_4945_4c44;
/// Position-keyed yield domain for ResourceObjectField::vfunc18 in x4_region_entry_refresh (C's RC_FILL_YIELD_DOMAIN).
pub const FILL_YIELD_DOMAIN: u64 = 0x5834_4c46_5949_454c;
/// Per-record probability domain in 0xedd610 Loop 1 (C's RC_AREA_REC_PROB_DOMAIN).
pub const AREA_REC_PROB_DOMAIN: u64 = 0x5834_4c41_5250_524f;
/// Per-record yield domain in 0xedd610 Loop 1 (C's RC_AREA_REC_YIELD_DOMAIN).
pub const AREA_REC_YIELD_DOMAIN: u64 = 0x5834_4c41_5259_4c44;
/// Per-object probability domain in 0xedd610 Loop 2 (C's RC_AREA_OBJ_PROB_DOMAIN).
pub const AREA_OBJ_PROB_DOMAIN: u64 = 0x5834_4c41_4f50_524f;
/// Per-object yield domain in 0xedd610 Loop 2 (C's RC_AREA_OBJ_YIELD_DOMAIN).
pub const AREA_OBJ_YIELD_DOMAIN: u64 = 0x5834_4c41_4f59_4c44;
/// The active list's entries one fill copies (C's RC_FILL_ENTRIES).
pub const FILL_ENTRIES: usize = 8192;
/// The rows of field_stores' table of cells with content (C's RC_FS_CELLS; open addressing, a power of 2).
pub const FS_CELLS: usize = 65536;
/// Stub of RegionManager::Run's store pass call 0xef325e (0xeea8a0; C's RC_FS_RUN_CALL).
pub const FS_RUN_CALL: u32 = 62;
/// Stub of RegionManager::Run's removed fields' call 0xef324a (0xef2e90; C's RC_FS_REMOVED_CALL).
pub const FS_REMOVED_CALL: u32 = 63;
/// Stub of the store pass's cell generation call 0xeeb350 (0xee7290; C's RC_FS_GENERATE_CALL).
pub const FS_GENERATE_CALL: u32 = 64;
/// Stub of the generation's exclusion call 0xee9029 (0xeed4c0; C's RC_FS_EXCLUDE_CALL).
pub const FS_EXCLUDE_CALL: u32 = 65;
/// Stub of the field's record return call 0xedca2f (0xeed700; C's RC_FS_RETURN_CALL).
pub const FS_RETURN_CALL: u32 = 66;
/// The memory of one extra store, X4's store constructed in it (C's RC_FS_STORE_BYTES).
pub const FS_STORE_BYTES: usize = 0x1000;
/// The pointer set of one relist: twice the active list's size at most (C's RC_FS_LISTED; a power of 2).
pub const FS_LISTED: usize = 16384;
/// Stub of Field::vfunc10's Camera::GetOffset call 0xedc629 (C's RC_FV_OFFSET_CALL).
pub const FV_OFFSET_CALL: u32 = 60;
/// Stub of Field::vfunc10's GetTransformRelativeTo call 0xedc734 (C's RC_FV_GTR_CALL).
pub const FV_GTR_CALL: u32 = 61;
/// The camera offset that keeps nothing (view point 1 in a highway; C's RC_FV_FAR).
pub const FV_FAR: f32 = 1.0e18;

/// The site groups the row arms ask for (C's enum of groups, bits of rc_armed_groups).
pub mod row_group {
    /// The mining pass's sites (C's RC_MINING).
    pub const MINING: u32 = 10;
    /// ShipExtraSmall's detail sites (C's RC_XS).
    pub const XS: u32 = 11;
    /// Crystal, walk, booster and zone probes (C's RC_PROBE).
    pub const PROBE: u32 = 12;
    /// The highway rows' sites (C's RC_HIGHWAY_ROWS).
    pub const HIGHWAY_ROWS: u32 = 13;
}

/// Second shadow universe on the stand-in page (RC_SHADOW2).
pub const SHADOW2: usize = 2048;
/// Second pair of stand-in cameras (RC_CAMERAS2).
pub const CAMERAS2: usize = 12288;
/// Call sites checked for ownership (RC_CALLS).
pub const CALLS: u32 = 140;
/// Jump sites checked for ownership (RC_JUMPS).
pub const JUMPS: u32 = 12;

/// The gate's stop reasons for region camera ownership failures.
pub mod stop {
    /// General ownership or pin failure.
    pub const GENERAL: u32 = 165;
    /// Mining group failure.
    pub const MINING: u32 = 166;
    /// Small ship detail group failure.
    pub const XS: u32 = 167;
    /// Camera probe group failure.
    pub const PROBE: u32 = 168;
    /// Highway rows group failure.
    pub const HIGHWAY_ROWS: u32 = 169;
}

/// The ordinary join point fails on this many waits for idle passes (RC_INSTALL_WAITS).
pub const INSTALL_WAITS: u64 = 600;

/// Effect settings shadow on the stand-in page.
pub const SETTINGS_SHADOW: usize = 0x40;
/// Policy thunks start here on the stub page.
pub const THUNKS: usize = 0x1180;
/// Jump thunks follow the policy thunks.
pub const JUMP_STUBS: usize = 0x1800;
/// Space per call stub.
pub const CALL_STRIDE: u32 = 0x20;
/// Space per jump stub.
pub const JUMP_STRIDE: u32 = 0x80;
/// Number of ranges verified by the pin checker.
pub const PIN_COUNT: usize = 228;

/// Size in bytes of the shared data page.
pub const PAGE_SIZE: usize = 0x16000;
/// Size in bytes of the executable stub page.
pub const STUB_SIZE: usize = 0x2000;

/// Number of policy thunks between the direct calls and the jump area.
pub const THUNK_SITES: u32 = 10;
/// Index of the density call in the field scan.
pub const SCAN_CALL: u32 = 68;
/// View scene step during the universe frame.
pub const VIEW_STEP_CALL: u32 = 41;
/// Scene anchor lookup during a context switch.
pub const VIEW_ANCHOR_CALL: u32 = 54;
/// Entries in the policy pick ring.
pub const PICK_ROWS: u64 = 65536;

const _: () = assert!(CALLS * CALL_STRIDE <= THUNKS as u32);
const _: () = assert!(THUNKS as u32 + THUNK_SITES * THUNK_SIZE as u32 <= JUMP_STUBS as u32);
const _: () = assert!(JUMP_STUBS as u32 + JUMP_STRIDE * JUMPS <= STUB_SIZE as u32);

/// A record's place (record, out 16 floats, zone, cell, late) (C's position, 0xee5b30).
pub type PositionFn = extern "C" fn(Opaque, *mut f32, Opaque, Opaque, u8);
/// The pending tree's emplace (tree, out, hint, &key, record) (C's emplace, 0xf33dd0).
pub type EmplaceFn = extern "C" fn(Opaque, Opaque, Opaque, *mut Opaque, Opaque) -> Opaque;
/// A new node of the pending tree (tree) (C's node, 0x6976e0).
pub type NodeFn = extern "C" fn(Opaque) -> Opaque;
/// A node's value built from {key, record} (at, &key, record) (C's construct, 0xf35460).
pub type ConstructFn = extern "C" fn(Opaque, *mut Opaque, Opaque);
/// The sized delete (node, size) (C's release, 0x174f310).
pub type ReleaseFn = extern "C" fn(Opaque, usize);
/// An entry's refresh (entry) (C's refresh, 0xee6a80).
pub type RefreshFn = extern "C" fn(Opaque);
/// A node's resource area (sector, pos, wares, a, b, c, d, e, factor) (C's area, 0x78a690).
pub type AreaFn =
    extern "C" fn(Opaque, *mut f32, Opaque, c_char, c_char, c_char, c_char, c_uint, *mut f32) -> Opaque;
/// X4's ResourceObjectField resource-area activation 0xedd610 (field, area, list_ptr, cell, aabb).
pub type AreaActivateFn = extern "C" fn(Opaque, Opaque, Opaque, Opaque, Opaque);
/// X4's published transform 0x3dde10 (object, out_posrot, sector, late).
pub type AreaTransformFn = extern "C" fn(Opaque, *mut f32, Opaque, u8);

/// Per-thread context scoping position/item-keyed yield and resource-area activation draws (C's rc_yield_ctx_t).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct YieldCtx {
    /// Armed yield seed consumed by the next ResourceObjectField::vfunc18 FloatState draw.
    pub yield_seed: u64,
    /// Lockstep tick captured at 0xeef06b entry.
    pub area_tick: u64,
    /// Sector pointer (`[area + 0x38]`) captured at 0xeef06b entry.
    pub area_sector: *mut c_void,
    /// Cell center position bits (`[aabb + 0x10]`) captured at 0xeef06b entry.
    pub cell_pos: [u32; 3],
    /// Resource area position bits (`[area + 0x40]`) captured at 0xeef06b entry.
    pub area_pos: [u32; 3],
    /// Non-zero when `yield_seed` is armed for the next 0xedfa93 draw.
    pub yield_armed: u32,
    /// Non-zero while inside 0xedd610.
    pub area_active: u32,
}

impl Default for YieldCtx {
    fn default() -> Self {
        Self {
            yield_seed: 0,
            area_tick: 0,
            area_sector: core::ptr::null_mut(),
            cell_pos: [0; 3],
            area_pos: [0; 3],
            yield_armed: 0,
            area_active: 0,
        }
    }
}

x4::plain_struct!(YieldCtx {
    yield_seed,
    area_tick,
    area_sector,
    cell_pos,
    area_pos,
    yield_armed,
    area_active,
});

/// The call table (C's rc_fill_calls_t, field for field).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct FillCalls {
    /// A record's place.
    pub position: Option<PositionFn>,
    /// The pending tree's emplace.
    pub emplace: Option<EmplaceFn>,
    /// A new node of the pending tree.
    pub node: Option<NodeFn>,
    /// A node's value.
    pub construct: Option<ConstructFn>,
    /// The sized delete.
    pub release: Option<ReleaseFn>,
    /// An entry's refresh.
    pub refresh: Option<RefreshFn>,
    /// A node's resource area.
    pub area: Option<AreaFn>,
}

/// A row of the cells' table (C's rc_fs_cell_t).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct FsCell {
    /// The holder cluster's id (0: a free row).
    pub holder: u64,
    /// The store level's key.
    pub level: u32,
    /// The cell's x (X4's int32, as its bits).
    pub x: u32,
    /// The cell's y.
    pub y: u32,
    /// The cell's z.
    pub z: u32,
    /// The store that owns the cell (-1: none yet).
    pub owner: i32,
}

/// Return slot of X4's 0x966d90 waypoint RB-tree emplace (C's rc_mt_emplace_result_t).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MtEmplaceResult {
    /// Found or newly inserted RB-tree node pointer.
    pub node: Opaque,
    /// Non-zero when a new node was inserted, zero when an equal key already existed.
    pub inserted: u8,
    /// Trailing ABI padding (16-byte return slot).
    pub pad: [u8; 7],
}
