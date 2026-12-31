//! Rust camera state: `STATE`, the fields every part shares (`PARTS`) and the pick rows' ring (`PICK_RING`).
//! C reads and writes them under their C names through the generated shell (c_api.rs `state`).
//! Owners: the frame thread writes the stand-ins 2..7 (rc_frame_body) and the arming; the first thread that sees the
//! world go sets `gone` (Interlocked; any thread, a stub's too); the stubs count `gone_asks` on X4's threads.
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::c::Opaque;

use super::c_api::{EffectRow, PickRow};
use super::fill::field_fill_calls::FillCalls;
use super::poses_latch::PoseCopy;
use super::transform_get::IDENTITY;
use x4::{Address, AtomicI32, AtomicI64, AtomicU32, CText, Cell};

use super::highway::highway_rows_log::HwRow;
use super::stores::store_cells_count::FsCell;
use super::types::{
    AreaActivateFn, AreaTransformFn, CALLS, EFFECT_ROWS, FILL_ENTRIES, FS_LISTED, HWROW_RING, JUMPS,
    MtEmplaceResult, PICK_ROWS, PROBE_SITES, SHAPE_KEYS, SITES, STANDINS, stop,
};

/// X4's camera offset of an effect: nothing it reads, where to, the effect's time, its owner (C's rc_effect_native's
/// type: 0x9fcb90).
pub type EffectFn = extern "C" fn(Opaque, Opaque, f64, Opaque) -> Opaque;
/// X4's GetOffset(camera, posrot, time, the component it is seen from) (C's rc_get_offset_native's type).
pub type GetOffsetFn = extern "C" fn(Opaque, Opaque, f64, Opaque);
/// X4's zone test of a component against a camera (C's rc_zone_test_fn).
pub type ZoneTestFn = extern "C" fn(Opaque, *mut f32, Opaque);
/// X4's switch of a traffic object on (C's rc_activate_fn).
pub type ActivateFn = extern "C" fn(Opaque);
/// X4's collection of a lane build's objects into a vector (C's rc_collect_fn).
pub type CollectFn = extern "C" fn(Opaque, *mut Opaque) -> Opaque;
/// X4's camera in a frame zone (C's rc_lane_camera_fn).
pub type LaneCameraFn = extern "C" fn(Opaque, *mut f32, Opaque) -> Opaque;
/// X4's published-cache relative transform 0x3dde10(component, out, target_space, flag) (C's rc_traffic_rel_fn).
pub type TrafficRelFn = extern "C" fn(Opaque, *mut f32, Opaque, u8) -> Opaque;
/// X4's place of a docked ship for a trade's traffic 0x7d3030(ship, out, space) (C's rc_trade_place_fn).
pub type TradePlaceFn = extern "C" fn(Opaque, *mut f32, Opaque);
/// X4's place of a ship in a bay 0x53f280(bay, out, ship, space, animated, turned, time) (C's rc_bay_place_fn).
pub type BayPlaceFn = extern "C" fn(Opaque, *mut f32, Opaque, Opaque, c_char, c_char, f64);
/// X4's BuildLanes waypoint filter 0x8b04f0(traffic, wp_vec) (C's rc_mt_wp_filter_fn).
pub type MtWpFilterFn = extern "C" fn(Opaque, *mut Opaque);
/// X4's BuildLanes 0x8b38b0 waypoint RB-tree emplace 0x966d90(tree, out, hint, wp) (C's rc_mt_wp_emplace_fn).
pub type MtWpEmplaceFn =
    extern "C" fn(Opaque, *mut MtEmplaceResult, Opaque, *const c_void) -> *mut MtEmplaceResult;
/// X4's BuildLanes 0x8b38b0 waypoint RB-tree node allocator 0xd03d0(tree) (C's rc_mt_wp_alloc_fn).
pub type MtWpAllocFn = extern "C" fn(Opaque) -> Opaque;
/// X4's BuildLanes 0x8b38b0 waypoint RB-tree node value constructor 0x96aa80(at, wp) (C's rc_mt_wp_construct_fn).
pub type MtWpConstructFn = extern "C" fn(Opaque, *const c_void);
/// X4's red-black tree insert rebalance leaf 0xb32e0(node) (C's rc_mt_rbtree_rebalance_fn).
pub type MtRbtreeRebalanceFn = extern "C" fn(Opaque);

/// X4's GetTransformRelativeTo(self, out PosRot, time, ancestor, 0) (C's rc_gtr_fn).
pub type GtrFn = extern "C" fn(Opaque, *mut f32, f64, Opaque, u8);

/// X4's Sector / Cluster of a component into out (C's rc_rsim_ancestor_fn).
pub type RsimAncestorFn = extern "C" fn(Opaque, *mut Opaque, u8) -> *mut Opaque;
/// X4's cached position of the region pass's view point in a Cluster (C's rc_rsim_position_fn).
pub type RsimPositionFn = extern "C" fn(Opaque, *mut f32, Opaque) -> *mut f32;
/// X4's squared distance of an object to a point (C's rc_rsim_distance_fn).
pub type RsimDistanceFn = extern "C" fn(Opaque, *mut f32, Opaque, u32, u64, f32) -> f32;

