/* Nav meshes, part: X4's functions, call sites and pinned blocks. */

/* ---- X4 facts ---- */

#define NMESH_CACHE X4_RVA_NAV_MESH_CACHE_INSTANCE            /* AI::NavMeshCache* */
#define NMESH_GENERATE 0x108bb90u         /* (cache, id) */
#define NMESH_REGENERATE 0x108adb0u       /* (cache, id, params) */
#define NMESH_BUSY 0x108ca70u             /* (cache, id): in the frame's busy sets */
/* KERNEL32!WaitForSingleObject: the thread's wait on its semaphore */
#define NMESH_WAIT_IAT X4_RVA_IMPORT_WAIT_FOR_SINGLE_OBJECT
/* (&object, &parts, &bounds, &obstacles, config): the simulation state a build reads */
#define NMESH_GATHER 0x1088940u
#define NMESH_PUBLISH 0x108c800u /* (cache, id, record) */
/* (x, z, ..., &size, &parts, &rcConfig, ...): one Recast tile, private memory */
#define NMESH_TILE 0x108a0f0u
/* U::EventSource::PostEventDeferred(object, event, time) */
#define NMESH_POST X4_RVA_EVENT_SOURCE_POST_EVENT_DEFERRED
/* U::EventSource::PostEvent(object, event, time, at once) */
#define NMESH_SLOTS_POST X4_RVA_EVENT_SOURCE_POST_EVENT
#define NMESH_SLOTS_OWNER 0x18u /* NPCSlotsValidatedEvent: the interior's ID */
#define NMESH_SLOTS_AGAIN 0x20u /* and whether its plan was rebuilt: the session hears of that one now */
#define NMESH_TILE_REF 0x150fc10u /* (navmesh, x, z): the tile ref at (x, z) */
#define NMESH_TILE_REMOVE 0x150fd90u /* (navmesh, ref) */
#define NMESH_TILE_ADD 0x150f5d0u /* (navmesh, data, size): status, bit 31 a failure */
#define NMESH_FREE 0x1a0e5c0u /* Detour's free (a tile the navmesh did not take) */
#define NMESH_DELETE X4_RVA_MEMORY_OPERATOR_DELETE_SIZED /* sized delete (a rebuild list node, 0x50 bytes) */
/* appStateFlags: & 8 while the world is torn down (0x9ec1d0 sets it first) */
#define NMESH_APP_FLAGS X4_RVA_APP_STATE_FLAGS
#define NMESH_SEMAPHORE X4_OFF_NAV_MESH_CACHE_SEMAPHORE /* cache+0x58: released once per request */
/* cache+0x60: the thread runs while set; cleared only by the cache's shutdown */
#define NMESH_RUN_FLAG X4_OFF_NAV_MESH_CACHE_RUNNING
#define NMESH_MAP_LOCK X4_OFF_NAV_MESH_CACHE_HELPERS_LOCK /* cache+0xa0: the published map's lock */
/* cache+0xd0: the map's head; the root at +8; node {parent, left, right, .., key +0x20, record +0x28} */
#define NMESH_MAP X4_OFF_NAV_MESH_CACHE_HELPERS
/* cache+0x1f0: the sets' and the rebuild list's lock */
#define NMESH_LIST_LOCK X4_OFF_NAV_MESH_CACHE_REQUESTS_LOCK
/* cache+0x320: the rebuild list's head node; node {next, prev, id +0x10, box +0x20} */
#define NMESH_LIST X4_OFF_NAV_MESH_CACHE_REBUILD_LIST
#define NMESH_LIST_SIZE X4_OFF_NAV_MESH_CACHE_REBUILD_LIST_SIZE
#define NMESH_RECORD_TIME X4_OFF_NAV_HELPER_TIME /* record+0x18: its game time */
#define NMESH_RECORD_LOCK X4_OFF_NAV_HELPER_LOCK /* record+0x20: the navmesh's lock */
/* the thread's TLS on demand (as every X4 function does first) */
#define NMESH_TLS_INIT X4_RVA_THREAD_STATE_INIT
#define NMESH_TLS_TIME X4_OFF_THREAD_STATE_GAME_TIME
#define NMESH_HIER 0x3dde10u /* (component, m, space, flag): the composition from the published view caches */
/* (component, m, time, space, 0): the live parent chain at a time */
#define NMESH_GTR X4_RVA_COMPONENT_TRANSFORM_RELATIVE_TO
#define NMESH_PART_POSE 0x74ccb0u /* (component, part): the published part pose, else the part's own +0xf0 */
/* GetNodeTransform(component, out, part, time, post, animated, 0): the live part pose */
#define NMESH_NODE X4_RVA_POSITIONAL_GET_NODE_TRANSFORM
#define NMESH_REQUEST 0x75b440u /* the rebuild request (nav owner, box) */
#define NMESH_ASK 0x1087df0u /* (cache, id, really, set): asks for a plan, in this one of the four sets */
#define NMESH_SET_ERASE 0xc9920u /* (set, &id): out of one of them; under the sets' lock */
/* the gather: call [rax+0x14c0], a component's bounds, once a component (watch) */
#define NMESH_BOUNDS_SITE 0x1088bf6u
#define NMESH_SITES 17u
#define NMESH_POSE_SITES 9u /* sites 9 and 10: the gather's links and animated parts ('sim') */
#define NMESH_WAIT_SITE 2u
/* Every site but the wait is a 5-byte call (e8 rel32 to the function); the wait is a 6-byte import call
 * (ff 15 disp32 to the import's slot). Only the 4-byte displacement at the end changes. */
