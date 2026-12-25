#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: IKV, ANIS and ANIL: skeleton joints and part animations. Included by
 * session/join/join_world.h only. */

/* ---- IKV: the skeletons' IK joints ---- */

/* A joint moves toward a target at a limited rate. A load leaves every joint at value 0, rate 0 and the
 * load's time, so the weapon frames a request check aims from sat at the rest pose on the joiner. IKV carries
 * each joint's value, time, rate and target; the admission writes them where the joiner's skeleton has the
 * same joint. Counted in the JOIN status row (ikv=, ikv_refused=). */
#define JOIN_IKV_CONTAINER 0x208u
#define JOIN_IKV_SKELETON 0x48u
#define JOIN_IKV_GROUP_VEC 0x10u
#define JOIN_IKV_JOINT 0x680u
#define JOIN_IKV_VBT 0x2c450c0u
#define JOIN_IKV_AT 0x08u
/* in Rust: session/join/join_world/state.rs */
static uint64_t join_ikv_written, join_ikv_equal, join_ikv_missing, join_ikv_shape;
typedef void (*join_ikv_visit)(void *ctx, uint16_t group, uint16_t joint, unsigned char *at);
/* in Rust: session/join/join_world/state.rs */
/* The last refusal: why (1 the group vector unreadable, 2 its size, 3 a group's joint array, 4 a joint's
 * vbtable) and what was seen there; the status lists the first few. */
static unsigned join_ikv_why;
static uintptr_t join_ikv_seen;
static char join_ikv_refused[320] = "-";
/* in Rust: session/join/join_world/animation_capture.rs */
/* Calls visit for each joint of an object's skeleton. 0: no skeleton; 1: walked; -1: a shape the walk does
 * not know, found before any visit. */
