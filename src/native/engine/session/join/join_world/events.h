#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: JOBE and the job hold (version 12), EVQ, EVQT and ANIT's listeners (version 13). Included
 * by session/join/join_world.h only. */

/* ---- JOBE and the job hold (version 12) ---- */

#define JOIN_JOBE_ENGINE 0x6cf2300u /* U::JobEngine *, a 0x68-byte object */
#define JOIN_JOBE_VT 0x2c49ae0u
/* the C twin's only */
#define JOIN_JOBE_ASSIGN 0x975a0u
/* The load's JobEngine::Init runs a full job pass when the global job switch is on, and the joiner's would
 * spawn job ships the session never had. The save's import sets the switch; the joiner turns it off after
 * every import it sees (counted), so Init passes no job. The admission sets the switch and the engine's flags
 * as the session had them, with its schedule, before the first frame. */
#define JOIN_JOBE_SWITCH 0x2f4b6deu
/* in Rust: session/join/join_world/state.rs */
static unsigned char *join_jobe_switch_test; /* tests: a synthetic switch */
static volatile unsigned char *join_jobe_switch(void) {
#ifdef JW_PLANT_R9SWITCH
    if (join_jobe_switch_test) {
        return join_jobe_switch_test + 1;
    }
#endif
    return join_jobe_switch_test ? join_jobe_switch_test : (volatile unsigned char *)(X4P(JOIN_JOBE_SWITCH));
}
/* in Rust: session/join/join_world/events_capture.rs */
static unsigned char *join_jobe_engine(void);
static void join_jobe_hold(void) {
    volatile unsigned char *g = join_jobe_switch();
    unsigned char *e = join_jobe_engine();
    if (*g) {
        *g = 0;
        InterlockedIncrement64((volatile LONG64 *)&join_rx.jobe_held);
    }
    /* the engine outlives the main menu's game with its running flag set, so its update would run without any
     * Init: held off too (its own 0x100 in the count) */
    if (e && ((volatile unsigned char *)e)[9]) {
        ((volatile unsigned char *)e)[9] = 0;
        InterlockedAdd64((volatile LONG64 *)&join_rx.jobe_held, 0x100);
    }
}
static unsigned char *join_jobe_engine_test; /* tests: a synthetic engine */
/* in Rust: session/join/join_world/events_capture.rs */
static unsigned char *join_jobe_engine(void) {
    unsigned char *e = join_jobe_engine_test;
    uintptr_t vt = 0;
    if (!e && !join_read(X4P(JOIN_JOBE_ENGINE), &e, 8)) {
        return NULL;
    }
    return e && join_read(e, &vt, 8) && vt == (uintptr_t)X4P(JOIN_JOBE_VT) ? e : NULL;
}
static void *join_jobe_assign_native(void *s, const char *text, size_t n) {
    return ((void *(*)(void *, const char *, size_t))(void *)(X4P(JOIN_JOBE_ASSIGN)))(s, text, n);
}
static void *(*join_jobe_assign)(void *, const char *,
                                 size_t) = join_jobe_assign_native; /* tests replace it */
