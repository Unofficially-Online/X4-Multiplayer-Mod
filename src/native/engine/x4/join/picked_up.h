/* A thing on its way to the ship that picks it up: a piece of ore, a crate, a drone's catch. X4's
 * StopAndAlignController turns it out in two seconds and glides it beside the ship in two more, and ships
 * steer round it meanwhile. X4's save leaves out a coordinate below 0.1 mm and writes a turn as angles, so
 * at a late join in those four seconds the joiner's piece lay and turned a hair otherwise (READING). The
 * package carries its numbers whole (records.h, PICKUPS), the joiner writes them over its load's; the ship
 * is the save's own. A speed it has not: X4 takes that away at the start. Crash notes JOIN_PICKUPS_SAVED
 * things=, gliding= of them (host), JOIN_PICKUPS the same (joiner) and other= those whose numbers were not
 * the session's here, above 0 = the case this is for; missing= another controller here; odd= left out, a
 * number that is none. History: docs/native/history/join_world.md */
#define JOIN_PICKUP_VTABLE 0x2c3e398u
#define JOIN_PICKUP_BEGAN 0x60u  /* a double, X4's clock */
#define JOIN_PICKUP_SPAN 0xa0u   /* two floats: the glide's seconds, the stop's */
#define JOIN_PICKUP_GLIDES 0x138u /* a byte: the stop is over */
#define JOIN_PICKUP_ENDED 4u      /* the first of the four vectors of where the stop ended */
/* A record the joiner takes; its package is refused for any other, so the saver leaves such a one out. */
static inline int join_pickup_fine(const join_pickup_rec *r) {
    int fine = r->portable && r->glides <= 1u && isfinite(join_double(r->began)) && isfinite(r->span[0]) &&
               isfinite(r->span[1]);
    for (unsigned k = 0; fine && k < 3u * JOIN_PICKUP_VECTORS; k++) {
        fine = isfinite(r->vector[k / 3u][k % 3u]) != 0;
    }
    return fine;
}
#ifndef X4MP_RUST_JOIN_WORLD
/* Where the record's vectors stand: where it began, where its stop ended, beside the ship, its spin. */
static const uint16_t join_pickup_at[JOIN_PICKUP_VECTORS] = {0x20, 0x30, 0x40, 0x50, 0xf0, 0x100, 0x110,
                                                             0x120, 0xb0, 0xc0, 0xd0, 0xe0, 0x90};
static struct {
    uint32_t things, gliding, other, missing, odd;
} join_pickups; /* the rows' numbers */
static int join_poke(uintptr_t at, const void *want, size_t n);
/* The numbers of an object's controller, if it is such a thing; the controller, else NULL. */
static unsigned char *join_pickup_read(unsigned char *object, join_pickup_rec *r) {
    unsigned char *c = NULL, glides = 0;
    uintptr_t vtable = 0;
    if (!object || !join_read(object + JOIN_CONTROLLER, &c, 8) || !c || !join_read(c, &vtable, 8) ||
        vtable != (uintptr_t)X4P(JOIN_PICKUP_VTABLE) || !join_read(c + JOIN_PICKUP_BEGAN, &r->began, 8) ||
        !join_read(c + JOIN_PICKUP_SPAN, r->span, 8) || !join_read(c + JOIN_PICKUP_GLIDES, &glides, 1)) {
        return NULL;
    }
    r->glides = glides != 0;
    for (unsigned i = 0; i < JOIN_PICKUP_VECTORS; i++) {
        if (!join_read(c + join_pickup_at[i], r->vector[i], 12)) {
            return NULL;
        }
    }
    return c;
}
static void join_pickups_row(const char *name) {
    char row[160];
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE %s things=%u gliding=%u other=%u missing=%u odd=%u\r\n",
                           name, join_pickups.things, join_pickups.gliding, join_pickups.other,
                           join_pickups.missing, join_pickups.odd);
    if (n > 0 && n < (int)sizeof(row)) {
        crash_note_write(row, n);
    }
}
/* The saver, for every object of the world: LDC's walk. */
static void join_pickup_capture(join_tables *t, uint32_t *cap, uint64_t portable, unsigned char *object) {
    join_pickup_rec r;
    memset(&r, 0, sizeof(r));
    r.portable = portable;
    if (join_pickup_read(object, &r)) {
        (void)JOIN_PUSH(t->pickups, t->npickups, *cap, r);
    }
}
static int join_pickup_cmp(const void *a, const void *b) {
    const uint64_t x = ((const join_pickup_rec *)a)->portable, y = ((const join_pickup_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
/* On the main thread, behind the walk. */
static void join_pickups_saved(join_tables *t) {
    const uint32_t n = t->npickups;
    memset(&join_pickups, 0, sizeof(join_pickups));
    t->npickups = 0;
    for (uint32_t i = 0; i < n; i++) {
        if (join_pickup_fine(&t->pickups[i])) {
            join_pickups.gliding += t->pickups[i].glides;
            t->pickups[t->npickups++] = t->pickups[i];
        }
    }
    join_pickups.things = t->npickups;
    join_pickups.odd = n - t->npickups;
    if (t->npickups > 1) {
        qsort(t->pickups, t->npickups, sizeof(*t->pickups), join_pickup_cmp);
    }
    join_pickups_row("JOIN_PICKUPS_SAVED");
}
/* The joiner. Until the stop is over every question writes anew where it ended, so that place counts as
 * another one only behind it. */
static void join_admit_pickups(const join_tables *s, const join_tables *mine) {
    memset(&join_pickups, 0, sizeof(join_pickups));
    join_pickups.things = s->npickups;
    for (uint32_t i = 0; i < s->npickups; i++) {
        const join_pickup_rec *r = &s->pickups[i];
        const unsigned char glides = (unsigned char)r->glides;
        join_pickup_rec own;
        memset(&own, 0, sizeof(own));
        unsigned char *c = join_pickup_read(join_object(join_runtime_of(mine, r->portable)), &own);
        join_pickups.gliding += r->glides;
        if (!c) {
            ++join_pickups.missing;
            continue;
        }
        own.portable = r->portable;
        if (!r->glides) {
            memcpy(own.vector[JOIN_PICKUP_ENDED], r->vector[JOIN_PICKUP_ENDED], 48);
        }
        join_pickups.other += memcmp(&own, r, sizeof(own)) != 0;
        (void)join_poke((uintptr_t)(c + JOIN_PICKUP_BEGAN), &r->began, 8);
        (void)join_poke((uintptr_t)(c + JOIN_PICKUP_SPAN), r->span, 8);
        (void)join_poke((uintptr_t)(c + JOIN_PICKUP_GLIDES), &glides, 1);
        for (unsigned k = 0; k < JOIN_PICKUP_VECTORS; k++) {
            (void)join_poke((uintptr_t)(c + join_pickup_at[k]), r->vector[k], 12);
        }
    }
    join_pickups_row("JOIN_PICKUPS");
}
#endif
