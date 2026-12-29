#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: SHGR, SHPW and the RCNT admission: docked ships' shield groups, ship words, reference
 * counts. Included by session/join/join_world.h only. */

/* ---- SHGR: the shield recharge groups of docked ships ---- */

/* in Rust: session/join/join_world/state.rs */
/* A container keeps a shield recharge group for each docked child that has asked for one, each stamped by
 * the client's own load: a docked ship got its group's changed time from the joiner's load. The capture
 * takes, for every container with such a list, each group's value and changed time by the container, the
 * child and the group's name: X4 has a number for it, given in the order this PC first met a name. With
 * native_gate_join_shgr (a join default) the admission writes the session's where they differ. A group the
 * joiner's load did not make cannot be made at the admission, since the engine keys it by the child only
 * once that is built. Such a record waits, and at each tick boundary join_shgr_late looks for the group
 * again: one the engine has made since, untouched, takes the session's value and time. A record waits at
 * most JOIN_SHGR_WAIT ticks. Counted in the JOIN status row (shgr=). */
static int join_shgr_on;
static uint64_t join_shgr_written, join_shgr_equal, join_shgr_missing, join_shgr_late_written,
        join_shgr_late_left, join_shgr_expired;
#define JOIN_SHGR_WAIT 216000u /* two hours of game time */
/* pad: the record's child by its runtime ID, which the load keeps: a child without a portable ID at T, such
 * as a part of a ship under construction */
#define JOIN_SHGR_RUNTIME 1u
#define JOIN_SHGR_NUMBER 8u /* above the flags: the name's number on the session's PC */
#define JOIN_SHGR_FLAGS 255u
#define JOIN_SHGR_PENDING 4096u
/* in Rust: session/join/join_world/state.rs */
static join_shgr_wait_rec join_shgr_wait[JOIN_SHGR_PENDING];
static uint32_t join_shgr_nwait;
static uint64_t join_shgr_wait_until;
#define JOIN_SHGR_LIST 0x5d8u /* a container's shield recharge groups: {begin, end} of group pointers */
#define JOIN_SHGR_SOURCE_VT 0x2b19700u /* U::ShieldRechargeSource, embedded at group +0x90 */
static int join_shgr_list(unsigned char *o, uintptr_t v[2]) {
    v[0] = v[1] = 0;
    return o && join_read(o + JOIN_SHGR_LIST, v, 16) && v[1] > v[0] && !((v[1] - v[0]) % 8u) &&
           (v[1] - v[0]) / 8u <= 4096u;
}
static unsigned char *join_shgr_group(uintptr_t at, uint64_t *ship_runtime, uint32_t *number) {
    unsigned char *g = NULL;
    uintptr_t src = 0;
    if (!join_read((void *)at, &g, 8) || !g || !join_read(g, ship_runtime, 8) ||
        !join_read(g + 8, number, 4) || !join_read(g + 0x90, &src, 8) ||
        src != (uintptr_t)X4P(JOIN_SHGR_SOURCE_VT)) {
        return NULL;
    }
    return g;
}
/* The group of the child with this runtime ID whose name has this key; pad is the record's. */
static unsigned char *join_shgr_find(unsigned char *o, uint64_t child, uint32_t key, uint32_t pad) {
    uintptr_t v[2];
    if (!join_shgr_list(o, v)) {
        return NULL;
    }
    for (uintptr_t q = v[0]; q < v[1]; q += 8u) {
        uint64_t runtime = 0;
        uint32_t number = 0, own = 0;
        unsigned char *g = join_shgr_group(q, &runtime, &number);
        if (g && runtime == child && slotw_number_key(number, &own) && own == key) {
            slotw.keys_unlike += (number << JOIN_SHGR_NUMBER) != (pad & ~JOIN_SHGR_FLAGS);
            return g;
        }
    }
    return NULL;
}
static int join_shgr_cmp(const void *a, const void *b) {
    const join_shgr_rec *x = a, *y = b;
    if (x->container != y->container) {
        return x->container < y->container ? -1 : 1;
    }
    if (x->ship != y->ship) {
        return x->ship < y->ship ? -1 : 1;
    }
    return x->key < y->key ? -1 : x->key > y->key;
}
/* One container's groups as records, under its key; with JOIN_SHGR_RUNTIME in pad, a child by its runtime ID.
 * 0: out of memory. A container is one by its vtable (join_need_is): X4's class test is true for a ship only
 * while it is not under construction. */
