/* Pilot slots, part: P_k's construction by X4's factory, its seat pointers, and the seat's end; a seat: the
 * take of the ship's controls in slot k's scope, C_k's vtable copy, control posts, a continued session's
 * saved starts, late seats. C twin of the Rust parts (construct.rs, seat.rs; C build only). Their state and
 * the other modules' seat hooks: construct_state.h, seat_state.h. */

/* ---- The ship's controller chain ---- */
static int pslot_controller_has(unsigned char *ship, int cls, const void *which) {
    void *c = NULL;
    if (!read_local(ship + 0x200, &c, 8)) {
        return -1;
    }
    for (unsigned steps = 0; c && steps < 16; steps++) {
        void **vtable = *(void ***)c;
        if (which ? c == which : ((unsigned char (*)(void *, int))vtable[3])(c, cls) != 0) {
            return 1;
        }
        c = ((void *(*)(void *))vtable[20])(c);
    }
    return 0;
}
static int pslot_is(void *component, int cls) {
    void **vtable = *(void ***)component;
    return ((unsigned char (*)(void *, int))vtable[PSLOT_IS_CLASS])(component, cls) != 0;
}

/* ---- Construction ---- */

static int pslot_construct(unsigned k) {
    unsigned char *p1 = NULL, *made = NULL;
    pjoin_mark(k, PJOIN_CONSTRUCT, 0);
    const int ok = vps_make(pnat_base, &p1, &made);
    pjoin_mark(k, PJOIN_CONSTRUCT, 1);
    if (!ok) {
        return pslot_fail(vps_why);
    }
    if (pslot_p1 && p1 != pslot_p1) {
        return pslot_fail("p1_changed");
    }
    pslot_p1 = p1;
    pslots[k].player = made;
    return 1;
}
/* take-2: every slot enrolled by take (an absent one later, pslot_enroll_late). With all of them absent the
 * canonical player is latched from the singleton, as vps_make would have answered it. */
static int pslot_construct_all(uint64_t take) {
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (!(pslot_mask >> (k - 1) & 1u) || !pilot_slot_enrolled(k, take)) {
            continue;
        }
        if (!pslot_construct(k)) {
            return 0;
        }
    }
    if (!pslot_p1) {
        unsigned char *universe = NULL, *p1 = NULL;
        if (!read_local(X4B(pnat_base, VPL_UNIVERSE), &universe, 8) || !universe ||
            !read_local(universe + VPS_SINGLETON, &p1, 8) || !p1) {
            return pslot_fail("p1_unknown");
        }
        pslot_p1 = p1;
    }
    pslot_stage = "constructed";
    return 1;
}

/* ---- Seat pointers ---- */

/* P_k's seat: its parent and controlled-object vector while it holds the ship (empty when shipless). */
static void pslot_seat_player(pslot_slot *s) {
    const unsigned held = s->ship ? s->post + 1 : 0;
    memcpy(s->saved_vector, s->player + 0x308, sizeof(s->saved_vector));
    void *vector[3] = {&s->vector[0], &s->vector[held], &s->vector[held]};
    memcpy(s->player + 0x308, vector, sizeof(vector));
    *(unsigned char *volatile *)(s->player + 0x70) = pslot_at(s);
}
/* X4 holds this component in its parent's child table (+0xa8, buckets of 0x20 bytes of child pointers): it is
 * in the world tree, not seated by an upward pointer of ours. Bounded reads; 0 also when nothing can be
 * read. */