static int join_ikv_walk(unsigned char *object, join_ikv_visit visit, void *ctx) {
    unsigned char *container = NULL, *skeleton = NULL;
    uintptr_t gv[2] = {0, 0};
    if (!object || !join_read(object + JOIN_IKV_CONTAINER, &container, 8) || !container ||
        !join_read(container + JOIN_IKV_SKELETON, &skeleton, 8) || !skeleton) {
        return 0;
    }
    if (!join_read(skeleton + JOIN_IKV_GROUP_VEC, gv, 16)) {
        join_ikv_why = 1;
        join_ikv_seen = 0;
        return -1;
    }
    if (gv[0] == gv[1]) {
        return 0;
    }
    if (gv[1] < gv[0] || (gv[1] - gv[0]) % 0x18u || (gv[1] - gv[0]) / 0x18u > JOIN_IKV_GROUPS) {
        join_ikv_why = 2;
        join_ikv_seen = gv[1] - gv[0];
        return -1;
    }
    for (int pass = 0; pass < 2; pass++) { /* the first pass checks the whole skeleton, the second visits */
        for (uintptr_t g = gv[0]; g < gv[1]; g += 0x18u) {
            uintptr_t jb[2] = {0, 0};
            if (!join_read((void *)g, jb, 16) || jb[1] < jb[0] || (jb[1] - jb[0]) % JOIN_IKV_JOINT ||
                (jb[1] - jb[0]) / JOIN_IKV_JOINT > JOIN_IKV_JOINTS) {
                join_ikv_why = 3;
                join_ikv_seen = jb[1] - jb[0];
                return -1;
            }
            for (uintptr_t j = jb[0]; j < jb[1]; j += JOIN_IKV_JOINT) {
                uintptr_t vbt = 0;
                if (!pass) {
                    if (!join_read((void *)j, &vbt, 8) || vbt != (uintptr_t)X4P(JOIN_IKV_VBT)) {
                        join_ikv_why = 4;
                        join_ikv_seen =
                                vbt >= (uintptr_t)image && X4R(vbt) < JOIN_FLIGHT_IMAGE ? X4R(vbt) : vbt;
                        return -1;
                    }
                    continue;
                }
                visit(ctx, (uint16_t)((g - gv[0]) / 0x18u), (uint16_t)((j - jb[0]) / JOIN_IKV_JOINT),
                      (unsigned char *)j);
            }
        }
    }
    return 1;
}
typedef struct {
    join_tables *t;
    uint32_t *cap;
    uint64_t portable;
    int full;
} join_ikv_capture_ctx;
static void join_ikv_capture_one(void *ctx, uint16_t group, uint16_t joint, unsigned char *at) {
    join_ikv_capture_ctx *c = (join_ikv_capture_ctx *)ctx;
    join_ikv_rec r;
    if (c->full) {
        return;
    }
    memset(&r, 0, sizeof(r));
    r.portable = c->portable;
    r.group = group;
    r.joint = joint;
    if (!join_read(at + JOIN_IKV_AT, r.state, JOIN_IKV_STATE)) {
        return;
    }
    if (!JOIN_PUSH(c->t->ikv, c->t->nikv, *c->cap, r)) {
        c->full = 1;
    }
}
static int join_ikv_cmp(const void *a, const void *b) {
    const join_ikv_rec *x = (const join_ikv_rec *)a, *y = (const join_ikv_rec *)b;
    if (x->portable != y->portable) {
        return x->portable < y->portable ? -1 : 1;
    }
    if (x->group != y->group) {
        return x->group < y->group ? -1 : 1;
    }
    return x->joint < y->joint ? -1 : x->joint > y->joint;
}
static void join_capture_ikv(join_tables *t) {
    uint32_t cap = 0;
    join_ikv_capture_ctx c = {t, &cap, 0, 0};
    for (uint32_t i = 0; i < t->nids && !c.full; i++) {
        if (!t->ids[i].portable) {
            continue;
        }
        c.portable = t->ids[i].portable;
        (void)join_ikv_walk(join_object(t->ids[i].runtime), join_ikv_capture_one, &c);
    }
    if (t->nikv > 1) {
        qsort(t->ikv, t->nikv, sizeof(*t->ikv), join_ikv_cmp);
    }
}
typedef struct {
    const join_tables *s;
    uint64_t portable;
} join_ikv_admit_ctx;
static void join_ikv_admit_one(void *ctx, uint16_t group, uint16_t joint, unsigned char *at) {
    const join_ikv_admit_ctx *c = (const join_ikv_admit_ctx *)ctx;
    const join_ikv_rec key = {c->portable, group, joint, 0, {0}};
    uint32_t lo = 0, hi = c->s->nikv;
    unsigned char own[JOIN_IKV_STATE];
    while (lo < hi) {
        uint32_t mid = lo + (hi - lo) / 2u;
        if (join_ikv_cmp(&c->s->ikv[mid], &key) < 0) {
            lo = mid + 1u;
        } else {
            hi = mid;
        }
    }
    if (lo >= c->s->nikv || join_ikv_cmp(&c->s->ikv[lo], &key)) {
        ++join_ikv_missing;
        return;
    }
    if (!join_read(at + JOIN_IKV_AT, own, JOIN_IKV_STATE)) {
        ++join_ikv_missing;
        return;
    }
    if (!memcmp(own, c->s->ikv[lo].state, JOIN_IKV_STATE)) {
        ++join_ikv_equal;
        return;
    }
    if (join_poke((uintptr_t)(at + JOIN_IKV_AT), c->s->ikv[lo].state, JOIN_IKV_STATE)) {
        ++join_ikv_written;
    } else {
        ++join_ikv_equal;
    }
}
static void join_admit_ikv(const join_tables *s, const join_tables *mine) {
    join_ikv_admit_ctx c = {s, 0};
    size_t at = 0;
    join_ikv_written = join_ikv_equal = join_ikv_missing = join_ikv_shape = 0;
    join_ikv_refused[0] = '-';
    join_ikv_refused[1] = 0;
    for (uint32_t i = 0; i < mine->nids; i++) {
        if (!mine->ids[i].portable) {
            continue;
        }
        c.portable = mine->ids[i].portable;
        unsigned char *o = join_object(mine->ids[i].runtime);
        if (join_ikv_walk(o, join_ikv_admit_one, &c) >= 0) {
            continue;
        }
        if (++join_ikv_shape <= 8u && at + 64u < sizeof(join_ikv_refused)) { /* portable/type RVA/why/seen */
            uintptr_t vt = 0;
            if (!join_read(o, &vt, 8) || vt < (uintptr_t)image || X4R(vt) >= JOIN_FLIGHT_IMAGE) {
                vt = (uintptr_t)image;
            }
            at += (size_t)snprintf(join_ikv_refused + at, sizeof(join_ikv_refused) - at, "%s%llx/%x/%u/%llx",
                                   at ? "," : "", (unsigned long long)c.portable, (unsigned)(X4R(vt)),
                                   join_ikv_why, (unsigned long long)join_ikv_seen);
        }
    }
}

/* ---- ANIS: the part animation sequences ---- */

/* A save keeps an animation unit's state and no time, and a load's unit queues the state's stage from the
 * load's time. So a sequence the session started before T ran from another time on the joiner, and what is
 * computed from it came at another tick. ANIS carries, per made sequence with a unit, its start, offset and
 * limit, and what identifies its queue: the count, the first stage's key, a signature of every stage's key.
 * With native_gate_join_anis (a join default) the admission writes the three words where the queue is the
 * same; another queue is counted and left. Counted in the JOIN status row (anis=, anis_cap=, anis_kinds=,
 * anis_shape=). */
