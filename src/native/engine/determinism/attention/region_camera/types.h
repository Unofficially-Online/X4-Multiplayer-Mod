/* Region camera, part: the constants, kinds and record types the parts, the own modules and the tests share
 * (text moved from the umbrella and sites.h). */

/* The field inventory keeps its original order for C array indexing and sizeof. */
#ifndef X4MP_RUST_REGION_CAMERA /* Rust: the shell defines these from the Rust layouts and state */
typedef struct {
    const char *name;
    unsigned rva;
    const char *what;
} rc_field_address_t;
#endif

#ifndef X4MP_RUST_REGION_CAMERA
#define RC_CUTSCENE 0x3d19900u
#define RC_UNIVERSE 0x3d198f8u
#define RC_PAGE_SIZE 0x16000u /* 0xa000 for stand-ins 0..3, 0x3000 for each of 4..7 (RC_K_BLOCK) */
#define RC_STUB_SIZE 0x2000u
#define RC_STOP_REASON 165u /* every group without its own (docs/LOCKSTEP-REGISTRY.txt) */
#define RC_MANAGER 0x100u /* stand-in cutscene manager on the page; +0xb0 its camera */
#define RC_SHADOW 0x400u /* shadow universe; +0x230 the viewpoint, +0x3d0 the stand-in camera */
#define RC_CAMERAS 0x1000u /* two stand-in cameras, RC_CAMERA_SIZE apart */
#define RC_MANAGER2 0x200u /* second stand-in manager (scenes); +0xb0 the viewpoint-2 camera */
#define RC_CAMERAS2 0x3000u /* two stand-in cameras at viewpoint 2 */
#define RC_CAMERA_SIZE 0x1000u
#define RC_SHADOW2 0x800u /* second shadow universe; +0x230 viewpoint 2, +0x3d0 its stand-in camera */
/* Stand-ins by index k: 0 view point 1, 1 view point 2, 2..7 the first view point of a third to an eighth
 * sector (native_gate_viewpoint_standins): their manager (+0xb0 the camera), shadow universe (+0x230, +0x3d0)
 * and camera pair. 0..3 keep their places in the first 0xa000 bytes; 4..7 (more than four players) follow,
 * RC_K_BLOCK(k): the manager at +0, the shadow universe at +0x400 and the two cameras at +0x1000. */
#define RC_K_BLOCK(k) (0xa000u + ((k) - 4u) * 0x3000u)
_Static_assert(VIEW_MAX == 8u && RC_K_BLOCK(VIEW_MAX) == RC_PAGE_SIZE, "one stand-in per view point");
#endif
/* policy thunks on the stub page, RC_THUNK_SIZE apart, after the calls' 0x20 bytes each */
#ifndef X4MP_RUST_REGION_CAMERA
#define RC_THUNKS 0x1180u
#define RC_JUMP_STUBS 0x1800u /* jump thunks (rc_jumps) on the stub page, 0x80 apart */
#define RC_MINING_STOP 166u
#define RC_XS_STOP 167u
#define RC_PROBE_STOP 168u
#define RC_HIGHWAY_ROWS_STOP 169u
#define RC_THUNK_SIZE 0xa0u
#define RC_BANK 0x2b0u
#define RC_INSTALL_WAITS 600u
enum {
    RC_OFF,
    RC_VIEW
};
enum {
    RC_REGION,
    RC_FIELDS,
    RC_TRAFFIC,
    RC_EFFECTS,
    RC_EFFECT_ROWS,
    RC_HIGHWAY,
    RC_SCENES,
    RC_CONTEXT,
    RC_POLICY,
    RC_SHAPE_REFRESH,
    RC_MINING,
    RC_XS,
    RC_PROBE,
    RC_HIGHWAY_ROWS,
    RC_HIGHWAY_SPEED,
    RC_SOUND,
    RC_VIEW_SCENES,
    RC_FIELD_FILL,
    RC_TRAFFIC_VIEWS,
    RC_TRAFFIC_ROWS,
    RC_TRAFFIC_PASS,
    RC_FIELD_STORES,
    RC_REGION_SIM,
    RC_EFFECT_VIEWS,
    RC_FIELD_SCAN,
    RC_QUIET_CELLS,
    RC_GROUPS
};
#define RC_PICK_ROWS 65536u
#endif
#ifndef X4MP_RUST_REGION_CAMERA /* Rust: the shell defines these from the Rust layouts and state */
typedef struct {
    uint64_t tick, key, runtime;
    uint32_t site, a, b, pend;
    unsigned char two, mover, has_pos, has_ab;
    float pos[3];
} rc_pick_row_t;
typedef void (*rc_context_fn)(void *, void *, void *);
#endif
#ifndef X4MP_RUST_REGION_CAMERA
typedef char (*rc_is_class_fn)(void *, int);
#endif
/* The object a policy site's thunk reads: none, r12 (component), r12 (mass traffic object: its zone), rdi
 * (component). */