static int pslot_listed(const unsigned char *component) {
    unsigned char *parent = NULL, *table = NULL, *begin = NULL, *end = NULL;
    if (!component || !read_local(component + 0x70, &parent, 8) || !parent ||
        !read_local(parent + PSLOT_KIDS_TABLE, &table, 8) || !table || !read_local(table + 8, &begin, 8) ||
        !read_local(table + 0x10, &end, 8) || !begin || end < begin || (size_t)(end - begin) % 0x20u ||
        (size_t)(end - begin) / 0x20u > PSLOT_KIDS_BUCKETS) {
        return 0;
    }
    for (unsigned char *b = begin; b < end; b += 0x20) {
        unsigned char *at = NULL, *last = NULL;
        if (!read_local(b, &at, 8) || !read_local(b + 8, &last, 8) || !at || last < at ||
            (size_t)(last - at) % 8u || (size_t)(last - at) / 8u > PSLOT_KIDS_PER_BUCKET) {
            continue;
        }
        for (unsigned char *p = at; p < last; p += 8u * 64u) {
            const unsigned char *kids[64];
            const size_t n = (size_t)(last - p) / 8u < 64u ? (size_t)(last - p) / 8u : 64u;
            if (!read_local(p, kids, 8u * n)) {
                break;
            }
            for (size_t i = 0; i < n; i++) {
                if (kids[i] == component) {
                    return 1;
                }
            }
        }
    }
    return 0;
}
/* The seat's end. A P_k that X4 holds in its parent's child table keeps its parent: a Player left in a child
 * list with no parent crashed X4's camera code. pilot_teleport takes such a P_k off with X4's own call
 * first. */
static void pslot_unseat_player(pslot_slot *s) {
    if (pslot_unplace) {
        pslot_unplace(s->player);
    }
    if (pview_slot_player == s->player) {
        pview_slot_player = NULL;
    }
    if (pslot_listed(s->player)) {
        InterlockedIncrement64(&pslot_unseat_kept);
    } else {
        *(unsigned char *volatile *)(s->player + 0x70) = NULL;
    }
    s->walk_room = NULL;
    memcpy(s->player + 0x308, s->saved_vector, sizeof(s->saved_vector));
}

/* ---- Control posts (C twin of seat.rs) ---- */

static int pslot_post_name(int index, char *out, size_t capacity) {
    unsigned char *table = NULL, *begin = NULL, *end = NULL, *entry;
    const unsigned char *text;
    uint64_t length = 0, room = 0;
    if (index <= 0 || !pnat_base || !read_local(X4B(pnat_base, PSLOT_POST_NAMES), &table, 8) || !table ||
        !read_local(table + 0x40, &begin, 8) || !read_local(table + 0x48, &end, 8) || !begin || end < begin ||
        (uint64_t)(end - begin) / 32u <= (uint64_t)index) {
        return 0;
    }
    entry = begin + 32u * (size_t)index;
    text = entry;
    if (!read_local(entry + 0x10, &length, 8) || !read_local(entry + 0x18, &room, 8) || !length ||
        length >= capacity || length > PSLOT_POST_NAME_MAX) {
        return 0;
    }
    if (room >= 0x10 && !read_local(entry, &text, 8)) {
        return 0;
    }
    if (!read_local(text, out, (size_t)length)) {
        return 0;
    }
    out[length] = 0;
    if (!(out[0] >= 'a' && out[0] <= 'z')) {
        return 0;
    }
    for (uint64_t i = 0; i < length; i++) {
        if (!((out[i] >= 'a' && out[i] <= 'z') || (out[i] >= '0' && out[i] <= '9') || out[i] == '_')) {
            return 0;
        }
    }
    return 1;
}
static int pslot_post_index(const char *name) {
    unsigned char *table = NULL, *begin = NULL, *end = NULL;
    char here[PSLOT_POST_NAME_MAX + 1];
    if (!name || !*name || !pnat_base || !read_local(X4B(pnat_base, PSLOT_POST_NAMES), &table, 8) || !table ||
        !read_local(table + 0x40, &begin, 8) || !read_local(table + 0x48, &end, 8) || !begin || end < begin ||
        (uint64_t)(end - begin) / 32u > 4096u) {
        return 0;
    }
    for (int i = 1; begin + 32u * (size_t)i < end; i++) {
        if (pslot_post_name(i, here, sizeof(here)) && !strcmp(here, name)) {
            return i;
        }
    }
    return 0;
}

/* ---- The seat (C twin of seat.rs) ---- */

