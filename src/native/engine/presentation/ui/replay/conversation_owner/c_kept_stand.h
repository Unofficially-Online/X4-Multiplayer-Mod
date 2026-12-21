/* Conversation owner, part kept in C in both builds: Slot 1's GetUpEvent vtable hook
 * (U::Player vtable 0x2b329a8 slot 537 = 0x706cc0). Swapping the vtable slot rather than
 * patching 0x706cc0 leaves pfslot_pins' byte check intact while consulting cvo_blocks_stand(1)
 * so another player's active or suspended conversation does not block Slot 1 from standing up. */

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
