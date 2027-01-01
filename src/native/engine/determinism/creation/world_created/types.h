#include "diagnostics/mem_count/session.h"
/* World created, part: X4's code, the ID's layout and limits, the records' types and the excluded classes.
 * Both builds: world_created.h includes it at this spot; world_created/rust.h when the module is Rust. */

/* ---- X4's code (9.00 addresses; the build table maps later builds), the ID's layout, limits ---- */

/* The Linux gate (linux/gate_world_created.h) has its own hook, reads, macro and class lookups. */
#ifndef CREATED_OWN_PLATFORM
#define CREATED_ENTRY 0xcc220u
#define CREATED_THUNK 448u
#define CREATED_TYPE_OF(vtable) \
    vtable >= (uintptr_t)image &&X4R(vtable) < 0x6fa9000u ? (uint32_t)(X4R(vtable)) : 0xffffffffu
#endif
#define CREATED_BIT 0x8000000000000000ULL
#define CREATED_ORPHAN 1ULL
#define CREATED_TICK_SHIFT 40u
#define CREATED_TICK_LIMIT 0x7fffffULL
#define CREATED_HASH_MASK 0xffffffffffULL
/* A frame's list of notes: this many at first and at each growth (4 MiB), and the new Components one frame may keep.
 * X4's fight scripts make a script group for every enemy a ship sees and drop it at once: 456,000 in one step with
 * 1,400 ships in battle (players' game, 31 Dec). */
#define CREATED_PENDING 262144u
#define CREATED_NOTES (1u << 24) /* the list's address range: it never grows past this */
/* live identities: a long session grows about 0.34 a tick */
#define CREATED_LIVE 524288u
#define CREATED_INDEX (CREATED_LIVE * 2u)
#define CREATED_BATCH_MAP (CREATED_PENDING * 2u)
#define CREATED_LOG 65536u
#define CREATED_SALTS 16u
#define CREATED_DOMAIN 0x58344c4352454154ULL /* "X4LCREAT" */
#define CREATED_CLASS_CACHE 1024u
#define CREATED_STOP_REASON 96u
#define CREATED_LOAD_NOTES (1u << 23)
#define CREATED_LOAD_MAX CREATED_PENDING /* created_resolve's batch arrays hold this many */
#define CREATED_LOAD_THREADS 16u

/* ---- Records and state ---- */

enum {
    CREATED_MOVEWORKER,
    CREATED_MAIN,
    CREATED_OTHER
};
/* native_gate_runtime_ids (determinism/creation/runtime_ids.h): who allocates, and from which list. */
#ifndef CREATED_OWN_PLATFORM
#ifndef X4MP_RUST_RUNTIME_IDS
static int rid_mode;
#else /* the Rust state as determinism/creation/runtime_ids/rust.h declares it, needed before it */
int *x4rid_state_rid_mode(void);
#define rid_mode (*x4rid_state_rid_mode())
#endif
static uint64_t rid_assign(void *object, void *caller);
#endif
enum {
    CREATED_KIND_COMPONENT = 1,
    CREATED_KIND_EXCLUDED,
    CREATED_KIND_OTHER
};
enum {
    CREATED_ROW_ASSIGN = 1,
    CREATED_ROW_RETIRE,
    CREATED_ROW_FOREIGN
};
#ifndef CREATED_OWN_PLATFORM
typedef uint64_t (*created_assign_fn)(void *);
#endif
typedef struct {
    uint64_t runtime;
    uint32_t thread, reserved;
} created_note_t;
typedef struct {
    uint64_t runtime, created;
    uint32_t tick, captured;
} created_live_t;
typedef struct {
    uint64_t runtime, parent_runtime, created, macro, slot;
    uintptr_t object;
    uint32_t type, assigned;
} created_candidate_t;
typedef struct {
    uint64_t key;
    uint32_t value, stamp;
} created_slot_t;
typedef struct {
    uint64_t id, parent, number; /* number: the runtime ID of what got the id, its generation too */
    uint32_t kind, tick, type, ordinal, thread;
    char macro[96];
} created_row_t;
typedef struct {
    uintptr_t vtable;
    unsigned kind;
} created_class_t;
static const unsigned created_excluded_classes[] = {11, 32, 42, 46, 58, 61, 97, 105};