/* Player fields, store and seat pointers common to ship seats and shipless room seats. */
static int pslot_seat_init(pslot_slot *s, unsigned char *ship, unsigned char *room,
                           unsigned char *walk_room, unsigned post, int position) {
    /* The player side of 716670's seat without the connection, Gravidar, HUD and menus. */
    memcpy(s->player + 0x6ab8, &position, 4);
    memcpy(s->player + 0x6aac, pslot_p1 + 0x6aac, 4);
    memset(s->player + 0x6ab4, 0, 4);
    memset(s->player + 0x6dd0, 0, 8);
    s->player[0x6e20] = 0;
    memset(s->vector, 0, sizeof(s->vector));
    s->post = post;
    s->vector[s->post] = ship;
    s->ship = ship;
    s->room = room;
    s->walk_room = walk_room;
    s->controller = NULL;
    s->runtime = 0;
    if (ship) {
        read_local(ship + 8, &s->runtime, 8);
    }
    /* The first seat's store: canonical SIM at the start; a later seat (after a death) starts from it.
     * Release any owned SharedPtr in the previous store before overwriting, and keep pointer regions zeroed. */
    pslot_store_release_pointers(s->store, s->length);
    if (s->first_length) {
        memcpy(s->store, s->first, s->first_length);
        pslot_store_zero_pointers(s->store, s->first_length);
        s->length = s->first_length;
    } else {
        if (!(s->length = pslot_store_init(s->store))) {
            return pslot_fail("store");
        }
        memcpy(s->first, s->store, s->length);
        s->first_length = s->length;
    }
    pslot_seat_player(s);
    return 1;
}
/* Slot k seated on foot in `room` with no ship of its own (a shipless suited passenger teleport). */
static int pslot_seat_room(unsigned k, unsigned char *room) {
    pslot_slot *s = &pslots[k];
    unsigned char *parent = NULL;
    pslot_seat_untaken = 0;
    if (!s->player || !room) {
        return pslot_fail("no_player");
    }
    if (!x4_component_read_parent_at(s->player, &parent, 8) || parent) {
        return pslot_fail("player_parented");
    }
    s->roomless = 0;
    if (!pslot_seat_init(s, NULL, NULL, room, 0, 0)) {
        return 0;
    }
    if (!pslot_enter(k)) {
        pslot_unseat_player(s);
        return pslot_fail("seat_scope");
    }
    if (k == stats.slot) {
        pview_slot_player = s->player;
    }
    if (!pslot_leave(k)) {
        pslot_unseat_player(s);
        return pslot_fail("seat_leave");
    }
    s->seated = 1;
    s->released = 0;
    s->docked = 0;
    s->dock_checked = 0;
    s->at_post = 0;
    s->aboard = NULL;
    return 1;
}
/* Walking slot k lets go of its parked ship and stays where it stands (C twin of lifecycle.rs let_go): the record
 * becomes that of a walker without a ship (pslot_seat_room), its walk, its place and its store untouched. Its caller
 * has asked that the room is not in that ship. 0 and nothing changed for a slot that does not walk in another room
 * than its seat's, or with a scope or a presentation open. */
