/* Mission owners, part: the session's end, a slot's offers, the mission's faction. */

/* ---- The session's end, and a slot's offers ---- */

static int amw_install(void);
static void amw_restore(void);
static int amw_status(char *out, size_t cap); /* players/missions/mission_waypoint.h */
static void hudev_news_restore(void); /* presentation/ui/hud_events/c_kept_news.h */
static int ofd_install(void);
static void ofd_restore(void);
static int ofd_status(char *out, size_t cap); /* players/missions/offer_discovery.h */
/* The session's end (uirep_restore): X4's calls go back; the table stays for the last status row. */
static void mpp_restore_hook(void) {
    if (!mpp_armed) {
        return;
    }
    mpp_sched_uninstall();
    amw_restore();
    hudev_news_restore();
    ofd_restore();
    mpp_hook_restored = mpp_hook_uninstall();
    mpp_generating = 0;
    mpp_depth = 0;
    mpp_depth1 = 0;
    mpp_gen1_depth = 0;
}
/* gate.mpp_generate(k): slot k's generic offers are generated until gate.mpp_generate(0); only inside slot
 * k's call scope. */
static int mpp_generate(unsigned k) {
    if (!k) {
        mpp_generating = 0;
        return 1;
    }
    if (!mpp_armed || k < 2 || k > PILOT_SLOTS || pstk_scope_slot != k) {
        return 0;
    }
    mpp_generating = k;
    InterlockedIncrement64(&mpp_generations);
    return 1;
}

/* ---- The mission's faction ---- */

/* A mission scope of slot k runs with g_PlayerFaction = slot k's faction, the owner of its ship. */
static void *uitrade_slot_faction(unsigned slot);
static void *mpp_faction_of_native(unsigned k) {
    return uitrade_slot_faction(k);
}
static void *(*mpp_faction_of)(unsigned) = mpp_faction_of_native; /* tests replace them */
#include "players/missions/mission_owners/c_kept.h" /* the faction cell: C in both builds */
/* The open faction scope: the frame thread. */
static void *mpp_faction_saved, *mpp_faction_put;
static unsigned mpp_faction_open;
static volatile LONG64 mpp_faction_swaps, mpp_faction_same, mpp_faction_changed;
/* A mission scope of slot k opens: the player faction becomes slot k's. 1 when this call opened it;
 * 0 when there is nothing to do, or a mission scope further out holds it already. */
static int mpp_faction_enter(unsigned k) {
    void *volatile *cell = mpp_faction_cell();
    if (mpp_faction_open || !cell) {
        return 0;
    }
    void *faction = mpp_faction_of(k), *now = *cell;
    if (!faction || !now) {
        return 0;
    }
    if (faction == now) {
        InterlockedIncrement64(&mpp_faction_same);
        return 0;
    }
    mpp_faction_saved = now;
    mpp_faction_put = faction;
    *cell = faction;
    mpp_faction_open = k;
    InterlockedIncrement64(&mpp_faction_swaps);
    return 1;
}
/* ...and closes: X4's own player faction again (a change inside the scope is counted and not kept). */
static void mpp_faction_leave(unsigned k) {
    void *volatile *cell = mpp_faction_cell();
    if (!k || mpp_faction_open != k || !cell) {
        return;
    }
    if (*cell != mpp_faction_put) {
        InterlockedIncrement64(&mpp_faction_changed);
    }
    *cell = mpp_faction_saved;
    mpp_faction_open = 0;
    mpp_faction_saved = mpp_faction_put = NULL;
}
/* Resolve a constant-folded faction.player literal pointer inside a split-company slot 2..N mission scope. */
static uintptr_t mpp_faction_literal(uintptr_t value) {
    if (value && mpp_faction_open >= 2 && mpp_faction_saved && mpp_faction_put &&
        value == (uintptr_t)mpp_faction_saved && GetCurrentThreadId() == ui_thread) {
        return (uintptr_t)mpp_faction_put;
    }
    return value;
}
