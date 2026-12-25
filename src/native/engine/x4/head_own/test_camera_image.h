/* The reset and blur sites in a disposable mapping of the pinned image. */
static void test_hown_camera_image(unsigned char *m) {
    /* The two instructions share one patch block. The following call must reset the cockpit. */
    assert(hash_ok(X4B(m, HOWN_JUDGE), HOWN_JUDGE_SIZE, HOWN_JUDGE_SHA));
    assert(!memcmp(X4B(m, HOWN_JUDGE_SITE), hown_judge_head, HOWN_JUDGE_SITE_SIZE) &&
           ((HOWN_JUDGE_SITE + HOWN_JUDGE_SITE_SIZE - 1u) & ~15u) == (HOWN_JUDGE_SITE & ~15u) &&
           HOWN_JUDGE_SITE + HOWN_JUDGE_SITE_SIZE == HOWN_JUDGE_CALL);
    {
        int32_t rel;
        assert(X4B(m, HOWN_JUDGE_CALL)[0] == 0xe8);
        memcpy(&rel, X4B(m, HOWN_JUDGE_CALL) + 1, 4);
        assert(X4REL(HOWN_JUDGE_CALL + 5u, rel) == HOWN_JUDGE_RESET);
    }
    assert(!memcmp(X4B(m, 0x711442u), "\x4c\x8b\xf9", 3) &&
           !memcmp(X4B(m, HOWN_JUDGE_AFTER), "\x49\x8b\xcf",
                   3)); /* mov r15,rcx; after the call: mov rcx,r15 */
    /* Both conditional jumps must land immediately after the reset call. */
    assert(HOWN_JUDGE_AFTER == HOWN_JUDGE_CALL + 5u && HOWN_JUDGE_RESUME_SKIP == 7u);
    assert(X4B(m, 0x713075u)[0] == 0x75 && 0x713077u + X4B(m, 0x713076u)[0] == HOWN_JUDGE_AFTER);
    assert(X4B(m, 0x713083u)[0] == 0x75 && 0x713085u + X4B(m, 0x713084u)[0] == HOWN_JUDGE_AFTER);
    /* the check reads the camera's mode, the cutscene's camera, the anchor, then the rule 0x9fa960 */
    {
        int32_t rel;
        assert(X4B(m, 0x71306eu)[0] == 0xe8);
        memcpy(&rel, X4B(m, 0x71306eu) + 1, 4);
        assert(X4REL(0x713073u, rel) == 0x9fa960u);
    }
    assert(!memcmp(X4B(m, 0x713037u), "\x41\x83\xb8\x68\x08\x00\x00\x00", 8) &&
           !memcmp(X4B(m, 0x713062u), "\x49\x8b\x90\x70\x07\x00\x00", 7));
    /* Check the blur block's branches, lookups and stores. */
    hown_blur_why = "-";
    assert(hown_blur_image_ok(m) && !strcmp(hown_blur_why, "-"));
    {
        static const uint32_t calls[4][2] = {{0x7114e1u, 0x9fc550u},
                                             {0x71151bu, 0xea7600u},
                                             {0x711639u, 0x9fc6f0u},
                                             {0x711772u, 0x5ef060u}};
        for (unsigned i = 0; i < 4; i++) {
            int32_t rel;
            assert(X4B(m, calls[i][0])[0] == 0xe8);
            memcpy(&rel, X4B(m, calls[i][0]) + 1, 4);
            assert(X4REL(calls[i][0] + 5u, rel) == calls[i][1]);
        }
    }
    /* a changed site or store is refused (a copy of the bytes, put back) */
    {
        unsigned char was = X4B(m, 0x71177bu)[3];
        X4B(m, 0x71177bu)[3] = 0x0d;
        assert(!hown_blur_image_ok(m) && !strcmp(hown_blur_why, "stores"));
        X4B(m, 0x71177bu)[3] = was;
        was = X4B(m, HOWN_BLUR_SITE)[0];
        X4B(m, HOWN_BLUR_SITE)[0] = 0xe8;
        assert(!hown_blur_image_ok(m) && !strcmp(hown_blur_why, "site"));
        X4B(m, HOWN_BLUR_SITE)[0] = was;
        assert(hown_blur_image_ok(m));
        hown_blur_why = "-";
    }
}
/* The cinematic camera key in the pinned image: the live stream's twin. */
static void test_hown_activate_image(unsigned char *m) {
    /* Its player from Universe+0x230 into rdx (add rbx,0x230; mov rdx,[rbx]; test rdx,rdx), rdx untouched up
     * to the site; the two regions differ only in the register rdx is reloaded from and the call's rel32; the
     * stream's skip lands on the same instructions past the zoom's call. */
    assert(!memcmp(X4B(m, 0x9fb714u), "\x48\x81\xc3\x30\x02\x00\x00", 7) &&
           !memcmp(X4B(m, 0x9fb724u), "\x48\x8b\x13\x48\x85\xd2", 6) &&
           !memcmp(X4B(m, 0x9fb730u), "\x48\x8b\x05", 3) &&
           !memcmp(X4B(m, HOWN_ACTIVATE_SITE), "\x48\x8b\x88\xb8\x03\x00\x00", HOWN_TELE_SITE_SIZE) &&
           !memcmp(X4B(m, HOWN_ACTIVATE_PAST), X4B(m, HOWN_STREAM_PAST), 13));
    assert(HOWN_ACTIVATE_SIZE == HOWN_STREAM_SIZE &&
           !memcmp(X4B(m, HOWN_ACTIVATE), X4B(m, HOWN_STREAM), 0x17) && X4B(m, HOWN_ACTIVATE)[0x17] == 0x13 &&
           X4B(m, HOWN_STREAM)[0x17] == 0x16 &&
           !memcmp(X4B(m, HOWN_ACTIVATE) + 0x18, X4B(m, HOWN_STREAM) + 0x18, 4));
    {
        unsigned char was = X4B(m, HOWN_ACTIVATE_SITE)[2];
        X4B(m, HOWN_ACTIVATE_SITE)[2] = 0x89;
        assert(!hown_tele_pins(m));
        X4B(m, HOWN_ACTIVATE_SITE)[2] = was;
        was = X4B(m, HOWN_ACTIVATE_CALL)[1];
        X4B(m, HOWN_ACTIVATE_CALL)[1] ^= 1;
        assert(!hown_tele_target(m));
        X4B(m, HOWN_ACTIVATE_CALL)[1] = was;
        assert(hown_tele_pins(m) && hown_tele_target(m));
    }
}
/* The teleport's two judged sites in the pinned image. */
static void test_hown_tele_image(unsigned char *m) {
    /* Both pins (the same digests on the hotfix), both calls of the reset, the player in r13 at both
     * (mov r13,rcx at each function's start); the stand-up's check jumps past its call. */
    assert(hown_tele_pins(m) && hown_tele_target(m));
    assert(!memcmp(X4B(m, 0x705320u), "\x4c\x8b\xe9", 3) &&
           !memcmp(X4B(m, 0x716e45u), "\x4c\x8b\xe9", 3));
    assert(X4B(m, 0x716f1au)[0] == 0x74 && 0x716f1cu + X4B(m, 0x716f1bu)[0] == HOWN_STAND_CALL + 5u);
    assert(X4B(m, 0x705440u)[0] == 0x74 && 0x705442u + X4B(m, 0x705441u)[0] == 0x705447u &&
           X4B(m, 0x705445u)[0] == 0xeb && 0x705447u + X4B(m, 0x705446u)[0] == HOWN_TELE_SITE);
    {
        unsigned char was = X4B(m, HOWN_STAND_SITE)[0];
        X4B(m, HOWN_STAND_SITE)[0] = 0xe8;
        assert(!hown_tele_pins(m));
        X4B(m, HOWN_STAND_SITE)[0] = was;
    }
    /* Slot 114: its player in rbp (mov rbp,rcx), the player's branch (cmp rdx,rcx; jne the watched
     * object's); each load is followed by X4's test of REG and a je past the camera's block. */
    assert(!memcmp(X4B(m, 0x703f83u), "\x48\x8b\xe9", 3) &&
           !memcmp(X4B(m, 0x703f91u), "\x48\x3b\xd1\x0f\x85", 5));
    assert(!memcmp(X4B(m, HOWN_EXT_SITE + 7u), "\x4d\x85\xf6\x0f\x84", 5) &&
           !memcmp(X4B(m, HOWN_WATCH_SITE + 7u), "\x48\x85\xf6\x74", 4));
    {
        unsigned char was = X4B(m, HOWN_WATCH_SITE)[1];
        X4B(m, HOWN_WATCH_SITE)[1] = 0x89;
        assert(!hown_tele_pins(m));
        X4B(m, HOWN_WATCH_SITE)[1] = was;
    }
    /* The live stream: the streamer read from Universe+0x230 into rdx (add rsi,0x230; mov rdx,[rsi]; test
     * rdx,rdx), rdx untouched up to the site; the skip lands on the instruction after the zoom's call. */
    assert(!memcmp(X4B(m, 0x9fb8d0u), "\x48\x81\xc6\x30\x02\x00\x00", 7) && HOWN_UNIVERSE_PLAYER == 0x230u &&
           !memcmp(X4B(m, 0x9fb8e0u), "\x48\x8b\x16\x48\x85\xd2", 6) &&
           !memcmp(X4B(m, 0x9fb8ecu), "\x48\x8b\x05", 3) &&
           !memcmp(X4B(m, HOWN_STREAM_PAST), "\xc7\x44\x24\x20", 4));
    {
        unsigned char was = X4B(m, HOWN_STREAM_ZOOM_SET)[2];
        X4B(m, HOWN_STREAM_ZOOM_SET)[2] = 0xbc;
        assert(!hown_tele_pins(m));
        X4B(m, HOWN_STREAM_ZOOM_SET)[2] = was;
    }
    test_hown_activate_image(m);
}
