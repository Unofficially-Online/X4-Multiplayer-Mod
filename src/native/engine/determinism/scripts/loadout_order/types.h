#include "diagnostics/mem_count/session.h"
/* Loadout order, part: the limits, modes and site kinds, the call and rest-loop tables, the function and
 * row types (included first by loadout_order.h, and by rust.h when the module is Rust). */

/* ---- Limits and X4 facts ---- */

#define LL_CALLS 6u /* the call sites that go through our stubs */
#define LL_DETOURS 2u /* the rest loops replaced */
#define LL_STOP_REASON 172u /* 170 UI lazy, 171 supply wants */
#define LL_RING 8192u /* rows kept */
#define LL_SHOWN 4u /* macros in a row */
#define LL_NODES 64u /* nodes of a map we can put in order */
#define LL_NAME 96u /* bytes of a macro ID */
#define LL_ROW_NAME 40u /* bytes of a macro ID in a row */
#define LL_STUB 0x20u /* bytes per call stub on our page */
#define LL_DETOUR_BASE 0x100u /* where the rest-loop stubs start on our page */
#define LL_DETOUR_STUB 0x40u /* bytes per rest-loop stub */
#define LL_GL_SITE 0x505fb0u /* U::Defensible::GenerateLoadout (0x505fb0 in 9.00, 0x5060d0 in 634655) */
#define LL_GL_BACK 0x505fb7u /* after the 7 displaced prologue bytes */
#define LL_GL_STUB_BASE 0x180u /* where GenerateLoadout's entry stub sits on our page */
#define LL_GL_STUB_SIZE 0x60u /* bytes of GenerateLoadout's entry stub */
#define LL_GL_BIT (LL_CALLS + LL_DETOURS) /* ll_done bit for GenerateLoadout's entry hook */
#define LL_PIN_MAX 0x100u /* bytes of a rest loop at most */
enum {
    LL_OFF = 0,
    LL_OBSERVE = 1,
    LL_CANONICAL = 2
};
enum {
    LL_WARES = 0,
    LL_AMMO = 1,
    LL_DEPLOYABLE = 2,
    LL_UNIT = 3,
    LL_EXISTING = 4,
    LL_PICK = 5
};
enum {
    LL_KIND_OUT = 0,
    LL_KIND_REMAINDER = 1
};
/* LL_OWN_PLATFORM (gate_loadout_order.h on Linux) defines ll_calls and ll_detours with the same fields, its
 * macro name, stock and ware list readers and everything from the stubs to the per-tick check; the rest is
 * shared. */
#ifndef LL_OWN_PLATFORM
static const struct {
    uint32_t site, target;
    const char *sha, *name;
} ll_calls[LL_CALLS] = {
        {0x429c64u, 0x316f60u, "824dd2eea992444cbb1b8aa05564f34627e1359548b24cecc4571562e3de02a0", "wares"},
        {0x42a40eu, 0x505730u, "1cb70eae526272a4dda0045d976ac6393637d930682ef3e7657788788e3e2899", "ammo"},
        {0x42a6eeu, 0x5046b0u, "4c25ab4e0059b68fefd46ad2afd30dd28e00199074372c9ea197cc1774b6457f",
         "deployable"},
        {0x42a9a8u, 0x503c40u, "9c874524f1b4e146145bf9c38bcd7c252acfca4b73c7435c6ddd4692712d2142", "unit"},
        {0x505ef8u, 0x504970u, "f663ae604c41fb681bf47edc162293ce39bf852cc645b3e6ec59a8925313bd17",
         "existing"},
        {0x504e20u, 0x5012f0u, "a1f0319aea4b671dd0482eb0109725d6daaa3c15a8bddff39c152df63bbe8d93", "pick"},
};
static const struct {
    uint32_t site, exit;
    const char *sha;
    unsigned char orig[5];
    const char *name;
} ll_detours[LL_DETOURS] = {
        {0x503349u,
         0x5033e4u,
         "f9b809017723f6d34fe3e7ac4cab2fb0a101bbda159fdc3f0e06dee636b1891c",
         {0x49, 0x8b, 0x4a, 0x28, 0x48},
         "remainder"},
        {0x5043ceu,
         0x504464u,
         "11be163bb0f4d421389849cea464493ac0044704854d5de8cecf0c37be875de0",
         {0x4c, 0x8b, 0x5d, 0x57, 0x49},
         "remainder2"},
};
#endif

typedef uint64_t (*ll_fn)(void *, void *, void *, void *, void *, void *, void *, void *);
/* One row of the window: written by the evaluating thread, published by `ready` = its index. */
typedef struct {
    volatile LONG64 ready;
    uint64_t tick, key, ptr[LL_SHOWN];
    int32_t amount[LL_SHOWN], stock[LL_SHOWN];
    uint32_t count, todo, rem;
    char name[LL_SHOWN][LL_ROW_NAME];
    uint8_t site, klass, kind, moved;
} ll_row_t;
