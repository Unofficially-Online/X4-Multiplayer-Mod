static void test_ctls_mapped_input(uint32_t active_was) {
    { /* the shaping through the hook: a live session skips it with +0x3d0 set; without one the
       * trampoline runs X4's (+0x3d0 clear: X4 returns at once) */
        static unsigned char controller[0x400];
        float request = 0.3f;
        ctls.shaped = ctls.shape_runs = 0;
        stats.active = 1;
        controller[CTLS_SHAPE_FLAG] = 1;
        ((ctls_shape_fn)(void *)X4P(CTLS_SHAPE))(controller, &request, 1.0f, 1.0f);
        assert(request == 0.3f && ctls.shaped == 1 && ctls.shape_runs == 1);
        stats.active = 0;
        controller[CTLS_SHAPE_FLAG] = 0;
        ((ctls_shape_fn)(void *)X4P(CTLS_SHAPE))(controller, &request, 1.0f, 1.0f);
        assert(request == 0.3f && ctls.shaped == 1 && ctls.shape_runs == 1);
        stats.active = active_was;
        ctls.shaped = ctls.shape_runs = 0;
    }
    {
        static unsigned char input[0x9200], client[0x400];
        static void *no_presenter;
        void *const input_at = input, *const presenter_at = &no_presenter;
        memcpy(X4P(CTLS_INPUT), &input_at, 8);
        memcpy(client + 0x3b8, &presenter_at, 8);
        float *const setpoint = (float *)(void *)X4P(CTLS_SETPOINT);
        float low = -1.0f, high = 1.0f;
        memcpy(X4P(CTLS_MIN), &low, 4);
        memcpy(X4P(0x2f4b76cu), &high, 4); /* the bank's limits */
        ctls.calls = ctls.changed = ctls.restored = 0;
        /* a session: the pad became active (+0x8fd0 1, GameClient saw 0): X4 writes 0, the hook
         * puts 0.6 back */
        stats.active = 1;
        input[CTLS_ACTIVE] = 1;
        client[0x3e3] = 0;
        *setpoint = 0.6f;
        ((ctls_fn)(void *)X4P(CTLS_ENTRY))(client);
        assert(*setpoint == 0.6f && client[0x3e3] == 1 && ctls.calls == 1 && ctls.changed == 1 &&
               ctls.restored == 1 && ctls.last_after == 0.0f);
        /* no session: X4's own write stays */
        stats.active = 0;
        input[CTLS_ACTIVE] = 0;
        ((ctls_fn)(void *)X4P(CTLS_ENTRY))(client); /* back to the mouse: no write */
        input[CTLS_ACTIVE] = 1;
        ((ctls_fn)(void *)X4P(CTLS_ENTRY))(client);
        assert(*setpoint == 0.0f && client[0x3e3] == 1 && ctls.calls == 1 && ctls.restored == 1);
        memset(X4P(CTLS_INPUT), 0, 8);
        stats.active = active_was;
    }
}

/* The real image (9.00 and the hotfix): the pins (each one's change refused), installed on the
 * mapped image; X4's own 0x122dbb0 runs through the stub and the trampoline with a controller
 * that became active (a fake input object and GameClient, no presenter) and writes its
 * clamped 0, which the hook puts back in a session and keeps without one; then restored. */
static void test_ctl_setpoint_native_image(const char *path) {
    unsigned char *const prior = image;
    const uint32_t active_was = stats.active;
    image = test_pmath_map(path);
    assert(ctls_pins() && ctls_setter_pin());
    {
        const unsigned at[] = {CTLS_ENTRY + 2u,
                               CTLS_ENTRY + CTLS_PIN_B_AT + 0x13u,
                               CTLS_ENTRY + CTLS_CLAMP_AT + 5u,
                               CTLS_ENTRY + CTLS_STORE_AT + 4u,
                               CTLS_CALLER + 1u,
                               CTLS_SHAPE + 8u,
                               ctls_shape_calls_at[0] + 1u,
                               ctls_shape_calls_at[1] - 11u,
                               ctls_shape_calls_at[2] - 15u};
        for (unsigned i = 0; i < sizeof(at) / sizeof(*at); i++) {
            X4P(at[i])[0] ^= 1;
            assert(!ctls_pins());
            X4P(at[i])[0] ^= 1;
        }
    }
    assert(ctls_pins() && ctls_arm(CTLS_ON) && ctls.installed && ctls.shaping_on && ctls_intact() &&
           X4P(CTLS_ENTRY)[0] == 0xe9 && X4P(CTLS_SHAPE)[0] == 0xe9 && ctls.mode == CTLS_ON);
    test_ctls_mapped_input(active_was);
    X4P(CTLS_ENTRY + 1)[0] ^= 1;
    assert(!ctls_intact());
    X4P(CTLS_ENTRY + 1)[0] ^= 1;
    X4P(CTLS_SHAPE + 1)[0] ^= 1;
    assert(!ctls_intact());
    X4P(CTLS_SHAPE + 1)[0] ^= 1;
    assert(ctls_arm(CTLS_OFF) && !ctls.installed && !ctls.shaping_on &&
           !memcmp(X4P(CTLS_ENTRY), ctls_pin_a, CTLS_PIN_A) &&
           !memcmp(X4P(CTLS_SHAPE), ctls_shape_pin, CTLS_SHAPE_PIN) && ctls_pins() && ctls.mode == CTLS_OFF);
    ctls.calls = ctls.changed = ctls.restored = 0;
    ctls.why = "off";
    VirtualFree(ctls.page, 0, MEM_RELEASE);
    ctls.page = NULL;
    assert(!shands.installed && shands.page);
    VirtualFree(shands.page, 0, MEM_RELEASE);
    shands.page = NULL;
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    printf("pinned native image ctl setpoint verified (entry, input reads, clamp, store, "
           "GameClient::Move's call, the setter, "
           "the shaping and its three calls; "
           "X4's write put back in a session through the hook, kept without one; restored)\n");
}