static int pslot_let_go(unsigned k) {
    pslot_slot *s = &pslots[k];
    if (k < 2 || k > PILOT_SLOTS || pstk_scope_slot || pres_open || !s->seated || !s->walking || s->controller ||
        !s->ship || !s->walk_room) {
        return 0;
    }
    pslot_post_drop(k, s);
    memset(s->vector, 0, sizeof(s->vector));
    s->post = 0;
    s->ship = NULL;
    s->room = NULL;
    s->runtime = 0;
    s->roomless = 0;
    s->docked = 0;
    s->dock_checked = 0;
    s->at_post = 0;
    s->aboard = NULL;
    void *nothing[3] = {&s->vector[0], &s->vector[0], &s->vector[0]};
    memcpy(s->player + 0x308, nothing, sizeof(nothing));
    return 1;
}
static int pslot_seat_ship_taken(unsigned k, unsigned char *ship) {
    pslot_slot *s = &pslots[k];
    unsigned char *room = NULL, *parent = (unsigned char *)1, *post = NULL;
    void **vtable = NULL, *take = NULL, *release = NULL;
    int64_t index = 0;
    int position = 0;
    const int untaken = pslot_seat_untaken;
    pslot_seat_untaken = 0;
    if (!read_local(ship, &vtable, 8) || !vtable || !read_local(vtable + PSLOT_TAKE, &take, 8) ||
        take != (void *)pslot_fn.take || !read_local(vtable + PSLOT_RELEASE, &release, 8) ||
        release != (void *)pslot_fn.release) {
        return pslot_fail("ship_vtable");
    }
    int adopt = 0;
    if (!untaken && pslot_controller_has(ship, PSLOT_CONTROLLER_CLASS, NULL) != 0) {
        if (!pslot_adopt) {
            return pslot_fail("ship_controlled");
        }
        adopt = 1;
    }
    s->roomless = !read_local(ship + PSLOT_ROOM, &room, 8) || !room || !pslot_is(room, PSLOT_ROOM_CLASS);
    if (s->roomless) {
        room = ship;
    }
    if (!read_local(s->player + 0x70, &parent, 8) || parent) {
        return pslot_fail("player_parented");
    }
    if (!read_local(X4B(pnat_base, PSLOT_POST), &post, 8)) {
        return pslot_fail("post");
    }
    if (post && (!read_local(post + 0x1b0, &index, 8) || index < 0 || index >= (int64_t)PSLOT_VEC_MAX - 1)) {
        return pslot_fail("post_index");
    }
    if (!read_local(X4B(pnat_base, PSLOT_PILOT_POSITION), &position, 4) || !position) {
        return pslot_fail("pilot_position");
    }
    const int again = s->first_length != 0; /* a seat after the first: a suit, the way home, a respawn */
    if (!pslot_seat_init(s, ship, room, NULL, (unsigned)index, position)) {
        return 0;
    }
    if (!pslot_enter(k)) {
        pslot_unseat_player(s);
        return pslot_fail("seat_scope");
    }
    void *controller = NULL;
    int fault = 0;
    volatile unsigned char *flag_at = NULL;
    unsigned char flag_was = 0;
    int flag_held = 0;
    /* The take's flight control from the slot's store, not this client's input (also at every later seat). */
    if ((pslot_first_stores || again) && !adopt && !untaken) {
        unsigned char *object = NULL;
        if (read_local(X4B(pnat_base, PSLOT_TAKE_INPUT), &object, 8) && object &&
            read_local(object + PSLOT_TAKE_FLIGHT_FLAG, &flag_was, 1)) {
            const unsigned char want = *PNAT_U8(PNAT_FLIGHT) ? 1u : 0u;
            flag_at = object + PSLOT_TAKE_FLIGHT_FLAG;
            if ((flag_was != 0) != (want != 0)) {
                *flag_at = want;
                flag_held = 1;
                InterlockedIncrement64(&pslot_take_flags);
            }
        }
    }
    if (!untaken) {
        __try {
            if (!adopt) {
                ((void (*)(void *))take)(ship);
            }
            controller = pnat_fn.controller(X4B(pnat_base, PNAT_CONTROLLER_KEY));
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
            fault = 1;
        }
    }
    if (flag_held) {
        *flag_at = flag_was;
    }
    void *back = NULL, *cvt = NULL;
    int ok = untaken || (!fault && controller && read_local(controller, &cvt, 8) &&
                         cvt == (void *)(X4B(pnat_base, PSLOT_VTABLE)) &&
                         read_local((unsigned char *)controller + 0x28, &back, 8) && back == ship &&
                         pslot_controller_has(ship, 0, controller) == 1);
    if (ok && !untaken) {
        s->controller = controller;
    }
    if (ok && adopt) {
        pjoin_adopted |= 1u << (k - 1);
    }
    if (ok && k == stats.slot) {
        pview_slot_player = s->player;
    }
    if (ok && !untaken) {
        pfslot_chair_seat(k); /* 716670's tail: the seat's chair activated in this scope */
    }
    if (ok) {
        phelm_seat(k); /* the NPC in the seat leaves, as beside X4's own seated player */
    }
    int left = pslot_leave(k);
    if (ok && left && !phelm_flush(k)) {
        return pslot_fail("seat_helm"); /* its signal, outside the scope */
    }
    if (!ok) {
        pslot_unseat_player(s);
    }
    if (!left) {
        return pslot_fail("seat_leave");
    }
    if (fault) {
        return pslot_fail("take_fault");
    }
    if (!ok) {
        return pslot_fail("take_controller");
    }
    /* C_k's own vtable; a seat without a take has it too, for the controller its undocking makes. */
    void **stock = (void **)(X4B(pnat_base, PSLOT_VTABLE));
    s->vt.col = stock[-1];
    s->vt.spare = NULL;
    for (unsigned i = 0; i < PSLOT_VT_SLOTS; i++) {
        if (!pslot_getter_orig[i]) {
            pslot_getter_orig[i] = stock[i];
        }
        s->vt.slots[i] = pslot_thunks[i];
    }
    s->vt.slots[6] = (void *)pslot_route6;
    s->vt.slots[7] = (void *)pslot_route7;
    s->vt.slots[10] = (void *)pslot_route10;
    s->vt.slots[33] = (void *)pslot_vf33;
    s->vt.slots[34] = (void *)pslot_vf34;
    s->vt.slots[35] = (void *)pslot_vf35;
    s->vt.slots[36] = (void *)pslot_vf36;
    s->vt.slots[49] = (void *)pslot_vf49;
    s->vt.slots[50] = (void *)pslot_vf50;
    s->vt.slots[14] = (void *)pslot_vf14;
    s->vt.slots[23] = (void *)pslot_vf23;
    s->vt.slots[51] = (void *)pslot_vf51;
    s->vt.slots[52] = (void *)pslot_vf52;
    s->vt.slots[53] = (void *)pslot_vf53; /* the docking's questions */
    s->vt.slots[22] = (void *)pslot_vf22; /* a contact of its ship */
    pslot_set_routes(s, 0);
    if (untaken) { /* no controller: the seat as the docked seat leaves it */
        s->seated = 1;
        s->released = 0;
        s->docked = 1;
        s->dock_checked = 1;
        InterlockedIncrement64(&pslot_untaken_seats);
        return 1;
    }
    if (InterlockedCompareExchangePointer((void *volatile *)controller, &s->vt.slots[0],
                                          X4B(pnat_base, PSLOT_VTABLE)) !=
        (void *)(X4B(pnat_base, PSLOT_VTABLE))) {
        return pslot_fail("controller_vtable");
    }
    s->seated = 1;
    s->released = 0;
    s->docked = 0;
    s->dock_checked = 0;
    s->at_post = 0;
    s->aboard = NULL;
    return 1;
}
/* The seat, with the ship slot k's in the eyes of a highway from its first moment (highway_players.h): a ship in a
 * highway's traffic leaves it first. */
