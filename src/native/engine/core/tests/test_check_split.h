#ifndef X4MP_RUST_GATE /* the Rust twin's test: core/gate/checks_split.rs */
/* Cut 4 (X4MP_CHECK_STRIDE): the setting's forms; plain 8 checks steps 0, 8, 16.. in full and the others run
 * only the working rows; alt8 checks the even blocks of 300 steps in full (the control first); verify8 checks
 * every step in full and counts the steps 8 would have strided out and a stop inside one of them. */
static void test_check_split(void) {
    const check_split_t saved = check_split;
    int mode = -1;
    assert(check_split_parse("8", &mode) == 8 && mode == CHECK_SPLIT_PLAIN);
    assert(check_split_parse("alt16", &mode) == 16 && mode == CHECK_SPLIT_ALT);
    assert(check_split_parse("verify8", &mode) == 8 && mode == CHECK_SPLIT_VERIFY);
    assert(check_split_parse("64", &mode) == 64);
    const char *refused[] = {"", "1", "65", "0008", "8x", "alt", "verify", "alt1", "-8", "off"};
    for (size_t i = 0; i < sizeof(refused) / sizeof(refused[0]); i++) {
        assert(check_split_parse(refused[i], &mode) == 0 && mode == CHECK_SPLIT_PLAIN);
    }
    memset(&check_split, 0, sizeof(check_split));
    check_split.read = 1; /* off: every step in full, nothing counted */
    for (uint64_t step = 0; step < 50; step++) {
        assert(check_split_open(step));
    }
    assert(!check_split.full && !check_split.work);
    check_split.setting = 8;
    for (uint64_t step = 0; step < 800; step++) {
        assert(check_split_open(step) == (step % 8 == 0));
        check_split_close();
    }
    assert(check_split.full == 100 && check_split.work == 700 && !check_split.skippable);
    for (int call = 0; call < 16; call++) { /* the step number stands still: in full every 8th call */
        assert(check_split_open(805) == (call % 8 == 0));
        check_split_close();
    }
    assert(check_split.full == 102 && check_split.work == 714);
    memset(&check_split, 0, sizeof(check_split));
    check_split.read = 1;
    check_split.setting = 8;
    check_split.mode = CHECK_SPLIT_ALT;
    for (uint64_t step = 0; step < 1200; step++) {
        const int control = !((step / CHECK_SPLIT_BLOCK) & 1u);
        assert(check_split_open(step) == (control || step % 8 == 0));
        check_split_close();
    }
    assert(check_split.full == 600 + 74 && check_split.work == 600 - 74);
    memset(&check_split, 0, sizeof(check_split));
    check_split.read = 1;
    check_split.setting = 8;
    check_split.mode = CHECK_SPLIT_VERIFY;
    for (uint64_t step = 0; step < 80; step++) {
        assert(check_split_open(step));
        if (step == 13 || step == 16) {
            check_split_stop(); /* a stop inside the checks: late only off the turn (13) */
        } else {
            check_split_close();
        }
    }
    assert(check_split.full == 80 && !check_split.work);
    assert(check_split.skippable == 70 && check_split.late == 1);
    check_split_stop(); /* outside the checks: not counted */
    assert(check_split.late == 1);
    check_split = saved;
    printf("x4 check split: plain, alt and verify turns of the frame's checks PASS\n");
}
#endif
