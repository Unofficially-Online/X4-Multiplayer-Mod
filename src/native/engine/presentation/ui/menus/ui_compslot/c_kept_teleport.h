/* UI compslot, part: X4's two teleport keys (kept C in both builds). X4 alone: the key on the target it offers (0x16c),
 * or on what the open map has selected (0x16d), takes the player there from the helm or on foot, with a fade, once
 * the teleport is researched and the target is in range; else the 'not possible' sound. The fade would run on this
 * PC only. Here X4 is asked as its own handler asks; its yes goes the way of the map menu's Teleport: the Lua core's
 * next frame stands up, asks again and sends the event every PC carries out (S.talk_click, K.map_teleport). When X4
 * says no its handler runs: it teleports nobody and makes its sound on this PC.
 * Turn on: with the claimed TeleportPlayerTo (session default). Status: teleport_keys= in the item_keys part of the
 * PILOT_INPUTS row. History: docs/native/history/ui_compslot.md */

#define UICS_GO_KEY 0x16c
#define UICS_GO_MAP_KEY 0x16d        /* the open map's: its script asks and calls TeleportPlayerTo */
#define UICS_GO_HANDLER 0x3574c0u    /* registered for the key while X4 offers the teleport */
#define UICS_GO_MAY 0x3664e0u        /* (action, target) -> it can be done now; it reads the target alone */

typedef unsigned char (*uics_go_may_fn)(void *action, void *target);
static uics_go_may_fn uics_go_may_test;
static uint64_t uics_go; /* where to, kept for the Lua core's frame: the UI thread */
static volatile LONG64 uics_go_asked, uics_go_refused;

static int uics_go_on(void) {
    return uics_armed && uics_teleport_index < UIGUARD_MAX;
}
static void uics_go_ask(uint64_t place) {
    uics_go = place;
    InterlockedIncrement64(&uics_go_asked);
}
static uint64_t uics_go_take(void) {
    const uint64_t place = uics_go;
    uics_go = 0;
    return place;
}
/* presentation/ui/replay/conversation_owner/c_kept_stand.h: this player's own talk, not another player's */
static int cvo_talk_keeps(unsigned slot);
/* 1: X4's handler must not run. pilot_stock's local dispatch, the UI thread. In a talk of this player's X4's handler
 * does nothing by itself, not even its sound. */
static int uics_go_key(const void *handler, int id) {
    void *target = NULL;
    uint64_t place = 0;
    if (id != UICS_GO_KEY || !uics_go_on() || !handler ||
        handler != (const void *)X4B(pnat_base, UICS_GO_HANDLER) || cvo_talk_keeps(pstk_capture_slot)) {
        return 0;
    }
    const uics_go_may_fn may =
            uics_go_may_test ? uics_go_may_test : (uics_go_may_fn)(void *)X4B(pnat_base, UICS_GO_MAY);
    if (!read_local(X4B(pnat_base, UICS_COMM_TARGET), &target, 8) || !target || !may(NULL, target)) {
        InterlockedIncrement64(&uics_go_refused);
        return 0;
    }
    if (!x4_component_read_runtime_id_at(target, &place, 8) || !place) {
        InterlockedIncrement64(&uics_go_refused); /* X4 would fade on this PC alone: nothing */
        return 1;
    }
    uics_go_ask(place);
    return 1;
}
