#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: FLIGHT, SPLINE (version 5) and AGENT (version 6). Included by session/join/join_world.h
 * only. */

/* ---- FLIGHT and SPLINE (version 5) ---- */

/* A linear flight model's state and its leg spline, which the save does not hold: a loaded model starts a
 * new leg from its own clock where the session's moves on along its leg. */
#define JOIN_AGENT_MODEL 0xf10u /* the Agent's flight control model */
#define JOIN_FLIGHT_LINEAR 0x2c4f610u /* U::Path::LinearFlightControlModel (model type 3) */
/* a FLIGHT record's kind for a pilot slot ship's Agent without a flight model */
#define JOIN_FLIGHT_NOMODEL 1u
#define JOIN_FLIGHT_OWNER 0x10u /* the model's Agent */
#define JOIN_FLIGHT_WORD_AT 0x60u /* SetState's third argument (0 from the Agent update) */
#define JOIN_FLIGHT_SPLINE 0xe0u /* the leg spline, a Math::CompositeSpline<5> */
#define JOIN_FLIGHT_SPLINE_VT 0x2b6c6d0u
#define JOIN_FLIGHT_SEGMENTS_AT 0xf0u /* spline +0x10: {begin, end, capacity} of 0xa0-byte Bezier segments */
#define JOIN_FLIGHT_PAIRS_AT 0x108u /* spline +0x28: {begin, end, capacity} of 8-byte parameter pairs */
/* Math::BezierSpline, at a segment's +0x10 */
#define JOIN_FLIGHT_BEZIER_VT 0x2a84ef8u
#define JOIN_FLIGHT_BEZIER_AT 0x10u
/* the C twin's only */
#define JOIN_FLIGHT_ALLOC 0x974c0u /* the engine's allocator (SMem below 0x1000 bytes, aligned above) */
#define JOIN_FLIGHT_IMAGE 0x6fa9000u
/* in Rust: x4 facts (port_tail_join.facts), read by c_api.rs flight_ranges */
static const struct {
    uint16_t at, len;
} join_flight_ranges[] = {{0x20, 0x40}, {0x68, 0x78}, {0xe8, 4}, {0x120, 0xc}, {0x130, 4}};
#endif
_Static_assert(0x40 + 0x78 + 4 + 0xc + 4 == JOIN_FLIGHT_STATE, "FLIGHT state ranges");
/* So many numbers of legs were a zero with a minus and were carried as 0 (join_flight_fourths), in this process. */
static uint64_t join_flight_zeros;
#ifndef X4MP_RUST_JOIN_WORLD
/* in Rust: session/join/join_world/shapes_flight.rs */
/* The records a FLIGHT section names in SPLINE, in order; 0 when they differ in any way. */
static int join_flight_shape(const join_flight_rec *f, uint32_t nf, const join_spline_rec *sp, uint32_t ns) {
    static const unsigned char zero[JOIN_FLIGHT_STATE];
    uint32_t j = 0;
    for (uint32_t i = 0; i < nf; i++) {
        const join_flight_rec *r = &f[i];
        if (!r->portable || !r->kind || r->reserved || (r->flags & ~7u) ||
            r->segments > JOIN_FLIGHT_SEGMENTS || r->pairs > JOIN_FLIGHT_PAIRS) {
            return 0;
        }
        if (r->flags & JOIN_FLIGHT_OTHER) {
            if (r->flags != JOIN_FLIGHT_OTHER || r->kind == JOIN_FLIGHT_LINEAR ||
                memcmp(r->state, zero, sizeof(zero))) {
                return 0;
            }
        } else if (r->kind == X4_RVA_HIGHWAY_FLIGHT_CONTROL_MODEL_VTABLE) {
            if (r->flags || r->segments || r->pairs ||
                memcmp(r->state + X4_HIGHWAY_FLIGHT_CONTROL_MODEL_WORDS, zero,
                       sizeof(zero) - X4_HIGHWAY_FLIGHT_CONTROL_MODEL_WORDS)) {
                return 0;
            }
        } else if (r->kind != JOIN_FLIGHT_LINEAR) {
            return 0;
        }
        if ((r->flags & (JOIN_FLIGHT_OTHER | JOIN_FLIGHT_UNCARRIED)) && (r->segments || r->pairs)) {
            return 0;
        }
        for (uint32_t k = 0; k < r->segments; k++, j++) {
            if (j >= ns || sp[j].portable != r->portable || sp[j].part != 0 || sp[j].index != k) {
                return 0;
            }
            for (unsigned b = JOIN_FLIGHT_BEZIER_AT; b < JOIN_FLIGHT_BEZIER_AT + 8; b++) {
                if (sp[j].data[b]) {
                    return 0;
                }
            }
        }
        for (uint32_t k = 0; k * JOIN_FLIGHT_PAIRS_PER < r->pairs; k++, j++) {
            if (j >= ns || sp[j].portable != r->portable || sp[j].part != 1 || sp[j].index != k) {
                return 0;
            }
            uint32_t used = r->pairs - k * JOIN_FLIGHT_PAIRS_PER;
            if (used > JOIN_FLIGHT_PAIRS_PER) {
                used = JOIN_FLIGHT_PAIRS_PER;
            }
            for (unsigned b = used * 8u; b < sizeof(sp[j].data); b++) {
                if (sp[j].data[b]) {
                    return 0;
                }
            }
        }
    }
    return j == ns;
}
/* in Rust: session/join/join_world/flight_read.rs */
/* A vector {begin, end, capacity} of elements: *n its length, *capacity its room. 0 when malformed. */
static int join_flight_vector(const unsigned char *at, unsigned element, uintptr_t v[3], uint64_t *n,
                              uint64_t *capacity) {
    if (!join_read(at, v, 24)) {
        return 0;
    }
    if (!v[0]) {
        *n = *capacity = 0;
        return !v[1] && !v[2];
    }
    if (v[1] < v[0] || v[2] < v[1] || (v[1] - v[0]) % element || (v[2] - v[0]) % element) {
        return 0;
    }
    *n = (v[1] - v[0]) / element;
    *capacity = (v[2] - v[0]) / element;
    return 1;
}
/* Padding inside the carried ranges holds each process's own bytes: carried as 0. */
static const struct {
    unsigned at, len;
} join_flight_padding[] = {{0xac, 4}, {0x133, 1}};
/* The fourth number of the place and of each row of the rotation the leg begins with: a zero, with a sign that is each
 * process's own. The sum of a sector was another one for it alone (MEASURED, s84-pairs and m85-late: 82c78, 1350a, 83bdf). So
 * it is carried without that sign; any other number there goes as it is. */
