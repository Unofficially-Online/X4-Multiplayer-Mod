/* Join part: what the solver remembers of bodies that touch, forgotten at T. Included by session/join/join.h only. */

/* Jolt keeps two things from one physics step to the next, and no save holds either: the pushes its last solve found
 * at every point where two bodies touch (the next solve starts from them), and every pair's pose to each other (while
 * it stays the same, the pair takes its old points and is not cast again). A joiner has neither, so of ships that
 * touched at T the session solved T+1 from step T's pushes and the joiner from none, and they were apart at T+1.
 *
 * With native_gate_join_shape_hold every playing client sets the pushes to 0 and empties the list of pairs after step
 * T, and the joiner does the same in its admission, should its load have left any. So T+1 casts every pair again and
 * solves it from nothing on every client. The touches themselves stay: X4 counts them by Jolt's added and removed
 * calls, and its answer to a touch that ended (a detector's animation) is an event no save holds.
 *
 * X4 keeps a third thing, in its own contact listener: a record for every two ships that touch, how they lay to each
 * other and an end time (5 s on, 30 s for one kind of body), written anew when they moved against each other. Past
 * the end time its physics step puts one of the two to a free place nearby, in every step until the touch ends. No
 * save holds the records: two ships stuck together at T were moved by the session up to 30 s before the joiner, whose
 * records begin at T+1. So every record is set as if the ships had moved: the next touch writes it with T+1's time,
 * as the joiner's. Until then it never ends; an end time of -1, X4's own 'not written', would move a ship at once.
 *
 * Jolt's ContactConstraintManager lies inside the PhysicsSystem. It holds two caches; after a step the word at +0x80
 * names the empty one, and the other is what the next step reads. */
#define JOIN_CONTACT_MANAGER 0x2b8u
#define JOIN_CONTACT_WRITE 0x80u /* u32: which cache the next step writes, 0 or 1 */
#define JOIN_CONTACT_CACHE 0x40u /* one cache's bytes */
#define JOIN_CONTACT_TOUCHES 0x10u /* the touches: block (a pointer to its pointer), buckets, number of buckets */
#define JOIN_CONTACT_PAIRS 0x30u /* the pairs' buckets, their number at +8 */
#define JOIN_CONTACT_NONE 0xffffffffu /* the end of a bucket's list */
#define JOIN_CONTACT_NEXT 0x10u /* a touch: the next one's place in the block */
#define JOIN_CONTACT_POINTS 0x26u /* u16: its points, at most 4 */
#define JOIN_CONTACT_POINT 0x28u /* the first point: 0x24 bytes, the pushes its last three floats */
#define JOIN_CONTACT_STRIDE 0x24u
#define JOIN_CONTACT_PUSH 0x18u
#define JOIN_CONTACT_BUCKETS 0x1000000u /* our bounds: buckets of a list, touches of a scene */
#define JOIN_CONTACT_MAX 0x100000u
/* The listener's records, a tree in the same block as the PhysicsSystem, and the time of its last step. */
#define JOIN_STUCK_RECORDS 0x5f0u /* the root at +8, the number of records at +0x28 */
#define JOIN_STUCK_NOW 0x568u
#define JOIN_STUCK_LEFT 0x8u
#define JOIN_STUCK_RIGHT 0x10u
#define JOIN_STUCK_SHIP 0x20u /* the two ships' runtime IDs, the second at JOIN_STUCK_OTHER */
#define JOIN_STUCK_OTHER 0x38u
#define JOIN_STUCK_PLACE 0x50u /* three floats: the one ship's place seen from the other */
#define JOIN_STUCK_END 0x90u /* double, game time */
#define JOIN_STUCK_BYTES 0x98u
#define JOIN_STUCK_DEPTH 64u /* our bound: records waiting on the way through the tree */
#define JOIN_STUCK_NAMED 12u /* rows of one join */
#define JOIN_STUCK_NEVER 1e300 /* the end time of one that waits to be written anew */
#define JOIN_STUCK_LONG 1e6 /* what such a one has still to go, for the log */
typedef struct {
    uint32_t scenes, touches, points, pushes, pairs, odd;
    uint32_t stuck, ended; /* the listener's records, and those past their end time */
} join_contact_counts;
static join_contact_counts join_contacts; /* the last call's */

