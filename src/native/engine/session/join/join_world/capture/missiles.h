/* Status missiles= (below); 0 while this part is Rust. */
static uint64_t join_missiles_written, join_missiles_equal, join_missiles_missing, join_missiles_unlike,
        join_missiles_here;
#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: whether enough missiles are on the way to a ship. Included by session/join/join_world.h only. */

/* A ship or station keeps the list of the missiles that fly at it (the save has it) and one byte: would they do for its
 * hull and shield together? While it is 1 no missile launcher fires at it (U::Weapon 0x816d20). X4 works it out only
 * when a missile joins or leaves the list (0x4e75f0), with the hull and shield of that moment, and once at a load, with
 * those of the save. So a joiner's launcher could fire where the session's holds. READING, not seen in a game.
 * One ATTK row (JOIN_ATTK_MISSILES) for each with a missile on the way or the byte set.
 * Status missiles=: written, equal, not found here, another number of missiles here, how many such the joiner had. */
#define JOIN_MISSILES_LIST 0x618u   /* U::Defensible: vector of universe IDs */
#define JOIN_MISSILES_ENOUGH 0x5fdu /* a byte */
/* U::Defensible and the ten classes deriving from it, by primary vtable. */
static const uint32_t join_missiles_vt[] = {0x2a8f1f0u, 0x2aaca18u, 0x2ae1fc0u, 0x2b764d8u, 0x2b789b0u, 0x2b7d738u,
                                            0x2b7feb8u, 0x2b82440u, 0x2b84a98u, 0x2b99a88u, 0x2b9bff8u};
/* Its row, the portable ID left to the caller: times[0] missiles on the way, times[1] the byte; 0 when it is none. */
static int join_missiles_read(unsigned char *object, join_attk_rec *r) {
    uint64_t list[2] = {0, 0};
    unsigned char enough = 0;
    memset(r, 0, sizeof(*r));
    if (!object || !join_shoot_rva(object, join_missiles_vt, sizeof(join_missiles_vt) / sizeof(join_missiles_vt[0])) ||
        !join_read(object + JOIN_MISSILES_LIST, list, 16) || list[1] < list[0] ||
        !join_read(object + JOIN_MISSILES_ENOUGH, &enough, 1)) {
        return 0;
    }
    r->times[0] = (list[1] - list[0]) >> 3;
    r->times[1] = enough != 0;
    r->pad = JOIN_ATTK_MISSILES;
    return 1;
}
static int join_missiles_wanted(unsigned char *object, join_attk_rec *r) {
    return join_missiles_read(object, r) && (r->times[0] | r->times[1]);
}
static void join_missiles_count(const join_tables *mine) {
    join_attk_rec r;
    join_missiles_written = join_missiles_equal = join_missiles_missing = join_missiles_unlike = join_missiles_here = 0;
    for (uint32_t i = 0; i < mine->nids; i++) {
        join_missiles_here += (unsigned)join_missiles_wanted(join_object(mine->ids[i].runtime), &r);
    }
}
static void join_admit_missiles(const join_attk_rec *r, unsigned char *object) {
    const unsigned char enough = r->times[1] != 0;
    join_attk_rec own;
    if (!join_missiles_read(object, &own)) {
        ++join_missiles_missing;
        return;
    }
    join_missiles_unlike += own.times[0] != r->times[0];
    if (join_poke((uintptr_t)(object + JOIN_MISSILES_ENOUGH), &enough, 1)) {
        ++join_missiles_written;
    } else {
        ++join_missiles_equal;
    }
}
#endif
