/* Every highway's frame as a load has it, on every client behind a late join. X4 keeps what is on a highway
 * by the highway's own frame, and lays that frame somewhere along the highway (+0x560, 0 at the beginning
 * to 1 at the end): a highway inside a sector next to the player's camera, one between sectors at the end
 * its player is at, and under a rider along with them (0x5f4a40, 0x9fdef0). Else it stays where it was, and
 * a highway inside a sector keeps it as well while the new place is less than 0.0001 off. No save holds it,
 * so a load begins at 0: behind a join the session's frames and the joiner's stood at two places, and what
 * came onto the highway from then on got another last digit across it. Measured with two PCs of a session
 * whose frames were unlike: 1.5 mm. */

/* With native_gate_join_shape_hold every playing client puts the frames of all highways back to 0 after
 * step T, by X4's own setter, and the joiner in its admission: X4 lays them anew in the next steps,
 * everywhere from the same place. With them goes the place mass traffic is seen from (+0x564, its point
 * +0x580), which has a memory of 10 km. X4 tells nobody: 'the player is in another section' asks for a way
 * up.
 * Crash note JOIN_HIGHWAYS: all= the highways, moved= those whose frame was not at 0, sum= where and which:
 * the same on all who played at T, on the joiner what its own first frames did; first= one of them,
 * highway:place. moved above 0 at T says that the case was there. ok=0: X4's setter is not the one we know,
 * nothing was done.
 * Included by session/join/join_parts.h only. History: docs/native/history/join.md */

#define JOIN_HIGHWAY_PLACE 0x560u
#define JOIN_HIGHWAY_SEEN 0x564u
#define JOIN_HIGHWAY_SEEN_AT 0x580u
#define JOIN_HIGHWAY_LINE 0x608u /* its spline; NULL: X4 made none */
#define JOIN_HIGHWAY_SET 0x5f7a50u
typedef void (*join_highway_fn)(void *highway, float place);
static struct {
    join_highway_fn set; /* X4's, behind its pin; a test's own */
    uint32_t all, moved, place;
    uint64_t sum, first;
} join_highways;

static int join_highway_pinned(void) {
    static int done;
    if (!join_highways.set && !done) {
        done = 1;
        if (hash_ok(X4P(JOIN_HIGHWAY_SET), 0x492,
                    "a2fa1dfed033a87f578ac2a037ee185eb3ebcaabb492e259b764830c271d366b")) {
            join_highways.set = (join_highway_fn)(void *)(X4P(JOIN_HIGHWAY_SET));
        }
    }
    return join_highways.set != NULL;
}
static void join_highway_begin(uint64_t key, unsigned char *highway) {
    static const unsigned char none[16];
    uintptr_t line = 0;
    uint32_t place = 0;
    if (!join_read(highway + JOIN_HIGHWAY_LINE, &line, 8) || !line ||
        !join_read(highway + JOIN_HIGHWAY_PLACE, &place, 4)) {
        return;
    }
    ++join_highways.all;
    if (place) {
        if (!join_highways.moved++) {
            join_highways.first = key;
            join_highways.place = place;
        }
        join_highways.sum += (key ^ place) * 0x9e3779b97f4a7c15ull;
        join_highways.set(highway, 0.0f);
    }
    memcpy(highway + JOIN_HIGHWAY_SEEN, none, 4);
    memcpy(highway + JOIN_HIGHWAY_SEEN_AT, none, 16);
}
static void join_highways_of(const join_id_rec *ids, uint32_t n) {
    const join_highway_fn set = join_highways.set;
    memset(&join_highways, 0, sizeof(join_highways));
    join_highways.set = set;
    for (uint32_t i = 0; i < n; i++) {
        unsigned char *o = ids[i].portable ? join_object(ids[i].runtime) : NULL;
        if (join_hwcf_is_highway(o)) {
            join_highway_begin(ids[i].portable, o);
        }
    }
}
/* On the walk of needs_cost.h, which has the names of all objects. */
static void join_highways_forget(uint64_t tick, const join_id_rec *ids, uint32_t n) {
    char row[240];
    const int ok = join_highway_pinned();
    join_highways_of(ids, ok ? n : 0);
    const int length = snprintf(row, sizeof(row),
                                "[X4LAN] NATIVE_GATE JOIN_HIGHWAYS tick=%llu joiner=%d ok=%d all=%u moved=%u "
                                "sum=%016llx first=%llx:%08x",
                                (unsigned long long)tick, join_shape_joiner, ok, join_highways.all,
                                join_highways.moved, (unsigned long long)join_highways.sum,
                                (unsigned long long)join_highways.first, join_highways.place);
    join_moved_write(row, length, (int)sizeof(row));
}