/* in Rust: session/join/join_world/events_capture.rs */
static int join_jobe_read(unsigned char *e, join_jobe_rec *r) {
    unsigned char b[2];
    uint64_t size = 0, capacity = 0;
    char *text = NULL;
    memset(r, 0, sizeof(*r));
    if (!join_read(e + 8, b, 2) || !join_read(e + 0x10, &r->last, 8) || !join_read(e + 0x28, &size, 8) ||
        !join_read(e + 0x30, &capacity, 8)) {
        return 0;
    }
    r->flags = (b[0] ? JOIN_JOBE_ENABLED : 0u) | (b[1] ? JOIN_JOBE_RUNNING : 0u) |
               (*join_jobe_switch() ? JOIN_JOBE_GATE : 0u);
    if (size >= JOIN_JOBE_CURSOR) {
        return 0;
    }
    text = capacity > 15u ? NULL : (char *)(e + 0x18);
    if (!text && !join_read(e + 0x18, &text, 8)) {
        return 0;
    }
    if (size && !join_read(text, r->cursor, (size_t)size)) {
        return 0;
    }
    r->len = (uint32_t)size;
    return 1;
}
static void join_capture_jobe(join_tables *t) {
    unsigned char *e = join_jobe_engine();
    join_jobe_rec r;
    if (!e) {
        return;
    }
    if (!join_jobe_read(e, &r)) {
        ++join_cap.grav_fault;
        return;
    }
    if (!(t->jobe = malloc(sizeof(r)))) {
        return;
    }
    t->jobe[0] = r;
    t->njobe = 1;
}
/* in Rust: session/join/join_world/shapes_census.rs */
/* At most one, known flags, a printable cursor shorter than the field, zero behind it. */
static int join_jobe_shape(const join_jobe_rec *j, uint32_t n) {
    if (n > 1u) {
        return 0;
    }
    for (uint32_t i = 0; i < n; i++) {
        if ((j[i].flags & ~7u) || j[i].len >= JOIN_JOBE_CURSOR) {
            return 0;
        }
        for (uint32_t k = 0; k < JOIN_JOBE_CURSOR; k++) {
            const unsigned char c = (unsigned char)j[i].cursor[k];
            if (k < j[i].len ? c < 33u || c > 126u : c != 0u) {
                return 0;
            }
        }
    }
    return 1;
}

/* ---- EVQ: the census of pending events ---- */

/* The events waiting in their sources at T, read-only. PostEvent delivers at once only when asked and due;
 * else the event waits in its source's time-ordered tree and the source in X4's event source schedule. The
 * save keeps none of them. Counted by event class. */
#define JOIN_EVQ_ROOT 0x2f6a9c8u
#define JOIN_EVQ_LEFT 0x2f6a9e0u
#define JOIN_EVQ_COUNT 0x2f6a9e8u
/* in Rust: session/join/join_world/state.rs */
static unsigned char
        *join_evq_head_test; /* tests: a synthetic header (root +0, leftmost +0x18, count +0x20) */
static unsigned char *join_evq_at(uint32_t at) {
#ifdef JW_PLANT_R9QUEUE
    if (join_evq_head_test) {
        return join_evq_head_test;
    }
#endif
    return join_evq_head_test ? join_evq_head_test + (at - JOIN_EVQ_ROOT) : X4P(at);
}
/* in Rust: session/join/join_world/events_capture.rs */
static unsigned char *join_evq_next(unsigned char *node) {
    unsigned char *n = NULL, *p = NULL;
    if (!join_read(node + 0x10, &n, 8)) {
        return NULL;
    }
    if (n) {
        unsigned char *l = NULL;
        while (join_read(n + 8, &l, 8) && l) {
            n = l;
        }
        return n;
    }
    for (unsigned guard = 0; guard < 64; guard++) {
        if (!join_read(node, &p, 8) || !p) {
            return NULL;
        }
        unsigned char *pr = NULL;
        if (!join_read(p + 0x10, &pr, 8)) {
            return NULL;
        }
        if (pr != node) {
            return p;
        }
        node = p;
    }
    return NULL;
}
static void join_evq_census(double now, uint32_t *sources, uint32_t *events, uint32_t *due, uint32_t *fault,
                            char *top, size_t cap) {
    enum {
        TOP = 12
    };
    uint32_t vt[TOP] = {0}, cnt[TOP] = {0};
    double lo[TOP], hi[TOP];
    uint64_t count = 0;
    unsigned char *node = NULL;
    *sources = *events = *due = *fault = 0;
    top[0] = 0;
    if (!join_read(join_evq_at(JOIN_EVQ_COUNT), &count, 8) || !count ||
        !join_read(join_evq_at(JOIN_EVQ_LEFT), &node, 8)) {
        return;
    }
    for (uint64_t i = 0; i < count && i < 200000u && node; i++, node = join_evq_next(node)) {
        unsigned char *src = NULL, *q = NULL, *e = NULL;
        uint64_t n = 0;
        if (!join_read(node + 0x28, &src, 8) || !src || !join_read(src + 0x20, &q, 8) || !q ||
            !join_read(q + 0x28, &n, 8) || !join_read(q + 0x20, &e, 8)) {
            ++*fault;
            continue;
        }
        ++*sources;
        for (uint64_t k = 0; k < n && k < 4096u && e; k++, e = join_evq_next(e)) {
            unsigned char *ev = NULL;
            uintptr_t v = 0;
            double t = 0;
            if (!join_read(e + 0x28, &ev, 8) || !ev || !join_read(ev, &v, 8) || !join_read(e + 0x20, &t, 8)) {
                ++*fault;
                break;
            }
            ++*events;
            if (t <= now + 0.04) {
                ++*due;
            }
            uint32_t rva = v >= (uintptr_t)image && X4R(v) < JOIN_FLIGHT_IMAGE ? (uint32_t)(X4R(v)) : 0u;
            for (unsigned j = 0; j < TOP; j++) {
                if (cnt[j] && vt[j] == rva) {
                    ++cnt[j];
                    if (t < lo[j]) {
                        lo[j] = t;
                    }
                    if (t > hi[j]) {
                        hi[j] = t;
                    }
                    break;
                }
                if (!cnt[j]) {
                    vt[j] = rva;
                    cnt[j] = 1;
                    lo[j] = hi[j] = t;
                    break;
                }
            }
        }
    }
    size_t at = 0;
    for (unsigned j = 0; j < TOP && cnt[j] && at + 48 < cap; j++) {
        at += (size_t)snprintf(top + at, cap - at, "%s%x*%u@%.3f-%.3f", j ? "," : "", vt[j], cnt[j],
                               lo[j] - now, hi[j] - now);
    }
}