#ifndef X4MP_RUST_REGION_CAMERA
enum {
    RC_OBJ_NONE,
    RC_OBJ_R12,
    RC_OBJ_R12_TRAFFIC,
    RC_OBJ_RDI
};
enum {
    RC_SLOT_MANAGER,
    RC_SLOT_UNIVERSE,
    RC_SLOT_MANAGER2,
    RC_SLOT_SETTINGS
};
#endif
/* The effects' visible distance: X4's detail settings object (+0x24 the player's effect distance, 0.0..1.0)
 * and the session's stand-in for it on the page, which the page's fourth slot points at. */
#ifndef X4MP_RUST_REGION_CAMERA
#define RC_SETTINGS 0x6cf1910u
#define RC_SETTINGS_SHADOW 0x40u
/* X4's own value for a profile without the setting (0x121efb7), every client's */
#define RC_EFFECT_DISTANCE 0.5f
#define RC_SITES 26u
#include "x4/ui/traffic_hook.h"
#define RC_CALLS 140u
#define RC_SCAN_CALL 68u /* 0xee92ff in 0xee7290's candidate loop: 0x768f40(region, &position) (field_scan) */
#define RC_FILL_AREA_CALL 42u /* 0xee6d32 in the refresh 0xee6a80: 0x78a690, a node's resource area */
#define RC_FILL_REFRESH_CALL 43u /* 0xeeb98a in the render pass 0xeeb650: the refresh 0xee6a80 */
#define RC_FILL_YIELD_CALL 71u /* 0xedfa93 in ResourceObjectField::vfunc18 0xedfa60: FloatState 0x14ddc90 */
#define RC_AREA_ACTIVATE_CALL 72u /* 0xeef06b in 0xeeee60: ResourceObjectField area activation 0xedd610 */
#define RC_AREA_REC_PROB_CALL 73u /* 0xedd6a0 in 0xedd610: FloatState 0x14ddc90 (unspawned records) */
#define RC_AREA_OBJ_PROB_CALL 74u /* 0xedd8a8 in 0xedd610: FloatState 0x14ddc90 (spawned objects) */
#define RC_VIEW_STEP_CALL 41u /* 0x9fe48b in UniverseFrameUpdate: Scene::Step of B */
#define RC_VIEW_ANCHOR_CALL 54u /* 0x97e4f9 in 0x97dff0: Scene anchor 0xbd410(scene, &zone, rebase) */
#define RC_SOUND_CALL 39u /* 39 0x14eefdf FloatState, 40 0x14eeee5 the choice 0x14f2550, both in 0x14eed60 */
/* 36 GetOffset 0x5f4d7a in Highway::vfunc674, 37 its 0x5f7a50 at 0x5f4fee, 38 UniverseFrameUpdate's at
 * 0x9fe3fd */
