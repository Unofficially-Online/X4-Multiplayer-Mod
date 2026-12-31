/* UI lazy, part: the lazy updates' table and the state every part shares. */

/* ---- X4 code: the lazy updates ---- */

#include "presentation/ui/replay/ui_lazy/c_shared.h"

/* ---- State ---- */

/* Counters of the decision: the UI thread, plain; ul_other and ul_failures interlocked. */
static uint64_t ul_map_blocked, ul_map_passed;
static uint64_t ul_window_from, ul_window_to; /* every call of these ticks is a row; 0/0: UI queries only */
/* The install: the UI thread at the arming, the main thread at the stop. */
static int ul_mode, ul_installed, ul_restored;
static unsigned ul_done;
static unsigned char *ul_page; /* per target: trampoline at +0, entry stub at +0x20 */
#include "presentation/ui/replay/ui_lazy/c_shared_ring.h"
static volatile LONG64 ul_failures, ul_other[UL_TARGETS];
static uint64_t ul_early; /* looks held before the first step */
static uint64_t ul_lua[UL_TARGETS], ul_sim[UL_TARGETS], ul_blocked, ul_unmapped, ul_keyed[UL_TARGETS],
        ul_unkeyed;
static uint64_t ul_replayed;   /* forced updates of replayed calls: run, not blocked */
static uint32_t ul_replayed_depth; /* nesting depth inside an admitted replayed lazy step (UI thread) */
static uint64_t *(*ul_tls_word_fn)(void); /* tests substitute */
static uintptr_t ul_lua_base, ul_lua_end; /* lua51_64.dll in memory */
static const char *ul_stage = "idle";
static int (*ul_from_lua_fn)(uint32_t *chain, int *display); /* tests substitute */