/* ---- EVQT and ANIT: pending events rebuilt (version 13) ---- */

/* the C twin's only */
#define JOIN_EVQT_POST 0x99a3f0u /* U::EventSource::PostEvent(source, event, double time, char immediate) */
#define JOIN_EVQT_REMOVE 0x99a870u /* (source, int type, double before; -1: all) */
#define JOIN_EVQT_MAX 400000u
/* The classes the joiner rebuilds: posted at a time of their own, without a payload but the turret event's. A load
 * schedules its own of the first four: it posts a KillCheckEvent to each wreck an hour after its own time while
 * the save keeps the earlier ones, so a joiner's wreck would have one more. The turret's is in no save, and a
 * gun's cooling down is worked out anew from what the load made of its heat (capture/gun_load.h). */
/* in Rust: session/join/join_world/events_capture.rs */
static const uint32_t join_evqt_rebuilt[] = {
        0x2baf650u /* UpdateEngineParametersEvent 0x20f */, 0x2ac1710u /* UpdateBuildEvent 0x20d */,
        0x2ac17b8u /* UpdateTradeOffersEvent 0x215 */, 0x2a36518u /* KillCheckEvent 0xec */,
        0x2ba69f8u /* TurretDeactivatedEvent 0x1ff */, 0x2b8a4f0u /* CooldownFinishedEvent */};
/* A resource area's KillCheckEvent has a source that is no object; the save holds it whole and both loads
 * keep it, so the joiner's is left. A source is an object when its runtime ID looks up to itself. */
#define JOIN_EVQT_KILLCHECK 0x2a36518u
/* U::NPCCreatedEvent, posted to the universe's one event source for every NPC, the NPC's runtime ID inside */
#define JOIN_NPC_CREATED_EVENT 0x2baa930u
#define JOIN_NPC_CREATED_NPC 0x18u
/* U::TurretDeactivatedEvent, posted to a ship for the moment one of its turrets will have folded in, the
 * turret's runtime ID inside. The ship then plays the animation of the turret's place. */