static const unsigned join_flight_fourths[] = {0x2c, 0x3c, 0x4c, 0x5c};
static int join_flight_state_read(const unsigned char *model, unsigned char state[JOIN_FLIGHT_STATE]) {
    unsigned at = 0;
    for (unsigned i = 0; i < sizeof(join_flight_ranges) / sizeof(*join_flight_ranges); i++) {
        if (!join_read(model + join_flight_ranges[i].at, state + at, join_flight_ranges[i].len)) {
            return 0;
        }
        for (unsigned p = 0; p < sizeof(join_flight_padding) / sizeof(*join_flight_padding); p++) {
            const unsigned lo = join_flight_ranges[i].at, hi = lo + join_flight_ranges[i].len;
            for (unsigned b = join_flight_padding[p].at;
                 b < join_flight_padding[p].at + join_flight_padding[p].len; b++) {
                if (b >= lo && b < hi) {
                    state[at + b - lo] = 0;
                }
            }
        }
        for (unsigned p = 0; p < sizeof(join_flight_fourths) / sizeof(*join_flight_fourths); p++) {
            const unsigned lo = join_flight_ranges[i].at, own = join_flight_fourths[p];
            static const unsigned char minus_zero[4] = {0, 0, 0, 0x80};
            if (own >= lo && own + 4u <= lo + join_flight_ranges[i].len && !memcmp(state + at + own - lo, minus_zero, 4)) {
                memset(state + at + own - lo, 0, 4);
                join_flight_zeros++;
            }
        }
        at += join_flight_ranges[i].len;
    }
    return 1;
}