static const struct {
    unsigned rva, target, len;
} nmesh_sites[NMESH_SITES] = {
        {0x108793cu, NMESH_GENERATE, 5},
        {0x1087a76u, NMESH_REGENERATE, 5},
        {0x10878d9u, NMESH_WAIT_IAT, 6},
        {0x108bda7u, NMESH_GATHER, 5}, /* 3: the generate's gather */
        {0x108b031u, NMESH_GATHER, 5}, /* 4: the rebuild's gather */
        {0x108c628u, NMESH_PUBLISH, 5}, /* 5: the generate's publish */
        {0x108c2c5u, NMESH_TILE, 5}, /* 6: the generate's tile (timing) */
        {0x108b562u, NMESH_TILE, 5}, /* 7: the rebuild's tile (taken in 'async') */
        {X4_RVA_NAV_MESH_CACHE_REGENERATE_CALL_POST, NMESH_POST, 5}, /* 8: the rebuild's event */
        {X4_RVA_NAV_MESH_CACHE_GATHER_CALL_PUBLISHED_POSE, NMESH_HIER,
         5}, /* 9: the gather's link of a component to the object */
        {0x1088ff2u, NMESH_PART_POSE, 5}, /* 10: the gather's animated part */
        /* 11 and 12, in NavContext's answer to a finished helper (0x6b8550): NPCSlotsValidatedEvent to the interior,
         * then to its station or ship */
        {0x6b8606u, NMESH_SLOTS_POST, 5},
        {0x6b869cu, NMESH_SLOTS_POST, 5},
        /* 13 and 14, the same two of a station's walkable module (0x6b2c60, for a rebuilt plan too) */
        {0x6b304au, NMESH_SLOTS_POST, 5},
        {0x6b30c9u, NMESH_SLOTS_POST, 5},
        /* 15 and 16, the same two for a rebuilt plan of a room or ship (0x6b86d0) */
        {0x6b8787u, NMESH_SLOTS_POST, 5},
        {0x6b881cu, NMESH_SLOTS_POST, 5}};
/* The sizes the thread's emptiness test reads (0x1087adb): the four priority sets and the rebuild list. */
static const unsigned nmesh_count_offsets[5] = {0x248u, 0x288u, 0x2c8u, 0x308u,
                                                X4_OFF_NAV_MESH_CACHE_REBUILD_LIST_SIZE};