#define RC_HWROW_CALL 36u
#define RC_HWROW_RING 65536u
/* 0x7e5346 in ShipExtraSmall::vfunc876: the soft target 0x9fcd70 (mov rcx, rsi: the ship) */
#define RC_XS_TARGET_CALL 35u
#define RC_XS_EXTERNAL_CALL 20u /* 0x7e5412 in ShipExtraSmall::vfunc876: IsExternalViewActive 0x9fc0e0 */
#define RC_XS_DISTANCE_CALL 21u /* 0x7e541e: GetCachedDistanceSqToCamera 0x3e40a0(ship) */
/* 99 0x7e5391, 100 0x7e5404: GetCachedDistanceSqTo 0x3e1d00(X4's player / the ship he steers from elsewhere, ship) */
#define RC_XS_PLAYER_CALL 99u
/* 22 the Crystal pass (group mining), 23..31 highway scene anchor walks, 32/33 booster, 34 Zone::vfunc921 */
#define RC_PROBE_CALL 22u
#define RC_PROBE_SITES 13u
#define RC_JUMPS 12u
#define RC_SHAPE_UPDATE_CALL 18u /* 0xbffb7 in Body_UpdateShape 0xbff80: 0xc2c00(holder, owner, force) */
/* 0xc2dac in 0xc2c00: 0xc2810(holder, owner), the next refresh's interval */
#define RC_SHAPE_INTERVAL_CALL 19u
/* shape.h: the aligned object keys' table (insert-only) and the refresh word's domain */
#define RC_SHAPE_KEYS 262144u
#define RC_SHAPE_RNG_DOMAIN 0x5348415045445545ULL /* "SHAPEDUE" */
/* 0x82ee9e, 0x831a54, 0x831ab9: 0x8aacb0 (switch a traffic object on); then 0x8ad25d */
#define RC_ACTIVATE_CALL 14u
#define RC_COLLECT_CALL 17u /* 0x8ad25d in 0x8ad220: 0x8afaf0, the zone's objects with cached waypoints */
#define RC_TRAFFIC_REL_CALL 75u /* 75..90: Mass Traffic simulation 0x3dde10 calls (UpdateObject, MemberGetPlace, BuildLanes, job distance, network, ship-lane) */
#define RC_MT_WP_FILTER_CALL 91u /* 91..95: BuildLanes 0x8b04f0 waypoint filter calls (0x8aff80, 0x8b38b0 x2, 0x8b4140 x2) */
#define RC_MT_WP_EMPLACE_CALL 96u /* 96..98: BuildLanes 0x8b38b0 0x966d90 waypoint map emplace calls */
#define RC_MT_WP_TREE_ALLOC 0xd03d0u /* BuildLanes 0x8b38b0 RB-tree node allocator */
#define RC_MT_WP_TREE_CONSTRUCT 0x96aa80u /* BuildLanes 0x8b38b0 RB-tree node value constructor */
#define RC_MT_RBTREE_REBALANCE 0xb32e0u /* BuildLanes 0x8b38b0 RB-tree insert rebalance leaf */
/* 0x8987a0 in 0x8985b0 (repair drones' own behaviour): where on the ship the part to be mended is; 0x3dde10 */
#define RC_REPAIR_BOX_CALL 103u
/* 107..139: where a place or a thing a script asks about lies in another space; 0x3dde10. The search for a free place
 * (3), a place reserved (1), a line of sight (2), a point on a surface (3), the flight orders (11), places to dock and to
 * park (5), the rest (6), things a drop's place in a zone keeps clear of (2): those eight kinds, in this order. */
#define RC_PLACE_CALL 107u
#define RC_PLACE_CALLS 33u
#define RC_PLACE_KINDS 8u
/* 104 0x83cef7 and 105 0x83cf71 in 0x83cd60 (a trade's own traffic: seller, buyer), 106 0x11ef548: 0x7d3030(ship, out, space) */
#define RC_TRADE_PLACE_CALL 104u
/* (bay, out, ship, space, animated, turned, time): where a ship stands in a bay */
#define RC_BAY_PLACE 0x53f280u
#define RC_ZONE_TEST_CALL 12u /* 0x83f26f in 0x83ef20: 0x3e35d0, component vs camera (view caches) */
/* 0x8ab419 in 0x8ab1e0: 0x979ef0, the camera in the frame zone (view caches) */
#define RC_LANE_CAMERA_CALL 13u
#define RC_PINS 228u
#define RC_THUNK_SITES 10u
#define RC_CONTEXT_CALL 11u /* index of SetParent's 0x97dff0 call in rc_calls */
#define RC_EFFECT_ROW_RING 65536u
#define RC_EFFECT_ATTEMPTS 0x6adfd28u /* EffectObject creations tried (0xd717a0) */
#define RC_EFFECT_CULLS 0x6adfd2cu /* of which culled by the camera distance */
#endif
#ifndef X4MP_RUST_REGION_CAMERA /* Rust: the shell defines these from the Rust layouts and state */
/* Rust bridge builds: the generated layout checks read the records' padding by its Rust name, so the C records name
 * it there and the tables give it its zero (RC_PAD_ZERO / RC_PADS_ZERO); the C-only build keeps C's implicit
 * padding: the same text and code as before. */
