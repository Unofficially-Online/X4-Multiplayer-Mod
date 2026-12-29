/* Where a rock stands when it gets its body, in numbers, behind a late join. A busy sector's rocks lose their
 * bodies when nobody is near and get them again; late-walk-look-0296m16, joined 2,024: in step 2,051 every
 * rock of one zone stood or lay otherwise at the friend, the ships and stations beside them alike.
 * Rows JOIN_LOOK_ROCK with X4MP_JOIN_LOOK, not in T+1: rock, what it hangs on, place, turn, speed, spin.
 * Reads only. Included by session/join/join_parts.h only. History: docs/native/history/join.md */
#define JOIN_ROCK_ROWS 64u /* a step; our bound */
#define JOIN_ROCK_RECORD 0x50u
#define JOIN_ROCK_PARENT 0x70u
static struct {
    uint64_t tick;
    uint32_t rows;
} join_rock_at;

static void join_rock_row(uint64_t tick, const unsigned char *body, uint64_t name) {
    unsigned char *record = NULL, *owner = NULL, *up = NULL;
    void *kind = NULL;
    uint64_t runtime = 0;
    unsigned klass = 0;
    uint32_t v[16];
    char row[360];
    if (!body || !join_read(body + JOIN_ROCK_RECORD, &record, 8) || !record ||
        !join_read(record, &owner, 8) || !owner || !join_read(owner, &kind, 8) ||
        kind != X4P(X4_RVA_ASTEROID_VTABLE) || !join_read(body, v, 32) ||
        !join_read(record + JOIN_MOVED_NOW, v + 8, 32)) {
        return;
    }
    if (join_rock_at.tick != tick) {
        join_rock_at.tick = tick;
        join_rock_at.rows = 0;
    }
    if (join_rock_at.rows++ >= JOIN_ROCK_ROWS) {
        return;
    }
    if (join_read(owner + JOIN_ROCK_PARENT, &up, 8) && up) {
        (void)join_read(up + 8, &runtime, 8);
    }
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_LOOK_ROCK tick=%llu joiner=%d rock=%llx on=%llx "
                           "place=%08x,%08x,%08x turn=%08x,%08x,%08x,%08x speed=%08x,%08x,%08x "
                           "spin=%08x,%08x,%08x",
                           (unsigned long long)tick, join_shape_joiner, (unsigned long long)name,
                           (unsigned long long)(runtime ? join_key(runtime, &klass) : 0), v[0], v[1], v[2],
                           v[4], v[5], v[6], v[7], v[8], v[9], v[10], v[12], v[13], v[14]);
    join_moved_write(row, n, (int)sizeof(row));
}
