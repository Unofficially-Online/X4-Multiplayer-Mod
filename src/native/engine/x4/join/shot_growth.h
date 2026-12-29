/* A shot that grows out of its barrel: a railgun's, or a beam. A controller of its length stands around
 * another one, a beam's own or, for a railgun's shot, one that stands still. As the growth's start X4's save
 * writes the start of the one inside, which is 0 for a shot that stands still: every load makes such a shot
 * as long as it can get at once, and in a joiner's first step it hit what the session's reached later (a
 * test of 27 December). BULLET's record tells the session's start; of a shot that stands still also the place
 * and turn, three floats of each vector. The Rust half: join_world/{solver_capture,admit/views}.rs.
 * History: docs/native/history/join_world.md */
#define JOIN_BULLET_STATIC 0x2a34b38u /* of a shot that stands still */
#define JOIN_BULLET_INNER 0x80u       /* the controller another stands around */
#define SHOT_GROWTH_START 0x60u /* in the length's controller: a double, X4's clock */
#define SHOT_PLACE 0x10u        /* in the one that stands still: place, right, up, forward, 16 bytes each */
#define SHOT_REC_PLACE 0x60u    /* in the record's motion */
#define SHOT_REC_FORWARD 0x84u
#define SHOT_REC_START 0x90u
#ifndef X4MP_RUST_JOIN_WORLD
static int join_poke(uintptr_t at, const void *want, size_t n);
static void shot_place_read(const unsigned char *inner, uintptr_t vtable, unsigned char *record) {
    for (unsigned i = 0; i < 4 && vtable == (uintptr_t)X4P(JOIN_BULLET_STATIC); i++) {
        (void)join_read(inner + SHOT_PLACE + 16u * i, record + SHOT_REC_PLACE + 12u * i, 12);
    }
}
/* The joiner's shot b takes the session's start, and of a shot that stands still the place and turn.
 * outer, inner: b's controllers. 1: written. */
static int join_bullet_growth(const join_bullet_rec *a, join_bullet_rec *b, unsigned char *outer,
                              unsigned char *inner) {
    static const unsigned char none[12];
    uintptr_t vtable = 0;
    double start;
    int wrote = 0;
    memcpy(&start, a->motion + SHOT_REC_START, 8);
    if (start > 0.0) {
        wrote = join_poke((uintptr_t)(outer + SHOT_GROWTH_START), &start, 8);
        memcpy(b->motion + SHOT_REC_START, &start, 8);
    }
    if ((a->flags & JOIN_BULLET_BEAM) || !memcmp(a->motion + SHOT_REC_FORWARD, none, 12) || !inner ||
        !join_read(inner, &vtable, 8) || vtable != (uintptr_t)X4P(JOIN_BULLET_STATIC)) {
        return wrote; /* a beam; a host that does not tell the place; another controller */
    }
    for (unsigned i = 0; i < 4; i++) {
        const unsigned char *vector = a->motion + SHOT_REC_PLACE + 12u * i;
        wrote |= join_poke((uintptr_t)(inner + SHOT_PLACE + 16u * i), vector, 12);
        memcpy(b->motion + SHOT_REC_PLACE + 12u * i, vector, 12);
    }
    return wrote;
}
#endif
