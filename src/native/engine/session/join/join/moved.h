/* Join part: how every body of the physics scenes moved in step T+1, for the log. Included by session/join/join.h only. */

/* When a ship is apart after a join's first step, these rows say in what: compare them between the session's PC and the
 * joiner's by the ship's key. X4 leaves both numbers in the body's record after its physics step (0xbfb00): the speed
 * and the turn now, and what the physics changed in them.
 *   push apart             the physics pushed it otherwise: a touch or a hit
 *   push equal, speed not  it wanted to fly otherwise: its steering
 *   only the place apart   X4 put it elsewhere
 * JOIN_MOVED: key:speed:push:place, three hashes. JOIN_PUSHED: the ships the physics pushed, in numbers. Read only. */
#define JOIN_MOVED_NOW 0x40u /* a body's record: speed and turn, four floats each; then the push, the same */
#define JOIN_MOVED_EACH 0x20u
#define JOIN_MOVED_IN_ROW 18u
#define JOIN_MOVED_ROWS 100u /* our bounds: rows, pushed ships with their numbers */
#define JOIN_PUSHED_MAX 24u
typedef struct {
    uint32_t bodies, nameless, pushed, rows;
} join_moved_counts;
static join_moved_counts join_moved; /* the last call's */

static uint32_t join_moved_hash(const unsigned char *p, size_t n) {
    uint32_t h = 0x811c9dc5u;
    for (size_t i = 0; i < n; i++) {
        h = (h ^ p[i]) * 0x1000193u;
    }
    return h;
}
static void join_moved_write(char *row, int n, int size) {
    if (n > 0 && n < size - 2) {
        row[n++] = '\r';
        row[n++] = '\n';
        crash_note_write(row, n);
    }
}
static void join_moved_rows(uint64_t tick) {
    static const unsigned char still[JOIN_MOVED_EACH] = {0};
    const unsigned long long at = (unsigned long long)tick;
    char row[1100], push_row[300];
    int n = 0;
    uint32_t in_row = 0;
    memset(&join_moved, 0, sizeof(join_moved));
    if (!join_shape_hold_on) {
        return;
    }
    for (unsigned s = 0; s < JOIN_SCENES; s++) {
        unsigned char *system = join_contact_system(s), **list = NULL;
        uint64_t slots = 0;
        if (!system || !join_read(system + 0x10, &slots, 8) || slots > 0x800000u ||
            !join_read(system + 0x20, &list, 8) || !list) {
            continue;
        }
        for (uint64_t i = 0; i < slots; i++) {
            unsigned char *body = NULL, *record = NULL, *owner = NULL, place[0x20], now[2 * JOIN_MOVED_EACH];
            uint64_t runtime = 0;
            unsigned klass = 0;
            if (!join_read(list + i, &body, 8) || !body || ((uintptr_t)body & 1u) ||
                !join_read(body, place, sizeof(place)) || !join_read(body + 0x50, &record, 8) || !record ||
                !join_read(record, &owner, 8) || !owner || !join_read(record + JOIN_MOVED_NOW, now, sizeof(now)) ||
                !join_read(owner + 8, &runtime, 8)) {
                continue;
            }
            ++join_moved.bodies;
            const unsigned long long key = runtime ? join_key(runtime, &klass) : 0;
            if (!key) {
                ++join_moved.nameless;
                continue;
            }
            const unsigned char *push = now + JOIN_MOVED_EACH;
            memset(place + 12, 0, 4); /* a place is three floats */
            if (memcmp(push, still, sizeof(still)) != 0 && join_moved.pushed++ < JOIN_PUSHED_MAX) {
                float v[16];
                memcpy(v, now, sizeof(v));
                const int p = snprintf(push_row, sizeof(push_row),
                                       "[X4LAN] NATIVE_GATE JOIN_PUSHED tick=%llu joiner=%d ship=%llx "
                                       "speed=%.7g,%.7g,%.7g push=%.7g,%.7g,%.7g turned=%.7g,%.7g,%.7g",
                                       at, join_shape_joiner, key, v[0], v[1], v[2], v[8], v[9], v[10], v[12],
                                       v[13], v[14]);
                join_moved_write(push_row, p, (int)sizeof(push_row));
            }
            if (join_moved.rows >= JOIN_MOVED_ROWS) {
                continue;
            }
            if (!in_row) {
                n = snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE JOIN_MOVED tick=%llu joiner=%d", at,
                             join_shape_joiner);
            }
            if (n > 0 && n < (int)sizeof(row) - 60) {
                n += snprintf(row + n, sizeof(row) - (size_t)n, " %llx:%08x:%08x:%08x", key,
                              join_moved_hash(now, JOIN_MOVED_EACH), join_moved_hash(push, JOIN_MOVED_EACH),
                              join_moved_hash(place, sizeof(place)));
            }
            if (++in_row == JOIN_MOVED_IN_ROW) {
                join_moved_write(row, n, (int)sizeof(row));
                in_row = 0;
                ++join_moved.rows;
            }
        }
    }
    if (in_row) {
        join_moved_write(row, n, (int)sizeof(row));
        ++join_moved.rows;
    }
    n = snprintf(row, sizeof(row),
                 "[X4LAN] NATIVE_GATE JOIN_MOVED_ALL tick=%llu joiner=%d bodies=%u nameless=%u pushed=%u rows=%u", at,
                 join_shape_joiner, join_moved.bodies, join_moved.nameless, join_moved.pushed, join_moved.rows);
    join_moved_write(row, n, (int)sizeof(row));
}
