/* Pilot teleport, part: a walking slot's move: in its scope, the upward pointer to the room and X4's room
 * handler with X4's place. */

/* ---- X4's handler, and its first test of the room ---- */

static void ptele_x4(void *self, void *target, double time, void *room, void *place, unsigned char control,
                     unsigned char posted, unsigned char bare) {
    (ptele_original ? ptele_original : (ptele_fn)(void *)(X4P(PTELE_HANDLER)))(self, target, time, room,
                                                                               place, control, posted, bare);
}
/* X4's handler's own first test of the room (0x705346..): there, not flagged, and its vfunc 0x1398. */
static int ptele_room_takes(unsigned char *room) {
    int32_t flag = 1;
    void **vt = NULL;
    unsigned char ok = 0;
    int fault = 0;
    if (!room || !read_local(room + PTELE_ROOM_FLAG, &flag, 4) || flag) {
        return 0;
    }
    if (ptele_room_ok_test) {
        return ptele_room_ok_test(room) != 0;
    }
    if (!read_local(room, &vt, 8) || !vt) {
        return 0;
    }
    __try {
        ok = ((unsigned char (*)(void *))vt[PTELE_ROOM_ASK])(room);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    return !fault && ok;
}

/* ---- Slot k's move ---- */

/* MD's U::TeleportSuccessfulEvent on P_k, at once, in its scope (X4's order: after the move, after the room
 * notices). */
static void ptele_teleported(unsigned k, uint64_t was, uint64_t is, unsigned char flag) {
    double now = 0;
    if ((!pvehk_events_more && !pvehk_event_test) || !is || !pnat_fn.time || !pnat_fn.time(&now)) {
        return;
    }
    pvehk_event_now_flag(k, PVEHK_EVENT_TELEPORT, PVEHK_EVENT_TELEPORT_SIZE, was, is, flag, now);
}
/* native_gate_teleport_room_entry: X4's original handler delivered inside the bodies' guard
 * (players/on_foot/pilot_foot_body/connect.h pfbody_guarded). */
typedef struct {
    double time;
    unsigned char *room;
    void *place;
    unsigned char posted;
} ptele_delivery;
static void ptele_deliver(void *player, void *context) {
    const ptele_delivery *d = context;
    if (ptele_connect_only) {
        (void)ptele_connect(player, d->room, d->place);
        return;
    }
    ptele_x4(player, player, d->time, d->room, d->place, 0, d->posted, 0);
}
/* X4 did not take the player into a story's room: back where they were, and the game goes on. */
static int ptele_story_refused(const char *why) {
    return ptele_connect_only && why && !strcmp(why, "teleport_arrival");
}
/* In the walking slot's scope. X4 needs a real source connection for the old room ID and for removal
 * from that room. The destination must already be the character's scene when the handler places it.
 * Leave the parent alone on an incomplete disconnect: the stop path knows how to release a listed player.
 * While it runs the player has a real connection and the bodies' hold and camera guard; X4 owns the change
 * of room, the placement of the walking character and the success event. Parked again before leaving. */
static const char *ptele_enter_room(unsigned k, unsigned char *old, ptele_delivery *d) {
    pslot_slot *s = &pslots[k];
    int fault = 0, level = -1;
    if (pslot_listed(s->player)) {
        return "slot_connected";
    }
    *(unsigned char *volatile *)(s->player + 0x70) = NULL;
    const char *why = pfbody_call(s, old, &fault);
    if (!why && !fault && pfbody_parent(s) != old) {
        why = "teleport_source";
    }
    if (!why && !fault) {
        vsc_fpc_rescene_at(pfslot_walking_fpc(k), d->room);
        why = pfbody_guarded(s, d->room, &fault, ptele_deliver, d);
    }
    unsigned char *parent = pfbody_parent(s);
    if (fault || parent == (unsigned char *)1) {
        return "teleport_fault";
    }
    if (!why && parent != d->room) {
        why = "teleport_arrival";
    }
    if (parent) {
        (void)read_local(s->player + 0x1ec, &level, 4);
        const char *off = pfbody_park_call(s, &fault);
        if (fault) {
            return "teleport_fault";
        }
        if (pfbody_parent(s)) {
            return off ? off : "teleport_park";
        }
        if (!why) {
            why = off;
        }
    }
    unsigned char *room = why ? old : d->room;
    *(unsigned char *volatile *)(s->player + 0x70) = room;
    s->walk_room = room == s->room ? NULL : room;
    if (!why || ptele_story_refused(why)) {
        pfbody_park_in(s, room, level);
    }
    return why;
}
/* Slot k's move: NULL done, else why it was held. */
static const char *ptele_apply(unsigned k, double time, unsigned char *room, void *place,
                               unsigned char control, unsigned char posted, unsigned char bare) {
    pslot_slot *s = &pslots[k];
    unsigned char *old = NULL, life = 1, in = 0;
    int fault = 0;
    if (!s->seated) {
        return "unseated";
    }
    if (pilot_slots[k - 1].dead) {
        return "dead";
    }
    if (pdeath_armed && pdeath_slots[k - 1].out) {
        return "suit";
    }
    if (!s->walking || !pfslot_walking_fpc(k)) {
        return "seated";
    }
    if (pfbody_mask >> (k - 1) & 1u) {
        return "body";
    }
    if (pslot_ship_dying(s)) {
        return "dying";
    }
    if (control) {
        return "control";
    }
    if (bare || !place) {
        return "no_place";
    }
    if (!read_local(room + PFBODY_LIFECYCLE, &life, 1) || life || !read_local(room + PFBODY_PLACED, &in, 1) ||
        !in) {
        return "room";
    }
    if (!read_local(s->player + 0x70, &old, 8) || !old || old != pslot_at(s)) {
        return "moved";
    }
    if (!ptele_room_handler) {
        return "functions";
    }
    const int own = pstk_scope_slot == k;
    if (!own && (pstk_scope_slot || !pslot_enter(k))) {
        return "scope";
    }
    const uint64_t was = pfbody_up_id(old, 0x54);
    uint64_t is = 0;
    (void)read_local(room + 8, &is, 8);
    vsc_arrival_note(k, room);
    const char *why = NULL;
    if (ptele_room_entry) {
        ptele_delivery d = {time, room, place, posted};
        why = ptele_enter_room(k, old, &d);
        if (why && !ptele_story_refused(why)) {
            ptele_failed_slot = k;
            (void)ptele_fail(why);
        }
    } else {
        *(unsigned char *volatile *)(s->player + 0x70) = room;
        s->walk_room = room == s->room ? NULL : room;
        /* X4's own: P_k in that room, so the place and the events */
        __try {
            ptele_room_handler(s->player, s->player, time, room, place, 1, 1);
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
            fault = 1;
        }
        if (!fault) {
            pfbody_room_notice(k, old, room);
            ptele_teleported(k, was, is, posted);
        }
    }
    if (!own && !pslot_leave(k)) {
        (void)ptele_fail(pslot_leave_named("teleport_leave"));
    }
    if (why) {
        return why;
    }
    if (fault) {
        (void)ptele_fail("teleport_fault");
        return "fault";
    }
    uint32_t at[3] = {0, 0, 0};
    (void)read_local(place, at, sizeof(at)); /* the place's position, as bits */
    const uint64_t words[5] = {stats.issued, k, is, (uint64_t)at[0] | ((uint64_t)at[1] << 32), at[2]};
    for (unsigned i = 0; i < 5; i++) {
        for (unsigned b = 0; b < 8; b++) {
            ptele_digest ^= (unsigned char)(words[i] >> (8 * b));
            ptele_digest *= 0x100000001b3ULL;
        }
    }
    ptele_slots[k].room = is;
    InterlockedIncrement64(&ptele_slots[k].applied);
    InterlockedIncrement64(&ptele_applied);
    if (ptele_room_entry && !ptele_failed) {
        InterlockedExchange(&ptele_arrival_pending, 1);
    }
    return NULL;
}