/// X4's refresh call in Body_UpdateShape (holder, owner, force) (C's rc_shape_update_fn).
pub type ShapeUpdateFn = extern "C" fn(Opaque, Opaque, u8) -> c_char;
/// X4's next refresh interval (holder, owner) (C's rc_shape_interval_fn).
pub type ShapeIntervalFn = extern "C" fn(Opaque, Opaque) -> f32;
/// X4's macro data of an object's macro (C's rc_shape_macro_fn).
pub type ShapeMacroFn = extern "C" fn(Opaque) -> *mut u8;
/// X4's Random::FloatState(word, range) (C's rc_shape_rand_fn).
pub type RandFn = extern "C" fn(*mut c_void, f32) -> f32;
/// A shape's bounds into a buffer: the box (min 0..2, max 4..6) (C's rc_shape_bounds_fn).
pub type BoundsFn = extern "C" fn(Opaque, *mut f32) -> *mut f32;
/// X4's sound choice that draws on the thread's random word (C's rc_sound_choice_fn).
pub type SoundChoiceFn = extern "C" fn(Opaque, Opaque, Opaque, Opaque) -> u64;
/// X4's IsExternalViewActive 0x9fc0e0 (C's rc_xs_external_fn).
pub type XsExternalFn = extern "C" fn() -> c_char;
/// X4's GetCachedDistanceSqToCamera 0x3e40a0 of a ship (C's rc_xs_distance_fn).
pub type XsDistanceFn = extern "C" fn(Opaque) -> f32;
/// X4's GetCachedDistanceSqTo 0x3e1d00 (from, to, space, flag) (C's rc_xs_player_fn).
pub type XsPlayerFn = extern "C" fn(Opaque, Opaque, Opaque, c_uint) -> f32;
/// X4's soft target getter 0x9fcd70 (ship, out) -> out (C's rc_xs_target_fn).
pub type XsTargetFn = extern "C" fn(Opaque, *mut Opaque) -> *mut Opaque;
/// The players' slot count (C's rc_vpl_count; None: pilot_stock_view's vpl_slot_count).
pub type VplCountFn = extern "C" fn() -> c_uint;
/// Slot k's soft target, a portable id (C's rc_vpl_target; None: vpl_soft_target).
pub type VplTargetFn = extern "C" fn(c_uint) -> u64;
/// Whether slot k is in external view (C's rc_vpl_external; None: vpl_external_view).
pub type VplExternalFn = extern "C" fn(c_uint) -> c_int;
/// Slot k's ship (C's rc_vpl_ship; None: rc_vpl_ship_native's answer).
pub type VplShipFn = extern "C" fn(c_uint) -> Opaque;
/// X4's camera distance of the Crystal pass 0x3e3a60 (object, camera) (C's rc_probe_distance_fn).
pub type ProbeDistanceFn = extern "C" fn(Opaque, Opaque) -> f32;
/// X4's highway scene anchor walk 0x9f9da0 (unused, out) -> out (C's rc_probe_walk_fn).
pub type ProbeWalkFn = extern "C" fn(Opaque, *mut Opaque) -> *mut Opaque;
/// X4's booster vector call (a, out, camera) (C's rc_probe_vector_fn).
pub type ProbeVectorFn = extern "C" fn(Opaque, *mut f32, Opaque) -> Opaque;
/// X4's GetOffset 0x97a300 (camera, out, time, frame) (C's rc_probe_offset_fn).
pub type ProbeOffsetFn = extern "C" fn(Opaque, *mut f32, f64, Opaque) -> Opaque;
/// X4's spline parameter setter 0x5f7a50 (highway, t) (C's rc_hw_set_fn).
pub type HwSetFn = extern "C" fn(Opaque, f32);
/// Tests only: the readers' count's stand-in (enter) (C's rc_fs_reader_test).
pub type FsReaderTestFn = extern "C" fn(c_int);
/// Tests only: a writer holds the readers' lock (C's rc_fs_writer_test).
pub type FsWriterTestFn = extern "C" fn() -> c_int;
/// X4's store constructor 0xeea060 (store memory) -> store.
pub type FsNewFn = extern "C" fn(Opaque) -> Opaque;
/// X4's store call taking the store or the manager (C's rc_fs_store_fn).
pub type FsStoreFn = extern "C" fn(Opaque);
/// X4's cell generation 0xee7290 (C's rc_fs_generate_fn).
pub type FsGenerateFn = extern "C" fn(Opaque, Opaque, Opaque, Opaque, Opaque, u32, u8) -> u64;
/// X4's exclusion 0xeed4c0 (C's rc_fs_exclude_fn).
pub type FsExcludeFn = extern "C" fn(Opaque, Opaque, Opaque, Opaque, i32, *mut f32, Opaque);
/// X4's record return 0xeed700 (C's rc_fs_return_fn).
pub type FsReturnFn = extern "C" fn(Opaque, Opaque, Opaque, Opaque) -> c_char;
/// X4's field removal from an entry 0xee66a0 (C's rc_fs_field_out_fn).
pub type FsFieldOutFn = extern "C" fn(Opaque, Opaque);
/// X4's vector insert 0xb2a30 (vector, at, &value) (C's rc_fs_insert_fn).
pub type FsInsertFn = extern "C" fn(Opaque, Opaque, Opaque);
/// A controller's pose at a time (controller, PosRot out, time, 1): its vtable slot 6.
pub type PoseAtFn = extern "C" fn(Opaque, *mut f32, f64, u8);

/// The object keys whose refresh due time was aligned (insert-only; cleared by the install and the join's shape
/// reset; C's rc_shape_keys). Its own static: 2 MiB of zeros.
pub static SHAPE_KEY_TABLE: [AtomicI64; SHAPE_KEYS] = [const { AtomicI64::new(0) }; SHAPE_KEYS];

