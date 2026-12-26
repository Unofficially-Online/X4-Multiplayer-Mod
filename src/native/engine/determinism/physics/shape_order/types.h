/* Shape order: the X4 sites, the modes and the records the C body, its Rust twin, the tests and
 * presentation/render/character_play.h share (determinism/physics/shape_order.h). */

#define SORDER_REMOVE 0x140ce60u
#define SORDER_ADD 0x140cb10u
#define SORDER_BOUNDS 0x140c5c0u
#define SORDER_PREPASS 0xbdc80u
#define SORDER_SHAPE_REQUEST 0xb1d40u
#define SORDER_MESH_REQUEST 0xb2060u
#define SORDER_ASSET 0x14bab90u
#define SORDER_ASSET_MANAGER X4_RVA_ASSET_MANAGER_INSTANCE
#define SORDER_QUEUE 0x14bb1d0u
#define SORDER_ASSET_LIMITS X4_RVA_ASSET_MANAGER_TYPE_LIMITS
#define SORDER_SYNC_LOCK 0x6b60ec0u
#define SORDER_SYNC_DONE X4_RVA_ASSET_MANAGER_SYNC_LOAD_SEMAPHORE
#define SORDER_SYNC_FLAGS 0x21u
#define SORDER_DIRECT_QUEUE 3u
#define SORDER_ENTRY_TABLE 0xad68u
#define SORDER_ENTRY_SIZE 0x58u
/* an entry's flags; queued: the loader thread has the file still before it */
#define SORDER_ENTRY_FLAGS 0x20u
#define SORDER_ENTRY_QUEUED 0x40u
/* the lock of a system's two request maps */
#define SORDER_REQUESTS_LOCK 0x698u
#define SORDER_CACHE X4_RVA_COLLISION_FILE_CACHE_INSTANCE
/* the asset manager's loading flag: while it is set, X4 loads synchronously itself */
#define SORDER_LOADING 0x104660u
#define SORDER_NOTIFY 0x14061e0u
#define SORDER_CALLS 6u
#define SORDER_WAIT_MS 30000u
#define SORDER_STOP_REASON 135u
#define SORDER_SUBSHAPE 0x28u
#define SORDER_MAX_CHILDREN 65536u
#define SORDER_RING 4096u
#define SORDER_STUB_SIZE 0x1000u
/* the collector's test of a file's reference count, which keep relies on */
#define SORDER_COLLECT 0xb2bd0u
#define SORDER_FILE_NODE 0xb1e22u   /* the shape lookup's hit: the node's file */
/* the builder's reference on the file it got */
#define SORDER_FILE_REF 0xc0e17u
#define SORDER_SEEN 65536u        /* distinct files a session (a power of two) */
enum {
    SORDER_OFF,
    SORDER_PLACE,
    SORDER_WAIT,
    SORDER_SYNC
};
typedef void (*sorder_remove_fn)(void *, uint32_t);
typedef uint64_t (*sorder_add_fn)(void *, void *, void *, void *, uint64_t, uint64_t);
typedef void (*sorder_bounds_fn)(void *, uint32_t, uint32_t);
typedef void (*sorder_pass_fn)(void *);
typedef uint64_t (*sorder_request_fn)(void *, void *, void *, void *, uint64_t, uint64_t, uint64_t);
typedef uint8_t (*sorder_queue_fn)(void *, const uint64_t *, uint32_t);
typedef void (*sorder_direct_fn)(void *, const uint32_t *);
/* The engine's synchronous load: queue, its lock and the loader's semaphore. */
typedef struct {
    sorder_queue_fn queue;
    unsigned char *manager;
    CRITICAL_SECTION *lock;
    HANDLE done;
    const unsigned char *limits;
    sorder_direct_fn direct;
} sorder_loader;
#include "determinism/physics/shape_order/direct.h"
/* The files the request maps ask for, each once (0: no such file). */
typedef struct {
    uint64_t under_way;       /* the key of a file the loader has not finished */
    uint64_t done, done_file; /* how many files it is through with, the key of one */
} sorder_asked;
typedef void (*sorder_notify_fn)(void *, void *, void *, uint64_t, uint64_t);
typedef struct {
    uint64_t tick;
    uint32_t from, to, count;
} sorder_row;
typedef struct {
    unsigned rva, target;
} sorder_call;
typedef struct {
    unsigned char *compound;
    uint32_t index;
    int pending;
} sorder_current;
/* a scene's flag: the next step's write-back syncs every body to its owner */
#define SORDER_SCENE_SYNC 0x4bu
#define SORDER_SCENES 16u
#define SORDER_QUEUES 4u
/* the manager's queue i: its record (sorder_hang_text computes where it is) */
#define SORDER_QUEUE_FIRST 0x1b38u
#define SORDER_QUEUE_STRIDE 0x199bu
/* in the record: the queue's count (the load queue raises it, the loader lowers it) */
#define SORDER_QUEUE_DEPTH 0x10u
#define SORDER_TYPE_COUNTS 0x6b60ef0u
#define SORDER_TYPES 16u
