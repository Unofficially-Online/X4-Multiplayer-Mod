/* When a missile asks again whether it is near enough to explode. X4 does so every 0.05 s (U::Explosive's
 * Move; the time of the last question at +0x420): with steps of 0.05 s in every other one, as the time has to
 * be above the last one + 0.05. No save has that time. So behind a late join every missile in flight asked in
 * the first step and kept that beat: where the session's was the other one it exploded a step apart, and its
 * launcher's next missile too (wall-0296m15-late-look-on, 1,028 steps in flight: 3,412 friend, 3,413 host).
 * The package carries the time of all that asked just now (records.h, FUSES); any other asks in the next step
 * on every PC. Crash notes JOIN_FUSES_SAVED fuses= (host); JOIN_FUSES fuses=, other= those with another time
 * here, above 0 = the case this is for; missing= no such missile here.
 * Included by session/join/join_world_parts.h only. History: docs/native/history/join_world.md */
#define JOIN_FUSE_ASKED 0x420u /* U::Explosive: when it asked last, -1 never (a load) */
#define JOIN_FUSE_JUST 0.1     /* X4 waits 0.05 s; older than this it asks in the next step */
#ifndef X4MP_RUST_JOIN_WORLD
static struct {
    uint32_t fuses, other, missing;
} join_fuses; /* the rows' numbers */
static int join_fuse_read(unsigned char *object, double *asked) {
    static const uint32_t vt[] = {X4_RVA_MISSILE_VTABLE, X4_RVA_BOMB_VTABLE, X4_RVA_EXPLOSIVE_VTABLE};
    return object && join_shoot_rva(object, vt, sizeof(vt) / sizeof(vt[0])) &&
           join_read(object + JOIN_FUSE_ASKED, asked, 8);
}
static void join_fuses_row(const char *name) {
    char row[120];
    const int n =
            snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE %s fuses=%u other=%u missing=%u\r\n", name,
                     join_fuses.fuses, join_fuses.other, join_fuses.missing);
    if (n > 0 && n < (int)sizeof(row)) {
        crash_note_write(row, n);
    }
}
/* The saver, for every object of the world (LDC's walk, a helper's thread). */
static void join_fuse_capture(join_tables *t, uint32_t *cap, uint64_t portable, unsigned char *object) {
    join_fuse_rec r = {portable, 0};
    if (portable && join_fuse_read(object, &r.asked) && r.asked >= 0) {
        (void)JOIN_PUSH(t->fuses, t->nfuses, *cap, r);
    }
}
static int join_fuse_cmp(const void *a, const void *b) {
    const uint64_t x = ((const join_fuse_rec *)a)->portable, y = ((const join_fuse_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
/* now: the game's time at the save. */
static void join_fuses_saved(join_tables *t, double now) {
    uint32_t kept = 0;
    for (uint32_t i = 0; i < t->nfuses; i++) {
        if (t->fuses[i].asked > now - JOIN_FUSE_JUST) {
            t->fuses[kept++] = t->fuses[i];
        }
    }
    t->nfuses = kept;
    if (kept > 1) {
        qsort(t->fuses, kept, sizeof(*t->fuses), join_fuse_cmp);
    }
    memset(&join_fuses, 0, sizeof(join_fuses));
    join_fuses.fuses = kept;
    join_fuses_row("JOIN_FUSES_SAVED");
}
/* The joiner: every missile it has, by portable ID as the session's records are. */
static void join_admit_fuses(const join_tables *s, const join_tables *mine) {
    uint32_t next = 0, met = 0;
    memset(&join_fuses, 0, sizeof(join_fuses));
    join_fuses.fuses = s->nfuses;
    for (uint32_t i = 0; i < mine->nids; i++) {
        const uint64_t portable = mine->ids[i].portable;
        unsigned char *const object = portable ? join_object(mine->ids[i].runtime) : NULL;
        double here;
        while (next < s->nfuses && s->fuses[next].portable < portable) {
            ++next;
        }
        if (!join_fuse_read(object, &here)) {
            continue;
        }
        const int known = next < s->nfuses && s->fuses[next].portable == portable;
        const double asked = known ? s->fuses[next].asked : -1.0;
        met += (unsigned)known;
        join_fuses.other += (unsigned)join_poke((uintptr_t)(object + JOIN_FUSE_ASKED), &asked, 8);
    }
    join_fuses.missing = s->nfuses - met;
    join_fuses_row("JOIN_FUSES");
}
#endif