/// The module's state (C's world.h statics).
#[repr(C, align(16))]
pub struct State {
    /// The camera offset of this thread's Field::vfunc10 in progress (C's rc_fv_camera; first: 16-aligned).
    pub fv_camera: Cell<[f32; 4]>,
    /// The world went: the stand-ins are off until the next install (Interlocked; C's rc_gone).
    pub gone: AtomicI32,
    /// g_Universe when the stand-ins were first latched (rc_frame_body; C's rc_universe).
    pub universe: Cell<Address>,
    /// Stub reads answered by X4 since the world went (Interlocked; C's rc_gone_asks).
    pub gone_asks: AtomicI64,
    /// Times the stand-ins went off (Interlocked; C's rc_gone_offs).
    pub gone_offs: AtomicI64,
    /// Stand-ins allowed, 2..STANDINS (native_gate_viewpoint_standins; C's rc_standins_max).
    pub standins_max: Cell<u32>,
    /// The stand-ins' Lua switch was armed (C's rc_standins_armed).
    pub standins_armed: Cell<u32>,
    /// Viewpoint two's next camera buffer, toggled by the frame writer after publication.
    pub second_buffer: Cell<u32>,
    /// Portable key for viewpoint two, written by the frame thread and read by status.
    pub second_key: Cell<u64>,
    /// Per stand-in k, the camera of its pair the next frame writes (C's rc_k_next).
    pub k_next: Cell<[u32; STANDINS]>,
    /// Stand-ins 2.. set by the last frame (Interlocked; C's rc_more).
    pub more: AtomicI32,
    /// Per stand-in k, its view point's Sector (class 0x58; C's rc_k_sector).
    pub k_sector: Cell<[Opaque; STANDINS]>,
    /// Per stand-in k, its view point's Cluster (class 0xf; C's rc_k_cluster).
    pub k_cluster: Cell<[Opaque; STANDINS]>,
    /// Per stand-in k, its view point's zone (class 0x6d; C's rc_k_zone).
    pub k_zone: Cell<[Opaque; STANDINS]>,
    /// Tests only: the zone test in place of X4's (C's rc_zone_test_native).
    pub zone_test_native: Cell<Option<ZoneTestFn>>,
    /// Tests only: the switch-on in place of X4's (C's rc_activate_native).
    pub activate_native: Cell<Option<ActivateFn>>,
    /// Tests only: the collection in place of X4's (C's rc_collect_native).
    pub collect_native: Cell<Option<CollectFn>>,
    /// Tests only: the lane camera in place of X4's (C's rc_lane_camera_native).
    pub lane_camera_native: Cell<Option<LaneCameraFn>>,
    /// Tests only: 0x3dde10 in place of X4's at Mass Traffic simulation sites (C's rc_traffic_rel_native).
    pub traffic_rel_native: Cell<Option<TrafficRelFn>>,
    /// Parts to be mended whose place on their ship was asked (Interlocked; C's rc_repair_boxes).
    pub repair_boxes: AtomicI64,
    /// Of these, X4's answer more than 1 cm from ours (Interlocked; C's rc_repair_apart).
    pub repair_apart: AtomicI64,
    /// The sum over X4's answers (C's rc_repair_x4).
    pub repair_x4: AtomicI64,
    /// The sum over ours, the same on every PC (C's rc_repair_ours).
    pub repair_ours: AtomicI64,
    /// Places scripts asked about, for each kind (Interlocked; C's rc_place_asked).
    pub place_asked: [AtomicI64; RC_PLACE_KINDS],
    /// Of these, X4's answer more than 1 cm from ours (Interlocked; C's rc_place_apart).
    pub place_apart: [AtomicI64; RC_PLACE_KINDS],
    /// The sum over X4's own answers: another one on another PC is the fault (C's rc_place_x4).
    pub place_x4: AtomicI64,
    /// The sum over ours (C's rc_place_ours).
    pub place_ours: AtomicI64,
    /// Tests only: 0x7d3030 in place of X4's (C's rc_trade_place_native).
    pub trade_place_native: Cell<Option<TradePlaceFn>>,
    /// Tests only: 0x53f280 in place of X4's (C's rc_bay_place_native).
    pub bay_place_native: Cell<Option<BayPlaceFn>>,
    /// Docked ships' places asked for a trade's traffic (Interlocked; C's rc_trade_bays).
    pub trade_bays: AtomicI64,
    /// Of these, X4's answer more than 1 cm from the bay's place at rest (Interlocked; C's rc_trade_apart).
    pub trade_apart: AtomicI64,
    /// The sum over X4's answers (C's rc_trade_x4).
    pub trade_x4: AtomicI64,
    /// The sum over ours, the same on every PC (C's rc_trade_rest).
    pub trade_rest: AtomicI64,
    /// Questions without a parent both share: X4's own answer went out, and into both sums (C's rc_place_none).
    pub place_none: AtomicI64,
    /// Questions of another thread than the steps': X4's own answer, in no sum (C's rc_place_helper).
    pub place_helper: AtomicI64,
    /// Tests only: 0x8b04f0 in place of X4's at BuildLanes waypoint filter sites (C's rc_mt_wp_filter_native).
    pub mt_wp_filter_native: Cell<Option<MtWpFilterFn>>,
    /// Tests only: 0x966d90 in place of X4's at BuildLanes 0x8b38b0 emplace sites (C's rc_mt_wp_emplace_native).
    pub mt_wp_emplace_native: Cell<Option<MtWpEmplaceFn>>,
    /// Tests only: 0xd03d0 node allocator in place of X4's (C's rc_mt_wp_alloc_native).
    pub mt_wp_alloc_native: Cell<Option<MtWpAllocFn>>,
    /// Tests only: 0x96aa80 node value constructor in place of X4's (C's rc_mt_wp_construct_native).
    pub mt_wp_construct_native: Cell<Option<MtWpConstructFn>>,
    /// Tests only: 0xb32e0 RB-tree rebalance leaf in place of X4's (C's rc_mt_rbtree_rebalance_native).
    pub mt_rbtree_rebalance_native: Cell<Option<MtRbtreeRebalanceFn>>,
    /// field_fill 'views' (every view point; C's rc_fill_views).
    pub fill_views: Cell<i32>,
    /// Field::vfunc10 in progress with view point 1 in a highway (C's rc_fv_highway).
    pub fv_highway: Cell<u32>,
    /// The thread of that Field::vfunc10 (C's rc_fv_thread).
    pub fv_thread: Cell<u32>,
    /// Effects placed at their own player ship (Interlocked; C's rc_effect_policy_own).
    pub effect_policy_own: AtomicI64,
    /// Effects placed by a stand-in camera (C's rc_effect_policy_standin).
    pub effect_policy_standin: AtomicI64,
    /// Effects placed by the nearest view point, not the first (C's rc_effect_policy_near).
    pub effect_policy_near: AtomicI64,
    /// Effects placed by the first view point (C's rc_effect_policy_first).
    pub effect_policy_first: AtomicI64,
    /// Effects not made: the player's object their stand-in camera hangs on had gone (C's rc_effect_policy_gone).
    pub effect_policy_gone: AtomicI64,
    /// Tests only: the effect camera in place of X4's (C's rc_effect_native).
    pub effect_native: Cell<Option<EffectFn>>,
    /// Tests only: GetOffset in place of X4's (C's rc_get_offset_native).
    pub get_offset_native: Cell<Option<GetOffsetFn>>,
    /// The latched view points' Sectors (rc_frame_body), NULL unknown (C's rc_vp_sector).
    pub vp_sector: Cell<[Opaque; STANDINS]>,
    /// The effect deferral rows (C's rc_effect_ring).
    pub effect_ring: Cell<[EffectRow; EFFECT_ROWS]>,
    /// Effect rows written (Interlocked; C's rc_effect_rows).
    pub effect_rows: AtomicI64,
    /// Tests only: GetTransformRelativeTo in place of X4's (C's rc_gtr_native).
    pub gtr_native: Cell<Option<GtrFn>>,
    /// The identity PosRot, read by the tests (C's const rc_identity; never written).
    pub identity: Cell<[f32; 16]>,
    /// The view points' pose copies; the latch writes the one not published (C's rc_poses).
    pub poses: Cell<[PoseCopy; 2]>,
    /// The published copy, -1 none: every ask goes to X4 (Interlocked; C's rc_pose_side).
    pub pose_side: AtomicI32,
    /// The MoveWorker (the latch's thread; it always asks X4; C's rc_pose_thread).
    pub pose_thread: AtomicU32,
    /// Region 'sim' (written by the Lua switch and the reset; C's rc_rsim).
    pub rsim: Cell<i32>,
    /// Field stores: the view point of an extra store's pass, else NULL (region thread; C's rc_rsim_view).
    pub rsim_view: Cell<Address>,
    /// Field stores: the holder Cluster's ID the pass in progress asked for (C's rc_fs_cluster_id).
    pub fs_cluster_id: Cell<u64>,
    /// The view point of the region pass in progress (region thread; C's rc_rsim_object).
    pub rsim_object: Cell<Address>,
    /// Ancestors that differed from X4's cached ones (Interlocked; C's rc_rsim_parents).
    pub rsim_parents: AtomicI64,
    /// Positions more than 0.5 m from X4's cached one (Interlocked; C's rc_rsim_moved).
    pub rsim_moved: AtomicI64,
    /// The largest such distance (status; C's rc_rsim_max).
    pub rsim_max: Cell<f32>,
    /// Tests only: the Sector / Cluster asks in place of X4's (C's rc_rsim_ancestor_native).
    pub rsim_ancestor_native: Cell<[Option<RsimAncestorFn>; 2]>,
    /// Tests only: the position ask in place of X4's (C's rc_rsim_position_native).
    pub rsim_position_native: Cell<Option<RsimPositionFn>>,
    /// Tests only: the distance ask in place of X4's (C's rc_rsim_distance_native).
    pub rsim_distance_native: Cell<Option<RsimDistanceFn>>,
    /// Effect distances more than 1 m from X4's (Interlocked; C's rc_rsim_effects).
    pub rsim_effects: AtomicI64,
    /// Zone tests asked (Interlocked; C's rc_rsim_zone_calls).
    pub rsim_zone_calls: AtomicI64,
    /// Zone tests where X4's answer would have differed (Interlocked; C's rc_rsim_zones).
    pub rsim_zones: AtomicI64,
    /// Mining asks (Interlocked; C's rc_mining_calls).
    pub mining_calls: AtomicI64,
    /// Mining asks answered near (Interlocked; C's rc_mining_near_count).
    pub mining_near_count: AtomicI64,
    /// Mining asks whose frame was not below the cluster (Interlocked; C's rc_mining_foreign).
    pub mining_foreign: AtomicI64,
    /// Highway speed seeds from a world key (Interlocked; C's rc_hw_speed_keyed).
    pub hw_speed_keyed: AtomicI64,
    /// Highway speed seeds without one (Interlocked; C's rc_hw_speed_unmapped).
    pub hw_speed_unmapped: AtomicI64,
    /// The view points rc_frame latched for the next frame's refresh intervals (C's rc_shape_points).
    pub shape_points: Cell<[Opaque; STANDINS]>,
    /// Their Sectors (class 0x58; C's rc_shape_sectors).
    pub shape_sectors: Cell<[Opaque; STANDINS]>,
    /// Their Clusters (class 0xf; C's rc_shape_clusters).
    pub shape_clusters: Cell<[Opaque; STANDINS]>,
    /// Points latched, -1 none yet: the native interval (Interlocked; C's rc_shape_count).
    pub shape_count: AtomicI32,
    /// Due times aligned at a key's first sight (Interlocked; C's rc_shape_aligned).
    pub shape_aligned: AtomicI64,
    /// Refresh calls of objects without a world key (Interlocked; C's rc_shape_unmapped).
    pub shape_unmapped: AtomicI64,
    /// Intervals from a point in the object's Sector (Interlocked; C's rc_shape_near).
    pub shape_near: AtomicI64,
    /// Intervals without one: 5 s (Interlocked; C's rc_shape_far).
    pub shape_far: AtomicI64,
    /// Intervals asked of X4 before the first latch (Interlocked; C's rc_shape_native).
    pub shape_native: AtomicI64,
    /// Intervals of objects without a world key: the tick's word (Interlocked; C's rc_shape_unkeyed).
    pub shape_unkeyed: AtomicI64,
    /// Tests only: the refresh call in place of X4's 0xc2c00 (C's rc_shape_update_native).
    pub shape_update_native: Cell<Option<ShapeUpdateFn>>,
    /// Tests only: the interval in place of X4's 0xc2810 (C's rc_shape_interval_native).
    pub shape_interval_native: Cell<Option<ShapeIntervalFn>>,
    /// Tests only: the macro data in place of X4's 0x7ad890 (C's rc_shape_macro_native).
    pub shape_macro_native: Cell<Option<ShapeMacroFn>>,
    /// Tests only: FloatState in place of X4's for the interval (C's rc_shape_rand_native).
    pub shape_rand_native: Cell<Option<RandFn>>,
    /// Tests only: FloatState in place of X4's for a sound (C's rc_sound_float_native).
    pub sound_float_native: Cell<Option<RandFn>>,
    /// Tests only: the sound choice in place of X4's 0x14f2550 (C's rc_sound_choice_native).
    pub sound_choice_native: Cell<Option<SoundChoiceFn>>,
    /// Sound words handed out (Interlocked; C's rc_sound_seeds).
    pub sound_seeds: AtomicI64,
    /// Tests only: IsExternalViewActive in place of X4's (C's rc_xs_external_native).
    pub xs_external_native: Cell<Option<XsExternalFn>>,
    /// Tests only: the camera distance in place of X4's (C's rc_xs_distance_native).
    pub xs_distance_native: Cell<Option<XsDistanceFn>>,
    /// Tests only: the soft target getter in place of X4's (C's rc_xs_target_native).
    pub xs_target_native: Cell<Option<XsTargetFn>>,
    /// Tests only: the distance to X4's player in place of X4's (C's rc_xs_player_native).
    pub xs_player_native: Cell<Option<XsPlayerFn>>,
    /// XS distances answered near (< 4.0e6, squared metres; Interlocked; C's rc_xs_near).
    pub xs_near: AtomicI64,
    /// XS distances answered far (Interlocked; C's rc_xs_far).
    pub xs_far: AtomicI64,
    /// XS ships answered as some slot's soft target (Interlocked; C's rc_xs_targets).
    pub xs_targets: AtomicI64,
    /// XS ships answered as near a player (< 4.0e6, squared metres; Interlocked; C's rc_xs_players).
    pub xs_players: AtomicI64,
    /// The players' view, test stand-ins (C's rc_vpl_count; None: pilot_stock_view's).
    pub vpl_count: Cell<Option<VplCountFn>>,
    /// The same, soft targets (C's rc_vpl_target).
    pub vpl_target: Cell<Option<VplTargetFn>>,
    /// The same, external views (C's rc_vpl_external).
    pub vpl_external: Cell<Option<VplExternalFn>>,
    /// The same, slot ships (C's rc_vpl_ship).
    pub vpl_ship: Cell<Option<VplShipFn>>,
    /// Per-site and thread-class counters. C imports provide interlocked increments and volatile reads.
    pub probe_counts: Cell<[[i64; 3]; PROBE_SITES]>,
    /// Crystal pass distances answered beyond 9.0e6 (Interlocked; C's rc_probe_crystal_far).
    pub probe_crystal_far: AtomicI64,
    /// Tests only: the Crystal pass's distance in place of X4's (C's rc_probe_distance_native).
    pub probe_distance_native: Cell<Option<ProbeDistanceFn>>,
    /// Tests only: the anchor walks in place of X4's (C's rc_probe_walk_native).
    pub probe_walk_native: Cell<Option<ProbeWalkFn>>,
    /// Tests only: the booster calls in place of X4's (C's rc_probe_vector_native).
    pub probe_vector_native: Cell<Option<ProbeVectorFn>>,
    /// Tests only: GetOffset of Zone::vfunc921 in place of X4's (C's rc_probe_offset_native).
    pub probe_offset_native: Cell<Option<ProbeOffsetFn>>,
    /// The highway rows (C's rc_hw_ring; Rust only).
    pub hw_ring: Cell<[HwRow; HWROW_RING]>,
    /// Highway rows noted since the arm (Interlocked; C's rc_hw_rows).
    pub hw_rows: AtomicI64,
    /// The highway rows' first tick, 0 none (C's rc_hw_from).
    pub hw_from: Cell<u64>,
    /// The highway rows' last tick, inclusive (C's rc_hw_to).
    pub hw_to: Cell<u64>,
    /// Tests only: GetOffset of Highway::vfunc674 in place of X4's (C's rc_hw_offset_native).
    pub hw_offset_native: Cell<Option<ProbeOffsetFn>>,
    /// Tests only: the spline parameter setter in place of X4's (C's rc_hw_set_native).
    pub hw_set_native: Cell<Option<HwSetFn>>,
    /// Tests only: the game time in place of the thread's (C's rc_hw_now_test).
    pub hw_now_test: Cell<*const f64>,
    /// Optional test functions copied before filling the field.
    pub fill_test: Cell<*const FillCalls>,
    /// Tests only: FloatState in place of X4's 0x14ddc90 for yield/area activation (C's rc_yield_float_native).
    pub yield_float_native: Cell<Option<RandFn>>,
    /// Tests only: ResourceObjectField area activation in place of X4's 0xedd610 (C's rc_area_activate_native).
    pub area_activate_native: Cell<Option<AreaActivateFn>>,
    /// Tests only: published transform in place of X4's 0x3dde10 (C's rc_area_transform_native).
    pub area_transform_native: Cell<Option<AreaTransformFn>>,
    /// field_fill 'view' (the fill runs) or 'block' (only the render pass's insert closed) (C's rc_fill_view).
    pub fill_view: Cell<i32>,
    /// Fill frames run (Interlocked; C's rc_fill_frames).
    pub fill_frames: AtomicI64,
    /// Cells the fills walked (Interlocked; C's rc_fill_cells).
    pub fill_cells: AtomicI64,
    /// Records the fills looked at (Interlocked; C's rc_fill_nodes).
    pub fill_nodes: AtomicI64,
    /// Records the fills made objects of (Interlocked; C's rc_fill_spawned).
    pub fill_spawned: AtomicI64,
    /// The far shortcut is off: one answer differed from X4's (Interlocked; C's rc_fill_far_off).
    pub fill_far_off: AtomicI32,
    /// Records answered far (Interlocked; C's rc_fill_fars).
    pub fill_fars: AtomicI64,
    /// Far answers checked against X4's place (Interlocked; C's rc_fill_far_checked).
    pub fill_far_checked: AtomicI64,
    /// Far answers X4's place contradicted (Interlocked; C's rc_fill_far_bad).
    pub fill_far_bad: AtomicI64,
    /// effect_views on (C's rc_effect_views).
    pub effect_views: Cell<i32>,
    /// effect_views' calls with a stand-in camera (Interlocked; C's rc_ev_calls).
    pub ev_calls: AtomicI64,
    /// Effects moved to another view point's sector (Interlocked; C's rc_ev_moved).
    pub ev_moved: AtomicI64,
    /// The points of the last fill (status; C's rc_fill_points).
    pub fill_points: Cell<u32>,
    /// The fill's copy of the active list's entries (C's function-local static `copy`; UI thread only; Rust only).
    pub fill_copy: Cell<[usize; FILL_ENTRIES]>,
    /// Objects kept for another view point (Interlocked; C's rc_fv_keeps).
    pub fv_keeps: AtomicI64,
    /// Camera offsets put far away in a highway (Interlocked; C's rc_fv_highways).
    pub fv_highways: AtomicI64,
    /// Calls on another thread than the Field::vfunc10's (Interlocked; C's rc_fv_foreign).
    pub fv_foreign: AtomicI64,
    /// Tests only: Camera::GetOffset in place of X4's (C's rc_fv_offset_native).
    pub fv_offset_native: Cell<Option<ProbeOffsetFn>>,
    /// Tests only: the radius factor in place of the image's 1.0201 (C's rc_fv_factor_test).
    pub fv_factor_test: Cell<f32>,
    /// field_stores: a region store per further view point (the switch; C's rc_field_stores).
    pub field_stores: Cell<i32>,
    /// View point i's extra store (1..STANDINS-1; X4's store memory; C's rc_fs_store).
    pub fs_store: Cell<[Address; STANDINS]>,
    /// The view point a store holds content for, NULL when unloaded (C's rc_fs_owner).
    pub fs_owner: Cell<[Opaque; STANDINS]>,
    /// The table of cells with content (made once, never freed; C's rc_fs_cells).
    pub fs_cells: Cell<*mut FsCell>,
    /// The store whose pass runs: 0 X4's, i view point i's (region thread; C's rc_fs_current).
    pub fs_current: Cell<i32>,
    /// region_reader: one registration per pass (the switch; C's rc_fs_reader).
    pub fs_reader: Cell<i32>,
    /// The pass's registration is held (region thread; C's rc_fs_reader_held).
    pub fs_reader_held: Cell<i32>,
    /// Tests only: in place of the readers' count (C's rc_fs_reader_test).
    pub fs_reader_test: Cell<Option<FsReaderTestFn>>,
    /// Tests only: a writer holds the readers' lock (C's rc_fs_writer_test).
    pub fs_writer_test: Cell<Option<FsWriterTestFn>>,
    /// Passes registered once (Interlocked; C's rc_fs_reader_passes).
    pub fs_reader_passes: AtomicI64,
    /// Registrations given up for a writer and taken again (Interlocked; C's rc_fs_reader_yields).
    pub fs_reader_yields: AtomicI64,
    /// The same yields, read by quiet_cells (its reads are then read again; Interlocked; C's rc_fs_gave_way).
    pub fs_gave_way: AtomicI64,
    /// Extra stores made (Interlocked; C's rc_fs_made).
    pub fs_made: AtomicI64,
    /// Extra stores' passes run (Interlocked; C's rc_fs_passes).
    pub fs_passes: AtomicI64,
    /// Cells skipped: another store owns them (Interlocked; C's rc_fs_skips).
    pub fs_skips: AtomicI64,
    /// Returned records sent to another store (Interlocked; C's rc_fs_returns).
    pub fs_returns: AtomicI64,
    /// Extra stores unloaded (Interlocked; C's rc_fs_unloads).
    pub fs_unloads: AtomicI64,
    /// Failures: no table, no store memory, a full list (Interlocked; C's rc_fs_failed).
    pub fs_failed: AtomicI64,
    /// Tests only: in place of X4's store constructor 0xeea060 (C's rc_fs_new_test).
    pub fs_new_test: Cell<Option<FsNewFn>>,
    /// Tests only: in place of X4's store unload 0xeeb530 (C's rc_fs_unload_test).
    pub fs_unload_test: Cell<Option<FsStoreFn>>,
    /// Tests only: in place of X4's store pass 0xeea8a0 (C's rc_fs_pass_test).
    pub fs_pass_test: Cell<Option<FsStoreFn>>,
    /// Tests only: in place of X4's cell generation 0xee7290 (C's rc_fs_generate_test).
    pub fs_generate_test: Cell<Option<FsGenerateFn>>,
    /// Tests only: in place of X4's exclusion 0xeed4c0 (C's rc_fs_exclude_test).
    pub fs_exclude_test: Cell<Option<FsExcludeFn>>,
    /// Tests only: in place of X4's record return 0xeed700 (C's rc_fs_return_test).
    pub fs_return_test: Cell<Option<FsReturnFn>>,
    /// Tests only: in place of X4's field removal from an entry 0xee66a0 (C's rc_fs_field_out_test).
    pub fs_field_out_test: Cell<Option<FsFieldOutFn>>,
    /// Tests only: in place of X4's removed fields' pass 0xef2e90 (C's rc_fs_removed_test).
    pub fs_removed_test: Cell<Option<FsStoreFn>>,
    /// Stops after the world went: the extra stores left to X4's teardown (Interlocked; C's rc_fs_abandoned).
    pub fs_abandoned: AtomicI64,
    /// Extra stores' entries put back into X4's active list (Interlocked; C's rc_fs_relisted).
    pub fs_relisted: AtomicI64,
    /// Tests only: in place of X4's vector insert 0xb2a30 (C's rc_fs_insert_test).
    pub fs_insert_test: Cell<Option<FsInsertFn>>,
    /// One relist's pointer set (open addressing; region thread; C's static set of rc_fs_relist).
    pub fs_listed: Cell<[usize; FS_LISTED]>,
}

