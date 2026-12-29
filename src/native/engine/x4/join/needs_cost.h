/* The money every container's needs cost, worked out anew on every client behind a late join. X4 keeps at a
 * container what its needs of two hours cost (+0x938), worked out by 0x425260 for the first who asks while
 * it is below 0: at a build storage from what its store lacks (0x4252af), at a station from its modules and
 * the prices its player set. A delivery or a new price does not make X4 forget it, and no save holds it. So
 * behind a join the session went on with the number of a while ago and the joiner worked out one of now.
 * Whether an offer gets the money it wants goes by it, and so does X4's script that pays a player what a
 * station has above it (READING). */

/* With native_gate_join_shape_hold every playing client forgets the number of every container after step T,
 * and the joiner in its admission: the simulation asks again in the same step everywhere, from the same
 * store. What a menu shows leaves none behind (presentation/ui/replay/ui_lazy.h, `money`).
 * Crash note JOIN_NEEDS_COST: kept= the containers that had a number, sum= of these numbers and whose they
 * are: the same on all who played at T, on the joiner what its load left. ok=0: the list of all objects was
 * not whole. With X4MP_JOIN_TRADE (trade_look.h) each number is named before it goes, JOIN_NEEDS_KEPT
 * container:number. The first number above -1 of that container in a JOIN_TRADE_ROW behind it is a fresh
 * one: where the two differ, a joiner would have gone by another number than the session.
 * Included by session/join/join_parts.h only. History: docs/native/history/join.md */

static struct {
    uint32_t containers, kept;
    uint64_t sum, named; /* named: the step whose numbers get a row each; 0: none */
} join_money;

static void join_money_name(uint64_t key, int64_t kept) {
    char row[160];
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_NEEDS_KEPT tick=%llu joiner=%d %llx:%lld",
                           (unsigned long long)join_money.named, join_shape_joiner, (unsigned long long)key,
                           (long long)kept);
    join_moved_write(row, n, (int)sizeof(row));
}
static void join_money_of(const join_id_rec *ids, uint32_t n) {
    static const int64_t forgotten = -1;
    for (uint32_t i = 0; i < n; i++) {
        unsigned char *o = ids[i].portable ? join_object(ids[i].runtime) : NULL;
        uint32_t kind;
        int64_t kept;
        if (!join_need_is(o, &kind) || !join_read(o + X4_OFF_CONTAINER_PRODUCTION_MONEY, &kept, 8)) {
            continue;
        }
        join_reserved_clear(ids[i].portable, o); /* reserved.h, on the same walk */
        ++join_money.containers;
        if (kept >= 0) {
            ++join_money.kept;
            join_money.sum += (ids[i].portable ^ (uint64_t)kept) * 0x9e3779b97f4a7c15ull;
            if (join_money.named) {
                join_money_name(ids[i].portable, kept);
            }
            memcpy(o + X4_OFF_CONTAINER_PRODUCTION_MONEY, &forgotten, 8);
        }
    }
}
/* The world's clock at step T: the package's in this PC's own admission; at a later join of somebody else the
 * step's, also here where this PC came late itself. */
static double join_money_clock(uint64_t tick) {
    return join_shape_joiner && tick == join_rx.t.gate.tick ? join_double(join_rx.t.gate.game) : stats.game;
}
/* After step T on every client of the session, and in the joiner's admission. */
static void join_money_forget(uint64_t tick) {
    static join_tables all; /* the names of all objects alone */
    char row[200];
    memset(&join_money, 0, sizeof(join_money));
    if (!join_shape_hold_on) {
        return;
    }
    memset(&all, 0, sizeof(all));
    const int ok = join_capture_ids(&all);
    join_reserved_begin(join_money_clock(tick));
    join_money.named = join_trade_steps() ? tick : 0;
    join_money_of(all.ids, all.nids);
    join_highways_forget(tick, all.ids, all.nids); /* highway_frames.h, with the same names */
    free(all.ids);
    all.ids = NULL;
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_NEEDS_COST tick=%llu joiner=%d ok=%d containers=%u "
                           "kept=%u sum=%016llx",
                           (unsigned long long)tick, join_shape_joiner, ok, join_money.containers,
                           join_money.kept, (unsigned long long)join_money.sum);
    join_moved_write(row, n, (int)sizeof(row));
    join_reserved_row(tick);
}
