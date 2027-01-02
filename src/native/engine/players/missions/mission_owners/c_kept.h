/* Mission owners, kept C part (C in both builds: offers.h includes it at its place, the Rust build's
 * rust.h too): the player faction's cell lookup that tests replace. It stays C because the shell generator
 * cannot spell a state entry whose function pointer answers a pointer to a volatile (RESHAPE CORE-REQUESTS:
 * mission_owners). The Rust module calls mpp_faction_cell() through an import. */

static void *volatile *uitrade_player_faction(void); /* presentation/ui/menus/ui_trade.h, behind this file */
static void *volatile *mpp_faction_cell_native(void) {
    return pnat_base ? uitrade_player_faction() : NULL;
}
static void *volatile *(*mpp_faction_cell)(void) = mpp_faction_cell_native; /* tests replace it */

static int hudev_mission(void); /* presentation/ui/hud_events.h, behind this file */
/* presentation/ui/hud_events/c_kept_news.h: another player's new objective is not announced here */
static int hudev_news_install(void);
static void hudev_news_restore(void);
static int hudev_news_status(char *out, size_t cap); /* amw_status' part and its own */
static void mpp_guidance_hud_refresh(void) {
    if (stats.active) {
        (void)hudev_mission();
    }
}

/* X4 tells the course's cue that its mission lost the active place: the Guidance script then ends the course. */
static void (*mpp_course_raise_test)(const unsigned char *cue);
static void mpp_course_raise(const unsigned char *cue) {
    static const uint64_t none[2]; /* a script value of no kind: the event's parameter */
    if (mpp_course_raise_test) {
        mpp_course_raise_test(cue);
        return;
    }
    if (cue && pnat_base) {
        ((void (*)(const unsigned char *, uint32_t, const void *))X4P(X4_RVA_CUE_RAISE_CUE_EVENT))(
                cue, X4_MD_EVENT_MISSION_DEACTIVATED, none);
    }
}

#include "x4/mission_owners/commands.h"