#define JOIN_TURRET_OFF_EVENT 0x2ba69f8u
#define JOIN_TURRET_OFF_TURRET 0x18u
/* in Rust: session/join/join_world/events_capture.rs */
/* Where an event of a class holds the runtime ID that goes along as a PAYLOAD record, 0 for none. */
static uint32_t join_evqt_inner(uint32_t cls) {
    return cls == JOIN_NPC_CREATED_EVENT ? JOIN_NPC_CREATED_NPC
                                         : cls == JOIN_TURRET_OFF_EVENT ? JOIN_TURRET_OFF_TURRET : 0u;
}
/* in Rust: session/join/join_world/events_capture.rs */
static int join_evqt_source_is_object(unsigned char *source) {
    uint64_t runtime = 0;
    return source && join_read(source + 8, &runtime, 8) && runtime && join_object(runtime) == source;
}
static int join_evqt_is_rebuilt(uint32_t cls) {
    for (unsigned i = 0; i < sizeof(join_evqt_rebuilt) / sizeof(*join_evqt_rebuilt); i++) {
        if (join_evqt_rebuilt[i] == cls) {
            return 1;
        }
    }
    return 0;
}
/* The type ID a class's slot 1 returns (mov eax, imm32; ret), 0 when it is not that. */
static uint32_t join_evqt_type_native(uint32_t cls) {
    uintptr_t slot = 0;
    unsigned char code[6];
    uint32_t id = 0;
    if (!cls || !join_read(X4P(cls) + 8, &slot, 8) || slot < (uintptr_t)image ||
        !join_read((void *)slot, code, 6) || code[0] != 0xb8 || code[5] != 0xc3) {
        return 0;
    }
    memcpy(&id, code + 1, 4);
    return id;
}
static uint32_t (*join_evqt_type)(uint32_t) = join_evqt_type_native; /* tests replace it */
/* in Rust: native_calls.rs */
static void join_evqt_post_native(void *source, void *event, double time, char immediate) {
    ((void (*)(void *, void *, double, char))(void *)(X4P(JOIN_EVQT_POST)))(source, event, time, immediate);
}
static void join_evqt_remove_native(void *source, int type, double before) {
    ((void (*)(void *, int, double))(void *)(X4P(JOIN_EVQT_REMOVE)))(source, type, before);
}
static void (*join_evqt_post)(void *, void *, double, char) = join_evqt_post_native; /* tests replace them */
static void (*join_evqt_remove)(void *, int, double) = join_evqt_remove_native;
/* in Rust: session/join/join_world/shapes_census.rs */
static int join_evqt_cmp(const void *a, const void *b) {
    const join_evqt_rec *x = a, *y = b;
    if (x->portable != y->portable) {
        return x->portable < y->portable ? -1 : 1;
    }
    if (x->cls != y->cls) {
        return x->cls < y->cls ? -1 : 1;
    }
    if (x->time != y->time) {
        double p, q;
        memcpy(&p, &x->time, 8);
        memcpy(&q, &y->time, 8);
        return p < q ? -1 : p > q ? 1 : (x->time < y->time ? -1 : 1);
    }
    return x->index < y->index ? -1 : x->index > y->index;
}
/* ANIT: a fence or cockpit animation state entered with a listener waiting gives the listener a pending
 * AnimationTickedEvent, whose handler asks for the owner's nav mesh rebuild. A load makes neither. Beside
 * each tick's EVQT record the capture writes a PAYLOAD record naming its listener: class, type 19, the
 * listener's flag, the tick's source and time. The k-th tick of a source pairs with its k-th fence or cockpit
 * listener of type 19, both in posting order. */
#define JOIN_ANIT_EVENT 0x2c80470u /* U::AnimationTickedEvent, 0x48 bytes */
#define JOIN_ANIT_TYPE 19u
#define JOIN_ANIT_SIZE 0x48u
#define JOIN_ANIT_LISTENER_FLAG 0x20u
#define JOIN_ANIT_FENCE_VT 0x2c7a628u /* U::Animation::DockingBayFenceStateListener */
#define JOIN_ANIT_COCKPIT_VT 0x2c78290u /* U::Animation::CockpitStateListener */
/* The other two animation listeners whose end changes the world (capture/dock_doors.h): a dock door's (the door
 * +0x18, its container +0x20, opens +0x28) and a ship's cockpit activation (the ship +0x18, opens +0x20). */
