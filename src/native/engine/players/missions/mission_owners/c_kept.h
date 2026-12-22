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
static void mpp_guidance_hud_refresh(void) {
    if (stats.active) {
        (void)hudev_mission();
    }
}

#include "x4/mission_owners/commands.h"
