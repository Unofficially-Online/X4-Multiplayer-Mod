/* Runtime IDs, part: X4's ID map, our limits, the records; it defines no variable and no function.
 * Included first by runtime_ids.h, and by runtime_ids/rust.h when the module is Rust. */

/* ---- X4's ID map (9.00 addresses; the build table maps later builds) and our limits ---- */

/* The Linux gate (linux/gate_runtime_ids.h) defines these for its executable, and its own patch. */
#ifndef RID_OWN_PLATFORM
#define RID_MAP X4_RVA_UNIVERSE_ID_MAP
#define RID_REMOVE_ENTRY 0xcbe70u
#define RID_REMOVE_THUNK 192u
#define RID_F_INSERTS 0x38
#define RID_F_LIVE 0x40
#define RID_F_FREE 0x44
#define RID_F_GENERATION 0x4c
#define RID_F_HEAD 0x50
#define RID_F_TAIL 0x54
#define RID_F_BLOCKS 0x58
#define RID_F_BLOCK1 0x60
#endif
#define RID_STOP_REASON 130u
#define RID_DEFAULT_BASE 0x10000u
#define RID_BASE_MAX 0x80000u
#define RID_BLOCK_LAST 0x100000u /* the last slot of block 0 */
#define RID_LIMIT_MAX (RID_BLOCK_LIMIT * RID_BLOCK_LAST)
#define RID_FREE_MIN 0x19000u    /* EnsureFreeSlots appends a block below this */
/* A diagnostic build may take deeper stacks and a larger table (-DRID_FRAMES=16u -DRID_CALLERS=8192u). */
#ifndef RID_CALLERS
#define RID_CALLERS 2048u
#endif
#define RID_CALLERS_LATE 256u
#ifndef RID_FRAMES
#define RID_FRAMES 8u
#endif
#define RID_STACK 126u /* x4::stack::WINDOW_WHOLE */
#define RID_BUCKETS 48u
#define RID_BLOCK_BYTES 0xaaaac0u  /* EnsureFreeSlots' block */
#define RID_BLOCK_LIMIT 29u        /* the head entering this block stops the gate */
/* SMem::Allocate(size, -, -, -, alignment): what the map's destructor frees */
#define RID_ALLOCATE 0x14b7140u
#define RID_LOCAL_UI_BLOCK 31u
#define RID_LOCAL_VIEW_BLOCK 30u
#define RID_LOCAL_MIN 1024u

enum {
    RID_OFF,
    RID_OBSERVE,
    RID_SET
};
enum {
    RID_ROUTE_SHARED,
    RID_ROUTE_UI,
    RID_ROUTE_VIEW,
    RID_ROUTES
};
typedef uint64_t (*rid_remove_fn)(void *, uint64_t);
/* An MD cue instance's ID carries the static cue's name, so rows of different cues on one stack count apart.
 * RID_CUE holds a name of up to 95 bytes; X4 9.00's longest is 76. */
#define RID_CUE 96u
#define RID_CUE_SANE 512u             /* a name this long or longer is not a name (CUE_PATH_NAME_MAX) */
#define RID_CUE_HANDLER 0xcaab18u     /* AssignNewID returns here, in the ScriptEventHandler constructor */
/* the constructor returns here, in MD::Cue_CreateInstance; rdi = the static cue */
#define RID_CUE_CREATE 0x1111aaau
#define RID_CUE_NAME 0xc8u /* the static cue's name, std::string (copied to the instance at +0xc8) */
/* An AI script context's ID carries the AI script's name, "ai.<name>". */
/* the constructor returns here, in AIScriptContext's constructor; rsi = the AI script */
#define RID_AI_CREATE 0x106321au
/* the AI script's name, std::string (ai_script_with: the context's +0xd8 is the script) */
#define RID_AI_NAME X4_OFF_AI_SCRIPT_NAME
typedef struct {
    uint64_t hash, count;
    uint32_t frames[RID_FRAMES];
    unsigned char phase, thread, route;
    char cue[RID_CUE];
} rid_caller_t;
typedef struct {
    uint64_t inserts;
    uint32_t live, free, head, tail, generation;
} rid_counts_t;
typedef struct {
    uint64_t allocs, frees;
    uint32_t head, tail, free;
} rid_local_t;
typedef struct {
    uint32_t head, tail, free;
} rid_fields_t;
typedef struct {
    uint32_t lo, hi, target;
    unsigned char route, ui_move;
} rid_site_t; /* return addresses lo..hi; target: the call that returns to lo */
typedef struct {
    unsigned rva, size;
    const char *sha;
} rid_body_t; /* a routed body's pin (rid_local_bodies) */
#ifndef RID_OWN_PLATFORM
#define RID_JOIN_BLOCK 29u /* session/join/join_ids.h: a hot joiner's load list */
#define RID_SITES ((size_t)65)        /* rid_sites (sites.h) */
#define RID_LOCAL_BODIES ((size_t)12) /* rid_local_bodies (sites.h) */
#endif

/* ---- Removal rows (removes.h) ---- */

#define RID_REMOVE_RING 1024u
typedef struct {
    uint64_t tick, saved;
    uint32_t seq, count;
    uint32_t frames[RID_FRAMES];
    unsigned char thread;
} rid_remove_row_t;

/* ---- Rows per tick (rows.h) ---- */

#define RID_ROW_KEYS 32u
#define RID_ROW_RING 1024u
#define RID_ROW_ENDS 4u
typedef struct {
    uint64_t tick, next, seq, sum;
    uint32_t count, first, last, keys, other, threads[3];
    uint32_t key[RID_ROW_KEYS], key_count[RID_ROW_KEYS];
    uint32_t head[RID_ROW_ENDS], tail[RID_ROW_ENDS];
} rid_row_t;

/* ---- Routes (routes.h) ---- */

#ifndef RID_OWN_PLATFORM
#define RID_SETATT_HANDLER_RET 0x3d5747u
#define RID_UI_ELEMENT_VT X4_RVA_UI_ELEMENT_VTABLE
#define RID_BODY_RET_A 0x51bc31u
#define RID_BODY_RET_B 0x51bc65u
#define RID_BODY_PENDING 64u
#endif

#include "x4/runtime_ids/load.h"