#define JOIN_ANIS_CONTAINER 0x208u
#define JOIN_ANIS_SEQ 0x90u
#define JOIN_ANIS_UNIT_VT 0x2c80090u
#define JOIN_ANIS_PARTS 4096u
#define JOIN_ANIS_STAGES 64u
#define JOIN_ANIS_LISTENERS 16u
/* in Rust: session/join/join_world/state.rs */
static int join_anis_on;
static uint64_t join_anis_apart, join_anis_written, join_anis_equal, join_anis_missing, join_anis_shape,
        join_anis_absent, join_anis_kind[5];
static char join_anis_refused[448] = "-";
/* in Rust: session/join/join_world/animation_capture.rs */
/* A made sequence with its unit as a record (portable and part are the caller's); 0: not one, or a shape this
 * does not know. *unit_out: its unit. */
static int join_anis_read_unit(unsigned char *seq, join_anis_rec *r, unsigned char **unit_out) {
    unsigned char raw[JOIN_ANIS_SEQ];
    uintptr_t tmpl = 0, unit = 0, data = 0, vt = 0, back = 0, tb = 0, te = 0, stages[JOIN_ANIS_STAGES];
    uint64_t cap = 0, count = 0;
    if (!join_read(seq, raw, sizeof(raw)) || !(raw[0x88] & 1u)) {
        return 0;
    }
    memcpy(&tmpl, raw + 0x48, 8);
    memcpy(&unit, raw + 0x50, 8);
    memcpy(&cap, raw + 0x30, 8);
    memcpy(&count, raw + 0x38, 8);
    if (!tmpl || !unit || count > JOIN_ANIS_STAGES || (cap == 4u && count > 4u)) {
        return 0;
    }
    if (!join_read((void *)unit, &vt, 8) || vt != (uintptr_t)X4P(JOIN_ANIS_UNIT_VT) ||
        !join_read((unsigned char *)unit + 8, &back, 8) || back != (uintptr_t)seq) {
        return 0;
    }
    if (count && cap == 4u) {
        memcpy(stages, raw + 0x10, (size_t)count * 8u);
    } else if (count) {
        memcpy(&data, raw + 0x10, 8);
        if (!data || !join_read((void *)data, stages, (size_t)count * 8u)) {
            return 0;
        }
    }
    if (!join_read((unsigned char *)tmpl + 0x28, &tb, 8) ||
        !join_read((unsigned char *)tmpl + 0x30, &te, 8)) {
        return 0;
    }
    uint32_t sig = 0x811c9dc5u;
    r->first = UINT32_MAX;
    memset(r->keys, 0, sizeof(r->keys));
    for (uint64_t i = 0; i < count; i++) {
        uint32_t index = UINT32_MAX;
        uint64_t key = 0;
        if (stages[i] >= tb && stages[i] < te && !((stages[i] - tb) & 0xffu)) {
            index = (uint32_t)((stages[i] - tb) >> 8);
        }
        if (!stages[i] || !join_read((void *)stages[i], &key, 8)) {
            return 0;
        }
        if (!i) {
            r->first = index;
        }
        if (i < JOIN_ANIS_KEYS) {
            r->keys[i] = key;
        }
        sig = (sig ^ (uint32_t)key) * 0x01000193u;
        sig = (sig ^ (uint32_t)(key >> 32)) * 0x01000193u;
    }
    r->stages = (uint16_t)count;
    r->flags = raw[0x88];
    r->sig = sig;
    r->state = r->next = 0;
    r->pending = 0;
    {
        uintptr_t state = 0, pv[2] = {0, 0};
        if (join_read((unsigned char *)unit + 0x28, &state, 8) && state) {
            (void)join_read((void *)state, &r->state, 8);
        }
        state = 0;
        if (join_read((unsigned char *)unit + 0x30, &state, 8) && state) {
            (void)join_read((void *)state, &r->next, 8);
        }
        if (join_read((unsigned char *)unit + 0x40, pv, 16) && pv[1] >= pv[0]) {
            r->pending = (uint8_t)((pv[1] - pv[0]) / 8u > 255u ? 255u : (pv[1] - pv[0]) / 8u);
        }
    }
    memcpy(&r->start, raw + 0x08, 8);
    memcpy(&r->w70, raw + 0x70, 8);
    r->w70 = r->w70 != 0;
    memcpy(&r->w78, raw + 0x78, 8);
    memcpy(&r->w80, raw + 0x80, 8);
    if (unit_out) {
        *unit_out = (unsigned char *)unit;
    }
    return 1;
}
static int join_anis_read(unsigned char *seq, join_anis_rec *r) {
    return join_anis_read_unit(seq, r, NULL);
}
typedef void (*join_anis_visit)(void *ctx, uint32_t part, unsigned char *seq);
/* in Rust: session/join/join_world/animation_capture.rs */
/* Every sequence of an object's array; 0: it has none, -1: an array this does not know. */
static int join_anis_walk(unsigned char *object, join_anis_visit visit, void *ctx) {
    uintptr_t container = 0, v[2] = {0, 0};
    if (!object || !join_read(object + JOIN_ANIS_CONTAINER, &container, 8) || !container) {
        return 0;
    }
    if (!join_read((void *)container, v, 16) || v[1] < v[0] || (v[1] - v[0]) % JOIN_ANIS_SEQ ||
        (v[1] - v[0]) / JOIN_ANIS_SEQ > JOIN_ANIS_PARTS) {
        return -1;
    }
    for (uintptr_t s = v[0]; s < v[1]; s += JOIN_ANIS_SEQ) {
        visit(ctx, (uint32_t)((s - v[0]) / JOIN_ANIS_SEQ), (unsigned char *)s);
    }
    return v[1] > v[0];
}
typedef struct {
    join_tables *t;
    uint32_t *cap, *lcap;
    uint64_t portable;
    int full;
} join_anis_capture_ctx;
/* A listener waiting in a unit, as a record: its class, whom it is for (+0x18) and its flag. */
static join_anil_rec join_anil_read(uintptr_t at, uint64_t portable, uint32_t part, uintptr_t place) {
    uintptr_t listener = 0, vt = 0;
    uint64_t target = 0;
    unsigned klass = 0;
    join_anil_rec l;
    memset(&l, 0, sizeof(l));
    l.portable = portable;
    l.part = part;
    l.place = (uint16_t)place;
    if (join_read((void *)at, &listener, 8) && listener && join_read((void *)listener, &vt, 8) &&
        vt >= (uintptr_t)image && X4R(vt) < JOIN_FLIGHT_IMAGE) {
        l.cls = (uint32_t)(X4R(vt));
        if (join_read((unsigned char *)listener + 0x18, &target, 8) && target) {
            l.target = join_key(target, &klass);
        }
        (void)join_read((unsigned char *)listener + join_anit_flag_at(l.cls), &l.flag, 1);
    }
    return l;
}
static void join_anis_capture_one(void *ctx, uint32_t part, unsigned char *seq) {
    join_anis_capture_ctx *c = (join_anis_capture_ctx *)ctx;
    join_anis_rec r;
    unsigned char *unit = NULL;
    uintptr_t pv[2] = {0, 0};
    if (c->full) {
        return;
    }
    memset(&r, 0, sizeof(r));
    if (!join_anis_read_unit(seq, &r, &unit)) {
        return;
    }
    r.portable = c->portable;
    r.part = part;
    if (!JOIN_PUSH(c->t->anis, c->t->nanis, *c->cap, r)) {
        c->full = 1;
        return;
    }
    /* ANIL: the listeners waiting in the unit, in order */
    if (!r.pending || !join_read(unit + 0x40, pv, 16) || pv[1] < pv[0]) {
        return;
    }
    for (uintptr_t p = pv[0]; p < pv[1] && (p - pv[0]) / 8u < JOIN_ANIS_LISTENERS; p += 8) {
        const join_anil_rec l = join_anil_read(p, c->portable, part, (p - pv[0]) / 8u);
        if (!JOIN_PUSH(c->t->anil, c->t->nanil, *c->lcap, l)) {
            c->full = 1;
            return;
        }
    }
}
static int join_anis_cmp(const void *a, const void *b) {
    const join_anis_rec *x = (const join_anis_rec *)a, *y = (const join_anis_rec *)b;
    if (x->portable != y->portable) {
        return x->portable < y->portable ? -1 : 1;
    }
    return x->part < y->part ? -1 : x->part > y->part;
}
static int join_anil_cmp(const void *a, const void *b) {
    const join_anil_rec *x = (const join_anil_rec *)a, *y = (const join_anil_rec *)b;
    if (x->portable != y->portable) {
        return x->portable < y->portable ? -1 : 1;
    }
    if (x->part != y->part) {
        return x->part < y->part ? -1 : 1;
    }
    return x->place < y->place ? -1 : x->place > y->place;
}
/* The first record of a unit's listeners in ANIL; nanil: none is at or behind it. */
static uint32_t join_anil_first(const join_tables *s, uint64_t portable, uint32_t part) {
    join_anil_rec key;
    uint32_t lo = 0, hi = s->nanil;
    memset(&key, 0, sizeof(key));
    key.portable = portable;
    key.part = part;
    while (lo < hi) {
        const uint32_t mid = lo + (hi - lo) / 2u;
        if (join_anil_cmp(&s->anil[mid], &key) < 0) {
            lo = mid + 1u;
        } else {
            hi = mid;
        }
    }
    return lo;
}
static void join_doors_capture(join_tables *t, uint32_t *cap); /* capture/dock_doors.h */
static void join_capture_anis(join_tables *t) {
    uint32_t cap = 0, lcap = 0;
    join_anis_capture_ctx c = {t, &cap, &lcap, 0, 0};
    for (uint32_t i = 0; i < t->nids && !c.full; i++) {
        if (!t->ids[i].portable) {
            continue;
        }
        c.portable = t->ids[i].portable;
        (void)join_anis_walk(join_object(t->ids[i].runtime), join_anis_capture_one, &c);
    }
    if (!c.full) {
        join_doors_capture(t, &lcap);
    }
    if (t->nanis > 1) {
        qsort(t->anis, t->nanis, sizeof(*t->anis), join_anis_cmp);
    }
    if (t->nanil > 1) {
        qsort(t->anil, t->nanil, sizeof(*t->anil), join_anil_cmp);
    }
}

