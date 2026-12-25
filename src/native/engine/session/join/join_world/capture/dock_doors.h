/* Join world part: what the dock doors and the ships' cockpits are doing at T. Included by
 * session/join/join_world.h only. */

/* ---- ANIL's state records and the dock door's listener ---- */

/* A container keeps, for each dock door in its map (+0x9d0), what the door is doing: 1 opens, 2 open, 3 shuts, 4 shut; a
 * ship keeps the same of its cockpit (+0xbd4). X4 begins the next motion only from 2 or 4, and the end of a motion is an
 * animation listener's (U::Animation::DockDoorStateListener, CockpitActivationStateListener), which writes 2 or 4. No save
 * holds the state or the listener: a load sets 2 or 4 by what the door should be, 4 for a cockpit. So a door that was
 * shutting at T opened again at the session (a listener more, a runtime ID more) and stood still at the joiner.
 *
 * The saver writes the states beside ANIL's listeners, as records of a part no sequence has: the door (or the ship), the
 * listener's class, the state as the flag, the container (or the ship) as the target. The joiner takes from them the
 * container a dock door's listener names (ANIT, ANIL) and, once the door maps are the session's (DOOR, DKEY), the states.
 * Switch: native_gate_join_door (a join default). Crash note JOIN_DOORS: written, equal, missing (no such object or door
 * here), odd (not a state), dropped (the joiner's own waiting listeners taken away) and unheard, then the first ones
 * written. Unheard: a motion whose listener the joiner did not get. Nothing would end it here and the door would never
 * move again, so it keeps the load's state, which is what the motion ends in as a rule. */
#define JOIN_DOORS_PART UINT32_MAX /* the state records' part; a unit's are below JOIN_ANIS_PARTS */
#define JOIN_DOORS_CTOR 0x116e9d0u /* DockDoorStateListener(listener, door, container, opens) */
#define JOIN_DOORS_LISTENER 0x30u
#define JOIN_DOORS_KEY 0x20u   /* a node of the map: the door's runtime ID */
#define JOIN_DOORS_STATE 0x60u /* the same: what it is doing */
#define JOIN_DOORS_COCKPIT 0xbd4u
enum {
    JOIN_DOORS_DOCK, /* a record's place */
    JOIN_DOORS_SHIP
};
static uint64_t join_doors_written, join_doors_equal, join_doors_missing, join_doors_odd;
#define JOIN_DOORS_UNHEARD 64u /* more: every motion counts as unheard */
static uint64_t join_doors_unheard_of[JOIN_DOORS_UNHEARD];

/* A listener of the class `cls` (0: not known) for this door or ship was not made (ANIT, ANIL). */
static void join_doors_unheard(uint64_t portable, uint32_t cls) {
    if (cls && cls != JOIN_ANIT_DOOR_VT && cls != JOIN_ANIT_ACTIVATION_VT) {
        return;
    }
    if (join_doors_unheard_n < JOIN_DOORS_UNHEARD) {
        join_doors_unheard_of[join_doors_unheard_n] = portable;
    }
    ++join_doors_unheard_n;
}
static int join_doors_is_unheard(uint64_t portable) {
    if (join_doors_unheard_n > JOIN_DOORS_UNHEARD) {
        return 1;
    }
    for (uint32_t i = 0; i < join_doors_unheard_n; i++) {
        if (join_doors_unheard_of[i] == portable) {
            return 1;
        }
    }
    return 0;
}

