/* The native listener also runs for player one on guest clients. Filter its sound there.
 * A seated guest needs its own listener only if X4 did not already notify that pilot. */
static int laud_alert_keep(unsigned char *player) {
    unsigned slot = 0;
    if (player && player == pslot_p1) {
        slot = 1;
    } else if (player) {
        for (unsigned i = 2; i <= PILOT_SLOTS; i++) {
            if (player == pslots[i].player) {
                slot = i;
                break;
            }
        }
    }
    if (!slot) {
        InterlockedIncrement64(&laud_alert_other);
    } else if (laud_on && stats.active && slot != stats.slot) {
        InterlockedIncrement64(&laud_alert_dropped);
        return 0;
    } else {
        InterlockedIncrement64(&laud_alert_own);
    }
    return 1;
}

static int laud_alert_enabled(void) {
    return laud_alert_on && laud_on && stats.active && stats.slot >= 2 && stats.slot <= PILOT_SLOTS;
}

static int uitrade_ship_given(unsigned slot, const unsigned char *ship); /* included later: ui_trade/factions.h */
static void laud_attack_alert(unsigned char *ship, double now) {
    const unsigned k = stats.slot;
    if (k < 2 || k > PILOT_SLOTS || !ship) {
        return;
    }
    pslot_slot *const s = &pslots[k];
    if (!s->seated || !s->player || s->ship != ship || uitrade_ship_given(k, ship)) {
        return;
    }
    if (laud_already_piloted(ship, s->player)) {
        InterlockedIncrement64(&laud_alert_x4);
        return;
    }
    laud_call_alert(k, s->player, now);
}
#include "x4/ui/audio_alert_calls.h"
