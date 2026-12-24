/* Pilot foot slots, part: looking up a seat. */

/* ---- Looking up a seat ---- */

static int pfslot_is(void *component, int cls, unsigned slot) {
    void **vtable = *(void ***)component;
    return ((unsigned char (*)(void *, int))vtable[slot / 8u])(component, cls) != 0;
}
static unsigned char *pfslot_ancestor_from(unsigned char *c, int cls) {
    for (unsigned depth = 0; c && depth < 32; depth++) {
        if (pfslot_is(c, cls, 0x11e8u)) {
            return c;
        }
        if (!read_local(c + 0x70, &c, 8)) {
            return NULL;
        }
    }
    return NULL;
}
static unsigned char *pfslot_ancestor(unsigned char *component, int cls) {
    unsigned char *c = NULL;
    if (!component || !read_local(component + 0x70, &c, 8)) {
        return NULL;
    }
    return pfslot_ancestor_from(c, cls);
}
/* The FirstPersonController in a player's movement controller chain (9fc670 for any player). */
/* Walk the controller chain once. A give-back must be the only controller of its class. */
static unsigned char *pfslot_controller_of(unsigned char *object, int cls, int unique) {
    unsigned char *c = NULL, *found = NULL;
    if (!object || !x4_positional_read_movement_controller_at(object, &c, 8)) {
        return NULL;
    }
    for (unsigned steps = 0; c && steps < 16; steps++) {
        void **vtable = *(void ***)c;
        if (((unsigned char (*)(void *, int))vtable[3])(c, cls)) {
            if (!unique) {
                return c;
            }
            if (found) {
                return NULL;
            }
            found = c;
        }
        c = ((unsigned char *(*)(void *))vtable[20])(c);
    }
    return found;
}
static unsigned char *pfslot_fpc_of(unsigned char *player) {
    return pfslot_controller_of(player, PFSLOT_FPC_CLASS, 0);
}
/* The seat's connection and its record for canonical (parent, position), as X4's stand-up and sit-down
 * find them: on the ship at or above `parent`, else on the room at or above `parent` (or the ship's cockpit
 * room). Writes *ship_out when non-NULL; out = {target, connection}, both NULL when there is none; returns
 * the record or NULL. Callers catch faults. */
static unsigned char *pfslot_seat_lookup_at(unsigned char *parent, int position, pfslot_pair out,
                                            void **ship_out) {
    unsigned char *ship = pfslot_ancestor_from(parent, PFSLOT_SHIP_CLASS),
                  *dock = pfslot_ancestor_from(parent, PFSLOT_DOCK_CLASS);
    if (ship_out) {
        *ship_out = ship;
    }
    if (!dock && ship) {
        unsigned char *room = NULL;
        if (read_local(ship + PSLOT_ROOM, &room, 8) && room && pfslot_is(room, PSLOT_ROOM_CLASS, 0x11e8u)) {
            dock = room;
        }
    }
    int type = PFSLOT_CONN_NONE;
    if (ship && dock) {
        type = pfslot_fn.conn_type(position);
    }
    unsigned char *record = NULL;
    out[0] = out[1] = NULL;
    if (type != PFSLOT_CONN_NONE) {
        if (pfslot_fn.ship_conn(ship, out, type)) {
            record = pfslot_fn.ship_record(ship, type);
        } else {
            out[0] = out[1] = NULL;
            if (pfslot_fn.dock_conn(dock, out, type)) {
                record = pfslot_fn.dock_record(dock, type);
            } else {
                out[0] = out[1] = NULL;
            }
        }
    }
    return record;
}
/* The seat's connection and its record for P_k's control position, as X4's stand-up and sit-down find them:
 * on the ship, else on the docked ancestor (or the ship's cockpit room). out = {target, connection}, both
 * NULL when there is none; returns the record or NULL. Callers catch faults. */
static unsigned char *pfslot_seat_lookup(pslot_slot *s, pfslot_pair out) {
    unsigned char *parent = NULL;
    int position = 0;
    if (!s->player || !read_local(s->player + 0x70, &parent, 8)) {
        out[0] = out[1] = NULL;
        return NULL;
    }
    memcpy(&position, s->player + PFSLOT_POSITION, 4);
    return pfslot_seat_lookup_at(parent, position, out, NULL);
}
/* The same lookup by the player alone: the Rust build's export (c_kept.h's pfslot_seat_lookup passes
 * s->player); unused in the C build. */
__attribute__((unused)) static unsigned char *pfslot_seat_lookup_player(unsigned char *player,
                                                                        pfslot_pair out) {
    pslot_slot s; /* the lookup reads only the player */
    memset(&s, 0, sizeof(s));
    s.player = player;
    return pfslot_seat_lookup(&s, out);
}
/* The stand-up's placement, in scope k with this client's first-person flags held, after the FPC's first
 * update: 2 tagged, 1 direct, 0 none found (P_k stands where the first update put it, at its seat). */
static int pfslot_place(pslot_slot *s) {
    pfslot_pair out = {NULL, NULL};
    unsigned char *record = pfslot_seat_lookup(s, out);
    if (!out[0] || !out[1] || !pfslot_is(out[0], PFSLOT_TARGET_CLASS, 0x11e0u)) {
        return 0;
    }
    /* X4's choice: a record with the get-up tag takes the tagged placement. */
    int tag = 0;
    memcpy(&tag, X4B(pnat_base, PFSLOT_GETUP_TAG), 4);
    if (record && pfslot_fn.tag_has(record + PFSLOT_RECORD_TAGS, &tag)) {
        void *name = NULL;
        memcpy(&name, record + PFSLOT_RECORD_NAME, 8);
        pfslot_fn.place_tagged(s->player, out[0], name, 1);
        return 2;
    }
    pfslot_fn.place(s->player, out[0], 1);
    return 1;
}