#define JOIN_ANIT_DOOR_VT 0x2c7ca08u       /* U::Animation::DockDoorStateListener */
#define JOIN_ANIT_ACTIVATION_VT 0x2c7b820u /* U::Animation::CockpitActivationStateListener */
#define JOIN_ANIT_DOOR_FLAG 0x28u
/* native_gate_join_fence_ticks (a session default): a type-19 source can have one fence listener but
 * several pending ticks. The capture marks (index bit 8) only a first tick whose event key matches the sole
 * fence listener; the old pairing stays for every other tick. The admission (admit/anit.h) then restores that
 * first tick alone where the later ticks have no listener on an empty bay. */
#define JOIN_ANIT_MATCHED_FENCE 0x100u
/* native_gate_join_storage_ticks (a session default): a ship storage or retrieval listener on a bay waits
 * for the same tick as a fence; the capture names it beside the tick by its state key, the admission restores
 * it alone (or after a verified first fence) on an empty bay (admit/anit.h). */
#define JOIN_ANIT_STORE_VT 0x2c7dbe8u
#define JOIN_ANIT_RETRIEVE_VT 0x2c7edd0u
/* in Rust: session/join/join_world/state.rs */
static int join_fence_ticks_on, join_storage_ticks_on;
/* in Rust: session/join/join_world/listener_order.rs */
static int join_lstn_table(unsigned char *o, uintptr_t v[2]); /* LSTN, in the second half */
static int join_lstn_entry(uintptr_t p, uint32_t *type, uintptr_t lv[2]);
/* in Rust: session/join/join_world/events_capture.rs */
static int join_anit_class(uint32_t rva) {
    return rva == JOIN_ANIT_FENCE_VT || rva == JOIN_ANIT_COCKPIT_VT || rva == JOIN_ANIT_DOOR_VT ||
           rva == JOIN_ANIT_ACTIVATION_VT;
}
/* Where a listener of the class keeps its flag. */
static uint32_t join_anit_flag_at(uint32_t cls) {
    return cls == JOIN_ANIT_DOOR_VT ? JOIN_ANIT_DOOR_FLAG : JOIN_ANIT_LISTENER_FLAG;
}
/* A source's listeners of type 19 of these classes in order (at most cap); their count. */
static uint32_t join_anit_listeners(unsigned char *source, unsigned char **out, uint32_t cap) {
    uintptr_t v[2], lv[2] = {0, 0};
    uint32_t n = 0;
    if (!source || !join_lstn_table(source, v)) {
        return 0;
    }
    for (uintptr_t p = v[0]; p < v[1]; p += 0x28u) {
        uint32_t type = 0;
        if (!join_lstn_entry(p, &type, lv) || type != JOIN_ANIT_TYPE) {
            continue;
        }
        for (uintptr_t q = lv[0]; q < lv[1] && n < cap; q += 8u) {
            unsigned char *l = NULL;
            uintptr_t vt = 0;
            if (join_read((void *)q, &l, 8) && l && join_read(l, &vt, 8) && vt >= (uintptr_t)image &&
                X4R(vt) < JOIN_FLIGHT_IMAGE && join_anit_class((uint32_t)X4R(vt))) {
                out[n++] = l;
            }
        }
        break;
    }
    return n;
}
#endif
/* session/join/join.h (PORD); the join saver calls it before its definition */
static int64_t join_pord_walk(int drop, uint32_t *v, uint32_t *n);
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/state.rs */
static int64_t join_pord_saver;
static uint32_t join_pord_svt[4], join_pord_svtn[4];
#endif /* X4MP_RUST_JOIN_WORLD */
#ifndef X4MP_RUST_JOIN_WORLD
#ifndef JOIN_OWN_PLATFORM
static int join_anit_first_fence(unsigned char *event, unsigned char *listener, uint32_t cls, uint32_t ticks,
                                 uint32_t heard); /* admit/anit.h */
static uint32_t join_anit_heard(unsigned char *event, unsigned char **heard, uint32_t n, uint32_t tick,
                                uint32_t *named); /* admit/anit.h */
