#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: VIEWF's keep set and histogram, VIEWK, the keep stamps and the BULLET rows. Included by
 * session/join/join_world.h only. */

/* ---- VIEWF's keep set ---- */

/* in Rust: session/join/join_world/state.rs */
/* The components whose views keep the joiner's own words: every one the session had in flight and all its
 * ancestors (the publication goes down from them), as sorted object pointers. Built at the admission (main
 * thread). */
static unsigned char **join_viewf_keep;
static uint32_t join_viewf_nkeep, join_viewf_keep_cap;
/* in Rust: admit/views.rs */
static int join_viewf_ptr_cmp(const void *a, const void *b) {
    uintptr_t x = *(const uintptr_t *)a, y = *(const uintptr_t *)b;
    return x < y ? -1 : x > y;
}
static void join_viewf_keep_build(const join_tables *s, const join_tables *mine) {
    free(join_viewf_keep);
    join_viewf_keep = NULL;
    join_viewf_nkeep = join_viewf_keep_cap = 0;
    for (uint32_t i = 0; i < s->nviewf; i++) {
        if (!(s->viewf[i].attention[1] & JOIN_VIEWF_INFLIGHT)) {
            continue;
        }
        unsigned char *o = join_object(join_runtime_of(mine, s->viewf[i].portable));
#ifdef JW_PLANT_AVPARENT
        for (unsigned d = 0; d < 1 && o; d++) {
#else
        for (unsigned d = 0; d < 12 && o; d++) {
#endif
            unsigned char *p = NULL;
            if (!JOIN_PUSH(join_viewf_keep, join_viewf_nkeep, join_viewf_keep_cap, o)) {
                return;
            }
            if (!join_read(o + JOIN_WATCH_PARENT, &p, 8)) {
                break;
            }
            o = join_watch_live(p);
        }
    }
    if (join_viewf_nkeep > 1) {
        qsort(join_viewf_keep, join_viewf_nkeep, sizeof(*join_viewf_keep), join_viewf_ptr_cmp);
    }
}
static int join_viewf_kept(unsigned char *o) {
    uint32_t lo = 0, hi = join_viewf_nkeep;
    while (lo < hi) {
        uint32_t mid = lo + (hi - lo) / 2u;
        if ((uintptr_t)join_viewf_keep[mid] < (uintptr_t)o) {
            lo = mid + 1u;
        } else {
            hi = mid;
        }
    }
#ifdef JW_PLANT_AVKEEP
    return lo < join_viewf_nkeep;
#else
    return lo < join_viewf_nkeep && join_viewf_keep[lo] == o;
#endif
}

/* ---- VIEWF's histogram (diagnostic) ---- */

/* VIEWF's rewrites: the 32 most common (view, joiner's word, session's word), one JOIN_VIEWF_HIST line at the
 * admission (main thread). */
#define JOIN_VIEWF_HIST 32u
/* in Rust: session/join/join_world/state.rs */
static join_viewf_hist_rec join_viewf_hist[JOIN_VIEWF_HIST];
static unsigned join_viewf_hist_n;
static uint64_t join_viewf_hist_other;
/* in Rust: admit/views.rs */
static void join_viewf_hist_add(uint32_t rel, uint32_t have, uint32_t want) {
    for (unsigned k = 0; k < join_viewf_hist_n; k++) {
        if (join_viewf_hist[k].rel == rel && join_viewf_hist[k].have == have &&
            join_viewf_hist[k].want == want) {
#ifdef JW_PLANT_AVHIST
            join_viewf_hist[k].n += 2;
#else
            ++join_viewf_hist[k].n;
#endif
            return;
        }
    }
    if (join_viewf_hist_n < JOIN_VIEWF_HIST) {
        join_viewf_hist[join_viewf_hist_n].rel = rel;
        join_viewf_hist[join_viewf_hist_n].have = have;
        join_viewf_hist[join_viewf_hist_n].want = want;
        join_viewf_hist[join_viewf_hist_n++].n = 1;
    } else {
#ifdef JW_PLANT_AVOTHER
        join_viewf_hist_other += 2;
#else
        ++join_viewf_hist_other;
#endif
    }
}
static void join_viewf_hist_note(void) {
    char out[4096];
    size_t at = (size_t)snprintf(out, sizeof(out), "[X4LAN] NATIVE_GATE JOIN_VIEWF_HIST other=%llu",
                                 (unsigned long long)join_viewf_hist_other);
    for (unsigned k = 0; k < join_viewf_hist_n && at + 64 < sizeof(out); k++) {
        at += (size_t)snprintf(out + at, sizeof(out) - at, " %u:%x>%x*%llu", join_viewf_hist[k].rel,
                               join_viewf_hist[k].have, join_viewf_hist[k].want,
                               (unsigned long long)join_viewf_hist[k].n);
    }
    at += (size_t)snprintf(out + at, sizeof(out) - at, "\r\n");
    crash_note_write(out, (int)at);
}

/* ---- VIEWK ---- */

/* in Rust: session/join/join_world/state.rs */
/* VIEWK: the views the session left unpublished, as its: their view flags and, when their children are among
 * the joiner's, their children. */
static uintptr_t join_viewk_want[JOIN_VIEWK_CHILDREN]; /* the admission's scratch (main thread) */
/* in Rust: admit/views.rs */
/* in Rust: session/join/join_world/state.rs */
static uint64_t join_viewk_given, join_viewk_last;
/* VIEWK into the joiner, after GRAVD and before VIEWF. A view's pointer to a child is a counted reference, so
 * a child cut out of a view gives one back (given; last: its last one or none read, left). Else a child from
 * the save, which RCNT does not carry, would never be deleted here (C37; JOIN status row viewk_refs=). */
static void join_admit_viewk(const join_tables *s, const join_tables *mine) {
    const uint32_t cur = join_view_index();
    uint32_t j = 0;
    join_viewk_given = join_viewk_last = 0;
    for (uint32_t i = 0; i < s->nviewk; i++) {
        const join_viewk_rec *r = &s->viewk[i];
        const join_viewkc_rec *c = s->viewkc + j;
        j += r->count;
        unsigned char *object = join_object(join_runtime_of(mine, r->portable));
        if (!object) {
            ++join_rx.viewk_missing;
            continue;
        }
        if (r->flags) {
            ++join_rx.viewk_unmapped;
            continue;
        }
        unsigned char *block = object + JOIN_VIEW_SLOTS + (size_t)(cur ^ r->rel) * 0x80u;
        uintptr_t begin = 0;
        uint64_t n = 0;
        uint32_t vf = 0;
        if (!join_grav_vector(block + JOIN_VIEW_CHILDREN, &begin, &n) ||
            (n && !join_read((void *)begin, join_grav_ids, (size_t)n * 8u)) ||
            !join_read(block + JOIN_VIEW_FLAGS, &vf, 4)) {
            ++join_rx.viewk_missing;
            continue;
        }
        int ok = 1, same = n == r->count;
        for (uint32_t x = 0; x < r->count && ok; x++) {
            const uintptr_t want = (uintptr_t)join_object(join_runtime_of(mine, c[x].child));
            int found = 0;
            for (uint64_t y = 0; y < n && want; y++) {
                if ((uintptr_t)join_grav_ids[y] == want) {
                    found = 1;
                    break;
                }
            }
            if (!found) {
                ok = 0;
            } else {
                join_viewk_want[x] = want;
                if (same && (uintptr_t)join_grav_ids[x] != want) {
                    same = 0;
                }
            }
        }
        if (!ok) {
#ifdef JW_PLANT_AVSUPER
            join_rx.viewk_superset += 2;
#else
            ++join_rx.viewk_superset;
#endif
            continue;
        }
        if (same && vf == r->vflags) {
            ++join_rx.viewk_equal;
            continue;
        }
        if (!same) {
            for (uint32_t x = 0; x < r->count; x++) {
                (void)join_poke(begin + (uintptr_t)x * 8u, &join_viewk_want[x], 8);
            }
#ifdef JW_PLANT_AVCHILD
            const uintptr_t end = begin;
#else
            const uintptr_t end = begin + (uintptr_t)r->count * 8u;
#endif
            (void)join_poke((uintptr_t)(block + JOIN_VIEW_CHILDREN + 8u), &end, 8);
            ++join_rx.viewk_children;
#ifndef JW_PLANT_VIEWKREFS
            for (uint64_t y = 0; y < n; y++) {
                uint32_t x = 0;
                while (x < r->count && join_viewk_want[x] != (uintptr_t)join_grav_ids[y]) {
                    ++x;
                }
                if (x == r->count && join_grav_ids[y]) {
                    if (join_ref_give((unsigned char *)(uintptr_t)join_grav_ids[y]) == 1) {
                        ++join_viewk_given;
                    } else {
                        ++join_viewk_last;
                    }
                }
            }
#endif
        }
        if (vf != r->vflags) {
            (void)join_poke((uintptr_t)(block + JOIN_VIEW_FLAGS), &r->vflags, 4);
#ifdef JW_PLANT_AVFLAGS
            join_rx.viewk_flags += 2;
#else
            ++join_rx.viewk_flags;
#endif
        }
    }
}

/* ---- KEEP STAMPS ---- */

/* The navigation controllers whose stamps the joiner's first step must not write, for join_pcf_hook. Built at
 * the admission after NAV wrote the session's stamps: those the session does not republish in T+1 itself.
 * Switch: native_gate_join_keep_stamps (a join default). */
/* the C twin's only */
static int join_pcf_install(void); /* session/join/join.h */
/* in Rust: admit/views.rs */
static int join_ks_ptr_cmp(const void *a, const void *b) {
    const uintptr_t x = (uintptr_t)*(unsigned char *const *)a, y = (uintptr_t)*(unsigned char *const *)b;
    return x < y ? -1 : x > y;
}
static int join_ks_session_pending(const join_tables *s, uint64_t portable) {
    uint32_t lo = 0, hi = s->npend;
    while (lo < hi) {
        const uint32_t mid = lo + (hi - lo) / 2u;
        if (s->pend[mid].portable < portable) {
            lo = mid + 1u;
        } else {
            hi = mid;
        }
    }
#ifdef JW_PLANT_AVPEND
    return lo < s->npend && s->pend[lo].portable == portable;
#else
    return lo < s->npend && s->pend[lo].portable == portable && s->pend[lo].word;
#endif
}
/* The first of a component's session SPEC records (sorted by portable ID, then kind); nspec: none. */
static uint32_t join_ks_session_spec(const join_tables *s, uint64_t portable) {
    uint32_t lo = 0, hi = s->nspec;
    while (lo < hi) {
        const uint32_t mid = lo + (hi - lo) / 2u;
        if (s->spec[mid].portable < portable) {
            lo = mid + 1u;
        } else {
            hi = mid;
        }
    }
    return lo < s->nspec && s->spec[lo].portable == portable ? lo : s->nspec;
}
/* Whether a component is of a class: its slot +0x11e8, as BuildCache asks it (0x3d4c48). 1, 0, -1 not
 * readable. */
#define JOIN_KS_ISA 0x11e8u
#define JOIN_KS_ANY 0x79u /* a specification for every class: never stopped (0x3d4c3d) */
/* in Rust: native_calls.rs */
static int join_ks_isa_native(unsigned char *object, uint32_t klass) {
    return join_watch_call(object, JOIN_KS_ISA, (int)klass, 1);
}
typedef int (*join_ks_isa_fn)(unsigned char *, uint32_t);
/* in Rust: session/join/join_world/state.rs */
static join_ks_isa_fn join_ks_isa = join_ks_isa_native; /* tests replace it */
/* in Rust: admit/views.rs */
/* Whether the session's BuildCache of step T+1 hands the object flags of an ancestor's due cache
 * specification: an entry for a class goes down until an ancestor of that class. A class question that cannot
 * be asked counts as "not of that class". up[0] is the parent, up[n-1] the root. */
static int join_ks_under_spec(const join_tables *s, unsigned char *object, double step_time) {
    unsigned char *up[24];
    unsigned n = 0;
    for (unsigned char *at = object; n < 24u;) {
        unsigned char *parent = NULL;
        if (!join_read(at + JOIN_PARENT, &parent, 8) || !parent) {
            break;
        }
        up[n++] = parent;
        at = parent;
    }
    for (unsigned k = 0; k < n; k++) {
        uint64_t runtime = 0;
        unsigned klass = 0;
        if (!join_read(up[k] + 8, &runtime, 8) || !runtime) {
            continue;
        }
        const uint64_t portable = join_key(runtime, &klass);
        if (!portable) {
            continue;
        }
        for (uint32_t i = join_ks_session_spec(s, portable); i < s->nspec && s->spec[i].portable == portable;
             i++) {
            const join_spec_rec *e = &s->spec[i];
            double interval, last;
            int stopped = 0;
            memcpy(&interval, &e->interval, 8);
            memcpy(&last, &e->last, 8);
#ifdef JW_PLANT_AVTIME
            if (!e->flags || !(step_time > last + interval)) {
#else
            if (!e->flags || !(step_time >= last + interval)) {
#endif
                continue;
            }
            if (e->klass != JOIN_KS_ANY) {
                for (unsigned m = 1; m <= k && !stopped; m++) {
#ifdef JW_PLANT_AVCLASS
                    stopped = join_ks_isa(up[m], e->klass) != 0;
#else
                    stopped = join_ks_isa(up[m], e->klass) == 1;
#endif
                }
            }
            if (!stopped) {
                return 1;
            }
        }
    }
    return 0;
}
/* the C twin's only */
static void join_shape_hold_admit(const join_tables *s); /* session/join/join.h */
/* in Rust: admit/views.rs */
/* KEEP STAMPS at the admission: the list, sorted, and join_pcf_hook installed for step T+1. */
static void join_admit_keep_stamps(const join_tables *s, const join_tables *mine) {
    join_ks_n = 0;
    join_ks_listed = join_ks_pending = join_ks_spec = join_ks_missing = join_ks_over = 0;
    InterlockedExchange64(&join_ks_tick, 0);
    InterlockedExchange64(&join_ks_seen, 0);
    InterlockedExchange64(&join_ks_kept, 0);
    if (!join_ks_on || s->version < 13) {
        return;
    }
    double step_time;
    memcpy(&step_time, &s->gate.game, 8);
    step_time += 1.0 / (double)(s->gate.tick_hz ? s->gate.tick_hz : 60u); /* step T+1's game time */
    for (uint32_t i = 0; i < s->nnav; i++) {
        const join_nav_rec *r = &s->nav[i];
        unsigned char *c = NULL;
        uintptr_t vt = 0;
        if (r->relation != 0u) {
            continue; /* stamped by the gate's walk of T: the walk of T+1 stamps it again */
        }
#ifdef JW_PLANT_AVLIST
        join_ks_listed += 2;
#else
        ++join_ks_listed;
#endif
        if (join_ks_session_pending(s, r->portable)) {
            ++join_ks_pending;
            continue;
        } /* the session republishes it in T+1 itself */
        unsigned char *object = join_object(join_runtime_of(mine, r->portable));
        if (!object || !join_read(object + JOIN_CONTROLLER, &c, 8) || !c || !join_read(c, &vt, 8) ||
            vt != (uintptr_t)X4P(JOIN_NAV_VTABLE)) {
            ++join_ks_missing;
            continue;
        }
        if (join_ks_under_spec(s, object, step_time)) {
            ++join_ks_spec;
            continue;
        } /* the session republishes it in T+1 itself */
        if (join_ks_n >= JOIN_KS_MAX) {
            ++join_ks_over;
            continue;
        }
        join_ks_controller[join_ks_n++] = c;
    }
    if (join_ks_n > 1u) {
        qsort(join_ks_controller, join_ks_n, sizeof(join_ks_controller[0]), join_ks_ptr_cmp);
    }
    if (join_ks_n && join_pcf_install()) {
        InterlockedExchange64(&join_ks_tick, (LONG64)(s->gate.tick + 1u));
    } else {
        join_ks_n = 0;
    }
}

/* ---- BULLET at the admission ---- */

/* The joiner's own bullets after its load against the session's census, paired by macro and start time; the
 * joiner writes a burning shot's damage clock (join_bullet_clock) and the flight (join_bullet_flight). A
 * JOIN_BULLET line in the crash note per bullet missing, extra or apart and per beam with both sides' sweep (at
 * most JOIN_BULLET_LINES each); one JOIN_SHOTS line: the shots of no known controller (nothing of their flight
 * is written) with the last one's, then every word that still differs after that, and in how many.
 * Counters: the admission (main thread).
 * Status: bullets=session:own:paired:missing:extra:apart, bullet_clock=written:without an object,
 * bullet_flight=shots written:not possible. */
#define JOIN_BULLET_LINES 48u
/* in Rust: session/join/join_world/state.rs */
static uint64_t join_bul_session, join_bul_own, join_bul_paired, join_bul_missing, join_bul_extra,
        join_bul_apart, join_bul_clock, join_bul_clock_missing, join_bul_flight, join_bul_flight_missing;
/* in Rust: admit/views.rs */
/* One JOIN_BULLET line for a bullet missing, extra or apart; `more` is appended when given. */
static void join_bullet_line(unsigned *lines, const char *side, const char *why, const join_bullet_rec *r,
                             const char *more) {
    char out[640];
    uint64_t start = 0, last = 0, next = 0, w118 = 0, id = 0;
    uint32_t xyz[3] = {0, 0, 0};
#ifdef JW_PLANT_AVLINES
    if (*lines > JOIN_BULLET_LINES) {
#else
    if (*lines >= JOIN_BULLET_LINES) {
#endif
        return;
    }
    ++*lines;
    memcpy(&id, r->bullet + 8, 8);
    memcpy(&start, r->bullet + 0x278, 8);
    memcpy(&last, r->bullet + 0x268, 8);
    memcpy(&next, r->bullet + 0x270, 8);
    memcpy(&w118, r->bullet + 0x118, 8);
    memcpy(xyz, r->bullet + 0x150, 12);
    int n = snprintf(
            out, sizeof(out),
            "[X4LAN] NATIVE_GATE JOIN_BULLET side=%s why=%s id=%llx macro=%.40s start=%016llx last=%016llx next=%016llx zone=%016llx"
            " shooter=%016llx slot=%u flags=%x w118=%016llx at=%08x:%08x:%08x%s%s\r\n",
            side, why, (unsigned long long)id, r->macro, (unsigned long long)start, (unsigned long long)last,
            (unsigned long long)next, (unsigned long long)r->zone, (unsigned long long)r->shooter,
            r->position, r->flags, (unsigned long long)w118, xyz[0], xyz[1], xyz[2], more ? " " : "",
            more ? more : "");
    if (n > 0) {
        crash_note_write(out, n < (int)sizeof(out) ? n : (int)sizeof(out) - 1);
    }
}
static int join_bullet_same(const join_bullet_rec *a, const join_bullet_rec *b, int shooter) {
    return !memcmp(a->bullet + 0x278, b->bullet + 0x278, 8) &&
#ifdef JW_PLANT_AVMATCH
           !memcmp(a->macro, b->macro, JOIN_BULLET_MACRO) && a->shooter == b->shooter && shooter >= 0;
#else
           !memcmp(a->macro, b->macro, JOIN_BULLET_MACRO) && (!shooter || a->shooter == b->shooter);
#endif
}
/* A beam and a clinging shot hurt every 0.1 s by their own clock, X4's -1 meaning "now". X4's save leaves the
 * clock out, so each one burning at T hurt its target in the joiner's first step whatever the session's clock
 * said. a: the session's shot; b: the joiner's own. */
static void join_bullet_clock(const join_bullet_rec *a, const join_bullet_rec *b) {
    double clock;
    uint64_t runtime;
    memcpy(&clock, a->bullet + X4_OFF_BULLET_LAST_DAMAGE_TIME, 8);
    if (!isfinite(clock) || clock <= -0.9999) {
        return; /* no tick yet, on both sides */
    }
    memcpy(&runtime, b->bullet + 8, 8);
    unsigned char *object = join_object(runtime);
    if (!object) {
        ++join_bul_clock_missing;
        return;
    }
    join_bul_clock += (unsigned)join_poke((uintptr_t)(object + X4_OFF_BULLET_LAST_DAMAGE_TIME), &clock, 8);
}
/* X4's save keeps a shot's turn as angles, which come back with other last bits, and of a beam's sweep only
 * the start, in name: the load starts the sweep now and without an angle, so a beam burning at T pointed
 * elsewhere for the rest of its life. The joiner's shot takes the session's place, turn, start and speeds, a
 * beam its sweep. a: the session's shot; b: the joiner's own, which takes what is written too. */
static void join_bullet_flight(const join_bullet_rec *a, join_bullet_rec *b) {
    static const struct {
        uint32_t kind, at, bytes;
    } part[] = {{JOIN_BULLET_LINEAR, 0x20, 0x48},
                {JOIN_BULLET_LINEAR, 0x80, 0x20},
                {JOIN_BULLET_STATIC, 0x10, 0x40},
                {JOIN_BULLET_SCALE, 0x60, 8},
                {JOIN_BULLET_SCALE, 0x80, 12}};
    const uint32_t shape = JOIN_BULLET_NO_MOTION | JOIN_BULLET_BEAM;
    const int grows = a->motion_kind == JOIN_BULLET_SCALE, beam = a->flags & JOIN_BULLET_BEAM;
    unsigned char *motion = NULL, *inner = NULL;
    uint64_t runtime;
    int wrote = 0;
    if (a->flags & b->flags & JOIN_BULLET_NO_MOTION) {
        return; /* neither has one */
    }
    memcpy(&runtime, b->bullet + 8, 8);
    unsigned char *object = join_object(runtime);
    if (a->motion_kind != b->motion_kind || ((a->flags ^ b->flags) & shape) || !object ||
        !join_read(object + JOIN_CONTROLLER, &motion, 8) || !motion ||
        (grows && !join_read(motion + JOIN_BULLET_INNER, &inner, 8)) || (beam && !inner)) {
        ++join_bul_flight_missing;
        return;
    }
    if (grows) {
        wrote = join_bullet_growth(a, b, motion, inner);
        motion = inner;
    }
    for (unsigned i = 0; i < sizeof(part) / sizeof(part[0]); i++) {
        if (part[i].kind == a->motion_kind && (!grows || beam)) {
            wrote |= join_poke((uintptr_t)(motion + part[i].at), a->motion + part[i].at, part[i].bytes);
            memcpy(b->motion + part[i].at, a->motion + part[i].at, part[i].bytes);
        }
    }
    join_bul_flight += (unsigned)wrote;
}
/* A beam's sweep on both sides, before the joiner takes the session's. */
static void join_bullet_sweep(unsigned *lines, const join_bullet_rec *a, const join_bullet_rec *b) {
    char text[200];
    uint64_t start[2];
    uint32_t x[3], y[3];
    memcpy(&start[0], a->motion + 0x60, 8);
    memcpy(&start[1], b->motion + 0x60, 8);
    memcpy(x, a->motion + 0x80, 12);
    memcpy(y, b->motion + 0x80, 12);
    (void)snprintf(text, sizeof(text),
                   "start=%016llx/%016llx wobble=%08x/%08x sweep=%08x/%08x life=%08x/%08x",
                   (unsigned long long)start[0], (unsigned long long)start[1], x[0], y[0], x[1], y[1], x[2],
                   y[2]);
    join_bullet_line(lines, "both", "beam", a, text);
}
/* Two words of a shot that say the same: equal, or both an address of their own process. */
static int join_bullet_word_same(uint64_t x, uint64_t y) {
    return x == y || (x >= (1ull << 32) && x < (1ull << 47) && y >= (1ull << 32) && y < (1ull << 47));
}
#define JOIN_SHOT_WORDS ((JOIN_BULLET_MOTION + JOIN_BULLET_BYTES) / 8u) /* the motion's, then the bullet's */
static void join_bullet_tally(const join_bullet_rec *a, const join_bullet_rec *b, uint32_t *count) {
    for (unsigned i = 0; i < JOIN_SHOT_WORDS; i++) {
        const unsigned at = 8u * i;
        const int motion = at < JOIN_BULLET_MOTION;
        uint64_t x, y;
        memcpy(&x, motion ? a->motion + at : a->bullet + (at - JOIN_BULLET_MOTION), 8);
        memcpy(&y, motion ? b->motion + at : b->bullet + (at - JOIN_BULLET_MOTION), 8);
        count[i] += (at != JOIN_BULLET_MOTION + 8u) && !join_bullet_word_same(x, y); /* not the runtime ID */
    }
}
/* A shot whose controller is none of the kinds the joiner writes. */
static int join_bullet_other(const join_bullet_rec *r) {
    return !(r->flags & JOIN_BULLET_NO_MOTION) && r->motion_kind != JOIN_BULLET_LINEAR &&
           r->motion_kind != JOIN_BULLET_STATIC && r->motion_kind != JOIN_BULLET_SCALE;
}
static void join_shots_line(const uint32_t *count, unsigned beams, unsigned others, uint32_t kind) {
    char out[2400];
    int at = snprintf(out, sizeof(out),
                      "[X4LAN] NATIVE_GATE JOIN_SHOTS paired=%llu flight=%llu:%llu beams=%u other=%u:%x words=",
                      (unsigned long long)join_bul_paired, (unsigned long long)join_bul_flight,
                      (unsigned long long)join_bul_flight_missing, beams, others, kind);
    for (unsigned i = 0; i < JOIN_SHOT_WORDS; i++) {
        const unsigned o = 8u * i;
        const int motion = o < JOIN_BULLET_MOTION;
        if (count[i] && at + 24 < (int)sizeof(out)) {
            at += snprintf(out + at, sizeof(out) - (size_t)at, "%c%x:%u,", motion ? 'm' : 'b',
                           motion ? o : o - JOIN_BULLET_MOTION, count[i]);
        }
    }
    at += snprintf(out + at, sizeof(out) - (size_t)at, "\r\n");
    crash_note_write(out, at);
}
/* The joiner's shots by their start time: `list` holds `size` first places (a power of two), then one next place per
 * shot; a place is a shot's index + 1, 0 none. Lower indexes come first. */
static uint32_t join_bullet_place(const join_bullet_rec *r, uint32_t size) {
    uint64_t start;
    memcpy(&start, r->bullet + 0x278, 8);
    return (uint32_t)((start * 0x9e3779b97f4a7c15ull) >> 32) & (size - 1u);
}
static uint32_t *join_bullet_places(const join_bullet_rec *own, uint32_t n, uint32_t *size) {
    uint32_t s = 1u;
    while (s < n && s < (1u << 20)) {
        s <<= 1;
    }
    uint32_t *list = calloc((size_t)s + n, sizeof(*list));
    for (uint32_t j = n; list && j-- > 0;) {
        const uint32_t p = join_bullet_place(&own[j], s);
        list[s + j] = list[p];
        list[p] = j + 1u;
    }
    *size = s;
    return list;
}
/* BULLET at the admission: the pairing, the clocks, the flight and the lines. Without memory for it every shot
 * counts as missing. */
static void join_admit_bullets(const join_tables *s) {
    join_tables own;
    uint32_t cap = 0;
    unsigned lines = 0, beam_lines = 0, beams = 0, others = 0;
    uint32_t kind = 0;
    uint32_t size = 0, *places = NULL, count[JOIN_SHOT_WORDS] = {0};
    unsigned char *used = NULL;
    memset(&own, 0, sizeof(own));
    join_bul_session = s->nbullet;
    join_bul_own = join_bul_paired = join_bul_missing = join_bul_extra = join_bul_apart = 0;
    join_bul_clock = join_bul_clock_missing = join_bul_flight = join_bul_flight_missing = 0;
    join_capture_bullets(&own, &cap);
    join_bul_own = own.nbullet;
    if (own.nbullet && (!(used = calloc(own.nbullet, 1)) ||
                        !(places = join_bullet_places(own.bullet, own.nbullet, &size)))) {
        join_bul_missing = s->nbullet;
        free(used);
        free(own.bullet);
        return;
    }
    for (uint32_t i = 0; i < s->nbullet; i++) {
        const join_bullet_rec *a = &s->bullet[i];
        uint32_t j = own.nbullet;
        for (int shooter = 1; places && shooter >= 0 && j == own.nbullet; shooter--) {
            for (uint32_t p = places[join_bullet_place(a, size)]; p; p = places[size + p - 1u]) {
                if (!used[p - 1u] && join_bullet_same(a, &own.bullet[p - 1u], shooter)) {
                    j = p - 1u;
                    break;
                }
            }
        }
        if (j == own.nbullet) {
            ++join_bul_missing;
            join_bullet_line(&lines, "session", "missing", a, NULL);
            continue;
        }
        used[j] = 1;
        ++join_bul_paired;
        join_bullet_clock(a, &own.bullet[j]);
        if (a->flags & JOIN_BULLET_BEAM) {
            ++beams;
            join_bullet_sweep(&beam_lines, a, &own.bullet[j]);
        } else if (join_bullet_other(a)) {
            ++others;
            kind = a->motion_kind;
        }
        join_bullet_flight(a, &own.bullet[j]);
        join_bullet_tally(a, &own.bullet[j], count);
        {
            const join_bullet_rec *b = &own.bullet[j];
            char text[360] = "words=";
            size_t at = 6;
            unsigned words = 0;
            for (unsigned pass = 0; pass < 2; pass++) {
                for (unsigned o = 0; o < JOIN_BULLET_BYTES;
                     o += 8) { /* the flight's words (+0x260..) first, then the rest */
                    if ((o >= 0x260u) != (pass == 0)) {
                        continue;
                    }
                    uint64_t x, y;
                    memcpy(&x, a->bullet + o, 8);
                    memcpy(&y, b->bullet + o, 8);
                    if (o == 8u || join_bullet_word_same(x, y)) {
                        continue;
                    }
                    if (++words <= 8u && at + 48 < sizeof(text)) {
                        at += (size_t)snprintf(text + at, sizeof(text) - at, "%s+%x:%llx/%llx",
                                               words > 1 ? "," : "", o, (unsigned long long)x,
                                               (unsigned long long)y);
                    }
                }
            }
            if (a->shooter != b->shooter || a->zone != b->zone) {
                ++words;
                if (at + 60 < sizeof(text)) {
                    at += (size_t)snprintf(text + at, sizeof(text) - at, ",owner:%llx/%llx",
                                           (unsigned long long)b->zone, (unsigned long long)b->shooter);
                }
            }
            if (words) {
#ifdef JW_PLANT_AVAPART
                join_bul_apart += 2;
#else
                ++join_bul_apart;
#endif
                join_bullet_line(&lines, "both", "apart", a, text);
            }
        }
    }
    for (uint32_t j = 0; j < own.nbullet; j++) {
        if (!used[j]) {
            ++join_bul_extra;
            join_bullet_line(&lines, "joiner", "extra", &own.bullet[j], NULL);
        }
    }
    join_shots_line(count, beams, others, kind);
    free(places);
    free(used);
    free(own.bullet);
}
#endif