/* ---- ANIS state and ANIL: the units' states and waiting listeners ---- */

/* native_gate_join_anis_state, a join default. A unit is a state machine: its state, the state it enters
 * next, and listeners waiting for a state. A ship docking at T had its cockpit closed and a listener waiting
 * on the session, which asked for a nav rebuild when the cockpit opened; the joiner's load treated the ship
 * as docked and made no listener. Where a unit's state, next state or queue differs, the admission gives it
 * the session's: the state through X4's own two calls as the unit's import makes them, the queue's stages by
 * key through X4's append (at most JOIN_ANIS_KEYS), the next state, flag bit 2 and the times. Where the
 * session's unit has listeners waiting and the joiner's others, it makes them as X4 does (ANIL); the joiner's
 * own go first, if all are of the classes made here. Counted in the JOIN status row (anis_state=, anis_why=,
 * anil=, anil_cap=). */
#define JOIN_ANIS_STATE_SET 0x116a1f0u
#define JOIN_ANIS_LISTENERS_OFF 0x999ef0u
#define JOIN_ANIS_QUEUE_PUSH 0xcb8c0u
#define JOIN_ANIL_PUSH 0x116a4e0u
#define JOIN_ANIL_COCKPIT_VT 0x2c78290u
#define JOIN_ANIL_COCKPIT_CTOR 0x116e130u
#define JOIN_ANIL_FENCE_VT 0x2c7a628u
#define JOIN_ANIL_FENCE_CTOR 0x116e5e0u
#define JOIN_ANIL_ACTIVATION_CTOR 0x116e510u /* (listener, ship, opens) */
#define JOIN_ANIL_SIZE 0x28u
/* The constructor of a class made here with (listener, target, flag); a dock door's takes its container too
 * (capture/dock_doors.h). */