#ifdef X4_RUST_BRIDGE
#define RC_PAD_ZERO , 0
#define RC_PADS_ZERO , {0}
#else
#define RC_PAD_ZERO
#define RC_PADS_ZERO
#endif
typedef struct {
    unsigned rva;
    unsigned char prefix[3], slot, group, object;
#ifdef X4_RUST_BRIDGE
    unsigned char pad[2];
#endif
} rc_site_t;
typedef struct {
    unsigned rva, target;
    unsigned char group, move[6];
#ifdef X4_RUST_BRIDGE
    unsigned char pad;
#endif
} rc_call_t; /* move: one or two register moves of 3 bytes before the jump */
typedef struct {
    unsigned rva, resume;
    unsigned char original[7], group;
} rc_jump_t;
typedef struct {
    unsigned rva, size;
    unsigned char group;
#ifdef X4_RUST_BRIDGE
    unsigned char pad[7];
#endif
    const char *sha;
} rc_pin_t;
#endif
/* A jump site's original bytes as the running build has them (x4/builds.h X4EXPECT). */
#define RC_JUMP_ORIGINAL(i) ((const unsigned char *)X4EXPECT(rc_jumps[i].rva, rc_jumps[i].original, 7))
#ifndef X4MP_RUST_REGION_CAMERA
/* EffectObject creation's camera position (0xd723e8, the policy's; 0x9fcb90's form: the 16 bytes of the
 * camera's GetOffset translation into out, out back). frame is 0xd717a0's rbp (the effect's position at
 * -0x80). */
#define RC_EFFECT_CAMERA_CALL 56u
#define RC_GET_OFFSET 0x97a300u
/* 0x9fcb90's three rows for the PosRot it hands GetOffset (+0x10 apart) */
#define RC_EFFECT_POSROT 0x2cc01d0u
/* [rbp+0x3f0]: 0xd717a0's seventh argument, the effect's time (xmm15, xmm2 at the call) */
#define RC_EFFECT_TIME 0x3f0u
#endif
/* Effect deferral rows (diagnostic). */
#ifndef X4MP_RUST_REGION_CAMERA /* Rust: the shell defines these from the Rust layouts and state */
typedef struct {
    uint64_t tick, key, time, now, word;
    uint32_t delay;
    unsigned char deferred, klass, unreadable;
} rc_effect_row_t;
/* X4's GetTransformRelativeTo (self, out PosRot, time, ancestor, 0); the tests' stand-in has this type. */
typedef void (*rc_gtr_fn)(void *, float *, double, void *, unsigned char);
#endif
/* The view points' pose copy for the pass threads (poses.h): per latched view point its parent chain, at most
 * RC_POSE_DEPTH objects, and its transform in each; two copies, the latch writes the one not published. */
#ifndef X4MP_RUST_REGION_CAMERA
#define RC_POSE_DEPTH 17u
#endif
#ifndef X4MP_RUST_REGION_CAMERA /* Rust: the shell defines these from the Rust layouts and state */
typedef struct {
    unsigned char *object;
    uint64_t id;
    unsigned n;
    unsigned char *chain[17]; /* RC_POSE_DEPTH */
    float m[17][16]; /* RC_POSE_DEPTH */
} rc_pose_entry;
typedef struct {
    double time;
    uint64_t tick;
    unsigned count;
    rc_pose_entry e[VIEW_MAX];
} rc_pose_copy;
#endif
/* region 'sim' (region_sim.h): the stubs of the region pass's three calls and of EffectField's distance,
 * the view banks. */
