#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: BCLK and DEFR: the gate's body clock notes and the events posted deferred at T. Included
 * by session/join/join_world.h only. */

/* ---- BCLK: the body clock's notes ---- */

/* The gate's body clock (determinism/random/move_rng.h) answers questions about a person's running animation
 * from a note it made when the animation was played. The joiner's load plays every person's current animation
 * anew with an empty table, so those animations ended at other ticks. The keys and slots are the same in
 * every process, so the saver records every note with its slot. With native_gate_join_bclk (a join default)
 * the joiner's admission replaces its table with them. A note the clock took from X4's answers keeps
 * JOIN_BCLK_OBSERVED in its slot word, stays observed and is never refined. A clip has another number on the
 * joiner, so each note is marked as brought and the clock finds it by person and length (move_rng/answers.h,
 * bclk_carry). Counted in the JOIN status row (bclk=, bclk_cap=). */
#define JOIN_BCLK_OBSERVED 0x80000000u
/* in Rust: session/join/join_world/state.rs */
static int join_bclk_on;
static uint64_t join_bclk_written, join_bclk_own;
/* in Rust: session/join/join_world/deferred_posts.rs */
static void join_capture_bclk(join_tables *t) {
    uint32_t cap = 0;
    for (uint32_t i = 0; i < BCLK_ENTRIES; i++) {
        const bclk_entry_t *e = &bclk_entries[i];
        join_bclk_rec r;
        if (!e->used || !e->id) {
            continue;
        }
        memset(&r, 0, sizeof(r));
        r.id = e->id;
        r.over_tick = e->over_tick;
        r.motion = e->motion;
        r.slot = i | (e->observed ? JOIN_BCLK_OBSERVED : 0u);
        memcpy(&r.start, &e->start, 8);
        memcpy(&r.whole, &e->whole, 8);
        if (!JOIN_PUSH(t->bclk, t->nbclk, cap, r)) {
            return;
        }
    }
}
static void join_admit_bclk(const join_tables *s) {
    join_bclk_written = join_bclk_own = 0;
    if (!join_bclk_on) {
        return;
    }
    for (uint32_t i = 0; i < BCLK_ENTRIES; i++) {
        if (bclk_entries[i].used) {
            ++join_bclk_own;
        }
    }
    memset(bclk_entries, 0, sizeof(bclk_entries));
    /* slots below BCLK_ENTRIES, each once: the package's shape check */
    for (uint32_t i = 0; i < s->nbclk; i++) {
        const join_bclk_rec *r = &s->bclk[i];
        bclk_entry_t *e = &bclk_entries[r->slot & ~JOIN_BCLK_OBSERVED];
        e->id = r->id;
        e->over_tick = r->over_tick;
        e->motion = r->motion;
        e->used = 1;
        memcpy(&e->start, &r->start, 8);
        memcpy(&e->whole, &r->whole, 8);
        e->observed = (r->slot & JOIN_BCLK_OBSERVED) != 0;
        e->seen = e->observed ? INFINITY : 0.0;
        e->carried = 1;
        ++join_bclk_written;
    }
    bclk_carried_left = s->nbclk != 0;
}

/* ---- DEFR: events posted deferred at T ---- */

/* Work off the main thread posts its events onto a pending list, which the next frame's drain moves into each
 * listener's own queue. The mass-traffic pass ends at the boundary, so what it posted is still on the list at
 * T: the save keeps none of it and EVQT reads the queues only. A transport drone's arrival and return events
 * were lost on the joiner, and a trade the session completed began anew there. The saver records the posts of
 * those two classes in list order, a trade by its three parties since a load gives each trade a new ID. With
 * native_gate_join_defr (a join default) the joiner finds its one trade of those parties and posts each event
 * through the same call, so its next drain moves the same events. Counted in the JOIN status row (defr=,
 * defr_cap=). */
