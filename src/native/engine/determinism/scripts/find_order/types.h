/* Find order, part: the X4 facts, limits, modes and records the tests, the Linux gate and the Rust port share
 * (included first by the umbrella and by the Rust shell). */

/* ---- X4 facts and limits ---- */

/* The Linux gate (linux/gate_find_order.h) defines these for its executable, and its own hook, pins and swap.
 */
#ifndef FIND_ORDER_OWN_PLATFORM
#define FIND_ORDER_EXECUTE X4_RVA_FIND_COMPONENT_ACTION_EXECUTE /* FindComponentAction::Execute */
#define FIND_ORDER_SITE X4_RVA_FIND_COMPONENT_ACTION_STORE_CALL /* E8 -> FIND_ORDER_ASSIGN */
/* result store: (declaration, vector*, exec, component) */
#define FIND_ORDER_ASSIGN X4_RVA_SCRIPTS_FIND_STORE_RESULT
#define FIND_ORDER_THUNK 4080u
/* FindSpaceInRangeAction::Execute, 0x6f3 bytes */
#define FIND_ORDER_SPACE_EXECUTE X4_RVA_FIND_SPACE_IN_RANGE_ACTION_EXECUTE
#define FIND_ORDER_SPACE_SITE X4_RVA_FIND_SPACE_IN_RANGE_ACTION_STORE_CALL /* E8 -> FIND_ORDER_SPACE_ASSIGN */
/* result store from the range tree: (declaration, tree, exec), 0x21b bytes */
#define FIND_ORDER_SPACE_ASSIGN X4_RVA_FIND_SPACE_IN_RANGE_ACTION_STORE_RESULT
/* its in-order walk of the tree, 0x315 bytes */
#define FIND_ORDER_SPACE_STORE 0xd2ada0u
#define FIND_ORDER_SPACE_THUNK 48u
#endif
#define FIND_ORDER_SPACE_MAX 4096u /* nodes of one range tree (X4 9.00: a few hundred sectors) */
/* steps of one in-order successor (red-black height of 4096 nodes <= 24) */
#define FIND_ORDER_SPACE_DEPTH 128u
enum {
    FIND_ORDER_SITE_COMPONENT = 0,
    FIND_ORDER_SITE_SPACE = 1
};
#define FIND_ORDER_MAX 16384u
#define FIND_ORDER_SCOPES 1024u
#define FIND_ORDER_RING 4096u
#define FIND_ORDER_IDS 32u
enum {
    FIND_ORDER_OFF = 0,
    FIND_ORDER_OBSERVE = 1,
    FIND_ORDER_SORT = 2
};

typedef uintptr_t (*find_assign_fn)(void *, void *, void *, void *);
/* Runtime ID -> portable key and its WORLD_KEY_* class. */
typedef uint64_t (*find_order_lookup_fn)(uint64_t, unsigned *);
typedef struct {
    uint64_t saved;
    uint64_t runtime;
    uintptr_t pointer;
    uint32_t index, klass;
} find_order_entry; /* saved: portable key, 0 none; runtime: Component::runtime_id fallback */
typedef struct {
    uint64_t tick, scope;
    uint32_t count, used;
} find_order_scope_t;
typedef struct {
    uint64_t tick, scope, ordinal, set, native, ids[FIND_ORDER_IDS];
    uint32_t raw, duplicates, unmapped, count, moved, shown;
    uint8_t mode, site;
    char name[64];
} find_order_row_t;
