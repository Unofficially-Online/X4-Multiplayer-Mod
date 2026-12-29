/* Whose turn it is among a ship's turrets. X4 lets a ship or station look at 25 of its turrets a step (new
 * target, stance) and keeps its place in their row; a ship with 310 needs 12 steps for one round. No save has
 * that place, a load starts it at 0. So behind a late join the same turret, due in the same step on every PC
 * (TURT), got its turn some steps sooner or later at the joiner and fired so (door-look-0296m15-late: 5
 * sooner, 7 later). The package carries the place of every such ship (records.h, TURNS); the joiner writes
 * it, and 0 where the session names none. Crash notes JOIN_TURNS_SAVED ships=, turrets= the most of one
 * (host); JOIN_TURNS ships=, other= those whose place was another one here, above 0 = the case this is for;
 * missing= no such ship here; unlike= those whose turrets stand in another row here than in the session, so
 * that the place alone does not do. History: docs/native/history/join_world.md */
#define JOIN_TURN_MANAGER 0x6b0u /* U::Defensible: its turrets' manager, whose first word is the ship */
#define JOIN_TURN_AT 0xa8u       /* the manager's place in the row */
#define JOIN_TURN_PARTS 0xb0u    /* a component's parts: at +8 a vector of rows, one for each kind */
#define JOIN_TURN_KIND 0x30u     /* bytes of a kind: first, last, two more, at +0x18 the kind that goes on */
#define JOIN_TURN_TURRETS 6u     /* the turrets' kind in it */
#define JOIN_TURN_KINDS 64u      /* our bound */
#define JOIN_TURN_STEP 25u       /* X4's, a step */
#ifndef X4MP_RUST_JOIN_WORLD
static struct {
    uint32_t ships, most, other, missing, unlike;
} join_turns; /* the rows' numbers */
/* The manager of a ship or station, else NULL. */
static unsigned char *join_turn_manager(unsigned char *object) {
    unsigned char *manager = NULL, *ship = NULL;
    if (!object ||
        !join_shoot_rva(object, join_missiles_vt, sizeof(join_missiles_vt) / sizeof(join_missiles_vt[0])) ||
        !join_read(object + JOIN_TURN_MANAGER, &manager, 8) || !manager || !join_read(manager, &ship, 8)) {
        return NULL;
    }
    return ship == object ? manager : NULL;
}
/* How many turrets stand in its row, a broken one last or not; with order: their names' sum in that order. */
static uint32_t join_turn_row(unsigned char *object, uint64_t *order) {
    unsigned char *parts = NULL, *kinds[2] = {NULL, NULL}, *kind;
    uint32_t n = 0;
    if (!join_read(object + JOIN_TURN_PARTS, &parts, 8) || !parts || !join_read(parts + 8, kinds, 16) ||
        kinds[1] < kinds[0] || (size_t)(kinds[1] - kinds[0]) / JOIN_TURN_KIND <= JOIN_TURN_TURRETS) {
        return 0;
    }
    kind = kinds[0] + (size_t)JOIN_TURN_TURRETS * JOIN_TURN_KIND;
    for (unsigned k = 0; kind && k < JOIN_TURN_KINDS; k++) {
        unsigned char **row[2] = {NULL, NULL};
        if (!join_read(kind, row, 16)) {
            break;
        }
        for (unsigned char **at = row[0]; at < row[1] && n < JOIN_TURN_MOST; at++) {
            unsigned char *turret = NULL;
            uint64_t runtime = 0;
            unsigned klass = 0;
            if (!join_read(at, &turret, 8) || !turret) {
                continue;
            }
            ++n;
            if (order && join_read(turret + 8, &runtime, 8)) {
                *order = (*order ^ (runtime ? join_key(runtime, &klass) : 0)) * 0x100000001b3ull;
            }
        }
        if (!join_read(kind + 0x18, &kind, 8)) {
            break;
        }
    }
    return n;
}
static void join_turns_row(const char *name) {
    char row[160];
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE %s ships=%u turrets=%u other=%u missing=%u unlike=%u\r\n",
                           name, join_turns.ships, join_turns.most, join_turns.other, join_turns.missing,
                           join_turns.unlike);
    if (n > 0 && n < (int)sizeof(row)) {
        crash_note_write(row, n);
    }
}
/* The saver, for every object of the world (LDC's walk, a helper's thread): the ships that take more than a
 * step for a round, and any whose place is not the first. order keeps the object's runtime ID until
 * join_turns_saved, on the main thread, puts the sum there. */
static void join_turn_capture(join_tables *t, uint32_t *cap, uint64_t portable, unsigned char *object) {
    unsigned char *const manager = join_turn_manager(object);
    uint64_t turn = 0;
    join_turn_rec r;
    memset(&r, 0, sizeof(r));
    if (!manager || !join_read(manager + JOIN_TURN_AT, &turn, 8) || !join_read(object + 8, &r.order, 8)) {
        return;
    }
    r.portable = portable;
    r.turn = (uint32_t)turn;
    r.turrets = join_turn_row(object, NULL);
    if (portable && turn < JOIN_TURN_MOST && (turn || r.turrets > JOIN_TURN_STEP)) {
        (void)JOIN_PUSH(t->turns, t->nturns, *cap, r);
    }
}
static int join_turn_cmp(const void *a, const void *b) {
    const uint64_t x = ((const join_turn_rec *)a)->portable, y = ((const join_turn_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
static void join_turns_saved(join_tables *t) {
    memset(&join_turns, 0, sizeof(join_turns));
    join_turns.ships = t->nturns;
    for (uint32_t i = 0; i < t->nturns; i++) {
        join_turn_rec *r = &t->turns[i];
        unsigned char *const object = join_object(r->order);
        r->order = 0;
        if (object) {
            (void)join_turn_row(object, &r->order);
        }
        join_turns.most = r->turrets > join_turns.most ? r->turrets : join_turns.most;
    }
    if (t->nturns > 1) {
        qsort(t->turns, t->nturns, sizeof(*t->turns), join_turn_cmp);
    }
    join_turns_row("JOIN_TURNS_SAVED");
}
/* The joiner: every ship and station it has, by portable ID as the session's records are. */
static void join_admit_turns(const join_tables *s, const join_tables *mine) {
    uint32_t next = 0, met = 0;
    memset(&join_turns, 0, sizeof(join_turns));
    join_turns.ships = s->nturns;
    for (uint32_t i = 0; i < mine->nids; i++) {
        const uint64_t portable = mine->ids[i].portable;
        unsigned char *const object = portable ? join_object(mine->ids[i].runtime) : NULL;
        unsigned char *const manager = join_turn_manager(object);
        while (next < s->nturns && s->turns[next].portable < portable) {
            ++next;
        }
        if (!manager) {
            continue;
        }
        const join_turn_rec *r =
                next < s->nturns && s->turns[next].portable == portable ? &s->turns[next] : NULL;
        const uint64_t turn = r ? r->turn : 0;
        if (r) {
            uint64_t order = 0;
            const uint32_t turrets = join_turn_row(object, &order);
            ++met;
            join_turns.most = turrets > join_turns.most ? turrets : join_turns.most;
            join_turns.unlike += turrets != r->turrets || order != r->order;
        }
        join_turns.other += (unsigned)join_poke((uintptr_t)(manager + JOIN_TURN_AT), &turn, 8);
    }
    join_turns.missing = s->nturns - met;
    join_turns_row("JOIN_TURNS");
}
#endif
