/* Player settings, part: the canonical player's fields a slot owns, the four getters by faction
 * ID, the patched entries' first bytes and the pins; the state. */

/* ---- The fields, the getters, the entries, the pins ---- */

#include "presentation/ui/menus/player_settings/c_shared.h"

/* ---- State ---- */

/* X4's functions: set at arming on the UI thread. */
static pss_fns pss_fn;
/* Each slot's faction and table: the pass writes them on the frame thread, the readers read them on any
 * thread. */
static pss_slot_t pss_slots[PILOT_SLOTS + 1];
/* Arming, the hooks and the stage: the UI thread at arming, the frame thread in the pass. pss_own_id is this
 * client's slot faction's ID for the getters' "player", written by the Lua surface. */
static int pss_armed, pss_installed, pss_pins_checked, pss_restored = 1;
static unsigned pss_done; /* bit per hook: patched */
static unsigned char *pss_page, pss_patched[PSS_HOOKS][5];
static const char *pss_stage = "off", *pss_why = "-", *pss_arm_why = "-", *pss_refused_region = "-";
static char pss_own_id[PSS_ID_MAX + 1];
/* The swap of the canonical player's fields (UI thread only; a stack: the view inside the presentation). */
static volatile unsigned pss_swap_slot;
static unsigned pss_swap_depth, pss_present_on;
static unsigned char pss_swap_kind[PSS_DEPTH], pss_swap_covered[PSS_DEPTH];
static unsigned char *pss_swap_player;
static __attribute__((aligned(16))) unsigned char pss_saved[PSS_BLOCK];
static void *pss_saved_cover, *pss_cover_faction;
static int pss_cover_on;
/* Counters of the status row: interlocked. */
static volatile LONG64 pss_swaps[4], pss_refused, pss_reads_slot[3], pss_reads_player[3], pss_reads_stock[3],
        pss_rewrites, pss_exchanged, pss_fills, pss_fill_wares, pss_swap_refused;
/* The swap section's presentation hook, which arming installs. */
static void pss_present_hook(int enter);