#define JOIN_DEFR_LIST 0x39943a8u
/* the C twin's only */
#define JOIN_DEFR_POST 0x99a720u
#define JOIN_DEFR_REGISTRY 0x6cf1750u
#define JOIN_DEFR_TRADE_VT 0x2b97240u
#define JOIN_DEFR_MAX 4096u
#define JOIN_DEFR_TRADES_MAX 262144u
/* in Rust: session/join/join_world/state.rs */
static void *(*join_flight_alloc)(size_t); /* defined with the FLIGHT admission */
static int join_defr_on;
static uint64_t join_defr_posted, join_defr_unmatched, join_defr_missing, join_defr_alloc;
static uint32_t join_defr_cap_other, join_defr_cap_unkeyed, join_defr_cap_class;
/* tests: a synthetic list header and registry */
static unsigned char *join_defr_list_test, *join_defr_registry_test;
static uintptr_t join_defr_vt_test[3]; /* tests: synthetic arrival, return and trade vtables */
/* in Rust: session/join/join_world/deferred_posts.rs */
static uintptr_t join_defr_vt(unsigned k) {
    static const uint32_t rva[3] = {JOIN_DEFR_ARRIVED, JOIN_DEFR_RETURN, JOIN_DEFR_TRADE_VT};
    return join_defr_vt_test[k] ? join_defr_vt_test[k] : (uintptr_t)X4P(rva[k]);
}
/* in Rust: native_calls.rs */
static void join_defr_post_native(void *listener, void *event, double time) {
#ifdef JW_PLANT_R10_DEFER
    time = 0.0;
#endif
    ((void (*)(void *, void *, double))(void *)(X4P(JOIN_DEFR_POST)))(listener, event, time);
}
typedef void (*join_defr_post_fn)(void *, void *, double);
#endif
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/state.rs */
static join_defr_post_fn join_defr_post = join_defr_post_native; /* tests replace it */
#endif /* X4MP_RUST_JOIN_WORLD */
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/deferred_posts.rs */
static unsigned char *join_defr_registry(void) {
    unsigned char *m = NULL;
    if (join_defr_registry_test) {
        return join_defr_registry_test;
    }
    return join_read(X4P(JOIN_DEFR_REGISTRY), &m, 8) ? m : NULL;
}
/* A slot's object in a bank of X4's object registry; NULL when the slot is not occupied. */
static unsigned char *join_defr_slot(unsigned char *bank, uint32_t slot) {
    unsigned char *g = bank + (size_t)(slot / 3u) * 32u, *o = NULL;
    const unsigned part = slot % 3u;
    uint32_t flags = 0;
    return join_read(g + 0x1c, &flags, 4) && (flags >> (16u + part * 4u) & 1u) &&
                           join_read(g + part * 8u, &o, 8)
                   ? o
                   : NULL;
}
/* A trade by its ID and its three parties; NULL unless the ID's slot holds a trade of that ID. */
static unsigned char *join_defr_trade(uint64_t id, uint64_t parties[3]) {
    const uint64_t low = id & 0x3ffffu;
    unsigned char *reg = join_defr_registry(), *bank = NULL, *o;
    uintptr_t vt = 0;
    uint64_t own = 0;
    if (!low || !reg || ((low - 1u) >> 15) >= 8u ||
        !join_read(reg + 0x58 + ((low - 1u) >> 15) * 8u, &bank, 8) || !bank ||
        !(o = join_defr_slot(bank, (uint32_t)((low - 1u) & 0x7fffu))) || !join_read(o, &vt, 8) ||
        vt != join_defr_vt(2) || !join_read(o + 8, &own, 8) || own != id ||
        !join_read(o + 0x10, parties, 24)) {
        return NULL;
    }
    return o;
}
/* The joiner's trades (ID and parties), from every bank of the registry. */
typedef struct {
    uint64_t id, parties[3];
} join_defr_trade_rec;
static join_defr_trade_rec *join_defr_trades;
static uint32_t join_defr_ntrades, join_defr_trades_cap;
static void join_defr_trades_build(void) {
    unsigned char *reg = join_defr_registry();
    join_defr_ntrades = 0;
    for (unsigned b = 0; reg && b < 8u; b++) {
        unsigned char *bank = NULL;
        if (!join_read(reg + 0x58 + b * 8u, &bank, 8) || !bank) {
            continue;
        }
        for (uint32_t slot = 0; slot < 0x8000u; slot++) {
            unsigned char *o = join_defr_slot(bank, slot);
            uintptr_t vt = 0;
            join_defr_trade_rec r;
            if (!o || !join_read(o, &vt, 8) || vt != join_defr_vt(2) || !join_read(o + 8, &r.id, 8) ||
                !join_read(o + 0x10, r.parties, 24)) {
                continue;
            }
            if (join_defr_ntrades >= JOIN_DEFR_TRADES_MAX ||
                !JOIN_PUSH(join_defr_trades, join_defr_ntrades, join_defr_trades_cap, r)) {
                return;
            }
        }
    }
}
static void join_capture_defr(join_tables *t) {
    unsigned char *list = join_defr_list_test ? join_defr_list_test : X4P(JOIN_DEFR_LIST), *head = NULL,
                  *node = NULL;
    uint64_t count = 0;
    uint32_t cap = 0;
    join_defr_cap_other = join_defr_cap_unkeyed = join_defr_cap_class = 0;
    if (!join_read(list, &head, 8) || !head || !join_read(list + 8, &count, 8) || !count ||
        !join_read(head, &node, 8)) {
        return;
    }
    for (uint32_t i = 0; i < count && i < JOIN_DEFR_MAX && node && node != head; i++) {
        uint32_t type = 0;
        uint64_t id = 0, time = 0;
        unsigned char *ev = NULL;
        uintptr_t vt = 0;
        unsigned klass;
        join_defr_rec r;
        memset(&r, 0, sizeof(r));
        if (!join_read(node + 0x10, &type, 4) || !join_read(node + 0x18, &id, 8) ||
            !join_read(node + 0x20, &ev, 8) || !join_read(node + 0x28, &time, 8)) {
            break;
        }
        if (type != 3u || !ev || !join_read(ev, &vt, 8)) {
            ++join_defr_cap_other;
        } else if (vt != join_defr_vt(0) && vt != join_defr_vt(1)) {
            ++join_defr_cap_other;
            if (!join_defr_cap_class) {
                join_defr_cap_class =
                        vt >= (uintptr_t)image && X4R(vt) < JOIN_FLIGHT_IMAGE ? (uint32_t)(X4R(vt)) : 1u;
            }
        } else {
            int keyed = (r.portable = id ? join_key(id, &klass) : 0) != 0;
            r.index = i;
            r.time = time;
            if (vt == join_defr_vt(0)) {
                uint64_t trade = 0, parties[3];
                r.cls = JOIN_DEFR_ARRIVED;
                r.flags = JOIN_DEFR_TRADE;
                if (!join_read(ev + 0x18, &trade, 8) || !join_read(ev + 0x20, &r.amount, 4) ||
                    !join_read(ev + 0x28, &r.stamp, 8) || !join_defr_trade(trade, parties)) {
                    keyed = 0;
                } else {
                    uint64_t *to[3] = {&r.seller, &r.buyer, &r.partner};
                    for (unsigned k = 0; k < 3u; k++) {
                        if (parties[k] && !(*to[k] = join_key(parties[k], &klass))) {
                            keyed = 0;
                        }
                    }
                    if (!r.seller && !r.buyer) {
                        keyed = 0;
                    }
                }
            } else {
                r.cls = JOIN_DEFR_RETURN;
                r.flags = JOIN_DEFR_UNIT;
                if (!join_read(ev + 0x18, &r.word, 8)) {
                    keyed = 0;
                }
            }
            if (!keyed) {
                ++join_defr_cap_unkeyed;
            } else if (t->ndefr >= JOIN_DEFR_MAX || !JOIN_PUSH(t->defr, t->ndefr, cap, r)) {
                return;
            }
        }
        if (!join_read(node, &node, 8)) {
            break;
        }
    }
}
static void join_admit_defr(const join_tables *s, const join_tables *mine) {
    join_defr_posted = join_defr_unmatched = join_defr_missing = join_defr_alloc = 0;
    if (!join_defr_on || !s->ndefr) {
        return;
    }
    int built = 0;
    for (uint32_t i = 0; i < s->ndefr; i++) {
        const join_defr_rec *r = &s->defr[i];
        unsigned char *o = join_object(join_runtime_of(mine, r->portable));
        uint64_t id = 0;
        if (!o) {
            ++join_defr_missing;
            continue;
        }
        if (r->flags & JOIN_DEFR_TRADE) {
            const uint64_t keys[3] = {r->seller, r->buyer, r->partner};
            uint64_t want[3];
            int mapped = 1;
            unsigned n = 0;
            for (unsigned k = 0; k < 3u; k++) {
                if (!(want[k] = keys[k] ? join_runtime_of(mine, keys[k]) : 0) && keys[k]) {
                    mapped = 0;
                }
            }
            if (!mapped) {
                ++join_defr_missing;
                continue;
            }
            if (!built) {
                join_defr_trades_build();
                built = 1;
            }
            for (uint32_t k = 0; k < join_defr_ntrades; k++) {
                if (!memcmp(join_defr_trades[k].parties, want, sizeof(want))) {
                    id = join_defr_trades[k].id;
                    ++n;
                }
            }
            if (n != 1u) {
                ++join_defr_unmatched;
                continue;
            }
        }
        const size_t size = r->flags & JOIN_DEFR_TRADE ? 0x38u : 0x20u;
        unsigned char *ev = join_flight_alloc(size);
        if (!ev) {
            ++join_defr_alloc;
            continue;
        }
        const uintptr_t vt = join_defr_vt(r->flags & JOIN_DEFR_TRADE ? 0u : 1u);
        memset(ev, 0, size);
        memcpy(ev, &vt, 8);
        if (r->flags & JOIN_DEFR_TRADE) {
            memcpy(ev + 0x18, &id, 8);
            memcpy(ev + 0x20, &r->amount, 4);
            memcpy(ev + 0x28, &r->stamp, 8);
        } else {
            memcpy(ev + 0x18, &r->word, 8);
        }
        double time;
        memcpy(&time, &r->time, 8);
        join_defr_post(o, ev, time);
        ++join_defr_posted;
    }
    free(join_defr_trades);
    join_defr_trades = NULL;
    join_defr_ntrades = join_defr_trades_cap = 0;
}
#endif /* X4MP_RUST_JOIN_WORLD */
