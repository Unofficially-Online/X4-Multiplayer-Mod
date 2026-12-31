/* Tests of session/join/join_load/hold.h, on X4's own image. Included by core/tests/test_gate.c only. */

static void tj_load_free(const join_load_state *held) {
    assert(!region_rest()->on && !held->signs.installed && !held->objects.installed);
}
/* A joiner's load: no region steps, X4's call that puts up a highway's signs and the one that fills the
 * regions' lists left out; all three back at the admission. An asteroid's question who pilots is ours. */
static void test_join_load_hold(void) {
    join_load_state *held = join_load_held();
    const int shape_hold = join_shape_hold_on;
    unsigned char *const prior_base = pnat_base;
    char why[48];
    pnat_base = image; /* mnode_arm allocates its page relative to the pilot's image. */
    join_shape_hold_on = 0;
    join_load_hold();
    tj_load_free(held);
    join_shape_hold_on = 1;
    for (unsigned round = 0; round < 2; round++) { /* a second load in the same process as well */
        join_load_hold();
        region_rng_move(NULL);
        assert(region_rest()->on && region_rest()->steps == 1);
        assert(x4_patch_owned(&held->signs) && x4_patch_owned(&held->objects));
        assert(x4_patch_owned(&mnode_self()->site));
        assert(join_pins_check(why, sizeof(why)));
        join_load_admit(7);
        tj_load_free(held);
        assert(x4_patch_state(&held->signs) == X4_PATCH_X4 && x4_patch_state(&held->objects) == X4_PATCH_X4);
    }
    assert(mnode_restore() && VirtualFree(mnode_self()->page, 0, MEM_RELEASE));
    mnode_self()->page = NULL;
    join_load_release(); /* the gate's stop, nothing held */
    tj_load_free(held);
    pnat_base = prior_base;
    join_shape_hold_on = shape_hold;
}
