/* UI compslot, part: the two wing keys (kept C in both builds): 'attack my target' and 'back to your places' for the
 * ships that follow the player's own. X4's handler posts an event to its player, which a script hears for slot 1
 * alone, and the script asks this PC's own target. Here the key waits for the Lua core's next frame, which sends the
 * order with the target as a signal of this player's to every PC (S.wing_key; native_gate_ui_replay.xml, cue WingKey).
 * Turn on: with the UI replay's events family (session default). Status: wing_keys= in the item_keys part of the
 * PILOT_INPUTS row. History: docs/native/history/pilot_stock.md */

#define UICS_WING_ATTACK 0x157
#define UICS_WING_RESUME 0x158
#define UICS_WING_HANDLER 0x71bac0u /* the player's action handler */
static volatile LONG uics_wing; /* the key that waits: 1 attack, 2 resume, 0 none */
static volatile LONG64 uics_wing_asked;

static int uics_wing_on(void) {
    return uics_armed && (uirep_families & UIREP_FAMILY_EVENTS) != 0;
}
/* 1: X4's handler must not run. pilot_stock's local dispatch, the UI thread. */
static int uics_wing_key(const void *handler, int id) {
    if ((id != UICS_WING_ATTACK && id != UICS_WING_RESUME) || !uics_wing_on() || !handler ||
        handler != (const void *)X4B(pnat_base, UICS_WING_HANDLER)) {
        return 0;
    }
    InterlockedExchange(&uics_wing, id == UICS_WING_ATTACK ? 1 : 2);
    InterlockedIncrement64(&uics_wing_asked);
    return 1;
}
static unsigned uics_wing_take(void) {
    return (unsigned)InterlockedExchange(&uics_wing, 0);
}
