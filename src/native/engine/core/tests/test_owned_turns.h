#ifndef X4MP_RUST_GATE
/* X4MP_PIPE_CHECKS, the sites' turns: the whole list at the start, at step % 16 == 8, at a step that saves the world,
 * at the one after it and after any jump of the step number; every site is looked at within 16 steps. */
static void test_owned_turns(void) {
    const owned_turns_t saved = owned_turns;
    memset(&owned_turns, 0, sizeof(owned_turns));
    assert(owned_turn(1, 0)); /* the first step */
    for (uint64_t step = 2; step < 400; step++) {
        assert(owned_turn(step, 0) == (step % 16u == 8u));
    }
    assert(owned_turns.forced == 1);
    assert(owned_turn(400, 1) && owned_turn(401, 0) && !owned_turn(402, 0)); /* a save at 400 */
    assert(owned_turn(900, 0) && !owned_turn(901, 0));                      /* a resync's jump */
    for (unsigned call = 2; call <= 16; call++) { /* the step number stands still: the 16th call at the latest */
        assert(owned_turn(901, 0) == (call == 16));
    }
    assert(owned_turn(300, 0) && !owned_turn(301, 0)); /* a step back */
    assert(owned_turns.forced == 5);
    owned_turns = saved;
    assert(SetEnvironmentVariableA("X4MP_PIPE_CHECKS", "2") && pipe_checks_mode(1) == 2 && pipe_checks_mode(2) == 2);
    assert(SetEnvironmentVariableA("X4MP_PIPE_CHECKS_PARTS", "2") && !pipe_checks_mode(1) && pipe_checks_mode(2) == 2);
    assert(SetEnvironmentVariableA("X4MP_PIPE_CHECKS", "1") && pipe_checks_mode(2) == 1);
    assert(SetEnvironmentVariableA("X4MP_PIPE_CHECKS", "on") && !pipe_checks_mode(2));
    assert(SetEnvironmentVariableA("X4MP_PIPE_CHECKS", NULL) && SetEnvironmentVariableA("X4MP_PIPE_CHECKS_PARTS", NULL));
    assert(!pipe_checks_mode(1));
}
#endif