static uint32_t join_anit_stranger(unsigned char *source, unsigned char *event); /* admit/anit.h */
static void (*join_evqt_diff_write)(const char *, int); /* admit/anit.h: the crash note */
static void join_anit_inspect(unsigned char *source, join_anit_list *list); /* admit/anit.h */
static int join_anit_storage_payload(const join_tables *s, const join_evqt_rec *tick, uint64_t key,
                                     uint32_t ordinal, const join_anit_list *ls, join_evqt_rec *out);
#endif
#endif /* X4MP_RUST_JOIN_WORLD */
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/events_capture.rs */
static void join_capture_evqt(join_tables *t) {
    uint64_t count = 0;
    unsigned char *node = NULL;
    uint32_t cap = 0;
#ifndef JOIN_OWN_PLATFORM
    join_anit_list observed;
#endif
    /* PORD: the session's queued Path orders at T (counted only) */
    join_pord_saver = join_pord_walk(0, join_pord_svt, join_pord_svtn);
    if (!join_read(join_evq_at(JOIN_EVQ_COUNT), &count, 8) || !count ||
        !join_read(join_evq_at(JOIN_EVQ_LEFT), &node, 8)) {
        return;
    }
    for (uint64_t i = 0; i < count && i < 200000u && node; i++, node = join_evq_next(node)) {
        unsigned char *src = NULL, *q = NULL, *e = NULL;
        uint64_t n = 0, runtime = 0;
        unsigned klass;
        if (!join_read(node + 0x28, &src, 8) || !src || !join_read(src + 8, &runtime, 8) ||
            !join_read(src + 0x20, &q, 8) || !q || !join_read(q + 0x28, &n, 8) ||
            !join_read(q + 0x20, &e, 8)) {
            ++join_cap.evq_fault;
            continue;
        }
        const uint64_t key = runtime ? join_key(runtime, &klass) : 0;
        uint32_t ticks = 0, nheard = 0;
#ifndef JOIN_OWN_PLATFORM
        uint32_t taken = 0;
#endif
        unsigned char *heard[8];
        int heard_read = 0;
        for (uint32_t k = 0; k < n && k < 4096u && e; k++, e = join_evq_next(e)) {
            unsigned char *ev = NULL;
            uintptr_t v = 0;
            join_evqt_rec r;
            memset(&r, 0, sizeof(r));
            if (!join_read(e + 0x28, &ev, 8) || !ev || !join_read(ev, &v, 8) ||
                !join_read(e + 0x20, &r.time, 8)) {
                ++join_cap.evq_fault;
                break;
            }
            r.portable = key ? key : runtime;
            r.flags = key ? 0u : runtime ? JOIN_EVQT_RUNTIME : JOIN_EVQT_UNMAPPED;
            r.index = k;
            r.cls = v >= (uintptr_t)image && X4R(v) < JOIN_FLIGHT_IMAGE ? (uint32_t)(X4R(v)) : 0u;
            r.type = join_evqt_type(r.cls);
            if (t->nevqt >= JOIN_EVQT_MAX || !JOIN_PUSH(t->evqt, t->nevqt, cap, r)) {
                ++join_cap.evq_fault;
                return;
            }
#ifndef JOIN_OWN_PLATFORM
            /* PAYLOAD: an NPC created event's NPC (the source is every NPC's) or a folded turret, as its own
             * record */
            const uint32_t inner = join_evqt_inner(r.cls);
            uint64_t named = 0;
            if (inner && join_read(ev + inner, &named, 8) && named) {
                const uint64_t named_key = join_key(named, &klass);
                join_evqt_rec p = r;
                p.portable = named_key ? named_key : named;
                p.flags = JOIN_EVQT_PAYLOAD | (named_key ? 0u : JOIN_EVQT_RUNTIME);
                if (t->nevqt >= JOIN_EVQT_MAX || !JOIN_PUSH(t->evqt, t->nevqt, cap, p)) {
                    ++join_cap.evq_fault;
                    return;
                }
            }
#endif
            if (r.cls == JOIN_ANIT_EVENT && !(r.flags & JOIN_EVQT_UNMAPPED)) {
                /* ANIT: the listener this tick goes to */
#ifndef JOIN_OWN_PLATFORM
                /* native_gate_join_storage_ticks: a storage or retrieval listener keyed to this tick */
                if (join_storage_ticks_on) {
                    uint64_t state = 0;
                    join_evqt_rec storage;
                    if (!heard_read) {
                        join_anit_inspect(src, &observed);
                    }
                    (void)join_read(ev + 0x18, &state, 8);
                    if (join_anit_storage_payload(t, &r, state, ticks, &observed, &storage) &&
                        (t->nevqt >= JOIN_EVQT_MAX || !JOIN_PUSH(t->evqt, t->nevqt, cap, storage))) {
                        ++join_cap.evq_fault;
                        return;
                    }
                }
#endif
                if (!heard_read) {
                    nheard = join_anit_listeners(src, heard, 8u);
                    heard_read = 1;
                }
#ifndef JOIN_OWN_PLATFORM
                const uint32_t at = join_anit_heard(ev, heard, nheard, ticks, &taken);
#else
                const uint32_t at = ticks;
#endif
                if (at < nheard) {
                    uintptr_t lvt = 0;
                    unsigned char flag = 0;
                    join_evqt_rec p = r;
                    if (join_read(heard[at], &lvt, 8) &&
                        join_read(heard[at] + join_anit_flag_at((uint32_t)X4R(lvt)), &flag, 1)) {
                        p.cls = (uint32_t)X4R(lvt);
                        p.type = JOIN_ANIT_TYPE;
                        p.index = flag;
                        p.flags |= JOIN_EVQT_PAYLOAD;
#ifndef JOIN_OWN_PLATFORM
                        if (join_anit_first_fence(ev, heard[at], p.cls, ticks, nheard)) {
                            p.index |= JOIN_ANIT_MATCHED_FENCE;
                        }
#endif
                        if (t->nevqt >= JOIN_EVQT_MAX || !JOIN_PUSH(t->evqt, t->nevqt, cap, p)) {
                            ++join_cap.evq_fault;
                            return;
                        }
                    }
                }
#ifndef JOIN_OWN_PLATFORM
                else {
                    /* a listener of a class this does not make: its name alone, for JOIN_ANIT_OTHER */
                    join_evqt_rec p = r;
                    p.cls = join_anit_stranger(src, ev);
                    p.type = JOIN_ANIT_TYPE;
                    p.index = 0;
                    p.flags |= JOIN_EVQT_PAYLOAD;
                    if (p.cls && (t->nevqt >= JOIN_EVQT_MAX || !JOIN_PUSH(t->evqt, t->nevqt, cap, p))) {
                        ++join_cap.evq_fault;
                        return;
                    }
                }
#endif
                ++ticks;
            }
        }
    }
    if (t->nevqt > 1) {
        qsort(t->evqt, t->nevqt, sizeof(*t->evqt), join_evqt_cmp);
    }
}
#endif /* X4MP_RUST_JOIN_WORLD */
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/shapes_census.rs */
/* Sorted by (portable, class, time, place), known flags, a portable source exactly without UNMAPPED, PAYLOAD
 * never UNMAPPED. */
static int join_evqt_shape(const join_evqt_rec *v, uint32_t n) {
    for (uint32_t i = 0; i < n; i++) {
        if ((v[i].flags & ~(JOIN_EVQT_UNMAPPED | JOIN_EVQT_RUNTIME | JOIN_EVQT_PAYLOAD)) ||
            (v[i].flags & JOIN_EVQT_UNMAPPED && v[i].flags & (JOIN_EVQT_RUNTIME | JOIN_EVQT_PAYLOAD)) ||
            !v[i].portable != !!(v[i].flags & JOIN_EVQT_UNMAPPED) ||
            (i && join_evqt_cmp(&v[i - 1], &v[i]) > 0)) {
            return 0;
        }
    }
    return 1;
}
#endif /* X4MP_RUST_JOIN_WORLD */
