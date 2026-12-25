/* Join world part: the views' published motion back after the joiner's first two steps. C in both builds.
 * Included by session/join/join_world_parts.h before admit/world.h. */

/* A load leaves a one-shot publication on every object it makes (kind 7: the cached parent, the pose, the motion).
 * X4 runs it in step T+1 for one view and in T+2 for the other. join_gravp_restore puts the session's poses back;
 * the motion beside them (+0x50..+0x6f, speed and turning) came back nowhere before 25 Dec, so an object the session
 * publishes no more showed its speed of today here and an old one there, to all that read it: avoidance, the paths,
 * missiles, a hit's push. The parts of a ship are among them, since X4 publishes the ship's speed at the part's place.
 * What the session publishes itself in these steps stays the joiner's:
 *   an object of join_gravp_set   its motion goes the way of its pose: back while the entry holds
 *   any other                     back while its attention is below JOIN_VIEWF_KEEP, at T (join_gravp_class) and now,
 *                                 no request of a parent for speeds is due (join_motion_asked) and its chain of
 *                                 parents is the admission's
 * A view is mended once, since X4 runs the one-shot once for each, and one that was left stays X4's. Rides on native_gate_join_viewm (default on).
 * Crash note JOIN_MOTION_BACK, one after each of the two steps: the objects looked at, the views apart, those put back,
 * those left by reason (high attention, a request due, moved, the second time), the objects gone, the greatest
 * difference of a view put back in m/s and rad/s, and the time it took. */
typedef struct {
    uint64_t runtime, portable, chain;
    const join_viewm_rec *want; /* NULL: the session had no motion in either view */
    uint32_t done, x4s;         /* bit v: view v was mended; it was left as X4 wrote it */
} join_motion_item;
static join_motion_item *join_motion;
static uint32_t join_motion_n, join_motion_cur; /* the current view at T */
static uint64_t join_motion_put, join_motion_apart;
static unsigned char *join_motion_at(unsigned char *object, uint32_t v) {
    unsigned char *pose = NULL;
    return object && join_read(object + JOIN_VIEW_SLOTS + (size_t)v * 0x80u + JOIN_VIEW_POSE, &pose, 8) && pose
                   ? pose + JOIN_VIEWM_AT
                   : NULL;
}
/* The parents up to the root, folded. */
static uint64_t join_motion_chain(unsigned char *object) {
    uint64_t sum = 0;
    for (unsigned n = 0; n < 24u && object; n++) {
        unsigned char *parent = NULL;
        if (!join_read(object + JOIN_PARENT, &parent, 8)) {
            return 0;
        }
        sum = (sum ^ (uint64_t)(uintptr_t)parent) * 0x100000001b3ull + 1u;
        object = parent;
    }
    return sum;
}
/* The session's requests for speeds (SPEC), as they stand before the step that is judged. X4's own lasting request of a
 * sector near a player asks for places alone (flags 0x4b), and X4MP_SECTOR_SPEEDS=2 adds the speed: only a request with it
 * publishes one. Only spec and nspec are used. */
#define JOIN_MOTION_SPEED 0x10u
static join_tables join_motion_asks;
static void join_motion_forget(void) {
    free(join_motion);
    free(join_motion_asks.spec);
    memset(&join_motion_asks, 0, sizeof(join_motion_asks));
    join_motion = NULL;
    join_motion_n = 0;
}
/* The list at the admission. */
static void join_motion_ask(const join_tables *s) {
    if (!s->nspec || !(join_motion_asks.spec = malloc(s->nspec * sizeof(*s->spec)))) {
        return;
    }
    for (uint32_t i = 0; i < s->nspec; i++) {
        if (s->spec[i].flags & JOIN_MOTION_SPEED) {
            join_motion_asks.spec[join_motion_asks.nspec++] = s->spec[i];
        }
    }
}
/* And after step T+1, as X4's build leaves it (0x3d4a80): what was due has that step's time; a one-shot goes from -1 to
 * -0.5 and then away. */