/// The one state.
pub static STATE: State = State {
    fv_camera: Cell::new([0.0; 4]),
    gone: AtomicI32::new(0),
    universe: Cell::new(Address::NULL),
    gone_asks: AtomicI64::new(0),
    gone_offs: AtomicI64::new(0),
    standins_max: Cell::new(2),
    standins_armed: Cell::new(0),
    second_buffer: Cell::new(0),
    second_key: Cell::new(0),
    k_next: Cell::new([0; STANDINS]),
    more: AtomicI32::new(0),
    k_sector: Cell::new([Opaque::NULL; STANDINS]),
    k_cluster: Cell::new([Opaque::NULL; STANDINS]),
    k_zone: Cell::new([Opaque::NULL; STANDINS]),
    zone_test_native: Cell::new(None),
    activate_native: Cell::new(None),
    collect_native: Cell::new(None),
    lane_camera_native: Cell::new(None),
    traffic_rel_native: Cell::new(None),
    repair_boxes: AtomicI64::new(0),
    repair_apart: AtomicI64::new(0),
    repair_x4: AtomicI64::new(0),
    repair_ours: AtomicI64::new(0),
    place_asked: [const { AtomicI64::new(0) }; RC_PLACE_KINDS],
    place_apart: [const { AtomicI64::new(0) }; RC_PLACE_KINDS],
    place_x4: AtomicI64::new(0),
    place_ours: AtomicI64::new(0),
    trade_place_native: Cell::new(None),
    bay_place_native: Cell::new(None),
    trade_bays: AtomicI64::new(0),
    trade_apart: AtomicI64::new(0),
    trade_x4: AtomicI64::new(0),
    trade_rest: AtomicI64::new(0),
    place_none: AtomicI64::new(0),
    place_helper: AtomicI64::new(0),
    mt_wp_filter_native: Cell::new(None),
    mt_wp_emplace_native: Cell::new(None),
    mt_wp_alloc_native: Cell::new(None),
    mt_wp_construct_native: Cell::new(None),
    mt_rbtree_rebalance_native: Cell::new(None),
    fill_views: Cell::new(0),
    fv_highway: Cell::new(0),
    fv_thread: Cell::new(0),
    effect_policy_own: AtomicI64::new(0),
    effect_policy_standin: AtomicI64::new(0),
    effect_policy_near: AtomicI64::new(0),
    effect_policy_first: AtomicI64::new(0),
    effect_policy_gone: AtomicI64::new(0),
    effect_native: Cell::new(None),
    get_offset_native: Cell::new(None),
    vp_sector: Cell::new([Opaque::NULL; STANDINS]),
    effect_ring: Cell::new([EffectRow::ZERO; EFFECT_ROWS]),
    effect_rows: AtomicI64::new(0),
    gtr_native: Cell::new(None),
    identity: Cell::new(IDENTITY),
    poses: Cell::new([PoseCopy::ZERO; 2]),
    pose_side: AtomicI32::new(-1),
    pose_thread: AtomicU32::new(0),
    rsim: Cell::new(0),
    rsim_view: Cell::new(Address::NULL),
    fs_cluster_id: Cell::new(0),
    rsim_object: Cell::new(Address::NULL),
    rsim_parents: AtomicI64::new(0),
    rsim_moved: AtomicI64::new(0),
    rsim_max: Cell::new(0.0),
    rsim_ancestor_native: Cell::new([None; 2]),
    rsim_position_native: Cell::new(None),
    rsim_distance_native: Cell::new(None),
    rsim_effects: AtomicI64::new(0),
    rsim_zone_calls: AtomicI64::new(0),
    rsim_zones: AtomicI64::new(0),
    mining_calls: AtomicI64::new(0),
    mining_near_count: AtomicI64::new(0),
    mining_foreign: AtomicI64::new(0),
    hw_speed_keyed: AtomicI64::new(0),
    hw_speed_unmapped: AtomicI64::new(0),
    shape_points: Cell::new([Opaque::NULL; STANDINS]),
    shape_sectors: Cell::new([Opaque::NULL; STANDINS]),
    shape_clusters: Cell::new([Opaque::NULL; STANDINS]),
    shape_count: AtomicI32::new(-1),
    shape_aligned: AtomicI64::new(0),
    shape_unmapped: AtomicI64::new(0),
    shape_near: AtomicI64::new(0),
    shape_far: AtomicI64::new(0),
    shape_native: AtomicI64::new(0),
    shape_unkeyed: AtomicI64::new(0),
    shape_update_native: Cell::new(None),
    shape_interval_native: Cell::new(None),
    shape_macro_native: Cell::new(None),
    shape_rand_native: Cell::new(None),
    sound_float_native: Cell::new(None),
    sound_choice_native: Cell::new(None),
    sound_seeds: AtomicI64::new(0),
    xs_external_native: Cell::new(None),
    xs_distance_native: Cell::new(None),
    xs_target_native: Cell::new(None),
    xs_player_native: Cell::new(None),
    xs_near: AtomicI64::new(0),
    xs_far: AtomicI64::new(0),
    xs_targets: AtomicI64::new(0),
    xs_players: AtomicI64::new(0),
    vpl_count: Cell::new(None),
    vpl_target: Cell::new(None),
    vpl_external: Cell::new(None),
    vpl_ship: Cell::new(None),
    probe_counts: Cell::new([[0; 3]; PROBE_SITES]),
    probe_crystal_far: AtomicI64::new(0),
    probe_distance_native: Cell::new(None),
    probe_walk_native: Cell::new(None),
    probe_vector_native: Cell::new(None),
    probe_offset_native: Cell::new(None),
    hw_ring: Cell::new([HwRow::ZERO; HWROW_RING]),
    hw_rows: AtomicI64::new(0),
    hw_from: Cell::new(0),
    hw_to: Cell::new(0),
    hw_offset_native: Cell::new(None),
    hw_set_native: Cell::new(None),
    hw_now_test: Cell::new(core::ptr::null()),
    fill_test: Cell::new(core::ptr::null()),
    yield_float_native: Cell::new(None),
    area_activate_native: Cell::new(None),
    area_transform_native: Cell::new(None),
    fill_view: Cell::new(0),
    fill_frames: AtomicI64::new(0),
    fill_cells: AtomicI64::new(0),
    fill_nodes: AtomicI64::new(0),
    fill_spawned: AtomicI64::new(0),
    fill_far_off: AtomicI32::new(0),
    fill_fars: AtomicI64::new(0),
    fill_far_checked: AtomicI64::new(0),
    fill_far_bad: AtomicI64::new(0),
    effect_views: Cell::new(0),
    ev_calls: AtomicI64::new(0),
    ev_moved: AtomicI64::new(0),
    fill_points: Cell::new(0),
    fill_copy: Cell::new([0; FILL_ENTRIES]),
    fv_keeps: AtomicI64::new(0),
    fv_highways: AtomicI64::new(0),
    fv_foreign: AtomicI64::new(0),
    fv_offset_native: Cell::new(None),
    fv_factor_test: Cell::new(0.0),
    field_stores: Cell::new(0),
    fs_store: Cell::new([Address::NULL; STANDINS]),
    fs_owner: Cell::new([Opaque::NULL; STANDINS]),
    fs_cells: Cell::new(core::ptr::null_mut()),
    fs_current: Cell::new(0),
    fs_reader: Cell::new(0),
    fs_reader_held: Cell::new(0),
    fs_reader_test: Cell::new(None),
    fs_writer_test: Cell::new(None),
    fs_reader_passes: AtomicI64::new(0),
    fs_reader_yields: AtomicI64::new(0),
    fs_gave_way: AtomicI64::new(0),
    fs_made: AtomicI64::new(0),
    fs_passes: AtomicI64::new(0),
    fs_skips: AtomicI64::new(0),
    fs_returns: AtomicI64::new(0),
    fs_unloads: AtomicI64::new(0),
    fs_failed: AtomicI64::new(0),
    fs_new_test: Cell::new(None),
    fs_unload_test: Cell::new(None),
    fs_pass_test: Cell::new(None),
    fs_generate_test: Cell::new(None),
    fs_exclude_test: Cell::new(None),
    fs_return_test: Cell::new(None),
    fs_field_out_test: Cell::new(None),
    fs_removed_test: Cell::new(None),
    fs_abandoned: AtomicI64::new(0),
    fs_relisted: AtomicI64::new(0),
    fs_insert_test: Cell::new(None),
    fs_listed: Cell::new([0; FS_LISTED]),
};

