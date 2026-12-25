#include "diagnostics/mem_count/session.h"
/* Move RNG, part: the module's types and constants; it defines no variable and no function.
 * Included first by move_rng.h. */

/* ---- The keyed Move ---- */

#define MRNG_ROWS 65536u
typedef struct {
    uint64_t tick, id, parent;
    uint32_t draws, site;
} mrng_row_t;
#define MRNG_SLOT 0x1510u /* vfunc 674: Move */
#define MRNG_DOMAIN 0x58344c4d4f564552ULL /* "X4LMOVER" */
#define MRNG_HEAD 0x40u
#define MRNG_SITES 2u
typedef void (*mrng_fn)(void *);
typedef struct {
    unsigned vtable, target;
    const char *sha, *name;
} mrng_site_t;
/* A third kind without an entry of its own: a Player's Move (players/player_timer.h holds that entry and
 * calls mrng_player). A player's body picks its animations as an NPC's does. */
#define MRNG_KINDS 3u
#define MRNG_PLAYER 2u
#define BCLK_RUNTIME_TAG 0x5254000000000000ULL /* "RT": a body keyed by its runtime ID (no portable ID yet) */
#define BCLK_RUNTIME_MASK 0x0000ffffffffffffULL

/* ---- The body clock ---- */

#define BCLK_VTABLE X4_RVA_CHARACTER_BASE_CLASS_VTABLE
#define BCLK_ROWS 262144u
typedef struct {
    uint64_t tick, id, value;
    uint32_t motion, which;
} bclk_row_t;
#define BCLK_ENTRIES 4096u
typedef struct {
    uint64_t id, over_tick;
    uint32_t motion, used;
    double start, whole;
    uint32_t observed, carried;
    double seen;
} bclk_entry_t; /* over_tick: 0 running; carried: a join brought it, no ask has taken it yet */
#define BCLK_CHARS 4096u
#define BCLK_AMBIGUOUS UINT64_MAX
typedef struct {
    uint32_t character, used;
    uint64_t npc;
} bclk_char_t;
#define BCLK_PENDING 64u
#define BCLK_PENDING_TICKS 30u
typedef struct {
    uint32_t character, motion, used;
    uint64_t tick;
    double start, whole;
} bclk_pending_t;