/* A bucket list's number and address: 0 when it is no list. */
static int join_contact_list(const unsigned char *at, unsigned char **list, uint32_t *n) {
    return join_read(at, list, 8) && *list && join_read(at + 8, n, 4) && *n && *n <= JOIN_CONTACT_BUCKETS;
}
/* One touch: its points' pushes to 0. 0: not a touch as we know it. */
static int join_contact_touch(unsigned char *touch, join_contact_counts *c, uint32_t *next) {
    unsigned char head[JOIN_CONTACT_POINT];
    uint16_t points = 0;
    if (!join_read(touch, head, sizeof(head))) {
        return 0;
    }
    memcpy(next, head + JOIN_CONTACT_NEXT, 4);
    memcpy(&points, head + JOIN_CONTACT_POINTS, 2);
    if (points > 4u) {
        return 0;
    }
    ++c->touches;
    for (uint32_t p = 0; p < points; p++) {
        static const float none[3] = {0.0f, 0.0f, 0.0f};
        unsigned char *push = touch + JOIN_CONTACT_POINT + p * JOIN_CONTACT_STRIDE + JOIN_CONTACT_PUSH;
        float was[3];
        if (!join_read(push, was, sizeof(was))) {
            return 0;
        }
        ++c->points;
        c->pushes += was[0] != 0.0f || was[1] != 0.0f || was[2] != 0.0f;
        memcpy(push, none, sizeof(none));
    }
    return 1;
}
static void join_contact_scene(unsigned char *system, join_contact_counts *c) {
    const unsigned char *manager = system + JOIN_CONTACT_MANAGER;
    unsigned char *cache, **block = NULL, *base = NULL, *list = NULL;
    uint32_t write = 0, n = 0, row[256];
    if (!join_read(manager + JOIN_CONTACT_WRITE, &write, 4) || write > 1u) {
        ++c->odd;
        return;
    }
    cache = (unsigned char *)manager + (write ^ 1u) * JOIN_CONTACT_CACHE;
    if (!join_read(cache + JOIN_CONTACT_TOUCHES, &block, 8) || !block || !join_read(block, &base, 8) || !base ||
        !join_contact_list(cache + JOIN_CONTACT_TOUCHES + 8, &list, &n)) {
        ++c->odd;
        return;
    }
    ++c->scenes;
    uint32_t seen = 0;
    for (uint32_t b = 0; b < n; b += 256u) {
        const uint32_t part = n - b < 256u ? n - b : 256u;
        if (!join_read(list + 4ull * b, row, 4ull * part)) {
            ++c->odd;
            return;
        }
        for (uint32_t i = 0; i < part; i++) {
            for (uint32_t at = row[i]; at != JOIN_CONTACT_NONE;) {
                if (++seen > JOIN_CONTACT_MAX || !join_contact_touch(base + at, c, &at)) {
                    ++c->odd;
                    return;
                }
            }
        }
    }
    if (!join_contact_list(cache + JOIN_CONTACT_PAIRS, &list, &n)) {
        ++c->odd;
        return;
    }
    for (uint32_t b = 0; b < n; b += 256u) {
        const uint32_t part = n - b < 256u ? n - b : 256u;
        if (!join_read(list + 4ull * b, row, 4ull * part)) {
            ++c->odd;
            return;
        }
        for (uint32_t i = 0; i < part; i++) {
            c->pairs += row[i] != JOIN_CONTACT_NONE;
        }
        memset(list + 4ull * b, 0xff, 4ull * part);
    }
}
/* One scene's records of ships that touch, one behind the other. `at`: the record itself, `node`: what it says. */
typedef struct {
    unsigned char *open[JOIN_STUCK_DEPTH], *at, node[JOIN_STUCK_BYTES];
    uint64_t count, seen;
    double now; /* the listener's */
    unsigned depth;
} join_stuck_walk;
/* 0: they are not as we know them. */
static int join_stuck_begin(join_stuck_walk *w, const unsigned char *system) {
    unsigned char *root = NULL;
    memset(w, 0, sizeof(*w));
    if (!join_read(system + JOIN_STUCK_RECORDS + 8, &root, 8) ||
        !join_read(system + JOIN_STUCK_RECORDS + 0x28, &w->count, 8) ||
        !join_read(system + JOIN_STUCK_NOW, &w->now, 8) || w->count > JOIN_CONTACT_MAX || !root != !w->count) {
        return 0;
    }
    if (root) {
        w->open[w->depth++] = root;
    }
    return 1;
}
/* The next one is there. 0: that was the last one, and all were seen when `seen` is `count`. */
static int join_stuck_next(join_stuck_walk *w) {
    if (!w->depth) {
        return 0;
    }
    unsigned char *next[2];
    w->at = w->open[--w->depth];
    if (++w->seen > w->count || !join_read(w->at, w->node, sizeof(w->node))) {
        w->seen = w->count + 1u;
        return 0;
    }
    memcpy(&next[0], w->node + JOIN_STUCK_LEFT, 8);
    memcpy(&next[1], w->node + JOIN_STUCK_RIGHT, 8);
    for (unsigned i = 0; i < 2; i++) {
        if (next[i] && w->depth >= JOIN_STUCK_DEPTH) {
            w->seen = w->count + 1u;
            return 0;
        }
        if (next[i]) {
            w->open[w->depth++] = next[i];
        }
    }
    return 1;
}
/* The runtime IDs of the two ships of the record it stands at, and how long it has still to go. */
static double join_stuck_of(const join_stuck_walk *w, uint64_t ship[2]) {
    double end;
    memcpy(&end, w->node + JOIN_STUCK_END, 8);
    memcpy(&ship[0], w->node + JOIN_STUCK_SHIP, 8);
    memcpy(&ship[1], w->node + JOIN_STUCK_OTHER, 8);
    return end < JOIN_STUCK_NEVER ? end - w->now : JOIN_STUCK_LONG;
}
/* That record waits for the next touch to be written anew, and does not end before. */
static void join_stuck_anew(const join_stuck_walk *w) {
    static const float far_away[3] = {1e18f, 1e18f, 1e18f}; /* its square is still a float */
    static const double never = JOIN_STUCK_NEVER;
    memcpy(w->at + JOIN_STUCK_PLACE, far_away, sizeof(far_away));
    memcpy(w->at + JOIN_STUCK_END, &never, sizeof(never));
}
static void join_stuck_row(uint64_t tick, const uint64_t ship[2], double left) {
    unsigned klass[2] = {WORLD_KEY_NONE, WORLD_KEY_NONE};
    char row[200];
    const uint64_t a = join_key(ship[0], &klass[0]), b = join_key(ship[1], &klass[1]);
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_TOUCH tick=%llu joiner=%d a=%u:%016llx b=%u:%016llx "
                           "left=%.3f\r\n",
                           (unsigned long long)tick, join_shape_joiner, klass[0], (unsigned long long)a, klass[1],
                           (unsigned long long)b, left);
    if (n > 0) {
        crash_note_write(row, n < (int)sizeof(row) ? n : (int)sizeof(row) - 1);
    }
}
/* One scene's records, named in the log. With `anew` each waits for the next touch to be written anew. */
static void join_contact_stuck(unsigned char *system, uint64_t tick, int anew, join_contact_counts *c) {
    join_stuck_walk w;
    if (!join_stuck_begin(&w, system)) {
        ++c->odd;
        return;
    }
    while (join_stuck_next(&w)) {
        uint64_t ship[2];
        const double left = join_stuck_of(&w, ship);
        c->ended += left < 0.0;
        if (c->stuck++ < JOIN_STUCK_NAMED) {
            join_stuck_row(tick, ship, left);
        }
        if (anew) {
            join_stuck_anew(&w);
        }
    }
    c->odd += w.seen != w.count;
}
/* The bodies of one physics scene, 0 when there is none. */
static unsigned char *join_contact_system(unsigned s) {
    unsigned char *scene = join_shape_scene(s), *system = NULL;
    return scene && join_read(scene + 0x20, &system, 8) ? system : NULL;
}
/* After step T+1: the ships that touch, by name again. The session and the joiner must name the same ones with the
 * same time left. */
