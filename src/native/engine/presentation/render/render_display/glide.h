/* Render display, part: a ship that a record set anew glides to its place, in this PC's picture only. */

/* Where sectors are shared, a ship that is otherwise on one PC is told once more by its owner and set in the record's
 * step (perf/sector_owner/onward.rs). There it would jump before the eyes of whoever looks. So the picture goes on
 * from where it had the ship: what the step moved it by, beyond its own motion of the step before, stands between the
 * place and the picture from then on, and goes to nothing in about a second. The simulation knows nothing of it.
 * The view shows what a record did in its own step or in one of the next two, so all three are looked at; a step in
 * which nothing jumped leaves nothing between.
 * A ship that is drawn ahead (render_ahead.h) takes over a jump by itself there: it gets its own motion from here alone.
 * Not covered: a ship that is in another zone than the step before, for its place is counted from there; one moved by
 * more than RDISP_SNAP_POSITION; its shots and trails; and a session without frames between the steps, which has no
 * sample of a step. A display module taken from Rust has no such part. */
#define RDISP_GLIDES 256u
/* Steps from the record's on in which the view may show what it did. */
#define RDISP_GLIDE_STEPS 3u
/* Seconds after which a third of the way is left. */
#define RDISP_GLIDE_TAU 0.25
/* So near to its place, in metres and in radians, a ship is there. */
#define RDISP_GLIDE_M 0.02
#define RDISP_GLIDE_RAD 0.002
typedef struct {
    unsigned char *object;
    uint64_t id, tick;             /* the step of its record */
    double dp[3], w[3];            /* from its place to where it is drawn, as a motion: at the last step, */
    double was_dp[3], was_w[3];    /* and one step back of that place */
} rdisp_glide;
static rdisp_glide rdisp_glides[RDISP_GLIDES];
static unsigned rdisp_glide_count;
static unsigned short rdisp_glide_of[RDISP_ITEMS]; /* an item's place there (+1), while there are any */
static uint64_t rdisp_glided, rdisp_glide_full;    /* ships that glided; and those there was no room for */
static double rdisp_glide_m;                       /* the furthest */

#ifdef X4_RUST_BRIDGE
extern uint32_t x4sown_set_anew(uint64_t *out, uint32_t room);
#else
static __inline uint32_t x4sown_set_anew(uint64_t *out, uint32_t room) {
    (void)out;
    (void)room;
    return 0;
}
#endif
static uint32_t (*rdisp_glide_told)(uint64_t *out, uint32_t room) = x4sown_set_anew; /* a test has its own */

/* What is left of a way after so many steps. */
static double rdisp_glide_left(double steps) {
    return exp(-steps * PREDICT_DT / RDISP_GLIDE_TAU);
}
/* It is drawn at its place. */
static void rdisp_glide_end(rdisp_glide *g) {
    memset(g->dp, 0, sizeof(g->dp));
    memset(g->w, 0, sizeof(g->w));
    memset(g->was_dp, 0, sizeof(g->was_dp));
    memset(g->was_w, 0, sizeof(g->was_w));
}
/* The ship `object` with the ID `id` was set anew in step `tick`. */
static void rdisp_glide_add(unsigned char *object, uint64_t id, uint64_t tick) {
    if (!object || stats.issued >= tick + RDISP_GLIDE_STEPS) {
        return;
    }
    for (unsigned i = 0; i < rdisp_glide_count; i++) {
        if (rdisp_glides[i].object == object && rdisp_glides[i].id == id) {
            rdisp_glides[i].tick = tick;
            return;
        }
    }
    if (rdisp_glide_count >= RDISP_GLIDES) {
        ++rdisp_glide_full;
        return;
    }
    rdisp_glide *g = &rdisp_glides[rdisp_glide_count++];
    memset(g, 0, sizeof(*g));
    g->object = object;
    g->id = id;
    g->tick = tick;
}
/* The step moved `it`, which was `was` in the sample before, by something that may be a record's: it goes on as before
 * in the picture, and what is between goes to `g`. */
