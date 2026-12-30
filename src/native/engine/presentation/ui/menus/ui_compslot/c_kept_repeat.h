/* UI compslot, part: the keys that put out the last item again (kept C in both builds): the last of any kind, of the
 * satellite kind, of the mine kind. X4 keeps a player's last items in its player entity. The entities of players 2 to
 * N are the gate's own and in no save, so a PC that joined later does not know another player's last items. So only the
 * presser's PC is asked: the item goes out by name as the ship menu's launch does (ui_replay, the flight family), and
 * every PC launches that one. When none is aboard X4's handler makes its 'not possible' sound on this PC.
 * Status: repeat_keys= in the item_keys part of the PILOT_INPUTS row. History: docs/native/history/pilot_stock.md */

#define UICS_REPEAT_HANDLER 0x71bac0u /* the player's action handler */
#define UICS_REPEAT_WORDS 0x8a708u /* player: the three macros, in the keys' order */
#define UICS_REPEAT_NOTICE 0x1257950u /* (manager, action, state, 0x4d, data): the key's short text */
#define UICS_REPEAT_ACTION 0x15eu /* the action X4 gives it for all three keys */
#define UICS_REPEAT_MANAGER 0x6cf1890u
#define UICS_REPEAT_DATA 0x31c0f60u

/* An item's kind as X4 numbers them, its launch, the state its text shows. */
static const struct {
    unsigned kind, hook, state;
} uics_repeat_kinds[] = {{4, UIREP_H_LAUNCH_SATELLITE, 0x1c},
                         {8, UIREP_H_LAUNCH_NAVBEACON, 0x18},
                         {16, UIREP_H_LAUNCH_PROBE, 0x1b},
                         {2, UIREP_H_LAUNCH_MINE, 0x17},
                         {1, UIREP_H_LAUNCH_LASERTOWER, 0x16}};
static uint64_t (*uics_repeat_test)(unsigned hook, uint64_t *args); /* a test's own launch */
static volatile LONG64 uics_repeat_sent, uics_repeat_none;

static void uics_repeat_send(unsigned i, uint64_t ship, const char *name) {
    uint64_t args[UIREP_ARGS] = {ship, (uint64_t)(uintptr_t)name};
    InterlockedIncrement64(&uics_repeat_sent);
    if (uics_repeat_test) {
        uics_repeat_test(uics_repeat_kinds[i].hook, args);
        return;
    }
    uirep_call(uics_repeat_kinds[i].hook, args);
    void *manager = NULL;
    if (read_local(X4B(pnat_base, UICS_REPEAT_MANAGER), &manager, 8) && manager) {
        ((void (*)(void *, unsigned, unsigned, unsigned, void *))(void *)X4B(pnat_base, UICS_REPEAT_NOTICE))(
                manager, UICS_REPEAT_ACTION, uics_repeat_kinds[i].state, 0x4d,
                X4B(pnat_base, UICS_REPEAT_DATA));
    }
}
/* 1: done here, X4's handler must not run. pilot_stock's local dispatch, the UI thread. */
static int uics_repeat_key(const void *handler, int id) {
    if (!pstk_repeat_key(PSTK_ACTION, id) || !(uirep_families & UIREP_FAMILY_FLIGHT) || !handler ||
        handler != (const void *)X4B(pnat_base, UICS_REPEAT_HANDLER)) {
        return 0;
    }
    /* A local key runs in pres_enter: the universe still points at player 1. Its presented ship is
     * the presser's, but the three last-item words are not in the presentation bank. */
    const unsigned slot = pstk_capture_slot;
    unsigned char *player = pnat_player(), *macro = NULL, *saved = NULL;
    unsigned char *const owner = slot >= 2 ? pslot_own_player(slot) : player;
    void *ship = NULL;
    uint64_t ship_id = 0;
    if (!player || (!uics_repeat_test && !uirep_capture_now())) {
        return 1; /* never a launch on this PC alone */
    }
    const unsigned offset = UICS_REPEAT_WORDS + 8u * (unsigned)(id - PSTK_REPEAT_FIRST);
    if (owner) {
        memcpy(&macro, owner + offset, 8);
    }
    if (macro) {
        pkey_fn.occupied(NULL, &ship);
        if (slot >= 2 && ship != pslots[slot].ship) {
            ship = NULL; /* the local presentation could not enter: never launch from player 1 */
        }
    }
    if (ship && pkey_stock_of(ship, macro) && x4_component_read_runtime_id_at(ship, &ship_id, 8) && ship_id) {
        const unsigned kind = pkey_fn.kind(macro);
        for (unsigned i = 0; i < sizeof(uics_repeat_kinds) / sizeof(*uics_repeat_kinds); i++) {
            if (uics_repeat_kinds[i].kind == kind) {
                uics_repeat_send(i, ship_id, pkey_name(macro));
                return 1;
            }
        }
    }
    /* The sound handler sees player 1. Preserve that player's own word even when the presser has none. */
    unsigned char *const word = player + offset;
    memcpy(&saved, word, 8);
    memset(word, 0, 8);
    ((void (*)(int))(uintptr_t)handler)(id);
    memcpy(word, &saved, 8);
    InterlockedIncrement64(&uics_repeat_none);
    return 1;
}