static void join_contacts_show(uint64_t tick) {
    join_contact_counts c = {0};
    if (!join_shape_hold_on) {
        return;
    }
    for (unsigned s = 0; s < JOIN_SCENES; s++) {
        unsigned char *system = join_contact_system(s);
        if (system) {
            join_contact_stuck(system, tick, 0, &c);
        }
    }
    char row[160];
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_TOUCHES tick=%llu joiner=%d stuck=%u ended=%u odd=%u\r\n",
                           (unsigned long long)tick, join_shape_joiner, c.stuck, c.ended, c.odd);
    if (n > 0) {
        crash_note_write(row, n < (int)sizeof(row) ? n : (int)sizeof(row) - 1);
    }
}
/* The physics scenes, between two steps (main thread, every physics job joined). Crash note JOIN_CONTACTS: odd
 * must be 0, and on the joiner a push that was not 0 means its load had stepped the physics. JOIN_TOUCH names the ships
 * that touch, at most JOIN_STUCK_NAMED pairs; left= below 0: X4 was moving one of them at every step. */
static void join_contacts_forget(uint64_t tick) {
    if (!join_shape_hold_on) {
        return;
    }
    memset(&join_contacts, 0, sizeof(join_contacts));
    for (unsigned s = 0; s < JOIN_SCENES; s++) {
        unsigned char *system = join_contact_system(s);
        if (system) {
            join_contact_scene(system, &join_contacts);
            join_contact_stuck(system, tick, 1, &join_contacts);
        }
    }
    char row[240];
    const int n = snprintf(
            row, sizeof(row),
            "[X4LAN] NATIVE_GATE JOIN_CONTACTS tick=%llu joiner=%d scenes=%u touches=%u points=%u pushes=%u "
            "pairs=%u odd=%u stuck=%u ended=%u\r\n",
            (unsigned long long)tick, join_shape_joiner, join_contacts.scenes, join_contacts.touches,
            join_contacts.points, join_contacts.pushes, join_contacts.pairs, join_contacts.odd, join_contacts.stuck,
            join_contacts.ended);
    if (n > 0) {
        crash_note_write(row, n < (int)sizeof(row) ? n : (int)sizeof(row) - 1);
    }
}