/// C's array length for camera probe counts.
pub const RC_PROBE_SITES: usize = PROBE_SITES;
/// C's RC_SITES by its C name (an array length).
pub const RC_SITES: usize = SITES;
/// C's RC_CALLS by its C name (an array length).
pub const RC_CALLS: usize = CALLS as usize;
/// C's RC_PLACE_KINDS by its C name (an array length): the kinds of questions where a place lies.
pub const RC_PLACE_KINDS: usize = 8;
/// C's RC_JUMPS by its C name (an array length).
pub const RC_JUMPS: usize = JUMPS as usize;
/// C's RC_PICK_ROWS by its C name (an array length).
pub const RC_PICK_ROWS: usize = PICK_ROWS as usize;

/// The tests' stand-in for X4's SetParent context call (C's rc_context_fn).
pub type ContextFn = extern "C" fn(*mut c_void, *mut c_void, *mut c_void);

/// What every part shares: the page, the patch states, the view points' sectors, the pick counters, the
/// counters of the status row. The frame thread writes the view points' fields; the stubs count interlocked on
/// X4's threads; the install fields are the UI thread's.
pub struct Parts {
    /// Seen by C as `rc_mode`.
    pub mode: Cell<c_int>,
    /// Seen by C as `rc_installed`.
    pub installed: Cell<c_int>,
    /// Seen by C as `rc_restored`.
    pub restored: Cell<c_int>,
    /// Seen by C as `rc_patched`.
    pub patched: Cell<c_int>,
    /// Seen by C as `rc_armed_groups`.
    pub armed_groups: Cell<c_uint>,
    /// Seen by C as `rc_installed_groups`.
    pub installed_groups: Cell<c_uint>,
    /// Seen by C as `rc_page`.
    pub page: Cell<Address>,
    /// Seen by C as `rc_stubs`.
    pub stubs: Cell<Address>,
    /// Seen by C as `rc_site_done`.
    pub site_done: Cell<[u8; RC_SITES]>,
    /// Seen by C as `rc_call_done`.
    pub call_done: Cell<[u8; RC_CALLS]>,
    /// Seen by C as `rc_jump_done`.
    pub jump_done: Cell<[u8; RC_JUMPS]>,
    /// Seen by C as `rc_stop`: the stop reason of the last failure (165, or a group's own).
    pub stop: Cell<c_uint>,
    /// Seen by C as `rc_next`: the stand-in camera written by the next update.
    pub next: Cell<c_uint>,
    /// Seen by C as `rc_vp2_zone`: viewpoint 2's class-0x6d ancestor.
    pub vp2_zone: Cell<*mut c_void>,
    /// Seen by C as `rc_vp2_sector`: viewpoint 2's class-0x58 ancestor.
    pub vp2_sector: Cell<*mut c_void>,
    /// Seen by C as `rc_vp2_id`.
    pub vp2_id: Cell<u64>,
    /// Seen by C as `rc_vp2_updates`.
    pub vp2_updates: Cell<u64>,
    /// Seen by C as `rc_uncovered_ticks`.
    pub uncovered_ticks: Cell<u64>,
    /// Seen by C as `rc_uncovered_now`: latched view points in neither stand-in's sector.
    pub uncovered_now: Cell<c_uint>,
    /// Seen by C as `rc_view_zone`: the viewpoint's class-0x6d ancestor (itself included).
    pub view_zone: Cell<*mut c_void>,
    /// Seen by C as `rc_view_sector`: the viewpoint's class-0xf ancestor (itself included).
    pub view_sector: Cell<*mut c_void>,
    /// Seen by C as `rc_view_sector58`: viewpoint 1's class-0x58 (Sector) ancestor.
    pub view_sector58: Cell<*mut c_void>,
    /// Seen by C as `rc_vp2_cluster`: viewpoint 2's class-0xf (Cluster) ancestor.
    pub vp2_cluster: Cell<*mut c_void>,
    /// Seen by C as `rc_policy`: the viewpoint policy is armed (the traffic/highway sites take the thunk form).
    pub policy: Cell<c_int>,
    /// Seen by C as `rc_picks`.
    pub picks: AtomicI64,
    /// Seen by C as `rc_picks_two`.
    pub picks_two: AtomicI64,
    /// Seen by C as `rc_hw_others_set`.
    pub hw_others_set: AtomicI64,
    /// Seen by C as `rc_hw_others_asked`.
    pub hw_others_asked: AtomicI64,
    /// Seen by C as `rc_site_picks`.
    pub site_picks: [AtomicI64; RC_SITES],
    /// Seen by C as `rc_pick_rows`: the pick rows written (the ring's interlocked index).
    pub pick_rows: AtomicI64,
    /// Seen by C as `rc_pick_rows_ticks`.
    pub pick_rows_ticks: Cell<c_uint>,
    /// Seen by C as `rc_pick_rows_from`: 0: rows for ticks 1..ticks; else for from..from+ticks.
    pub pick_rows_from: Cell<u64>,
    /// Seen by C as `rc_updates`.
    pub updates: Cell<u64>,
    /// Seen by C as `rc_native_frames`.
    pub native_frames: Cell<u64>,
    /// Seen by C as `rc_viewpoint_id`.
    pub viewpoint_id: Cell<u64>,
    /// Seen by C as `rc_viewpoint_key`.
    pub viewpoint_key: Cell<u64>,
    /// Seen by C as `rc_tick`.
    pub tick: Cell<u64>,
    /// Original effect distance saved while loading.
    pub effect_own: Cell<f32>,
    /// Nonzero while the gate holds the effect distance.
    pub effect_held: Cell<c_int>,
    /// First early install, or the sentinel before it runs.
    pub early_tick: Cell<u64>,
    /// Early installs deferred until the worker parks.
    pub early_waits: Cell<u64>,
    /// Successful installs at admission.
    pub join_installs: Cell<u64>,
    /// Admissions with the worker running.
    pub join_not_parked: Cell<u64>,
    /// Admissions with a camera pass still active.
    pub join_busy: Cell<u64>,
    /// Seen by C as `rc_install_tick`.
    pub install_tick: Cell<u64>,
    /// Seen by C as `rc_install_waits`.
    pub install_waits: Cell<u64>,
    /// Seen by C as `rc_stub_calls`.
    pub stub_calls: [AtomicI64; RC_CALLS],
    /// Seen by C as `rc_context_skipped`: SetParent's context call with a stand-in and no live camera.
    pub context_skipped: AtomicI64,
    /// Seen by C as `rc_context_native`: tests only, in place of X4's context call.
    pub context_native: Cell<Option<ContextFn>>,
    /// Seen by C as `rc_failures`.
    pub failures: AtomicI64,
    /// Seen by C as `rc_stage`.
    pub stage: Cell<CText>,
    /// Seen by C as `rc_place_on`: scripts get the simulation's places (latched by the policy arm).
    pub place_on: Cell<c_int>,
    /// Seen by C as `rc_lt_prepared`: X4MP_LOAD_TRAFFIC_ONCE latched by the policy arm, taken by the load request.
    pub lt_prepared: Cell<c_int>,
    /// Seen by C as `rc_lt_patched`: the switch-on pass's exit word is ours (UI thread).
    pub lt_patched: Cell<c_int>,
    /// Seen by C as `rc_lt_patches`.
    pub lt_patches: Cell<u64>,
    /// Seen by C as `rc_lt_restores`.
    pub lt_restores: Cell<u64>,
    /// Seen by C as `rc_lt_failures`.
    pub lt_failures: Cell<u64>,
    /// Seen by C as `rc_lt_calls`: load requests seen.
    pub lt_calls: Cell<u64>,
    /// Seen by C as `rc_lt_why`: the last load request's outcome (load_traffic.rs).
    pub lt_why: Cell<c_int>,
}

