/* Pilot foot body, part: connect, disconnect, a parked body's attention, seats. */

/* ---- Connect ---- */

/* Stop reason 185 with the first why. */
static int pfbody_fail(const char *why) {
    why = pslot_leave_named(why); /* "body_leave:parent" (players/slots/pilot_slots.h) */
    pfbody_stage = "failed";
    if (!strcmp(pfbody_why, "-")) {
        pfbody_why = why;
    }
    pfbody_failed = 1;
    pfoot_failed = 1;
    pfoot_why = pfbody_why;
    return 0; /* stop reason 185 */
}
/* P_k's parent; 1 when it cannot be read. */
static unsigned char *pfbody_parent(const pslot_slot *s) {
    unsigned char *parent = NULL;
    return read_local(s->player + 0x70, &parent, 8) ? parent : (unsigned char *)1;
}
/* X4's connect for P_k in its scope: into the target, or off its parent without one. P_k holds one more hold
 * and the stand-in camera for the call, so X4 neither kills it nor gives it a camera. NULL, or the why X4
 * did it anyway. A P_k with a camera of its own is not put into a room again. An event that calls ConnectTo
 * itself (deliver, with its context) gets the same protection for its whole delivery. */
static const char *pfbody_guarded(pslot_slot *s, void *target, int *fault, pfbody_delivery_fn deliver,
                                  void *context) {
    unsigned char *p = s->player, *universe = NULL, *cameras[2] = {NULL, NULL}, *now[2] = {NULL, NULL},
                  *camera = (unsigned char *)1, *after = NULL;
    int32_t hold = -1, held = -1;
    unsigned char life = 1;
    const char *why = NULL;
    if (!read_local(X4B(pnat_base, VPL_UNIVERSE), &universe, 8) || !universe ||
        !read_local(universe + PFBODY_CAMERAS, cameras, sizeof(cameras))) {
        return "body_universe";
    }
    if (!read_local(p + PFBODY_CAMERA, &camera, 8) || (camera && target)) {
        return "body_camera";
    }
    if (!read_local(p + PFBODY_HOLD, &hold, 4) || hold < 0 || hold == INT32_MAX) {
        return "body_hold";
    }
    if (!read_local(p + PFBODY_LIFECYCLE, &life, 1) || life) {
        return "body_killed"; /* already dying: nothing to move */
    }
    *(volatile int32_t *)(p + PFBODY_HOLD) = hold + 1;
    if (!camera) {
        *(unsigned char *volatile *)(p + PFBODY_CAMERA) = pfbody_no_camera;
    }
    if (target || deliver) {
        script_rng_player_made(); /* X4 tells the scripts of a player made: nobody was */
    }
    __try {
        deliver ? deliver(p, context) : pfbody_connect(p, pfbody_filter, target, NULL);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        *fault = 1;
    }
    InterlockedIncrement64(&pfbody_held);
    /* Our hold off again by a write (3e5680 would kill an unheld parentless component), the stand-in out. */
    if (!read_local(p + PFBODY_HOLD, &held, 4) || held != hold + 1) {
        why = "body_hold";
    }
    *(volatile int32_t *)(p + PFBODY_HOLD) = held > 0 ? held - 1 : 0;
    if (!read_local(p + PFBODY_CAMERA, &after, 8) || after != (camera ? camera : pfbody_no_camera)) {
        why = "body_camera"; /* X4's camera stays */
    } else if (!camera) {
        *(unsigned char *volatile *)(p + PFBODY_CAMERA) = NULL;
    }
    for (unsigned i = 0; i < PFBODY_CAMERA_SIZE; i++) {
        if (pfbody_no_camera[i]) {
            why = "body_camera";
            memset(pfbody_no_camera, 0, sizeof(pfbody_no_camera));
            break;
        }
    }
    if (!read_local(universe + PFBODY_CAMERAS, now, sizeof(now)) || now[0] != cameras[0] ||
        now[1] != cameras[1]) {
        why = "body_camera";
    }
    if (!read_local(p + PFBODY_LIFECYCLE, &life, 1) || life) {
        why = "body_killed"; /* X4 kills it: the game over follows */
    }
    return why;
}
static const char *pfbody_call(pslot_slot *s, void *target, int *fault) {
    return pfbody_guarded(s, target, fault, NULL, NULL);
}
/* P_k off the tree while its seat goes on: to X4 the player has left the ship, and it would give a ship on a highway
 * to the highway's traffic, where the player's controls find no way out. The ship keeps its player: that one call of
 * X4's is left out. */
static void hwp_park(int on); /* determinism/navigation/highway_players.h */
static const char *pfbody_park_call(pslot_slot *s, int *fault) {
    hwp_park(1);
    const char *why = pfbody_call(s, NULL, fault);
    hwp_park(0);
    return why;
}
/* P_k into its seat's room, in its scope. */
static int pfbody_connect_slot(unsigned k) {
    pslot_slot *s = &pslots[k];
    int fault = 0;
    if (!s->seated || s->roomless || !s->room || !s->player) {
        return pfbody_fail("body_seat");
    }
    if (pfbody_parent(s) != s->room) {
        return pfbody_fail("body_parent");
    }
    if (!pslot_enter(k)) {
        return pfbody_fail("body_scope");
    }
    *(unsigned char *volatile *)(s->player + 0x70) =
            NULL; /* the seat's upward pointer: ConnectTo takes it out of no list */
    const char *why = pfbody_call(s, s->room, &fault);
    unsigned char *parent = pfbody_parent(s);
    if (fault || why ||
        parent != s->room) { /* not at the seat as asked: off again, the upward pointer back, then stop */
        if (!fault && parent) {
            const char *off = pfbody_call(s, NULL, &fault);
            if (!why) {
                why = off;
            }
        }
        *(unsigned char *volatile *)(s->player + 0x70) = s->room;
    }
    int left = pslot_leave(k);
    if (fault) {
        return pfbody_fail("body_connect_fault");
    }
    if (why) {
        return pfbody_fail(why);
    }
    if (parent != s->room) {
        return pfbody_fail("body_connect");
    }
    if (!left) {
        return pfbody_fail("body_leave");
    }
    pfbody_mask |= 1u << (k - 1);
    InterlockedIncrement64(&pfbody_connects);
    return 1;
}

