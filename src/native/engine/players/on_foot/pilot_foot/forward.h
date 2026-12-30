/* Pilot foot, part: what it declares of other modules, defined later (players/input/pilot_native.h,
 * presentation/ui/replay/pilot_foot_guard.h, presentation/ui/menus/ui_compslot.h,
 * players/on_foot/pilot_foot_slots.h). Both builds include it (the Rust one through rust.h): the modules
 * between this one and those owners use these declarations too. */

static int pstk_arm_refuse(const char *why);
static char pstk_arm_why[48];
static unsigned pin_failed_rva;
static void pnat_async_fail(const char *why);
static int pfoot_claim(void);
static int uics_hooks_wanted(void); /* presentation/ui/menus/ui_compslot.h: armed */
static int pfslot_armed; /* players/on_foot/pilot_foot_slots.h (pilot_stock reads it) */
static int pfslot_canon_seated(void); /* the same: X4's own player holds a control position */

/* Conversation owner runs after the input modules in the gate unit. */
static int cvo_own_choices(unsigned slot);
static int cvo_own_speaking(unsigned slot);
static int cvo_other_speaking(unsigned slot);
static int cvo_blocks_stand(unsigned slot);

#include "players/on_foot/pilot_foot/stale_rows.h"

static unsigned char pfoot_request_byte(void) {
    const volatile unsigned char *const requested = X4B(pnat_base, X4_RVA_WALKING_BANK_CONTEXTS_REQUESTED);
    return *requested;
}