static uint32_t join_anil_ctor(uint32_t cls) {
    return cls == JOIN_ANIL_FENCE_VT          ? JOIN_ANIL_FENCE_CTOR
           : cls == JOIN_ANIT_ACTIVATION_VT ? JOIN_ANIL_ACTIVATION_CTOR
                                            : JOIN_ANIL_COCKPIT_CTOR;
}
/* capture/dock_doors.h */
static unsigned char *join_doors_container(const join_tables *s, const join_tables *mine, uint64_t door);
static unsigned char *join_doors_make_native(unsigned char *door, unsigned char *container, unsigned flag);
static void join_doors_unheard(uint64_t portable, uint32_t cls);
static unsigned char *(*join_doors_make)(unsigned char *, unsigned char *, unsigned) =
        join_doors_make_native; /* tests replace it */
/* in Rust: session/join/join_world/state.rs */
static int join_anis_state_on;
static uint64_t join_anis_restated, join_anis_requeued, join_anis_unplaced, join_anis_drift, join_anis_ids,
        join_anis_why[5], join_anil_made, join_anil_equal, join_anil_unknown, join_anil_conflict;
static uint64_t join_doors_dropped; /* the joiner's own waiting listeners taken away (row JOIN_DOORS) */
static uint32_t join_doors_unheard_n; /* capture/dock_doors.h */
/* in Rust: native_calls.rs */
static void join_anis_set_native(unsigned char *owner, unsigned char *unit, unsigned char *state) {
#ifdef JW_PLANT_R10_STATE
    owner = unit;
#endif
    ((void (*)(void *, void *))(void *)(X4P(JOIN_ANIS_LISTENERS_OFF)))(owner, unit + 0x10);
    ((void (*)(void *, void *, int))(void *)(X4P(JOIN_ANIS_STATE_SET)))(unit, state, 1);
}
typedef void (*join_anis_set_fn)(unsigned char *, unsigned char *, unsigned char *);
#endif
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/state.rs */
static join_anis_set_fn join_anis_set = join_anis_set_native; /* tests replace it */
#endif /* X4MP_RUST_JOIN_WORLD */
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: native_calls.rs */
static void join_anis_push_native(unsigned char *seq, uintptr_t stage) {
    ((void (*)(void *, void *))(void *)(X4P(JOIN_ANIS_QUEUE_PUSH)))(seq + 0x10, &stage);
}
typedef void (*join_anis_push_fn)(unsigned char *, uintptr_t);
#endif
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/state.rs */
static join_anis_push_fn join_anis_push = join_anis_push_native; /* tests replace it */
static void *join_fobj_alloc_native(size_t n); /* below (FOBJ): SMem::Allocate */
#endif /* X4MP_RUST_JOIN_WORLD */
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: native_calls.rs */
static int join_anil_make_native(unsigned char *unit, uint32_t cls, unsigned char *target, unsigned flag) {
#ifdef JW_PLANT_R10_CLASS
    cls = JOIN_ANIL_COCKPIT_VT;
#endif
    const uint32_t ctor = join_anil_ctor(cls);
    void *listener = join_fobj_alloc_native(JOIN_ANIL_SIZE);
    if (!listener) {
        return 0;
    }
    ((void *(*)(void *, void *, unsigned char))(void *)(X4P(ctor)))(listener, target, (unsigned char)flag);
    ((unsigned char (*)(void *, void *))(void *)(X4P(JOIN_ANIL_PUSH)))(unit, listener);
    return 1;
}
/* A listener made elsewhere (a dock door's) into the unit's waiting list. */
static void join_anil_push_native(unsigned char *unit, unsigned char *listener) {
    ((unsigned char (*)(void *, void *))(void *)(X4P(JOIN_ANIL_PUSH)))(unit, listener);
}
static void (*join_anil_push)(unsigned char *, unsigned char *) = join_anil_push_native; /* tests replace it */
static void join_anil_free_native(unsigned char *listener) {
    void **vt = *(void ***)listener;
    ((void (*)(void *, int))vt[0])(listener, 1);
}
static void (*join_anil_free)(unsigned char *) = join_anil_free_native; /* tests replace it */
typedef int (*join_anil_make_fn)(unsigned char *, uint32_t, unsigned char *, unsigned);
#endif
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/state.rs */
static join_anil_make_fn join_anil_make = join_anil_make_native; /* tests replace it */
#endif /* X4MP_RUST_JOIN_WORLD */
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/animation_capture.rs */
/* A state of the unit's by its key; NULL: none. */
static unsigned char *join_anis_state_of(unsigned char *unit, uint64_t key) {
    uintptr_t list = 0, v[2] = {0, 0};
    if (!key || !join_read(unit + 0x38, &list, 8) || !list || !join_read((void *)list, v, 16) ||
        v[1] < v[0] || (v[1] - v[0]) / 8u > 1024u) {
        return NULL;
    }
    for (uintptr_t p = v[0]; p < v[1]; p += 8) {
        uintptr_t s = 0;
        uint64_t k = 0;
        if (join_read((void *)p, &s, 8) && s && join_read((void *)s, &k, 8) && k == key) {
            return (unsigned char *)s;
        }
    }
    return NULL;
}
/* A stage of the sequence's template by its key; 0: none. */
static uintptr_t join_anis_stage_of(unsigned char *seq, uint64_t key) {
    uintptr_t tmpl = 0, tb = 0, te = 0;
    if (!key || !join_read(seq + 0x48, &tmpl, 8) || !tmpl ||
        !join_read((unsigned char *)tmpl + 0x28, &tb, 8) ||
        !join_read((unsigned char *)tmpl + 0x30, &te, 8) || te < tb || ((te - tb) & 0xffu) ||
        (te - tb) >> 8 > 4096u) {
        return 0;
    }
    for (uintptr_t s = tb; s < te; s += 0x100u) {
        uint64_t k = 0;
        if (join_read((void *)s, &k, 8) && k == key) {
            return s;
        }
    }
    return 0;
}
/* The session's start and limits on a sequence; the cache and +0x70 cleared, as X4's start setter leaves
 * them. */
