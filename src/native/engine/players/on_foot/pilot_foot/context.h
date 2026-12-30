/* Pilot foot, part: the FIRST_PERSON context edge. */

/* ---- The FIRST_PERSON context edge ---- */

/* X4's input object. */
static unsigned char *pfoot_input(void) {
    unsigned char *input = NULL;
    return pnat_base && read_local(X4B(pnat_base, 0x6cf1560u), &input, 8) ? input : NULL;
}
static int pstk_record_event(unsigned kind, unsigned id, uint32_t value); /* players/input/pilot_stock.h */
static int pnat_is_live(void);
/* This client's own edge, from the callback vector: the input side only; slot 1's client records it. */
static void pfoot_context(int context, unsigned char active) {
    if (context != (int)PFOOT_CONTEXT) {
        return; /* d7d6c0 handles FIRST_PERSON only */
    }
    if (!pfoot_armed || !pnat_is_live()) {
        pfoot_context_original(context, active);
        return;
    }
    unsigned char *input = pfoot_input();
    if (!input) {
        pfoot_fail_async("foot_input");
        return;
    }
    /* X4 calls every entry of the vector (two or more, pfoot_install): the first call of an edge acts. */
    if (pfoot_local_fp == (active ? 1 : 0)) {
        return;
    }
    input[PFOOT_INPUT_FLAG] = active ? 1 : 0;
    pfoot_local_fp = active ? 1 : 0;
    InterlockedIncrement64(&pfoot_edges_local);
    if (pstk_capturing && pstk_capture_slot == 1 && pstk_record_event(3u, PFOOT_CONTEXT, active ? 1u : 0u)) {
        InterlockedIncrement64(&pfoot_edges_recorded);
    }
}
/* Slot 1's edge on every client at the apply tick: X4's callback, this client's +0x9063 kept. */
static void pfoot_context_replay(unsigned char active, uint64_t tick) {
    unsigned char *input = pfoot_input(), keep = input ? input[PFOOT_INPUT_FLAG] : 0;
    pfoot_context_original((int)PFOOT_CONTEXT, active);
    if (input) {
        input[PFOOT_INPUT_FLAG] = keep;
    }
    pfoot_on = active != 0;
    pfoot_transition_tick = tick;
    InterlockedIncrement64(&pfoot_edges_replayed);
}
/* Every replayed event of slot 1 passes here after it ran (pstk_frame). */
static void pfoot_note_replay(unsigned kind, unsigned id, uint64_t tick) {
    if (!pfoot_armed) {
        return;
    }
    if (kind == 0u && id == PFOOT_GET_UP) {
        InterlockedIncrement64(&pfoot_getups_replayed);
        if (pfoot_state == PFOOT_SEATED || pfoot_seated_off_controls()) {
            if (pfoot_state == PFOOT_POST) {
                InterlockedIncrement64(&pfoot_post_leaves);
            }
            pfoot_state = PFOOT_LEAVING;
            pfoot_leave_tick = tick;
            pfoot_transition_tick = tick;
        } else if (pfoot_in_chair()) { /* it stays walking: X4 stands it up a moment later */
            InterlockedIncrement64(&pfoot_chair_leaves);
            pfoot_transition_tick = tick;
        }
    }
    if (kind == 2u && pfoot_id(kind, (int)id) == PFOOT_SPLIT_ID) {
        InterlockedIncrement64(&pfoot_split_replayed);
    }
}