static void rdisp_glide_take(rdisp_glide *g, const rdisp_item *was, rdisp_item *it) {
    rdisp_xf from, now, next;
    double dp[3], w[3];
    rdisp_xf_from(was->pose, &from);
    rdisp_xf_from(it->pose, &now);
    next = from;
    if (was->moved) {
        rdisp_advance(&from, was->dp, was->w, 1.0, &next);
    }
    rdisp_motion_of(&now, &next, dp, w);
    const double far_off = rdisp_norm3(dp);
    if (!(far_off < RDISP_SNAP_POSITION)) {
        rdisp_glide_end(g); /* at once: the way so far, too */
        return;
    }
    if (far_off > rdisp_glide_m) {
        rdisp_glide_m = far_off;
    }
    for (unsigned i = 0; i < 3; i++) {
        g->dp[i] += dp[i];
        g->was_dp[i] += dp[i];
        g->w[i] += w[i];
        g->was_w[i] += w[i];
        it->dp[i] = was->moved ? was->dp[i] : 0.0;
        it->w[i] = was->moved ? was->w[i] : 0.0;
    }
    it->motion = 1;
    it->moved = was->moved;
    it->snap = 0;
}
/* Once a step, after the step's sample. */
static void rdisp_glide_step(void) {
    uint64_t told[3 * RDISP_GLIDES];
    const uint32_t n = rdisp_glide_told(told, RDISP_GLIDES);
    if (!n && !rdisp_glide_count) {
        return;
    }
    for (uint32_t i = 0; i < n && i < RDISP_GLIDES; i++) {
        rdisp_glide_add((unsigned char *)(uintptr_t)told[3 * i], told[3 * i + 1], told[3 * i + 2]);
    }
    memset(rdisp_glide_of, 0, sizeof(rdisp_glide_of));
    const double left = rdisp_glide_left(1.0);
    unsigned kept = 0;
    for (unsigned i = 0; i < rdisp_glide_count; i++) {
        rdisp_glide g = rdisp_glides[i];
        const int at = rdisp_items_valid ? rdisp_lookup(rdisp_gen, g.object) : -1;
        const int is_new = stats.issued < g.tick + RDISP_GLIDE_STEPS;
        rdisp_item *it = at >= 0 ? &rdisp_items[rdisp_gen][at] : NULL;
        if (!it || it->id != g.id) {
            continue;
        }
        const int before = it->fresh ? -1 : rdisp_lookup(rdisp_gen ^ 1, g.object);
        const rdisp_item *was = before >= 0 ? &rdisp_items[rdisp_gen ^ 1][before] : NULL;
        if (!was || was->parent != it->parent) {
            rdisp_glide_end(&g);
        } else {
            for (unsigned k = 0; k < 3; k++) {
                g.was_dp[k] = g.dp[k];
                g.was_w[k] = g.w[k];
                g.dp[k] *= left;
                g.w[k] *= left;
            }
            if (is_new) {
                rdisp_glide_take(&g, was, it);
            }
        }
        if (!is_new && rdisp_norm3(g.dp) < RDISP_GLIDE_M && rdisp_norm3(g.w) < RDISP_GLIDE_RAD) {
            ++rdisp_glided;
            continue;
        }
        rdisp_glides[kept] = g;
        rdisp_glide_of[at] = (unsigned short)++kept;
    }
    rdisp_glide_count = kept;
}
/* The one of the item `index`, or NULL. */
static const rdisp_glide *rdisp_glide_at(unsigned index) {
    const unsigned place = rdisp_glide_count ? rdisp_glide_of[index] : 0;
    return place && place <= rdisp_glide_count ? &rdisp_glides[place - 1] : NULL;
}
/* `x`, the ship's own place `s` steps from the last one, as it is drawn then. */
static void rdisp_glide_show(const rdisp_glide *g, double s, rdisp_xf *x) {
    const double back = s < 0 ? (s > -1.0 ? -s : 1.0) : 0.0, left = s > 0 ? rdisp_glide_left(s) : 1.0;
    double dp[3], w[3];
    for (unsigned i = 0; i < 3; i++) {
        dp[i] = left * g->dp[i] + back * (g->was_dp[i] - g->dp[i]);
        w[i] = left * g->w[i] + back * (g->was_w[i] - g->w[i]);
    }
    rdisp_advance(x, dp, w, 1.0, x);
}
