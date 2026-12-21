/* Pilot eye, part: the seat or the walk to present, found once per tick outside any scope. */

/* ---- The seat this tick ---- */

/* The seat's own target, where the ship has no UI anchor for that control position (an L or XL
 * ship's bridge): X4 places its player's camera at the UI anchor of the seat's connection target.
 * Asked through the same lookup as the chair and the stand-up; counted eye_target=. */
static void *peye_seat_target(const pslot_slot *s) {
    void *out[2] = {NULL, NULL};
    if (!pfslot_armed) {
        return NULL; /* its functions are X4's once the foot slots are armed */
    }
    (void)pfslot_seat_lookup((pslot_slot *)s, out);
    return out[0] && out[1] ? out[0] : NULL;
}
static void *(*peye_target_of)(const pslot_slot *s) = peye_seat_target; /* tests: their own */
static volatile LONG64 peye_target_seats;
static int peye_set(const char *stage, int on) {
    peye_stage = stage;
    peye_on = on;
    if (!on) {
        peye_identity(peye_delta);
        peye_seat_mode = 0;
        peye_walk_fpc = NULL;
    }
    return on;
}
/* Slot 1 on foot: slot k's seat alone (canonical state, simulation RNG word held, as below). */
static int peye_update_seat(const pslot_slot *s, unsigned char *room1) {
    int posk = 0;
    __attribute__((aligned(16))) float b[16];
    unsigned char found = 0;
    int fault = 0;
    if (!read_local(s->player + PEYE_POSITION, &posk, 4)) {
        return peye_set("skip:position", 0);
    }
    memset(peye_key, 0, sizeof(peye_key));
    uint64_t word = 0, *rng = pres_rng_hold(&word);
    peye_identity(b);
    __try {
        found = peye_seat(s->ship, b, s->room, &posk);
        if (!found && peye_target_of) { /* the seat's own target (above) */
            void *target = peye_target_of(s);
            if (target && target != (void *)s->ship) {
                peye_identity(b);
                found = peye_seat(target, b, s->room, &posk);
                if (found) {
                    InterlockedIncrement64(&peye_target_seats);
                }
            }
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    pres_rng_back(rng, word);
    if (fault) {
        return peye_set("skip:fault", 0);
    }
    if (!found) {
        return peye_set("skip:no_seat", 0);
    }
    if (!peye_rigid(b)) {
        return peye_set("skip:not_rigid", 0);
    }
    memcpy(peye_seat_pose, b, sizeof(b));
    peye_seat_mode = 1;
    peye_identity(peye_delta);
    peye_key[0] = pilot_slots[0].object;
    peye_key[1] = room1;
    peye_key[2] = s->ship;
    peye_key[3] = s->room;
    return peye_set("seat", 1);
}
/* The vtable copy: built once from the stock vtable (read only, the same for the whole process). */
static void peye_prepare(void) {
    if (peye_vt_ready || !peye_fpc_stock) {
        return;
    }
    peye_vt[0] = peye_fpc_stock[-1];
    for (unsigned i = 0; i < PEYE_FPC_SLOTS; i++) {
        peye_vt[1 + i] = peye_fpc_stock[i];
    }
    peye_vt[1 + PEYE_POSE_SLOT] = (void *)peye_pose;
    peye_vt_ready = 1;
}
/* D for this tick (frame thread, no scope open: the canonical player as the simulation has it). Taken every
 * tick: a seat is static, but a slot's ship may be a new one after a death. */
static int peye_update(const pslot_slot *s) {
    unsigned char *p1 = pslot_p1, *ship1 = pilot_slots[0].object, *room1 = NULL, *cockpit = NULL;
    int pos1 = 0, posk = 0;
    __attribute__((aligned(16))) float a[16], b[16];
    InterlockedIncrement64(&peye_updates);
    peye_seat_mode = 0;
    peye_walk_fpc = NULL;
    if (!peye_seat || !peye_fpc_stock || !peye_fpc_pose) {
        return peye_set("off:functions", 0);
    }
    peye_prepare();
    {
        unsigned char *walker = pfslot_walking_fpc(pres_slot); /* slot k on foot: its own FPC's pose */
        if (walker) {
            if (!s->seated || !pslot_at(s) || !p1 || !read_local(p1 + PRES_PARENT, &room1, 8) || !room1) {
                return peye_set("skip:parent", 0);
            }
            peye_identity(peye_delta);
            memset(peye_key, 0, sizeof(peye_key));
            peye_key[0] = ship1;
            peye_key[1] = room1;
            peye_key[2] = s->ship;
            peye_key[3] = pslot_at(s);
            peye_walk_fpc = walker;
            return peye_set("walk", 1);
        }
    }
    if (peye_own_seat) {
        if (!s->seated || !s->ship || !s->room || !s->player || !p1 ||
            !read_local(p1 + PRES_PARENT, &room1, 8) || !room1) {
            return peye_set("skip:parent", 0);
        }
        return peye_update_seat(s, room1);
    }
    if (!s->seated || !s->ship || !s->room || !s->player || !p1 || !ship1 ||
        !read_local(p1 + PRES_PARENT, &room1, 8) || !room1) {
        return peye_set("skip:parent", 0);
    }
    if (!read_local(ship1 + PSLOT_ROOM, &cockpit, 8)) {
        cockpit = NULL;
    }
    if (room1 != ship1 && room1 != cockpit) {
        return pfoot_armed ? peye_update_seat(s, room1) : peye_set("skip:slot1_seat", 0);
    }
    if (!read_local(p1 + PEYE_POSITION, &pos1, 4) || !read_local(s->player + PEYE_POSITION, &posk, 4)) {
        return peye_set("skip:position", 0);
    }
    /* Slot 1 standing in its own cockpit has no control position: slot k's seat alone. */
    {
        int none = 0;
        if (pfoot_armed && pnat_base && read_local(X4B(pnat_base, PEYE_POSITION_NONE), &none, 4) &&
            pos1 == none) {
            return peye_update_seat(s, room1);
        }
    }
    memset(peye_key, 0, sizeof(peye_key));
    uint64_t word = 0, *rng = pres_rng_hold(&word);
    unsigned char found1 = 0, foundk = 0;
    int fault = 0;
    peye_identity(a);
    peye_identity(b);
    __try {
        found1 = peye_seat(ship1, a, room1, &pos1);
        foundk = peye_seat(s->ship, b, s->room, &posk);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    pres_rng_back(rng, word);
    if (fault) {
        return peye_set("skip:fault", 0);
    }
    if (!found1 || !foundk) {
        return peye_set("skip:no_seat", 0);
    }
    if (!peye_rigid(a) || !peye_rigid(b)) {
        return peye_set("skip:not_rigid", 0);
    }
    __attribute__((aligned(16))) float d[16];
    int moves = peye_delta_from(a, b, d);
    memcpy(peye_delta, d, sizeof(d));
    peye_key[0] = ship1;
    peye_key[1] = room1;
    peye_key[2] = s->ship;
    peye_key[3] = s->room;
    return peye_set(moves ? "on" : "same", moves);
}