static void join_anis_write_times(unsigned char *seq, const join_anis_rec *r) {
    static const uint64_t none = 0xbff0000000000000ull, zero = 0;
    (void)join_poke((uintptr_t)(seq + 0x08), &r->start, 8);
    (void)join_poke((uintptr_t)(seq + 0x70), &zero, 8);
    (void)join_poke((uintptr_t)(seq + 0x78), &r->w78, 8);
    (void)join_poke((uintptr_t)(seq + 0x80), &r->w80, 8);
    (void)join_poke((uintptr_t)(seq + 0x68), &none, 8);
}
/* The session's state, next state and queue on a unit of the joiner's; 0: it cannot take them (nothing
 * written). */
static int join_anis_restate(unsigned char *owner, unsigned char *seq, unsigned char *unit,
                             const join_anis_rec *own, const join_anis_rec *r) {
    unsigned char *state = NULL, *next = NULL, *now = NULL;
    uintptr_t stage[JOIN_ANIS_KEYS];
    if (!owner || r->stages > JOIN_ANIS_KEYS) {
        ++join_anis_why[0];
        return 0;
    }
    if (!r->state && own->state) {
        ++join_anis_why[1];
        return 0;
    }
    if (r->state && !(state = join_anis_state_of(unit, r->state))) {
        ++join_anis_why[2];
        return 0;
    }
    if (r->next && !(next = join_anis_state_of(unit, r->next))) {
        ++join_anis_why[3];
        return 0;
    }
    for (unsigned i = 0; i < r->stages; i++) {
        if (!(stage[i] = join_anis_stage_of(seq, r->keys[i]))) {
            ++join_anis_why[4];
            return 0;
        }
    }
    if (state && own->state != r->state) {
        const unsigned long long before = RID_JOIN_ALLOCS;
        join_ids_admit_load = 1;
        join_anis_set(owner, unit, state);
        join_ids_admit_load = 0;
        join_anis_ids += RID_JOIN_ALLOCS - before;
        ++join_anis_restated;
        if (!join_read(unit + 0x28, &now, 8) || now != state) {
            ++join_anis_drift;
        }
    }
    {
        const uint64_t none = 0;
        /* The queue emptied, as X4 empties a finished one, and filled in the session's order. */
        unsigned char flags = 0;
        (void)join_poke((uintptr_t)(seq + 0x38), &none, 8);
        for (unsigned i = 0; i < r->stages; i++) {
            join_anis_push(seq, stage[i]);
        }
        if (join_read(seq + 0x88, &flags, 1)) {
            flags = (unsigned char)((flags & ~4u) | (r->flags & 4u));
            (void)join_poke((uintptr_t)(seq + 0x88), &flags, 1);
        }
    }
    (void)join_poke((uintptr_t)(unit + 0x30), &next, 8);
    join_anis_write_times(seq, r);
    ++join_anis_requeued;
    return 1;
}
typedef struct {
    const join_tables *s, *mine;
    uint64_t portable;
    unsigned char *object;
    size_t at;
    uint64_t matched;
} join_anis_admit_ctx;
/* The joiner's own waiting listeners off a unit, if all are of the classes made here; 0: they stay. */
static int join_anil_drop(unsigned char *unit) {
    uintptr_t v[2];
    unsigned char *own[JOIN_ANIS_LISTENERS];
    unsigned n = 0;
    if (!join_read(unit + 0x40, v, 16) || v[1] < v[0] || (v[1] - v[0]) / 8u > JOIN_ANIS_LISTENERS) {
        return 0;
    }
    for (uintptr_t p = v[0]; p < v[1]; p += 8, n++) {
        uintptr_t vt = 0;
        if (!join_read((void *)p, &own[n], 8) || !own[n] || !join_read(own[n], &vt, 8) || vt < (uintptr_t)image ||
            X4R(vt) >= JOIN_FLIGHT_IMAGE || !join_anit_class((uint32_t)X4R(vt))) {
            return 0;
        }
    }
    (void)join_poke((uintptr_t)(unit + 0x48), &v[0], 8);
    for (unsigned k = 0; k < n; k++) {
        join_anil_free(own[k]);
        ++join_doors_dropped;
    }
    return 1;
}
/* The unit's own waiting listeners, as many as the session's, are of the same classes for the same objects. A package
 * without their records says nothing against them. */