/// The shared part state, C's initial values.
pub static PARTS: Parts = Parts {
    mode: Cell::new(0),
    installed: Cell::new(0),
    restored: Cell::new(0),
    patched: Cell::new(0),
    armed_groups: Cell::new(0),
    installed_groups: Cell::new(0),
    page: Cell::new(Address::NULL),
    stubs: Cell::new(Address::NULL),
    site_done: Cell::new([0; RC_SITES]),
    call_done: Cell::new([0; RC_CALLS]),
    jump_done: Cell::new([0; RC_JUMPS]),
    stop: Cell::new(stop::GENERAL),
    next: Cell::new(0),
    vp2_zone: Cell::new(core::ptr::null_mut()),
    vp2_sector: Cell::new(core::ptr::null_mut()),
    vp2_id: Cell::new(0),
    vp2_updates: Cell::new(0),
    uncovered_ticks: Cell::new(0),
    uncovered_now: Cell::new(0),
    view_zone: Cell::new(core::ptr::null_mut()),
    view_sector: Cell::new(core::ptr::null_mut()),
    view_sector58: Cell::new(core::ptr::null_mut()),
    vp2_cluster: Cell::new(core::ptr::null_mut()),
    policy: Cell::new(0),
    picks: AtomicI64::new(0),
    picks_two: AtomicI64::new(0),
    hw_others_set: AtomicI64::new(0),
    hw_others_asked: AtomicI64::new(0),
    site_picks: [const { AtomicI64::new(0) }; RC_SITES],
    pick_rows: AtomicI64::new(0),
    pick_rows_ticks: Cell::new(0),
    pick_rows_from: Cell::new(0),
    updates: Cell::new(0),
    native_frames: Cell::new(0),
    viewpoint_id: Cell::new(0),
    viewpoint_key: Cell::new(0),
    tick: Cell::new(u64::MAX),
    effect_own: Cell::new(-1.0),
    effect_held: Cell::new(0),
    early_tick: Cell::new(u64::MAX),
    early_waits: Cell::new(0),
    join_installs: Cell::new(0),
    join_not_parked: Cell::new(0),
    join_busy: Cell::new(0),
    install_tick: Cell::new(0),
    install_waits: Cell::new(0),
    stub_calls: [const { AtomicI64::new(0) }; RC_CALLS],
    context_skipped: AtomicI64::new(0),
    context_native: Cell::new(None),
    failures: AtomicI64::new(0),
    stage: Cell::new(CText::of(c"idle")),
    place_on: Cell::new(1),
    lt_prepared: Cell::new(0),
    lt_patched: Cell::new(0),
    lt_patches: Cell::new(0),
    lt_restores: Cell::new(0),
    lt_failures: Cell::new(0),
    lt_calls: Cell::new(0),
    lt_why: Cell::new(0),
};

/// The empty pick row.
const NO_PICK: PickRow = PickRow {
    tick: 0,
    key: 0,
    runtime: 0,
    site: 0,
    a: 0,
    b: 0,
    pend: 0,
    two: 0,
    mover: 0,
    has_pos: 0,
    has_ab: 0,
    pos: [0.0; 3],
};

/// Seen by C as `rc_pick_ring`: the pick rows' ring (zero at start, kept apart so it takes no room in the image).
pub static PICK_RING: Cell<[PickRow; RC_PICK_ROWS]> = Cell::new([NO_PICK; RC_PICK_ROWS]);
