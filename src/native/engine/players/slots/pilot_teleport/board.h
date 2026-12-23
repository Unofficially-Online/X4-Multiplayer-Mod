/* Pilot teleport, part: a suited slot's event at a ship is noted, and the death module's pass boards it the
 * next tick: the suit off, seated without a take in the ship it left, on foot where X4 puts its player. */

/* ---- The board ---- */

/* The board's way: armed and live, and the pieces it needs. */
static int ptele_board_on(void) {
    return ptele_armed && ptele_installed && !ptele_failed && pfslot_armed && pfbody_armed &&
           ptele_room_handler;
}
/* A suited slot's event (the board): noted for the pass; NULL noted, else why it was held. */
static const char *ptele_board_note(unsigned k, unsigned char *room, void *place, unsigned char control,
                                    unsigned char posted, unsigned char bare) {
    ptele_slot *t = &ptele_slots[k];
    unsigned char life = 1, in = 0;
    uint64_t id = 0;
    if (!pslots[k].seated || pilot_slots[k - 1].dead || pdeath_slots[k - 1].lost) {
        return "suit";
    }
    if (control) {
        return "control";
    }
    if (bare || !place) {
        return "no_place";
    }
    if (!read_local(room + 8, &id, 8) || !id || !read_local(room + PFBODY_LIFECYCLE, &life, 1) || life ||
        !read_local(room + PFBODY_PLACED, &in, 1) || !in) {
        return "room";
    }
    if (uics_under(room, pslots[k].ship)) {
        return "suit";
    }
    t->board = 1;
    t->board_flag = posted;
    t->board_room = room;
    t->board_id = id;
    t->board_tick = stats.issued;
    memcpy(t->board_place, place, sizeof(t->board_place));
    InterlockedIncrement64(&ptele_board_noted);
    return NULL;
}
/* The board, from the death module's pass outside every scope: 1 done or nothing due (X4 asks again), 0
 * failed (pdeath_why names it). */
static int ptele_board(unsigned k) {
    ptele_slot *t = &ptele_slots[k];
    pslot_slot *x = &pslots[k];
    pdeath_slot *d = &pdeath_slots[k - 1];
    if (!t->board) {
        return 1;
    }
    t->board = 0;
    unsigned char *room = t->board_room, *suit = x->ship, *home = pvehk_home_ship(k), life = 1, in = 0;
    uint64_t id = 0;
    void **vtable = NULL;
    double now = 0;
    int fault = 0;
    if (!x->seated || !suit || suit == home || uics_under(room, suit) || !x->player ||
        pilot_slots[k - 1].dead || d->lost || !room || !read_local(room + 8, &id, 8) || id != t->board_id ||
        !read_local(room + PFBODY_LIFECYCLE, &life, 1) || life || !read_local(room + PFBODY_PLACED, &in, 1) ||
        !in || !pnat_fn.time(&now)) {
        InterlockedIncrement64(&ptele_board_gone);
        return 1;
    }
    /* The suit, as the way home leaves it (pilot_death.h pvehk_pass): its body off it, its seat's pointers
     * back, killed. */
    uint64_t left_object = 0, left_room = 0;
    unsigned left_class = 0x79u;
    pvehk_where(k, &left_object, &left_room);
    {
        uint64_t control_id = 0;
        pvehk_control_of(suit, &control_id, &left_class);
    }
    if (!pfbody_release_slot(k)) {
        pdeath_why = pfbody_why;
        return 0;
    }
    if (!pslot_release(k)) {
        pdeath_why = pslot_why;
        return 0;
    }
    if (read_local(suit, &vtable, 8) && vtable) {
        ((hitn_kill_fn)vtable[PDEATH_KILL_SLOT])(suit, PDEATH_KILL_REMOVED, NULL, now);
    }
    /* Seated without a take in the ship it left (or shipless in the destination room when no home ship),
     * then on foot where X4 puts its own player: in its scope. */
    if (home) {
        pslot_seat_untaken = 1;
        phelm_board = 1; /* on foot at once: the ship's NPC pilot keeps its seat (players/slots/pilot_helm.h) */
        const int seated = pvehk_seat_as(k, d->home, "board", 1);
        phelm_board = 0;
        pslot_seat_untaken = 0;
        if (!seated) {
            return 0;
        }
    } else if (!pvehk_seat_room(k, room, "board")) {
        return 0;
    }
    /* Clear the transient docked/post flags and controlled-object entry before entering slot k's scope so
     * pslot_post_enter_cell does not claim the ship's pilot post and the boarding player never claims ship
     * controls while a hired NPC captain occupies the pilot chair. (Saved-on-foot starts keep the vector
     * populated through pres_start at pilot_start and clear it inside pfslot_stand at pilot_start+PSTART_LAG.) */
    x->docked = 0;
    x->at_post = 0;
    x->aboard = NULL;
    if (x->post < PSLOT_VEC_MAX - 1) {
        x->vector[x->post] = NULL;
    }
    if (!pslot_enter(k)) {
        pdeath_why = "board_scope";
        return 0;
    }
    const int stood = pfslot_stand(k, now, 0, NULL);
    if (stood) {
        x->docked = 0;
        x->at_post = 0;
        x->aboard = NULL;
        vsc_arrival_note(k, room);
        *(unsigned char *volatile *)(x->player + 0x70) = room;
        x->walk_room = room == x->room ? NULL : room;
        /* X4's own: P_k in that room, the place */
        __try {
            ptele_room_handler(x->player, x->player, now, room, t->board_place, 1, 1);
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
            fault = 1;
        }
        if (!fault) {
            pfbody_park_in(x, room, -1);
        }
    }
    const int left = pslot_leave(k);
    if (!stood) {
        pdeath_why = pfslot_why;
        return 0;
    }
    if (fault) {
        pdeath_why = "board_fault";
        return 0;
    }
    if (!left) {
        pdeath_why = pslot_leave_named("board_leave");
        return 0;
    }
    /* MD, in X4's order for its own player: the object and the room (deferred), the teleport at once, the
     * suit's controls left. */
    if (pvehk_events_on || pvehk_event_test) {
        pvehk_event_post(x->player, PVEHK_EVENT_OBJECT, left_object, pfbody_up_id(room, 0x49), now);
        pvehk_event_post(x->player, PVEHK_EVENT_ROOM, left_room, id, now);
    }
    ptele_teleported(k, left_room, id, t->board_flag);
    pvehk_control_id(k, 0, left_object, left_class);
    d->out = 0;
    d->home = 0;
    d->suit = 0;
    d->ask = d->ranged = 0;
    d->dock_tick = 0;
    d->arrive = 0;
    d->arrive_room = NULL;
    uint32_t at[3] = {0, 0, 0};
    memcpy(at, t->board_place, sizeof(at));
    const uint64_t words[5] = {stats.issued, k | 0x100u, id, (uint64_t)at[0] | ((uint64_t)at[1] << 32),
                               at[2]};
    for (unsigned i = 0; i < 5; i++) {
        for (unsigned b = 0; b < 8; b++) {
            ptele_digest ^= (unsigned char)(words[i] >> (8 * b));
            ptele_digest *= 0x100000001b3ULL;
        }
    }
    t->room = id;
    InterlockedIncrement64(&ptele_board_done);
    return 1;
}