static int pslot_seat_ship(unsigned k, unsigned char *ship) {
    const int free = hwp_take_begin(k, ship);
    const int seated = free ? pslot_seat_ship_taken(k, ship) : pslot_fail("seat_highway");
    hwp_take_end();
    return seated;
}
static int pslot_seat(unsigned k) {
    pslot_slot *s = &pslots[k];
    pilot_slot *ps = &pilot_slots[k - 1];
    if (!s->player) {
        return pslot_fail("no_player");
    }
    if (!ps->resolved || !ps->object || ps->player) {
        return pslot_fail("ship_unresolved");
    }
    int post = 0;
    /* a continued session's slot saved at a secondary post: its first seat there, untaken */
    if (pslot_start_post[k][0]) {
        if (!(post = pslot_post_index(pslot_start_post[k]))) {
            return pslot_fail("start_post");
        }
        pslot_start_post[k][0] = 0;
        pslot_seat_untaken = 1;
    }
    /* saved on foot: untaken as the board's seat, stood up in the window (pilot_start) */
    const int foot = pstart[k].kind == PSTART_FOOT;
    if (foot) {
        pslot_seat_untaken = 1;
        phelm_board = 1;
    }
    if (!pslot_seat_untaken && pfslot_armed && pfslot_seat_docked(ps->object)) {
        pslot_seat_untaken = 1;
        InterlockedIncrement64(&pslot_docked_seats);
    }
    pjoin_mark(k, PJOIN_SEAT, 0);
    const int ok = pslot_seat_ship(k, ps->object);
    pjoin_mark(k, PJOIN_SEAT, 1);
    if (foot) {
        phelm_board = 0;
    }
    if (ok && post) {
        memcpy(s->player + 0x6ab8, &post, 4);
        s->at_post = post;
        InterlockedIncrement64(&pslot_start_posts);
    }
    return ok;
}