/* ---- AGENT (version 6) ---- */

/* in Rust: x4 facts (port_tail_join.facts), read by c_api.rs agent_value_at */
/* The Agent's inputs to the linear step and the Agent update: speeds, turn rates, clamps, throttle rates and
 * flags. The save writes none of them. The joiner writes the first JOIN_AGENT_WRITTEN values (agent fixed)
 * and only counts the flags, the vector lengths and the pending factor (agent state). */
static const uint16_t join_agent_value_at[JOIN_AGENT_VALUES] = {0x340, 0x344, 0x348, 0x34c, 0x358, 0x35c,
                                                                0x360, 0x364, 0x36c, 0x38c, 0x390, 0x4c8,
                                                                0x4d8, 0x504, 0x518, 0x51c, 0x520, 0xf34};
/* +0xf34, a factor the Agent update hands its model once and then clears, is only compared */
#define JOIN_AGENT_WRITTEN 17u
#define JOIN_AGENT_FLAG_COUNT 10u
/* in Rust: x4 facts (port_tail_join.facts), read by c_api.rs agent_flag_at */
static const uint16_t join_agent_flag_at[JOIN_AGENT_FLAG_COUNT] = {0x4d0, 0x4d1, 0x4d2, 0x4d3, 0xf33,
                                                                   0xf5e, 0xf5f, 0xf77, 0xf79, 0xf7a};
#define JOIN_AGENT_WAYPOINTS 0x6a8u /* {begin, end} of the waypoints (0x90-byte entries) */
#define JOIN_AGENT_PENDING 0x6c0u /* {begin, end} of the waypoints not applied yet */
#define JOIN_AGENT_WAYPOINT 0x90u
#define JOIN_AGENT_GROUP 0xf18u /* the group the Agent leads: its member vector {begin, end} at +0x48 */
#define JOIN_AGENT_FORMATION 0xf20u /* the formation the Agent follows */
#define JOIN_AGENT_WAITED 0xf6cu /* its updates since +0xf7a is set */
/* in Rust: x4 facts (port_tail_join.facts), read by c_api.rs agent_made_at */
/* Accelerations and side speeds in the Agent's fourth copy of its flight limits. X4 fills that copy once, from the
 * hold's load when it makes the Agent, and never again; each time a ship's avoiding is switched on it works out from
 * it how far the ship looks for obstacles. An Agent made at another moment has others: the joiner writes them.
 * The last four are how fast it can turn faster (three axes; the load is in them, too) and its speed backwards. READING: each time
 * a ship begins to fight another way, X4 works out from the first of them how long and how wide it turns (0xed1560, what the
 * dogfight, the chase and the big fight begin with). They were carried by nobody, and compared by nobody. */
static const uint16_t join_agent_made_at[JOIN_AGENT_MADE] = {0x4e0, 0x4e4, 0x4e8, 0x4ec, 0x510, 0x514,
                                                             0x4f8, 0x4fc, 0x500, 0x50c};
#define JOIN_AGENT_FIELDS (JOIN_AGENT_VALUES + JOIN_AGENT_FLAG_COUNT + 5u + JOIN_AGENT_MADE)
#endif
#define JOIN_AGENT_MADE_FIELD (JOIN_AGENT_FIELDS - JOIN_AGENT_MADE)
_Static_assert(JOIN_AGENT_FIELDS == sizeof(join_rx.agent_field) / sizeof(*join_rx.agent_field),
               "JOIN_STATUS agent_fields");
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/c_api.rs (AGENT_FIELD_NAMES) */
static const char *const join_agent_field_names[JOIN_AGENT_FIELDS] = {
        "a340", "a344", "a348", "a34c", "a358", "a35c", "a360",      "a364",    "a36c",    "a38c",     "a390",
        "a4c8", "a4d8", "a504", "a518", "a51c", "a520", "af34",      "b4d0",    "b4d1",    "b4d2",     "b4d3",
        "bf33", "bf5e", "bf5f", "bf77", "bf79", "bf7a", "waypoints", "pending", "members", "formation",
        "af6c", "a4e0", "a4e4", "a4e8", "a4ec", "a510", "a514",
        "a4f8", "a4fc", "a500", "a50c"};