static int join_anil_same(const join_anis_admit_ctx *c, uint32_t part, const unsigned char *unit, unsigned n) {
    const uint32_t first = join_anil_first(c->s, c->portable, part);
    uintptr_t v[2];
    if (!join_read(unit + 0x40, v, 16) || (uint64_t)first + n > c->s->nanil ||
        c->s->anil[first + n - 1u].portable != c->portable || c->s->anil[first + n - 1u].part != part) {
        return 1;
    }
    for (unsigned k = 0; k < n; k++) {
        const join_anil_rec own = join_anil_read(v[0] + k * 8u, c->portable, part, k);
        if (memcmp(&own, &c->s->anil[first + k], sizeof(own))) {
            return 0;
        }
    }
    return 1;
}
/* The session's waiting listeners on a unit that has none, or other ones. */
static void join_anil_admit(const join_anis_admit_ctx *c, uint32_t part, unsigned char *unit,
                            unsigned own_pending, const join_anis_rec *r) {
    if (!r->pending && !own_pending) {
        return;
    }
    if (own_pending == r->pending && (!join_anis_state_on || join_anil_same(c, part, unit, own_pending))) {
        join_anil_equal += own_pending;
        return;
    }
    const int refused = !join_anis_state_on || (own_pending && !join_anil_drop(unit));
    join_anil_conflict += refused;
    uint32_t lo = join_anil_first(c->s, c->portable, part);
    for (; lo < c->s->nanil && c->s->anil[lo].portable == c->portable && c->s->anil[lo].part == part; lo++) {
        const join_anil_rec *l = &c->s->anil[lo];
        if (refused) {
            join_doors_unheard(l->target, l->cls);
            continue;
        }
        unsigned char *target = l->target ? join_object(join_runtime_of(c->mine, l->target)) : NULL;
        const int door = l->cls == JOIN_ANIT_DOOR_VT;
        unsigned char *const container = door && target ? join_doors_container(c->s, c->mine, l->target) : NULL;
        if (!join_anit_class(l->cls) || !target || (door && !container)) {
            ++join_anil_unknown;
            join_doors_unheard(l->target, l->cls);
            continue;
        }
        const unsigned long long before = RID_JOIN_ALLOCS;
        join_ids_admit_load = 1;
        int made;
        if (door) {
            unsigned char *const listener = join_doors_make(target, container, l->flag);
            made = listener != NULL;
            if (made) {
                join_anil_push(unit, listener);
            }
        } else {
            made = join_anil_make(unit, l->cls, target, l->flag);
        }
        join_ids_admit_load = 0;
        join_anis_ids += RID_JOIN_ALLOCS - before;
        if (made) {
            ++join_anil_made;
        } else {
            ++join_anil_unknown;
            join_doors_unheard(l->target, l->cls);
        }
    }
}
static void join_anis_admit_one(void *ctx, uint32_t part, unsigned char *seq) {
    join_anis_admit_ctx *c = (join_anis_admit_ctx *)ctx;
    join_anis_rec own, key;
    uint32_t lo = 0, hi = c->s->nanis;
    unsigned char *unit = NULL;
    memset(&own, 0, sizeof(own));
    memset(&key, 0, sizeof(key));
    key.portable = c->portable;
    key.part = part;
    if (!join_anis_read_unit(seq, &own, &unit)) {
        return;
    }
    while (lo < hi) {
        uint32_t mid = lo + (hi - lo) / 2u;
        if (join_anis_cmp(&c->s->anis[mid], &key) < 0) {
            lo = mid + 1u;
        } else {
            hi = mid;
        }
    }
    if (lo >= c->s->nanis || join_anis_cmp(&c->s->anis[lo], &key)) {
        ++join_anis_missing;
        return;
    }
    const join_anis_rec *r = &c->s->anis[lo];
    ++c->matched;
    const int other_state = own.state != r->state || own.next != r->next;
    const int other_queue = own.stages != r->stages || own.keys[0] != r->keys[0] || own.sig != r->sig;
    if (other_state) {
        ++join_anis_kind[4];
    }
    if (other_queue) {
        ++join_anis_kind[own.stages != r->stages ? 0 : own.keys[0] != r->keys[0] ? 1 : 2];
        if (++join_anis_shape <= 6u && c->at + 72u < sizeof(join_anis_refused)) {
            c->at += (size_t)snprintf(
                    join_anis_refused + c->at, sizeof(join_anis_refused) - c->at, "%s%llx/%u/%u:%llx>%u:%llx",
                    c->at ? "," : "", (unsigned long long)c->portable, part, own.stages,
                    (unsigned long long)own.keys[0], r->stages, (unsigned long long)r->keys[0]);
        }
    }
    int placed = 0;
    if (other_state || other_queue) {
        placed = join_anis_state_on && join_anis_restate(c->object, seq, unit, &own, r);
        if (join_anis_state_on && !placed) {
            ++join_anis_unplaced;
        }
    }
    join_anil_admit(c, part, unit, own.pending, r);
    if (placed || other_queue) {
        return;
    }
    if (own.first != r->first) {
        ++join_anis_kind[3];
    }
    if (own.start == r->start && own.w78 == r->w78 && own.w80 == r->w80) {
        ++join_anis_equal;
        return;
    }
    ++join_anis_apart;
    if (!join_anis_on) {
        return;
    }
    join_anis_write_times(seq, r);
    ++join_anis_written;
}
static void join_admit_anis(const join_tables *s, const join_tables *mine) {
    join_anis_admit_ctx c = {s, mine, 0, NULL, 0, 0};
    join_anis_apart = join_anis_written = join_anis_equal = join_anis_missing = join_anis_shape =
            join_anis_absent = 0;
    memset(join_anis_kind, 0, sizeof(join_anis_kind));
    memset(join_anis_why, 0, sizeof(join_anis_why));
    join_anis_restated = join_anis_requeued = join_anis_unplaced = join_anis_drift = join_anis_ids =
            join_anil_made = join_anil_equal = join_anil_unknown = join_anil_conflict = 0;
    join_doors_dropped = join_doors_unheard_n = 0;
    join_anis_refused[0] = '-';
    join_anis_refused[1] = 0;
    for (uint32_t i = 0; i < mine->nids; i++) {
        if (!mine->ids[i].portable) {
            continue;
        }
        c.portable = mine->ids[i].portable;
        c.object = join_object(mine->ids[i].runtime);
        (void)join_anis_walk(c.object, join_anis_admit_one, &c);
    }
    join_anis_absent = s->nanis > c.matched ? s->nanis - c.matched : 0;
}
#endif /* X4MP_RUST_JOIN_WORLD */
