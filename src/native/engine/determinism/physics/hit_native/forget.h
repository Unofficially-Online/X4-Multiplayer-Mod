/* Hit native, part: every client forgets the shots' names at the same step; kept C, used with either half.
 * Included last by determinism/physics/hit_native.h. */

/* A shot's name (its key) is made at its first ray, from the step, its gun and its place among that gun's first rays of
 * the step, and lives in this client's table only. Forgotten by all at one step, the shots in flight are named again
 * at the next, on every client alike: a zone moves its shots by runtime ID, and a save keeps that order. A claim under
 * an old name is then refused by all ('projectile'). Called before a round's first step (the load's last frames can
 * name a shot on one client only) and at a join (session/join/join/hits.h). Returns the entries forgotten. */
static unsigned hitn_forget(void) {
    unsigned entries = 0;
    for (unsigned i = 0; i < HITN_TABLE; i++) {
        entries += hitn_table[i].object != NULL;
    }
#ifndef X4MP_RUST_HIT_NATIVE
    hitn_table_clear();
#else
    memset(hitn_table, 0, sizeof(hitn_table));
    hitn_far = 0;
#endif
    hitn_ordinal_tick = UINT64_MAX;
    hitn_queue_count = 0;
#ifndef X4MP_RUST_HIT_NATIVE
    hitn_names_clear();
#endif
    bullet_start_again();
    return entries;
}
