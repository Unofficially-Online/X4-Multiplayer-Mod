/* UI guard, part: the guarded entries (the group names, the generated table), the guard's state, groups
 * and claims, the pin check. */

/* ---- Entries: the group names, the generated table ---- */

static const char *const uiguard_group_names[UIGUARD_GROUPS] = {
        "flight",   "orders", "fleet",        "trade",   "faction", "assets", "build", "conflict",
        "missions", "events", "conversation", "session", "cheat",   "editor", "mods",
        "reads"};
#include "presentation/ui/replay/ui_guard_table.h"
_Static_assert(UIGUARD_ENTRIES <= UIGUARD_MAX, "ui guard table larger than its arrays");

/* ---- State ---- */

/* The table (tests swap it) and the install: UI thread at the arming, the replay's pass and the stop.
 * uiguard_armed is ui_replay.h's: the replay's pass and restore read it before this file. */
static const uiguard_entry *uiguard_tab = uiguard_table;
static unsigned uiguard_count = UIGUARD_ENTRIES;
static int uiguard_installed, uiguard_restored = 1, uiguard_live, uiguard_pins_checked;
static unsigned uiguard_groups;
static const char *uiguard_stage = "off", *uiguard_why_text = "-", *uiguard_arm_why = "-";
static unsigned char *uiguard_region;
static size_t uiguard_region_size;
static void *uiguard_tramp[UIGUARD_MAX];
static unsigned char uiguard_patched[UIGUARD_MAX][5], uiguard_on[UIGUARD_MAX];
/* The wait before the session's first step (UIGUARD_WAIT_*): the groups refused in it (0: only counted), and per entry
 * the calls made and the calls refused in it. Written by the arming and the main thread, read on any thread. */
static int uiguard_wait;
static unsigned uiguard_wait_groups;
static unsigned char uiguard_wait_only[UIGUARD_MAX]; /* entries in for the wait alone */
static volatile LONG64 uiguard_wait_calls[UIGUARD_MAX], uiguard_wait_refused[UIGUARD_MAX];
static volatile LONG64 uiguard_wait_late; /* of the calls: those of the Lua's one frame on the MoveWorker, behind the load */
/* Counters: any thread, interlocked. */
static volatile LONG64 uiguard_refused_by[UIGUARD_MAX], uiguard_passed, uiguard_queries, uiguard_refused,
        uiguard_ring_lost;
/* One call's answer, and the refusals waiting for the probe's log: the guarded call's thread (the UI
 * thread). */
static volatile uint64_t uiguard_ret;
static const char uiguard_empty[1] = "";
static uiguard_refusal uiguard_ring[UIGUARD_RING];
/* Why a claim's handler refused this call: UI_GUARD_REFUSED args= of an entry without arguments of its own.
 * Set by the handler (presentation/ui/menus/ui_compslot.h), empty none. No ',' or ':': the row's
 * separators. */
static char uiguard_detail[UIGUARD_ARGS_TEXT];
static unsigned uiguard_ring_head, uiguard_ring_tail;

/* ---- Groups and claims ---- */

/* The entry's group is armed. X4's readers change nothing: only a claim installs them; what it leaves runs. */
static int uiguard_selected(const uiguard_entry *e) {
    return e->group != UIGUARD_G_READS && ((uiguard_groups >> e->group) & 1u);
}
/* Claims: replay families that capture in this hook (docs/LOCKSTEP-REGISTRY.txt section 3). Each entry holds
 * at most one family's handler. A claimed entry is installed whatever the groups say. In a local phase its
 * handler answers first (1: handled, its value returned); otherwise the guard's own rule applies. A family
 * claims at its arming, never an entry another family holds (claim_taken) or one an armed family hooks itself
 * (claim_covered). */
static unsigned char uiguard_claimed[UIGUARD_MAX];
static uiguard_claim_handler uiguard_claim_by[UIGUARD_MAX];
static const char *uiguard_claim_why = "-";
/* 1: entry index is fn's (now or already); 0 and uiguard_claim_why: refused. */
static int uiguard_claim(unsigned index, uiguard_claim_handler fn) {
    if (!fn || index >= uiguard_count || index >= UIGUARD_MAX) {
        uiguard_claim_why = "claim_index";
        return 0;
    }
    if (uiguard_claim_by[index] && uiguard_claim_by[index] != fn) {
        uiguard_claim_why = "claim_taken";
        return 0;
    }
    if (uirep_families & uiguard_tab[index].covered) {
        uiguard_claim_why = "claim_covered";
        return 0;
    }
    uiguard_claim_by[index] = fn;
    uiguard_claimed[index] = 1;
    return 1;
}
/* Every entry fn holds back to the guard (NULL: every claim). */
static void uiguard_unclaim(uiguard_claim_handler fn) {
    for (unsigned i = 0; i < UIGUARD_MAX; i++) {
        if (!fn || uiguard_claim_by[i] == fn) {
            uiguard_claim_by[i] = NULL;
            uiguard_claimed[i] = 0;
        }
    }
}
/* Installed: selected, and no armed replay family captures it below the entry; or claimed. */
static int uiguard_wanted(const uiguard_entry *e) {
    unsigned i = (unsigned)(e - uiguard_tab);
    return (uiguard_selected(e) && !(uirep_families & e->covered)) || (i < UIGUARD_MAX && uiguard_claimed[i]);
}

/* ---- Pins ---- */

/* Every entry's prefix bytes and the pin of its first bytes. Checked once and cached; a mismatch names
 * pin_failed_rva. */
static int uiguard_pins(void) {
    if (!uiguard_pins_checked) {
        int ok = 1;
        for (unsigned i = 0; ok && i < uiguard_count; i++) {
            const uiguard_entry *e = &uiguard_tab[i];
            if (!(ok = e->prefix >= 5 && e->prefix <= 16 &&
                       !memcmp(X4P(e->rva), UIGUARD_BYTES(e), e->prefix) &&
                       hash_ok(X4P(e->rva), e->pin, e->sha))) {
                pin_failed_rva = e->rva;
            }
        }
        uiguard_pins_checked = ok ? 1 : -1;
    }
    return uiguard_pins_checked == 1;
}