static void join_motion_asked(double when) {
    uint32_t kept = 0;
    for (uint32_t i = 0; i < join_motion_asks.nspec; i++) {
        join_spec_rec r = join_motion_asks.spec[i];
        double interval, last;
        memcpy(&interval, &r.interval, 8);
        memcpy(&last, &r.last, 8);
        if (when >= last + interval) {
            memcpy(&r.last, &when, 8);
        }
        if (interval < 0) {
            if (interval >= -0.5) {
                continue;
            }
            interval += 0.5;
            memcpy(&r.interval, &interval, 8);
        }
        join_motion_asks.spec[kept++] = r;
    }
    join_motion_asks.nspec = kept;
}
/* At the admission, after VIEWM: the joiner's objects that have a published block, with the session's motion. */
static void join_motion_keep(const join_tables *s, const join_tables *mine) {
    join_motion_forget();
    join_motion_put = join_motion_apart = 0;
    if (!join_viewm_on || !s->nviewm || !mine->nids || !(join_motion = malloc(mine->nids * sizeof(*join_motion)))) {
        return;
    }
    join_motion_ask(s);
    join_motion_cur = join_view_index();
    for (uint32_t i = 0, k = 0; i < mine->nids; i++) { /* both lists are sorted by portable ID */
        const uint64_t portable = mine->ids[i].portable;
        unsigned char *object = portable ? join_object(mine->ids[i].runtime) : NULL;
        if (!join_motion_at(object, 0) && !join_motion_at(object, 1)) {
            continue;
        }
        while (k < s->nviewm && s->viewm[k].portable < portable) {
            ++k;
        }
        join_motion[join_motion_n++] = (join_motion_item){
                mine->ids[i].runtime, portable, join_motion_chain(object),
                k < s->nviewm && s->viewm[k].portable == portable ? &s->viewm[k] : NULL, 0, 0};
    }
}
/* The restore's entry of a view; NULL: the object is none of its set. */
static const join_gravp_settled *join_motion_settled(uint64_t runtime, uint32_t slot) {
    uint32_t lo = 0, hi = join_gravp_nset;
    while (lo < hi) {
        const uint32_t mid = lo + (hi - lo) / 2u;
        const join_gravp_settled *e = &join_gravp_set[mid];
        if (e->runtime < runtime || (e->runtime == runtime && e->slot < slot)) {
            lo = mid + 1u;
        } else {
            hi = mid;
        }
    }
    return lo < join_gravp_nset && join_gravp_set[lo].runtime == runtime && join_gravp_set[lo].slot == slot
                   ? &join_gravp_set[lo]
                   : NULL;
}
/* Whose publication of step `at` (1, 2) this is: 0 the load's, else the reason to leave it (JOIN_MOTION_BACK's). */
enum { JOIN_MOTION_HIGH = 1, JOIN_MOTION_DUE, JOIN_MOTION_MOVED, JOIN_MOTION_AGAIN, JOIN_MOTION_WHY };
static unsigned join_motion_whose(const join_tables *s, const join_motion_item *e, unsigned char *object, uint32_t v,
                                  uint32_t at, double when) {
    const join_gravp_settled *pose = join_motion_settled(e->runtime, v);
    uint32_t now = JOIN_VIEWF_KEEP;
    int stale = 0;
    if (e->done >> v & 1u) {
        return JOIN_MOTION_AGAIN;
    }
    if (pose) {
        return join_gravp_set[pose->head].dropped                ? JOIN_MOTION_MOVED
               : pose->extra && at > JOIN_GRAVP_SETTLED_STEPS ? JOIN_MOTION_HIGH
                                                              : 0u;
    }
    if (join_spec_in_progress(s, e->portable)) {
        return JOIN_MOTION_DUE;
    }
    if (join_gravp_class(s, e->portable, 0, &stale) != 1 || !join_read(object + JOIN_ATTENTION, &now, 4) ||
        now >= JOIN_VIEWF_KEEP) {
        return JOIN_MOTION_HIGH;
    }
    if (!e->chain || join_motion_chain(object) != e->chain) {
        return JOIN_MOTION_MOVED;
    }
    return join_ks_under_spec(&join_motion_asks, object, when) ? JOIN_MOTION_DUE : 0u;
}
static float join_motion_far(const float *own, const float *want) {
    const float x = own[0] - want[0], y = own[1] - want[1], z = own[2] - want[2];
    return sqrtf(x * x + y * y + z * z);
}
/* After the steps T+1 and T+2 (at 1, 2), after join_gravp_restore. when: that step's game time. */
static void join_motion_back(const join_tables *s, uint64_t completed, uint32_t at, double when) {
    static const float still[JOIN_VIEWM_BYTES / 4u];
    uint64_t apart = 0, put = 0, gone = 0, left[JOIN_MOTION_WHY] = {0};
    float most = 0, turn = 0;
    LARGE_INTEGER from, to, rate;
    char row[320];
    if (!join_motion || !at || at > JOIN_GRAVP_LOAD_STEPS) {
        return;
    }
    QueryPerformanceFrequency(&rate);
    QueryPerformanceCounter(&from);
    for (uint32_t i = 0; i < join_motion_n; i++) {
        join_motion_item *e = &join_motion[i];
        unsigned char *object = join_object(e->runtime);
        if (!object) {
            ++gone;
            continue;
        }
        for (uint32_t v = 0; v < 2u; v++) {
            float own[JOIN_VIEWM_BYTES / 4u], want[JOIN_VIEWM_BYTES / 4u];
            unsigned char *m = join_motion_at(object, v);
            if (!m || (e->x4s >> v & 1u) || !join_read(m, own, sizeof(own))) {
                continue;
            }
            memcpy(want, e->want ? (const void *)e->want->motion[v ^ join_motion_cur] : (const void *)still,
                   sizeof(want));
            if (!memcmp(own, want, sizeof(own))) {
                continue;
            }
            ++apart;
            const unsigned why = join_motion_whose(s, e, object, v, at, when);
            if (why) {
                e->x4s |= 1u << v;
                ++left[why];
            } else if (join_poke((uintptr_t)m, want, sizeof(want))) {
                const float d = join_motion_far(own, want), t = join_motion_far(own + 4, want + 4);
                e->done |= 1u << v;
                ++put;
                most = d > most ? d : most;
                turn = t > turn ? t : turn;
            }
        }
    }
    join_motion_apart += apart;
    join_motion_put += put;
    QueryPerformanceCounter(&to);
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_MOTION_BACK tick=%llu looked=%u apart=%llu put=%llu high=%llu "
                           "due=%llu moved=%llu again=%llu gone=%llu most=%.6f turn=%.6f us=%lld\r\n",
                           (unsigned long long)completed, join_motion_n, (unsigned long long)apart,
                           (unsigned long long)put, (unsigned long long)left[JOIN_MOTION_HIGH],
                           (unsigned long long)left[JOIN_MOTION_DUE], (unsigned long long)left[JOIN_MOTION_MOVED],
                           (unsigned long long)left[JOIN_MOTION_AGAIN], (unsigned long long)gone, (double)most,
                           (double)turn, (long long)((to.QuadPart - from.QuadPart) * 1000000 / rate.QuadPart));
    if (n > 0) {
        crash_note_write(row, n < (int)sizeof(row) ? n : (int)sizeof(row) - 1);
    }
    if (at == JOIN_GRAVP_LOAD_STEPS) {
        join_motion_forget();
    } else {
        join_motion_asked(when);
    }
}
