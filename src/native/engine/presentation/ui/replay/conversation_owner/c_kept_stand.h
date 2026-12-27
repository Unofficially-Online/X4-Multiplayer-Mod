/* Conversation owner, part kept in C in both builds: Slot 1's GetUpEvent vtable hook
 * (U::Player vtable 0x2b329a8 slot 537 = 0x706cc0). Swapping the vtable slot rather than
 * patching 0x706cc0 leaves pfslot_pins' byte check intact while consulting cvo_blocks_stand(1)
 * so another player's active or suspended conversation does not block Slot 1 from standing up. */

/* ---- A conversation that only one PC has ---- */

/* With sector loading on, a person near one player speaks on that player's PC only. A key asked of each PC's own
 * conversation would stand the player up on one PC and keep it seated on the other. So the PC of the player who
 * presses decides, when it records the key, and every PC carries out what was recorded. */
static int cvo_talk_local_test = -1; /* tests: sector loading on (1) or off (0) */
static volatile LONG64 cvo_keys_kept, cvo_talks_passed, cvo_views_passed;
static int cvo_talk_local(void) {
    return cvo_talk_local_test >= 0 ? cvo_talk_local_test : x4perf_satt_mode() == 2u;
}
/* This PC's conversation, active or suspended, keeps `slot` where it is. Idle or unreadable manager never does;
 * another slot's owned conversation (including state 6 menus) does not keep `slot`. */
static int cvo_talk_keeps(unsigned slot) {
    int state = CVO_IDLE, current = 0;
    const int ok = cvo_state ? cvo_state(&state, &current) : uimis_conv_state(&state, &current);
    if (!ok || state == CVO_IDLE) {
        return 0;
    }
    return !(cvo_armed && slot && cvo_owner && cvo_owner != slot);
}
/* The presser's PC, before it records slot's key to get up or, on foot, the undock key (to its ship): 1 when its
 * conversation keeps the player there (the key is not recorded). Always 0 with sector loading off, where every PC asks
 * when it carries the key out. */
static int cvo_key_kept(unsigned slot, unsigned id) {
    const int on_foot = slot == 1 ? pfoot_walking() && !pfoot_seated_off_controls()
                                  : slot >= 2 && slot <= PILOT_SLOTS && pslots[slot].seated &&
                                            pslots[slot].walking;
    if ((id != PFOOT_GET_UP && !(id == 0xd3u && on_foot)) || !cvo_talk_local() || !cvo_talk_keeps(slot)) {
        return 0;
    }
    InterlockedIncrement64(&cvo_keys_kept);
    return 1;
}
/* Until cvo_talk_back the manager reads idle; the state it had, idle when nothing was laid aside. */
static LONG cvo_talk_lay(LONG volatile **at, volatile LONG64 *passed) {
    unsigned char *manager = uimis_manager(UIMIS_CONVERSATION_MANAGER);
    LONG state = CVO_IDLE;
    if (!manager || !read_local(manager + UIMIS_CONV_STATE, &state, 4) || state == CVO_IDLE) {
        return CVO_IDLE;
    }
    *at = (LONG volatile *)(void *)(manager + UIMIS_CONV_STATE);
    InterlockedIncrement64(passed);
    return InterlockedExchange(*at, CVO_IDLE);
}
/* X4's own key handler (0x71bac0: GET_UP, and UNDOCK on foot in 0x71b190) asks this PC's manager too, for player 1,
 * and sends no event while anybody talks. Around that one call the manager reads idle when the conversation is another
 * player's (the same on every PC), and always with sector loading on, where the presser's PC has decided; the state it
 * had comes back unless the call itself changed it. Player 1's own conversation, or nobody's, still keeps them. */
static LONG cvo_talk_aside(LONG volatile **at) {
    *at = NULL;
    return !cvo_talk_local() && cvo_talk_keeps(1u) ? CVO_IDLE : cvo_talk_lay(at, &cvo_talks_passed);
}
/* X4's view keys (cockpit, outside, target, free camera) do nothing either while anybody talks. They change this PC's
 * own picture only: around the call of this PC's player `slot` another player's conversation reads idle; its own, or
 * nobody's, keeps the view as X4 does. */
static LONG cvo_talk_aside_view(unsigned slot, LONG volatile **at) {
    *at = NULL;
    return cvo_talk_keeps(slot) ? CVO_IDLE : cvo_talk_lay(at, &cvo_views_passed);
}
static void cvo_talk_back(LONG volatile *at, LONG state) {
    if (at) {
        InterlockedCompareExchange(at, state, CVO_IDLE);
    }
}

/* ---- Player 1's get-up event ---- */

static cvo_get_up_fn cvo_stand_original;
static cvo_may_stand_fn cvo_stand_may_fn; /* optional test override */
static cvo_stand_up_fn cvo_stand_up_fn_ptr; /* optional test override */
static int cvo_stand_installed;

static void **cvo_stand_slot(const unsigned char *at) {
    return (void **)(X4B(at, CVO_PLAYER_VTABLE) + 8u * CVO_GET_UP_SLOT);
}

static void cvo_get_up_event(void *self, void *source) {
    if (!cvo_armed) {
        if (cvo_stand_original) {
            cvo_stand_original(self, source);
        }
        return;
    }
    if (source != self) {
        return;
    }
    const cvo_may_stand_fn may_stand =
            cvo_stand_may_fn ? cvo_stand_may_fn : (cvo_may_stand_fn)X4P(CVO_MAY_STAND_FN);
    const cvo_stand_up_fn stand_up =
            cvo_stand_up_fn_ptr ? cvo_stand_up_fn_ptr : (cvo_stand_up_fn)X4P(CVO_STAND_UP_FN);
    if (may_stand(self) && !cvo_blocks_stand(1u)) {
        stand_up(self, 1u, 0u);
    }
}

static int cvo_stand_install_at(unsigned char *at) {
    if (cvo_stand_installed) {
        return 1;
    }
    void **slot = cvo_stand_slot(at);
    void *expected = (void *)X4B(at, CVO_GET_UP_FN);
    void *current = NULL;
    if (!read_local(slot, &current, 8) || current != expected) {
        return 0;
    }
    cvo_stand_original = (cvo_get_up_fn)expected;
    if (!cvo_slot_swap(slot, expected, (void *)cvo_get_up_event)) {
        cvo_stand_original = NULL;
        return 0;
    }
    cvo_stand_installed = 1;
    return 1;
}

static void cvo_stand_restore_at(unsigned char *at) {
    if (!cvo_stand_installed) {
        return;
    }
    if (cvo_slot_swap(cvo_stand_slot(at), (void *)cvo_get_up_event, (void *)cvo_stand_original)) {
        cvo_stand_installed = 0;
    }
}

static int cvo_stand_intact_at(const unsigned char *at) {
    return !cvo_stand_installed || *cvo_stand_slot(at) == (void *)cvo_get_up_event;
}