static int join_shgr_capture_one(join_tables *t, uint32_t *cap, unsigned char *o, uint64_t container,
                                 uint32_t pad) {
    uintptr_t v[2];
    uint32_t kind;
    if (!join_need_is(o, &kind) || !join_shgr_list(o, v)) {
        return 1;
    }
    for (uintptr_t q = v[0]; q < v[1]; q += 8u) {
        uint64_t ship_runtime = 0;
        uint32_t number = 0;
        unsigned klass = 0;
        join_shgr_rec r;
        unsigned char *g = join_shgr_group(q, &ship_runtime, &number);
        if (!g) {
            continue;
        }
        memset(&r, 0, sizeof(r));
        r.container = container;
        r.pad = pad | number << JOIN_SHGR_NUMBER;
        r.ship = join_key(ship_runtime, &klass);
        if (!r.ship && ship_runtime) {
            r.ship = ship_runtime;
#ifdef JW_PLANT_SHGRKEY
            r.pad &= ~JOIN_SHGR_FLAGS;
#else
            r.pad |= JOIN_SHGR_RUNTIME;
#endif
        } /* no portable ID yet: the runtime the load keeps */
        if (!r.ship || !join_read(g + 0x68, &r.value, 8) || !join_read(g + 0x70, &r.changed, 8)) {
            continue;
        }
        if (!slotw_number_key(number, &r.key)) {
            ++slotw.keys_unread;
            continue;
        }
        if (!JOIN_PUSH(t->shgr, t->nshgr, *cap, r)) {
            return 0;
        }
    }
    return 1;
}
static void join_capture_shgr(join_tables *t) {
    uint32_t cap = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        if (!t->ids[i].portable) {
            continue;
        }
        if (!join_shgr_capture_one(t, &cap, join_object(t->ids[i].runtime), t->ids[i].portable, 0)) {
            return;
        }
    }
    if (t->nshgr > 1) {
        qsort(t->shgr, t->nshgr, sizeof(*t->shgr), join_shgr_cmp);
    }
    {
        uint32_t k = 0;
        for (uint32_t i = 0; i < t->nshgr; i++) {
            if (k && !join_shgr_cmp(&t->shgr[k - 1], &t->shgr[i])) {
                continue;
            }
            t->shgr[k++] = t->shgr[i];
        }
        t->nshgr = k;
    }
}
static void join_admit_shgr(const join_tables *s, const join_tables *mine) {
    join_shgr_written = join_shgr_equal = join_shgr_missing = join_shgr_late_written = join_shgr_late_left =
            join_shgr_expired = 0;
    join_shgr_nwait = 0;
    join_shgr_wait_until = 0;
    if (!join_shgr_on) {
        return;
    }
    for (uint32_t i = 0; i < s->nshgr; i++) {
        const join_shgr_rec *r = &s->shgr[i];
        const uint64_t crt = join_runtime_of(mine, r->container);
        unsigned char *o = join_object(crt);
        const uint64_t want = (r->pad & JOIN_SHGR_RUNTIME) ? r->ship : join_runtime_of(mine, r->ship);
        unsigned char *hit = want ? join_shgr_find(o, want, r->key, r->pad) : NULL;
        /* a group the joiner's load did not make, or a container its lookup does not return yet: it waits */
        if (!hit && want && crt && join_shgr_nwait < JOIN_SHGR_PENDING) {
            join_shgr_wait_rec *w = &join_shgr_wait[join_shgr_nwait++];
            w->container = crt;
            w->child = want;
            w->key = r->key;
            w->pad = r->pad;
            w->value = r->value;
            w->changed = r->changed;
        }
        if (!hit) {
            ++join_shgr_missing;
            continue;
        }
        int changed = join_poke((uintptr_t)(hit + 0x68), &r->value, 8);
#ifdef JW_PLANT_SHGRTIME
        (void)r->changed;
#else
        changed |= join_poke((uintptr_t)(hit + 0x70), &r->changed, 8);
#endif
        if (changed) {
            ++join_shgr_written;
        } else {
            ++join_shgr_equal;
        }
    }
}
/* At a tick boundary on the joiner (join_boundary): SHGR's waiting records whose group the engine has made
 * since. */