#ifndef X4MP_RUST_REGION_CAMERA
#define RC_RSIM_SECTOR_CALL 57u /* 0xeea9c2 in 0xeea8a0: 0xcd350(viewpoint, &sector, 1) */
#define RC_RSIM_CLUSTER_CALL 58u /* 0xeeaa15: 0x490040(sector, &cluster, 0) */
#define RC_RSIM_POSITION_CALL 59u /* 0xeeaa3d: 0x9fcc10(-, &position, cluster) */
#define RC_VIEW_INDEX RCF_VIEW_INDEX /* g_ComponentViewCacheIndex (the published bank) */
#define RC_VIEW_INDEX_ALT RCF_VIEW_INDEX_ALT /* the bank of a thread with a view (TLS+0x314) */
typedef void **(*rc_rsim_ancestor_fn)(void *, void **, unsigned char);
typedef float *(*rc_rsim_position_fn)(void *, float *, void *);
#endif
/* 0xee096d in EffectField::vfunc10: 0x3e0e70(player, &point, region, 1, -, 0.0) */
#ifndef X4MP_RUST_REGION_CAMERA
#define RC_RSIM_EFFECT_CALL 67u
typedef float (*rc_rsim_distance_fn)(void *, float *, void *, uint32_t, uint64_t, float);
#endif
/* field_fill: region content becomes objects from view point 1 at a fixed point of the frame. */
#ifndef X4MP_RUST_REGION_CAMERA
#define RC_FILL_MANAGER RCF_MANAGER /* the U::Regions::RegionManager; its store at +0x60 */
#define RC_FILL_RADII RCF_RADII /* {begin, end} of rows of 5 floats: field value from [0], radius [3] */
/* the active list's entries one fill copies (field_stores add every store's) */
#define RC_FILL_ENTRIES 8192u
#define RC_FILL_DOMAIN 0x58344c4649454c44ULL
#define RC_FILL_AREA_DOMAIN 0x58344c4641524541ULL
#define RC_FILL_YIELD_DOMAIN 0x58344c465949454cULL
#define RC_AREA_REC_PROB_DOMAIN 0x58344c415250524fULL
#define RC_AREA_REC_YIELD_DOMAIN 0x58344c4152594c44ULL
#define RC_AREA_OBJ_PROB_DOMAIN 0x58344c414f50524fULL
#define RC_AREA_OBJ_YIELD_DOMAIN 0x58344c414f594c44ULL
typedef void (*rc_area_activate_fn)(void *, void *, void *, void *, void *);
typedef void (*rc_area_transform_fn)(void *, float *, void *, unsigned char);
#endif
#ifndef X4MP_RUST_REGION_CAMERA /* the shells define it while the module is Rust (c_api.rs layouts) */
typedef struct {
    uint64_t yield_seed;
    uint64_t area_tick;
    void *area_sector;
    uint32_t cell_pos[3];
    uint32_t area_pos[3];
    uint32_t yield_armed;
    uint32_t area_active;
} rc_yield_ctx_t;
typedef struct {
    void (*position)(void *record, float *out, void *zone, void *cell, unsigned char late);
    void *(*emplace)(void *tree, void *out, void *hint, void **key, void *record);
    void *(*node)(void *tree);
    void (*construct)(void *at, void **key, void *record);
    void (*release)(void *node, size_t size);
    void (*refresh)(void *entry);
    void *(*area)(void *sector, float *pos, void *wares, char a, char b, char c, char d, unsigned e,
                  float *factor);
} rc_fill_calls_t;
#endif
/* field_stores (stores.h): the stubs of the region pass, X4's store calls, the cells' table. */
#ifndef X4MP_RUST_REGION_CAMERA
#define RC_FS_RUN_CALL 62u /* 0xef325e in RegionManager::Run: 0xeea8a0(manager+0x60) */
#define RC_FS_REMOVED_CALL 63u /* 0xef324a: 0xef2e90(manager) */
/* 0xeeb350 in 0xeea8a0: 0xee7290(entry, &centre, &list, sector, &regions, size, flag) */
#define RC_FS_GENERATE_CALL 64u
#define RC_FS_EXCLUDE_CALL 65u /* 0xee9029 in 0xee7290: 0xeed4c0(store, a, b, c, size, &position, d) */
#define RC_FS_RETURN_CALL 66u /* 0xedca2f in 0xedc9a0: 0xeed700(store, field, object, cluster) */
#define RC_FS_STORE_NEW RCF_STORE_NEW
#define RC_FS_STORE_UNLOAD RCF_STORE_UNLOAD
#define RC_FS_ENTRY_FIELD_OUT RCF_ENTRY_FIELD_OUT
#define RC_FS_STORE_BYTES 0x1000u
#define RC_FS_ENTRY 0x920u
#define RC_FS_CELLS 65536u /* the pass's table of cells with content (open addressing) */
typedef void (*rc_fs_store_fn)(void *);
typedef uint64_t (*rc_fs_generate_fn)(void *, void *, void *, void *, void *, uint32_t, unsigned char);
typedef void (*rc_fs_exclude_fn)(void *, void *, void *, void *, int32_t, float *, void *);
typedef char (*rc_fs_return_fn)(void *, void *, void *, void *);
typedef void (*rc_fs_field_out_fn)(void *, void *);
#endif
#ifndef X4MP_RUST_REGION_CAMERA /* the shells define it while the module is Rust */
typedef struct {
    uint64_t holder;
    uint32_t level, x, y, z;
    int32_t owner;
} rc_fs_cell_t;
typedef struct {
    void *node;
    unsigned char inserted;
    unsigned char pad[7];
} rc_mt_emplace_result_t;
#endif