/* ---- A parked player's attention ---- */

/* Off the tree X4 leaves a component at the lowest attention, so a parked slot's autopilot never moved.
 * After a park X4's own attention routine runs on P_k: its level is then what its seat's room gives it. The
 * entry is called as it stands: determinism/attention/attention.h hooks it when armed. */
static pfbody_attention_fn pfbody_attention; /* the image's at the arming, a test's */
static int pfbody_park_levels[3] = {-1, -1, -1}; /* the last park: in the tree, parked, after the routine */
static volatile LONG64 pfbody_park_attentions;
/* In slot k's scope right after a park, the upward pointer back in place. */
static void pfbody_park_attention(pslot_slot *s, int level_in) {
    int parked = -1, after = -1, fault = 0;
    (void)read_local(s->player + 0x1ec, &parked, 4);
    pfbody_park_levels[0] = level_in;
    pfbody_park_levels[1] = parked;
    pfbody_park_levels[2] = parked;
    if (!pfbody_attention) {
        return;
    }
    __try {
        pfbody_attention(s->player, 1);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    if (fault) {
        pnat_async_fail("body_attention_fault");
        return;
    }
    (void)read_local(s->player + 0x1ec, &after, 4);
    pfbody_park_levels[2] = after;
    InterlockedIncrement64(&pfbody_park_attentions);
}
/* A parked P_k (its upward pointer to `room`): the mark of that room when it is placed, then the attention
 * it has in its seat (pfbody_park_attention). */
static void pfbody_park_in(pslot_slot *s, unsigned char *room, int level_in) {
    unsigned char in = 0;
    if (pfbody_mark && room && read_local(room + PFBODY_PLACED, &in, 1) && in) {
        pfbody_mark(s->player, 1);
        InterlockedIncrement64(&pfbody_marks);
    }
    pfbody_park_attention(s, level_in);
}

/* ---- Disconnect ---- */

/* P_k off its room again, in its scope; the seat's upward pointer back for its release. place: the seat goes
 * on (a park), so P_k keeps the mark of its room. */
static int pfbody_disconnect_slot_as(unsigned k, int place) {
    pslot_slot *s = &pslots[k];
    int fault = 0;
    if (!(pfbody_mask >> (k - 1) & 1u)) {
        return 1;
    }
    if (!pslot_enter(k)) {
        return pfbody_fail("body_scope");
    }
    int level_in = -1;
    (void)read_local(s->player + 0x1ec, &level_in, 4);
    const char *why = place ? pfbody_park_call(s, &fault) : pfbody_call(s, NULL, &fault);
    unsigned char *parent = pfbody_parent(s);
    if (!fault && !parent) {
        *(unsigned char *volatile *)(s->player + 0x70) = s->room;
        pfbody_mask &= ~(1u << (k - 1));
        InterlockedIncrement64(&pfbody_disconnects);
        if (place && !why) {
            pfbody_park_in(s, s->room, level_in);
        }
    }
    int left = pslot_leave(k);
    if (fault) {
        return pfbody_fail("body_disconnect_fault");
    }
    if (why) {
        return pfbody_fail(why);
    }
    if (parent) {
        return pfbody_fail("body_disconnect");
    }
    return left ? 1 : pfbody_fail("body_leave");
}
/* Off its room for good: the seat ends, or the session stops. */
static int pfbody_disconnect_slot(unsigned k) {
    return pfbody_disconnect_slot_as(k, 0);
}

/* ---- Body seats ---- */

/* A seat a body sits at: slot k alive and seated in its own ship's cockpit room, not walking. A dead slot,
 * one in its suit, a stranded one, a roomless seat and a post aboard another ship have none. */
static int pfbody_seat_ok(unsigned k) {
    const pslot_slot *s = &pslots[k];
    if (pstart[k].kind == PSTART_FOOT) {
        return 0; /* about to stand where it was saved (players/slots/pilot_start.h) */
    }
    return (pslot_mask >> (k - 1) & 1u) && s->seated && !s->walking && !s->aboard && !s->roomless &&
           s->room && s->player && !pilot_slots[k - 1].dead;
}
/* Before slot k's seat ends: the body off its room, where the kill guard could not take it. */
static int pfbody_release_slot(unsigned k) {
    if (!pfbody_armed || k < 2 || k > PILOT_SLOTS || !(pfbody_mask >> (k - 1) & 1u)) {
        return 1;
    }
    if (!pfbody_disconnect_slot(k)) {
        return 0;
    }
    InterlockedIncrement64(&pfbody_kill_late);
    return 1;
}