static void join_shgr_late(uint64_t completed) {
    if (!join_shgr_nwait) {
        return;
    }
    if (!join_shgr_wait_until) {
        join_shgr_wait_until = completed + JOIN_SHGR_WAIT;
    }
    uint32_t k = 0;
    for (uint32_t i = 0; i < join_shgr_nwait; i++) {
        const join_shgr_wait_rec *w = &join_shgr_wait[i];
        unsigned char *hit = join_shgr_find(join_object(w->container), w->child, w->key, w->pad);
        if (!hit) {
#ifdef JW_PLANT_SHGREXP
            ++join_shgr_wait_until;
#endif
            if (completed < join_shgr_wait_until) {
                join_shgr_wait[k++] = *w;
            } else {
                ++join_shgr_expired;
            }
            continue;
        }
        double value = 1.0, changed = 1.0;
        if (join_read(hit + 0x68, &value, 8) && join_read(hit + 0x70, &changed, 8) && value == 0.0 &&
            changed == 0.0) {
#ifndef JW_PLANT_SHGRLATE
            memcpy(hit + 0x68, &w->value, 8);
#endif
            memcpy(hit + 0x70, &w->changed, 8);
            ++join_shgr_late_written;
        } else {
            ++join_shgr_late_left;
        }
    }
    join_shgr_nwait = k;
    if (!k) {
        join_shgr_wait_until = 0;
    }
}

/* ---- SHPW: ship words a load leaves at defaults (off) ---- */

/* in Rust: x4 facts (port_tail_join.facts), read by c_api.rs ship_offset */
/* Some words of a ship object differ from the load on: four floats, an int and a float, a stamp, flags and a
 * sub-object's first field. The capture takes them from every ship; with native_gate_join_shpw (off: no gain)
 * the admission writes the session's where they differ. Counted in the JOIN status row (shpw=). */
static const unsigned short join_shpw_offsets[JOIN_SHPW_WORDS] = {0x3b0, 0x3b8, 0xa10, 0xa18, 0xa78, 0xc38};
/* in Rust: session/join/join_world/state.rs */
static int join_shpw_on;
/* native_gate_join_shpw_words (experiment): which of the six words the admission writes, bit k for
 * join_shpw_offsets[k]; default all. Carrying the stamp was wrong. */
static unsigned join_shpw_mask = 0x3fu;
static uint64_t join_shpw_written, join_shpw_equal, join_shpw_missing;
/* in Rust: x4 facts (port_tail_join.facts), read by c_api.rs ship_vtable */
/* ShipXS, S, M, L, XL */
static const uint32_t join_shpw_vtables[] = {0x2b7d738u, 0x2b7feb8u, 0x2b82440u, 0x2b9bff8u, 0x2b99a88u};
static int join_shpw_type(unsigned char *o) {
    uintptr_t vt = 0;
    if (!o || !join_read(o, &vt, 8) || vt < (uintptr_t)image) {
        return 0;
    }
    for (unsigned i = 0; i < sizeof(join_shpw_vtables) / sizeof(*join_shpw_vtables); i++) {
        if (vt == (uintptr_t)X4P(join_shpw_vtables[i])) {
            return 1;
        }
    }
    return 0;
}
/* STNW (native_gate_join_stnw, default 3). The float at +0xa14 of a container, beside the traffic level
 * +0xa10 (set from the docking request lists), is a value the container's first update re-initialises from
 * the configuration when it is negative; a load leaves it at -1.0, while the session holds its running value
 * (0.0 on the session and -1.0 on the joiner on every station with docking requests; the same on ships). So
 * the joiner's first update took a branch the session's did not. SHPW's capture carries the qword +0xa10 of
 * every ship and every station (stations: that word alone); the admission writes the session's float (4
 * bytes, the level beside it untouched) on stations (mask bit 1) and ships (bit 2) where it differs. A ship
 * whose whole qword SHPW writes (with its word 2) is SHPW's. Status stnw=mask:written:equal:missing. */