#endif /* X4MP_RUST_JOIN_WORLD */
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/flight_read.rs */
/* A vector {begin, end} of element-sized entries: *n its length (at most 0xffff). 0 malformed. */
static int join_vector_length(const unsigned char *at, unsigned element, uint64_t *n) {
    uintptr_t v[2];
    if (!join_read(at, v, 16) || v[1] < v[0] || (v[1] - v[0]) % element) {
        return 0;
    }
    *n = (v[1] - v[0]) / element;
    return *n <= 0xffffu;
}
/* An Agent's AGENT fields (r->portable kept). 0: unreadable or a vector out of shape. */
static int join_agent_read(const unsigned char *agent, join_agent_rec *r) {
    uint64_t portable = r->portable, n = 0;
    unsigned char *group = NULL, *formation = NULL;
    memset(r, 0, sizeof(*r));
    r->portable = portable;
    for (unsigned i = 0; i < JOIN_AGENT_VALUES; i++) {
        if (!join_read(agent + join_agent_value_at[i], &r->value[i], 4)) {
            return 0;
        }
    }
    for (unsigned i = 0; i < JOIN_AGENT_FLAG_COUNT; i++) {
        if (!join_read(agent + join_agent_flag_at[i], &r->flag[i], 1)) {
            return 0;
        }
    }
    if (!join_read(agent + JOIN_AGENT_WAITED, &r->waited, 4)) {
        return 0;
    }
    for (unsigned i = 0; i < JOIN_AGENT_MADE; i++) {
        if (!join_read(agent + join_agent_made_at[i], &r->made[i], 4)) {
            return 0;
        }
    }
    if (!r->flag[JOIN_AGENT_FLAG_COUNT - 1u]) {
        r->waited = 0; /* the rest of a wait that is over: X4 begins at 0 when it sets the flag +0xf7a */
    }
    if (!join_vector_length(agent + JOIN_AGENT_WAYPOINTS, JOIN_AGENT_WAYPOINT, &n)) {
        return 0;
    }
    r->waypoints = (uint16_t)n;
    if (!join_vector_length(agent + JOIN_AGENT_PENDING, JOIN_AGENT_WAYPOINT, &n)) {
        return 0;
    }
    r->pending = (uint16_t)n;
    if (!join_read(agent + JOIN_AGENT_GROUP, &group, 8) ||
        !join_read(agent + JOIN_AGENT_FORMATION, &formation, 8)) {
        return 0;
    }
    if (group) {
        if (!join_vector_length(group + 0x48, 8u, &n)) {
            return 0;
        }
        r->members = (uint16_t)n;
    }
    r->formation = formation != NULL;
    return 1;
}
#endif /* X4MP_RUST_JOIN_WORLD */
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/shapes_flight.rs */
/* AGENT: exactly one record per FLIGHT record, in its order; unused flag bytes 0, formation 0 or 1. */
static int join_agent_shape(const join_flight_rec *f, uint32_t nf, const join_agent_rec *a, uint32_t na) {
    if (na != nf) {
        return 0;
    }
    for (uint32_t i = 0; i < na; i++) {
        if (a[i].portable != f[i].portable || a[i].formation > 1u ||
            a[i].flag[JOIN_AGENT_FLAG_COUNT] || a[i].flag[JOIN_AGENT_FLAG_COUNT + 1]) {
            return 0;
        }
    }
    return 1;
}
#endif /* X4MP_RUST_JOIN_WORLD */
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/flight_read.rs */
static int join_agent_cmp(const void *a, const void *b) {
    uint64_t x = ((const join_agent_rec *)a)->portable, y = ((const join_agent_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
#endif /* X4MP_RUST_JOIN_WORLD */