/* ---- Late seats (C twin of seat.rs) ---- */

/* X4 keeps a destroyed ship registered as a wreck (about 30 minutes, with its ID and its place) and makes no
 * controller for it: its state is not 0, or it is dying. A ship that cannot be read counts as one. */
static int pslot_wrecked(const unsigned char *ship) {
    uint32_t state = 1;
    unsigned char lifecycle = 1;
    return !read_local(ship + X4_CAM_CULL_COMP_STATE_OFFSET, &state, 4) || state ||
           !read_local(ship + X4_OFF_COMPONENT_LIFECYCLE, &lifecycle, 1) || lifecycle;
}

static int pslot_seat_live(unsigned k) {
    unsigned char *o = pilot_slots[k - 1].object;
    void *parent[2] = {NULL, NULL};
    int took[2] = {0, 0};
    if (!pslot_seat_live_pose || !o) {
        return pslot_seat(k);
    }
    for (unsigned v = 0; v < 2u; v++) {
        void *volatile *at = (void *volatile *)(o + PSLOT_VIEW_SLOTS + 0x80u * v);
        if (!read_local((const void *)at, &parent[v], 8) || !parent[v]) {
            continue;
        }
        took[v] = InterlockedCompareExchangePointer(at, NULL, parent[v]) == parent[v];
        if (took[v]) {
            InterlockedIncrement64(&pslot_seat_live_cleared);
        }
    }
    const int ok = pslot_seat(k);
    for (unsigned v = 0; v < 2u; v++) {
        if (took[v]) {
            (void)InterlockedCompareExchangePointer((void *volatile *)(o + PSLOT_VIEW_SLOTS + 0x80u * v),
                                                    parent[v], NULL);
        }
    }
    InterlockedIncrement64(&pslot_seat_live_seats);
    return ok;
}
/* An absent slot (hot join) enrolled at E after take: its player at E-2, its seat at E-1, as take-2 and
 * take-1 do for the others. Its ship as the identity plan left it may be gone or a wreck by now (AI-flown,
 * nobody's): then the slot comes in as one whose ship was just lost (pdeath_pass at E), or, without the respawn,
 * stops (161). */
static int pslot_enroll_late(uint64_t tick, uint64_t take) {
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (!(pslot_mask >> (k - 1) & 1u) || !pilot_slot_absent(k) || pilot_enroll[k - 1] == UINT64_MAX ||
            pilot_enroll[k - 1] <= take) {
            continue;
        }
        const uint64_t e = pilot_enroll[k - 1];
        if (tick + 2 == e && !pslots[k].player && !pslot_construct(k)) {
            return 0;
        }
        if (tick + 1 == e && !pslots[k].seated) {
            pilot_slot *ps = &pilot_slots[k - 1];
            if (!ps->resolved || !ps->object || pslot_wrecked(ps->object)) {
                if (pslot_respawn_armed) {
                    pslot_absent_lost_mask |= 1u << (k - 1);
                    pslot_start_post[k][0] = 0; /* the lost ship's post is none of the new one's */
                    InterlockedIncrement64(&pslot_late_lost);
                    continue;
                }
                return pslot_fail("absent_ship_lost");
            }
            if (!pslot_seat_live(k)) {
                return 0; /* its body follows after the settle ticks (pfbody_guard, as after a respawn) */
            }
        }
    }
    return 1;
}