#define JOIN_STNW_FLOAT 0xa14u
#define JOIN_SHPW_TRAFFIC 2u /* join_shpw_offsets[2] = +0xa10, the qword holding +0xa14 in its high half */
enum {
    JOIN_STNW_STATION = 1,
    JOIN_STNW_SHIP = 2
};
static unsigned join_stnw_mask = JOIN_STNW_STATION | JOIN_STNW_SHIP;
static uint64_t join_stnw_written, join_stnw_equal, join_stnw_missing;
static int join_stnw_kind(unsigned char *o) {
    uintptr_t vt = 0;
    if (join_shpw_type(o)) {
        return JOIN_STNW_SHIP;
    }
    return o && join_read(o, &vt, 8) && vt == (uintptr_t)X4P(JOIN_VIEWF_STATION_VT) ? JOIN_STNW_STATION : 0;
}
static int join_shpw_cmp(const void *a, const void *b) {
    uint64_t x = ((const join_shpw_rec *)a)->portable, y = ((const join_shpw_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
static void join_capture_shpw(join_tables *t) {
    uint32_t cap = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        if (!t->ids[i].portable) {
            continue;
        }
        unsigned char *o = join_object(t->ids[i].runtime);
        join_shpw_rec r;
        int ok = 1;
        const int kind = join_stnw_kind(o);
        if (!kind) {
            continue;
        }
        memset(&r, 0, sizeof(r));
        r.portable = t->ids[i].portable;
        for (unsigned k = 0; ok && k < JOIN_SHPW_WORDS; k++) {
            if (kind != JOIN_STNW_SHIP && k != JOIN_SHPW_TRAFFIC) {
                continue; /* a station: the traffic word alone */
            }
#ifdef JW_PLANT_SHPWWORD
            ok = join_read(o + join_shpw_offsets[0], &r.word[k], 8);
#else
            ok = join_read(o + join_shpw_offsets[k], &r.word[k], 8);
#endif
        }
        if (!ok) {
            continue;
        }
        if (!JOIN_PUSH(t->shpw, t->nshpw, cap, r)) {
            return;
        }
    }
    if (t->nshpw > 1) {
        qsort(t->shpw, t->nshpw, sizeof(*t->shpw), join_shpw_cmp);
    }
    {
        uint32_t k = 0;
        for (uint32_t i = 0; i < t->nshpw; i++) {
            if (k && t->shpw[k - 1].portable == t->shpw[i].portable) {
                continue;
            }
            t->shpw[k++] = t->shpw[i];
        }
        t->nshpw = k;
    }
}
static void join_admit_shpw(const join_tables *s, const join_tables *mine) {
    join_shpw_written = join_shpw_equal = join_shpw_missing = 0;
    if (!join_shpw_on) {
        return;
    }
    for (uint32_t i = 0; i < s->nshpw; i++) {
        const join_shpw_rec *r = &s->shpw[i];
        unsigned char *o = join_object(join_runtime_of(mine, r->portable));
        int changed = 0;
        const int kind = join_stnw_kind(o);
        if (kind == JOIN_STNW_STATION) {
            continue; /* STNW's */
        }
        if (kind != JOIN_STNW_SHIP) {
            ++join_shpw_missing;
            continue;
        }
        for (unsigned k = 0; k < JOIN_SHPW_WORDS; k++) {
#ifdef JW_PLANT_SHPWMASK
            join_shpw_mask = 0;
#endif
            if (join_shpw_mask >> k & 1u) {
                changed |= join_poke((uintptr_t)(o + join_shpw_offsets[k]), &r->word[k], 8);
            }
        }
        if (changed) {
            ++join_shpw_written;
        } else {
            ++join_shpw_equal;
        }
    }
}
static void join_admit_stnw(const join_tables *s, const join_tables *mine) {
    join_stnw_written = join_stnw_equal = join_stnw_missing = 0;
    if (!join_stnw_mask) {
        return;
    }
    for (uint32_t i = 0; i < s->nshpw; i++) {
        const join_shpw_rec *r = &s->shpw[i];
        unsigned char *o = join_object(join_runtime_of(mine, r->portable));
        const int kind = join_stnw_kind(o);
        const uint32_t want = (uint32_t)(r->word[JOIN_SHPW_TRAFFIC] >> 32);
        if (!kind) {
            ++join_stnw_missing;
            continue;
        }
        if (!(join_stnw_mask & (unsigned)kind)) {
            continue;
        }
        if (kind == JOIN_STNW_SHIP && join_shpw_on && (join_shpw_mask >> JOIN_SHPW_TRAFFIC & 1u)) {
            continue; /* SHPW writes the qword */
        }
        if (join_poke((uintptr_t)(o + JOIN_STNW_FLOAT), &want, 4)) {
            ++join_stnw_written;
        } else {
            ++join_stnw_equal;
        }
    }
}

/* ---- RCNT: the admission ---- */

/* The counts are compared, never written: a reference count belongs to one PC. Until 24 Dec the admission lowered
 * a count 1..4 higher than the session's to it. What a load left too many were the references of the views'
 * children VIEWK cuts out (it gives them back itself now); the rest are holders of this PC alone, and one that
 * lets go later deletes the object (C33: a message of the joiner's UI held one reference on each of 22 pieces of
 * a station part under construction; lowered to 1, all were deleted in the first step).
 * While the boot event hold (native_gate_join_hold_boot_events) keeps an event, the event still owns the
 * reference the load's PostEvent took on its source, and gives it back once delivered. The count compared is the
 * own one less those references (join_rcnt_kept_refs). Counted in the JOIN status row (rcnt_held=). */
/* session/join/join.h, behind the boot event hold */
/* the C twin's only */
static uint32_t join_rcnt_kept_refs(unsigned char *object, double now);
/* in Rust: session/join/join_world/state.rs */
static uint64_t join_rcnt_held_objects, join_rcnt_held_refs;
/* A waiting event holds a reference on its source as well (PostEvent takes it, the event's destructor gives it
 * back), and the two PCs do not wait for the same events: a load posts some of its own (two or three
 * RelationRangeChangedEvents to everything with a gun). So the counts are compared without them, the joiner's
 * queue and kept events on one side, the package's EVQT records of the object (every class is in them) on the
 * other. Counted in the JOIN status row (rcnt_events=): objects with more of them here than the session has, how
 * many references more, and objects that events alone hold on the session. */
#define JOIN_RCNT_QUEUE 0x20u /* an event source's tree of waiting events: +0x20 its first, +0x28 its size */
#define JOIN_RCNT_QUEUED_MAX 4096u /* as EVQT reads them */
#define JOIN_RCNT_EVENT_HOLDS 0x10u /* an event's handle, the source's +0x38 with the count at +8 */
/* in Rust: session/join/join_world/state.rs */
static uint64_t join_rcnt_event_objects, join_rcnt_event_refs, join_rcnt_event_alone;
/* in Rust: capture/ship_state.rs */
/* As the queue is now, by the handles: a stand-in the holds left there (join/boot_events.h) has none. UINT32_MAX,
 * more than any count, when it does not read or is longer than EVQT walks. */
static uint32_t join_rcnt_waiting(unsigned char *object) {
    unsigned char *queue = NULL, *e = NULL;
    uint64_t n = 0;
    uint32_t holding = 0;
    if (!join_read(object + JOIN_RCNT_QUEUE, &queue, 8) ||
        (queue && (!join_read(queue + 0x28, &n, 8) || !join_read(queue + 0x20, &e, 8))) ||
        n > JOIN_RCNT_QUEUED_MAX) {
        return UINT32_MAX;
    }
    for (; n; n--, e = join_evq_next(e)) {
        unsigned char *event = NULL, *holds = NULL;
        if (!e || !join_read(e + 0x28, &event, 8) || !event ||
            !join_read(event + JOIN_RCNT_EVENT_HOLDS, &holds, 8)) {
            return UINT32_MAX;
        }
#ifdef JW_PLANT_RCNTSTANDIN
        holds = object + 0x38;
#endif
        holding += holds == object + 0x38;
    }
    /* nothing is due before the game's time began: every kept event with a first reference here */
    return holding + join_rcnt_kept_refs(object, -1.0);
}
static uint32_t join_rcnt_session_waiting(const join_tables *s, uint64_t portable) {
    uint32_t lo = 0, hi = s->nevqt, n = 0;
    while (lo < hi) {
        const uint32_t mid = lo + (hi - lo) / 2u;
        if (s->evqt[mid].portable < portable) {
            lo = mid + 1u;
        } else {
            hi = mid;
        }
    }
    for (; lo < s->nevqt && s->evqt[lo].portable == portable; lo++) {
        n += !s->evqt[lo].flags; /* a PAYLOAD record belongs to another source's event */
    }
    return n;
}
static void join_admit_rcnt(const join_tables *s, const join_tables *mine) {
    join_rcnt_higher = join_rcnt_equal = join_rcnt_kept = join_rcnt_missing = 0;
    join_rcnt_held_objects = join_rcnt_held_refs = 0;
    join_rcnt_event_objects = join_rcnt_event_refs = join_rcnt_event_alone = 0;
    if (!join_rcnt_on) {
        return;
    }
    double now;
    memcpy(&now, &s->gate.game, 8);
    for (uint32_t i = 0; i < s->nrcnt; i++) {
        const join_rcnt_rec *r = &s->rcnt[i];
        unsigned char *o = NULL;
        for (uint32_t k = 0; k < mine->nids && !o; k++) {
            if (mine->ids[k].portable == r->portable) {
                o = join_object(mine->ids[k].runtime);
            }
        }
        uint32_t own = 0;
        if (!join_rcnt_type(o) || !join_read(o + 0x40, &own, 4)) {
            ++join_rcnt_missing;
            continue;
        }
        /* a kept boot event's reference goes with its event, not here */
        const uint32_t held = join_rcnt_kept_refs(o, now);
        if (held) {
            ++join_rcnt_held_objects;
            join_rcnt_held_refs += held;
        }
#ifdef JW_PLANT_RCNTEVENT
        const uint32_t waiting = held, theirs = 0;
#else
        const uint32_t waiting = join_rcnt_waiting(o), theirs = join_rcnt_session_waiting(s, r->portable);
#endif
        if (own < waiting || r->count < theirs) {
            ++join_rcnt_kept; /* the events alone hold more, or the queue is not known */
            continue;
        }
        if (waiting > theirs) {
            ++join_rcnt_event_objects;
            join_rcnt_event_refs += waiting - theirs;
        }
        own -= waiting;
        const uint32_t want = r->count - theirs;
        join_rcnt_event_alone += !want;
        if (own == want) {
            ++join_rcnt_equal;
        } else if (own > want) {
            ++join_rcnt_higher;
#ifdef JW_PLANT_RCNTLOWER
            InterlockedExchangeAdd((volatile LONG *)(o + 0x40), -(LONG)(own - want));
#endif
        } else {
            ++join_rcnt_kept;
        }
    }
}
#endif