static unsigned char *join_doors_make_native(unsigned char *door, unsigned char *container, unsigned flag) {
    unsigned char *l = (unsigned char *)join_fobj_alloc_native(JOIN_DOORS_LISTENER);
    if (l) {
        ((void *(*)(void *, void *, void *, unsigned char))(void *)(X4P(JOIN_DOORS_CTOR)))(l, door, container,
                                                                                           (unsigned char)flag);
    }
    return l;
}
/* The node of a door in its container's map; NULL: none. */
static unsigned char *join_doors_node(const unsigned char *container, uint64_t door) {
    unsigned char *node = NULL;
    if (!door || !join_read(container + JOIN_DOOR_MAP + 8u, &node, 8)) {
        return NULL;
    }
    for (unsigned depth = 0; node && depth < 64u; depth++) {
        uint64_t key = 0;
        if (!join_read(node + JOIN_DOORS_KEY, &key, 8)) {
            return NULL;
        }
        if (key == door) {
            return node;
        }
        if (!join_read(node + (key < door ? 0x10u : 0x08u), &node, 8)) {
            return NULL;
        }
    }
    return NULL;
}
static int join_doors_ship(const unsigned char *o) {
    uintptr_t vt = 0;
    return o && join_read(o, &vt, 8) && join_is_ship_vt(pslot_canonical_vtable(vt));
}
static int join_doors_push(join_tables *t, uint32_t *cap, uint64_t portable, unsigned place, uint64_t target,
                           const unsigned char *at) {
    uint32_t state = 0;
    join_anil_rec r;
    if (!portable || !join_read(at, &state, 4) || !state || state > 4u) {
        return 1;
    }
    memset(&r, 0, sizeof(r));
    r.portable = portable;
    r.part = JOIN_DOORS_PART;
    r.place = (uint16_t)place;
    r.cls = place == JOIN_DOORS_DOCK ? JOIN_ANIT_DOOR_VT : JOIN_ANIT_ACTIVATION_VT;
    r.flag = (uint8_t)state;
    r.target = target;
    return JOIN_PUSH(t->anil, t->nanil, *cap, r);
}
/* Into ANIL, before its sort. A door two containers hold is left out: one record a door. */
static void join_doors_capture(join_tables *t, uint32_t *cap) {
    const uint32_t from = t->nanil;
    for (uint32_t i = 0; i < t->nids; i++) {
        const uint64_t own = t->ids[i].portable;
        unsigned char *o = own ? join_object(t->ids[i].runtime) : NULL;
        uint64_t keys[JOIN_DKEY_MAX];
        uint32_t kind;
        if (!join_need_is(o, &kind)) {
            continue;
        }
        if (join_doors_ship(o) && !join_doors_push(t, cap, own, JOIN_DOORS_SHIP, own, o + JOIN_DOORS_COCKPIT)) {
            return;
        }
        const int n = join_dkey_keys(o, keys, JOIN_DKEY_MAX);
        for (int k = 0; k < n; k++) {
            const unsigned char *node = join_doors_node(o, keys[k]);
            unsigned klass;
            if (node && !join_doors_push(t, cap, join_key(keys[k], &klass), JOIN_DOORS_DOCK, own,
                                         node + JOIN_DOORS_STATE)) {
                return;
            }
        }
    }
    if (t->nanil - from < 2) {
        return;
    }
    qsort(t->anil + from, t->nanil - from, sizeof(*t->anil), join_anil_cmp);
    uint32_t n = from;
    for (uint32_t i = from, j; i < t->nanil; i = j) {
        for (j = i + 1; j < t->nanil && !join_anil_cmp(&t->anil[i], &t->anil[j]); j++) {
        }
        if (j == i + 1) {
            t->anil[n++] = t->anil[i];
        }
    }
    t->nanil = n;
}
/* The container a session's door belongs to, as the joiner's object; NULL: no record, or no such container here. */
static unsigned char *join_doors_container(const join_tables *s, const join_tables *mine, uint64_t door) {
    join_anil_rec key;
    uint32_t lo = 0, hi = s->nanil, kind;
    memset(&key, 0, sizeof(key));
    key.portable = door;
    key.part = JOIN_DOORS_PART;
    key.place = JOIN_DOORS_DOCK;
    while (lo < hi) {
        const uint32_t mid = lo + (hi - lo) / 2u;
        if (join_anil_cmp(&s->anil[mid], &key) < 0) {
            lo = mid + 1u;
        } else {
            hi = mid;
        }
    }
    if (lo >= s->nanil || join_anil_cmp(&s->anil[lo], &key)) {
        return NULL;
    }
    unsigned char *o = join_object(join_runtime_of(mine, s->anil[lo].target));
    return join_need_is(o, &kind) ? o : NULL;
}
static void join_admit_doors(const join_tables *s, const join_tables *mine) {
    char row[512];
    unsigned named = 0, unheard = 0;
    join_doors_written = join_doors_equal = join_doors_missing = join_doors_odd = 0;
    if (!join_door_on) {
        return;
    }
    char first[256] = "-";
    size_t at = 0;
    for (uint32_t i = 0; i < s->nanil; i++) {
        const join_anil_rec *r = &s->anil[i];
        if (r->part != JOIN_DOORS_PART) {
            continue;
        }
        const uint64_t runtime = join_runtime_of(mine, r->portable);
        unsigned char *o = join_object(r->place == JOIN_DOORS_DOCK ? join_runtime_of(mine, r->target) : runtime);
        unsigned char *where = NULL;
        uint32_t kind, state = 0;
        const uint32_t want = r->flag;
        if (r->place == JOIN_DOORS_DOCK ? join_need_is(o, &kind) : join_doors_ship(o)) {
            where = r->place == JOIN_DOORS_DOCK ? join_doors_node(o, runtime) : o + JOIN_DOORS_COCKPIT;
            if (where && r->place == JOIN_DOORS_DOCK) {
                where += JOIN_DOORS_STATE;
            }
        }
        if (!where || !join_read(where, &state, 4)) {
            ++join_doors_missing;
            continue;
        }
        if (!want || want > 4u || !state || state > 4u) {
            ++join_doors_odd;
            continue;
        }
        if ((want & 1u) && state != want && join_doors_is_unheard(r->portable)) {
            ++unheard;
            continue;
        }
        if (!join_poke((uintptr_t)where, &want, 4)) {
            ++join_doors_equal;
            continue;
        }
        ++join_doors_written;
        if (named < 6u) {
            at += (size_t)snprintf(first + at, sizeof(first) - at, "%s%llx/%c:%u>%u", named ? "," : "",
                                   (unsigned long long)r->portable, r->place == JOIN_DOORS_DOCK ? 'd' : 's',
                                   state, want);
            ++named;
        }
    }
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_DOORS written=%llu equal=%llu missing=%llu odd=%llu "
                           "dropped=%llu unheard=%u first=%s\r\n",
                           (unsigned long long)join_doors_written, (unsigned long long)join_doors_equal,
                           (unsigned long long)join_doors_missing, (unsigned long long)join_doors_odd,
                           (unsigned long long)join_doors_dropped, unheard, first);
#ifndef JOIN_OWN_PLATFORM
    join_evqt_diff_write(row, n);
#else
    (void)row;
    (void)n;
#endif
}