static const struct {
    unsigned rva, size;
    const char *sha;
} nmesh_pins[] = {
        {0x1087810u, 0x571u,
         "88483ea207403b2ed3834cc79edef441a64cb5674e5fb1664a7e60fd20ba2ca0"}, /* the thread loop (sites as X4 has them) */
        {0x108bb90u, 0xc66u,
         "e1a9ecc1e6510fc92961c349fbc0525f638d1638b2c4046727be4857c8d63ae3"}, /* the build */
        {0x108c800u, 0x26eu,
         "f148e1529e7c4959a5709d8179c3275ef7afc3b5852629d752b48a924585bc70"}, /* publish and post */
        {0x108adb0u, 0xa98u,
         "96a941cf3aee59be9c745683739639169fdda486b2d24c322468aebd3bff9857"}, /* the rebuild */
        {0x108ca70u, 0xbdu,
         "630db395df5523e2bce2ebd2aac2bae4ea086ca1a4b37631dad4c087c2c6f312"}, /* the busy test */
        {0x1087d90u, 0x5du,
         "ba8bd83cd65fe4a912a7bcbe0a4027e398a34f8172698fb1da6e1e610b55889a"}, /* the frame update: clears the busy sets */
        {0x1088940u, 0xd47u,
         "85dbbbbf0095693df79a08b6f996b9937cc4d31d2015569c19b0a3ef489b4f40"}, /* the gather */
        {0x108a0f0u, 0xad9u,
         "436b5270b6c86350c8f2c3893b455a71046bdb7f2d5fc5f0565b6cb45f335501"}, /* the tile */
        {0x150fc10u, 0x86u,
         "18b2989d38150bac46c88e47fbb790e3dbe3e4f69a3d6fbfb67d3dd9d9f471f1"}, /* Detour: the tile ref at (x, z) */
        {0x150fd90u, 0x82u,
         "3f417a336ccdf99e37368f0b1c312ac4d92b567fa3a2d5e8bbdf4144b0697b08"}, /* Detour: remove a tile (its first block) */
        {0x150f5d0u, 0x55u,
         "cf781b1340024a69e974b85bfeb07d80f3f64ec32751e19d54eeb17761bafc00"}, /* Detour: add a tile (its first block) */
        {0x174f310u, 0x5u,
         "2bfe6841644386f7ccbe96cec53800ac8bd03bbe22208861b894f64db857be9c"}, /* the sized delete */
        {0x1a0e5c0u, 0x11u,
         "908c4bb1d0c171e573fe35aef9c2e1d040862cd2db0e3acdd9ffff345532d722"}, /* Detour's free */
        {0x3dde10u, 0x811u,
         "3b757e4ac925248a081c1a675a3491b28a368289fb7434ced473c75dd073d0eb"}, /* the cached composition (site 9's) */
        {0x3db8a0u, 0x465u,
         "6e28847e1ab6eb2e206ec564645b32dee94a0fdd2eefe0884bdedad46da1ad90"}, /* the live composition */
        {0x74ccb0u, 0x73u,
         "807ca854ea3743262faddda76137759a9df753dc9ae90e5e574c69d62a311eaf"}, /* the published part pose (site 10's) */
        {0x74c2d0u, 0x242u,
         "0f7247795dc7a948cbc5595117b28914ea8ef3a33e090b93fddd55017f6ff6ed"}}; /* GetNodeTransform */
typedef uint64_t (*nmesh_generate_fn)(void *, uint64_t);
typedef uint64_t (*nmesh_regenerate_fn)(void *, uint64_t, void *);
typedef unsigned char (*nmesh_busy_fn)(void *, uint64_t);
typedef unsigned char *(*nmesh_tls_fn)(void);
typedef void (*nmesh_gather_fn)(void *, void *, void *, void *, void *);
typedef uint64_t (*nmesh_publish_fn)(void *, uint64_t, void *);
typedef void *(*nmesh_tile_fn)(int, int, void *, int *, void *, void *, void *, void *, void *);
typedef uint64_t (*nmesh_post_fn)(void *, void *, double);
typedef uint64_t (*nmesh_slots_post_fn)(void *, void *, double, unsigned char);
typedef uint32_t (*nmesh_tile_ref_fn)(void *, int, int);
typedef uint32_t (*nmesh_tile_remove_fn)(void *, uint32_t);
typedef uint32_t (*nmesh_tile_add_fn)(void *, void *, int);
typedef void (*nmesh_free_fn)(void *);
typedef void (*nmesh_delete_fn)(void *, size_t);
typedef void *(*nmesh_hier_fn)(void *, float *, void *, uint64_t);
typedef void (*nmesh_gtr_fn)(void *, float *, double, void *, unsigned char);
typedef float *(*nmesh_part_pose_fn)(void *, void *);
typedef float *(*nmesh_node_fn)(void *, float *, void *, double, unsigned char, unsigned char, void *);
typedef void (*nmesh_request_fn)(void *, void *);
typedef uint64_t (*nmesh_ask_fn)(void *, uint64_t, unsigned char, unsigned);
typedef uint64_t (*nmesh_erase_fn)(void *, const uint64_t *);
