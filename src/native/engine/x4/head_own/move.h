/* Local owner cells and the native camera instructions shared by both implementations. */
static const unsigned char hown_judge_head[HOWN_JUDGE_SITE_SIZE] = {0x41, 0xb0, 0x01, 0x41, 0x0f, 0xb6, 0xd0};
/* The stub's cell: this client's own player (NULL: every Move judges), resets skipped, resets kept. */
static volatile struct {
    void *own;
    LONG64 skipped, kept;
} __attribute__((aligned(16))) hown_judge;
/* The native call saves SITE+5. Foreign Moves skip the padding and the reset call.
 * Both builds use this emitter so the synthetic native call exercises the exact instruction stream. */
static unsigned hown_judge_write(unsigned char *p, volatile void *cell) {
    static const unsigned char tail[] = {
            0x49,
            0x8b,
            0x03,                 /* mov rax,[r11]: this client's own player */
            0x48,
            0x85,
            0xc0,                 /* test rax,rax */
            0x74,
            0x10,                      /* je keep: nobody named, X4's own check */
            0x4c,
            0x39,
            0xf8,                 /* cmp rax,r15: the Move's player */
            0x74,
            0x0b,                      /* je keep */
            0xf0,
            0x49,
            0xff,
            0x43,
            0x08,       /* lock inc qword [r11+8]: skipped */
            0x48,
            0x83,
            0x04,
            0x24,
            HOWN_JUDGE_RESUME_SKIP,   /* add qword [rsp],7: X4's no-reset target, after the reset's call */
            0xc3,                           /* ret */
            0xf0,
            0x49,
            0xff,
            0x43,
            0x10,       /* keep: lock inc qword [r11+16] */
            0xc3};                          /* ret: on to the call */
    const uint64_t at = (uint64_t)(uintptr_t)cell;
    unsigned n = 0;
    memcpy(p + n, hown_judge_head, HOWN_JUDGE_SITE_SIZE);
    n += HOWN_JUDGE_SITE_SIZE;
    p[n++] = 0x49;
    p[n++] = 0xbb;
    memcpy(p + n, &at, 8);
    n += 8;   /* mov r11,&cell */
    memcpy(p + n, tail, sizeof(tail));
    n += (unsigned)sizeof(tail);
    return n;
}

/* The two builds pin the entire reset decision, its overwritten instructions and the reset call. */
static int hown_judge_pins(void) {
    return hash_ok(X4B(pnat_base, HOWN_JUDGE), HOWN_JUDGE_SIZE, HOWN_JUDGE_SHA) &&
           !memcmp(X4B(pnat_base, HOWN_JUDGE_SITE), hown_judge_head, HOWN_JUDGE_SITE_SIZE) &&
           X4B(pnat_base, HOWN_JUDGE_CALL)[0] == 0xe8;
}
static int hown_judge_target(void) {
    int32_t rel;
    memcpy(&rel, X4B(pnat_base, HOWN_JUDGE_CALL) + 1, 4);
    return X4REL(HOWN_JUDGE_CALL + 5u, rel) == HOWN_JUDGE_RESET;
}

static const unsigned char hown_blur_head[9] = {
        0x49, 0x8b, 0x5f, 0x70, 0x48, 0x85, 0xdb, 0x74, 0x22};   /* site + test's rest + je 0x7114b5 */
static volatile struct {
    void *own;
    LONG64 skipped, kept;
} __attribute__((aligned(16))) hown_blur;
static const float *hown_blur_global;

#ifndef X4MP_RUST_HEAD_OWN
static void *hown_first_player_in(const unsigned char *universe) {
    void *player;
    return universe && read_local(universe + HOWN_UNIVERSE_PLAYER, &player, sizeof(player)) ? player : NULL;
}

static int hown_blur_read(float *value) {
    return hown_blur_global && read_local(hown_blur_global, value, sizeof(*value));
}
#endif

/* Preserve the test flags for the local player or an empty cell. Other players skip to the
 * pause branch target. Both return paths may clobber rax and r11. */
static unsigned hown_blur_write(unsigned char *p, volatile void *cell, const void *past) {
    static const unsigned char tail[] = {
            0x49, 0x8b, 0x03,                 /* mov rax,[r11]: this client's own player */
            0x48, 0x85, 0xc0,                 /* test rax,rax */
            0x74, 0x1c,                      /* je keep: nobody named, X4's block */
            0x4c, 0x39, 0xf8,                 /* cmp rax,r15: the Move's player */
            0x74, 0x17,                      /* je keep */
            0xf0, 0x49, 0xff, 0x43, 0x08,       /* lock inc qword [r11+8]: skipped */
            0x48, 0x83, 0xc4, 0x08,            /* add rsp,8: the call's return address off */
            0xff, 0x25, 0x00, 0x00, 0x00, 0x00}; /* jmp [rip]: the block's end (the address follows) */
    static const unsigned char keep[] = {
            0xf0, 0x49, 0xff, 0x43, 0x10,       /* keep: lock inc qword [r11+16] */
            0x48, 0x83, 0x04, 0x24, HOWN_BLUR_RESUME_SKIP,   /* add qword [rsp],2: back at the je */
            0x48, 0x85, 0xdb,                 /* test rbx,rbx: X4's test, its flags for the je */
            0xc3};                          /* ret */
    const uint64_t at = (uint64_t)(uintptr_t)cell, to = (uint64_t)(uintptr_t)past;
    unsigned n = 0;
    memcpy(p + n, hown_blur_head, 4);
    n += 4;                  /* mov rbx,[r15+0x70] */
    p[n++] = 0x49;
    p[n++] = 0xbb;
    memcpy(p + n, &at, 8);
    n += 8;   /* mov r11,&cell */
    memcpy(p + n, tail, sizeof(tail));
    n += (unsigned)sizeof(tail);
    memcpy(p + n, &to, 8);
    n += 8;
    memcpy(p + n, keep, sizeof(keep));
    n += (unsigned)sizeof(keep);
    return n;
}

/* The teleport's cockpit view resets (HOWN_TELE_SITE, HOWN_STAND_SITE): X4 resets the view for the player
 * it moves, and the module's room entry runs that handler for every slot on every client, so another
 * player's teleport moved this client's camera to that player. Each site's mov dl,1 and call become a call
 * of this stub: the reset runs only for this client's own player (the judge's cell; NULL: every player).
 * Counters: skipped, kept; then slot 114's (ext), the live stream's and the cinematic key's (activate). */
static const unsigned char hown_tele_head[3] = {0xb2, 0x01, 0xe8}; /* the call's rel32 is checked apart */
static const uint32_t hown_tele_sites[HOWN_TELE_SITES] = {HOWN_TELE_SITE,   HOWN_STAND_SITE,
                                                          HOWN_EXT_SITE,    HOWN_WATCH_SITE,
                                                          HOWN_STREAM_SITE, HOWN_ACTIVATE_SITE};
static volatile struct {
    LONG64 skipped, kept, ext_skipped, ext_kept, stream_skipped, stream_kept, activate_skipped, activate_kept;
} __attribute__((aligned(16))) hown_tele;
/* Slot 114's camera loads, as pinned: mov r14,[r14+0x3d0] and mov rsi,[rsi+0x3d0]. */
static const unsigned char hown_ext_load[2][HOWN_TELE_SITE_SIZE] = {
        {0x4d, 0x8b, 0xb6, 0xd0, 0x03, 0x00, 0x00}, {0x48, 0x8b, 0xb6, 0xd0, 0x03, 0x00, 0x00}};
/* The live stream's and the key's: mov rcx,[rax+0x3b8] (the UI controller's cell); the zoom's
 * mov [rcx+0x6db8],1.0 */
static const unsigned char hown_stream_load[HOWN_TELE_SITE_SIZE] = {0x48, 0x8b, 0x88, 0xb8, 0x03, 0x00, 0x00};
static const unsigned char hown_stream_zoom[10] = {0xc7, 0x81, 0xb8, 0x6d, 0x00,
                                                   0x00, 0x00, 0x00, 0x80, 0x3f};
/* Site i's stub on the head module's page. */
static inline unsigned hown_tele_stub(unsigned i) {
    if (i < HOWN_TELE_CALLS) {
        return HOWN_TELE_STUB;
    }
    if (i < HOWN_TELE_CALLS + HOWN_EXT_LOADS) {
        return HOWN_EXT_STUB + (i - HOWN_TELE_CALLS) * HOWN_EXT_STUB_STEP;
    }
    return hown_tele_sites[i] == HOWN_STREAM_SITE ? HOWN_STREAM_STUB : HOWN_ACTIVATE_STUB;
}
/* The live stream's stub and the cinematic key's (counts: its own pair of hown_tele, skipped then kept):
 * this client's own streamer (rdx), or an empty cell, gets X4's load (kept); a
 * foreign one gets its zoom set to 1 (X4's own store) and returns past the zoom's call: no UI controller
 * call and no camera zoom reset on this client. Only rcx, r11 and the flags, as X4's path. */
static unsigned hown_stream_write(unsigned char *p, volatile void *owner, volatile void *counts) {
    static const unsigned char judge[] = {
            0x49, 0x83, 0x3b, 0x00, /* cmp qword [r11],0: nobody named */
            0x74, 0x26,             /* je keep */
            0x49, 0x39, 0x13,       /* cmp [r11],rdx: the streamer */
            0x74, 0x21,             /* je keep */
            0x48, 0x8b, 0xca};      /* mov rcx,rdx */
    static const unsigned char skip[] = {
            0xf0, 0x49, 0xff, 0x03,                         /* lock inc [r11]: skipped */
            0x48, 0x83, 0x04, 0x24, HOWN_STREAM_RESUME_SKIP, /* add qword [rsp],skip: past the zoom's call */
            0xc3};
    static const unsigned char keep[] = {0xf0, 0x49, 0xff, 0x43, 0x08, 0xc3}; /* lock inc [r11+8]; ret */
    const uint64_t own = (uint64_t)(uintptr_t)owner, at = (uint64_t)(uintptr_t)counts;
    unsigned n = 0;
    p[n++] = 0x49;
    p[n++] = 0xbb;
    memcpy(p + n, &own, 8);
    n += 8; /* mov r11,&judge cell */
    memcpy(p + n, judge, sizeof(judge));
    n += (unsigned)sizeof(judge);
    memcpy(p + n, hown_stream_zoom, sizeof(hown_stream_zoom));
    n += (unsigned)sizeof(hown_stream_zoom);
    p[n++] = 0x49;
    p[n++] = 0xbb;
    memcpy(p + n, &at, 8);
    n += 8; /* mov r11,&counts */
    memcpy(p + n, skip, sizeof(skip));
    n += (unsigned)sizeof(skip);
    memcpy(p + n, hown_stream_load, HOWN_TELE_SITE_SIZE);
    n += HOWN_TELE_SITE_SIZE; /* keep: X4's load */
    p[n++] = 0x49;
    p[n++] = 0xbb;
    memcpy(p + n, &at, 8);
    n += 8; /* mov r11,&counts */
    memcpy(p + n, keep, sizeof(keep));
    return n + (unsigned)sizeof(keep);
}
/* Slot 114's stub for load k: X4's load, then a foreign player (rbp) gets REG 0 (X4's next test skips the
 * camera's block); this client's own player, or an empty cell, keeps the camera. Only r11 and the flags. */
static unsigned hown_ext_write(unsigned char *p, unsigned k, volatile void *owner, volatile void *counts) {
    const unsigned char *load = hown_ext_load[k];
    const unsigned char reg = (unsigned char)((load[2] >> 3) & 7u);
    const unsigned char zero[3] = {load[0], 0x31, (unsigned char)(0xc0u | reg << 3 | reg)}; /* xor REG,REG */
    static const unsigned char judge[] = {
            0x49, 0x83, 0x3b, 0x00, /* cmp qword [r11],0: nobody named */
            0x74, 0x17,             /* je keep */
            0x49, 0x39, 0x2b,       /* cmp [r11],rbp: slot 114's player */
            0x74, 0x12,             /* je keep */
            0x49, 0xbb};            /* mov r11,imm64: the counts */
    static const unsigned char skip[] = {0xf0, 0x49, 0xff, 0x03};             /* lock inc [r11]: skipped */
    static const unsigned char keep[] = {0xf0, 0x49, 0xff, 0x43, 0x08, 0xc3}; /* lock inc [r11+8]; ret */
    const uint64_t own = (uint64_t)(uintptr_t)owner, at = (uint64_t)(uintptr_t)counts;
    unsigned n = HOWN_TELE_SITE_SIZE;
    memcpy(p, load, n);
    p[n++] = 0x49;
    p[n++] = 0xbb;
    memcpy(p + n, &own, 8);
    n += 8; /* mov r11,&judge cell */
    memcpy(p + n, judge, sizeof(judge));
    n += (unsigned)sizeof(judge);
    memcpy(p + n, &at, 8);
    n += 8;
    memcpy(p + n, skip, sizeof(skip));
    n += (unsigned)sizeof(skip);
    memcpy(p + n, zero, 3);
    n += 3;
    p[n++] = 0xc3; /* ret: onto the site's nop, then X4's test of REG */
    p[n++] = 0x49;
    p[n++] = 0xbb;
    memcpy(p + n, &at, 8);
    n += 8; /* keep: mov r11,&counts */
    memcpy(p + n, keep, sizeof(keep));
    return n + (unsigned)sizeof(keep);
}
static unsigned hown_tele_write(unsigned char *p, volatile void *owner, volatile void *counts,
                                const void *reset) {
    static const unsigned char judge[] = {
            0x48, 0x85, 0xc0,       /* test rax,rax: nobody named */
            0x74, 0x0a,             /* je keep */
            0x4c, 0x39, 0xe8,       /* cmp rax,r13: the handler's player */
            0x74, 0x05,             /* je keep */
            0xf0, 0x49, 0xff, 0x03, /* lock inc qword [r11]: skipped */
            0xc3,                   /* ret: past the site's call, its padding next */
            0xf0, 0x49, 0xff, 0x43, 0x08, /* keep: lock inc qword [r11+8] */
            0x48, 0xb8};            /* mov rax,imm64: X4's reset */
    const uint64_t own = (uint64_t)(uintptr_t)owner, at = (uint64_t)(uintptr_t)counts,
                   to = (uint64_t)(uintptr_t)reset;
    unsigned n = 0;
    p[n++] = 0xb2;
    p[n++] = 0x01; /* mov dl,1: the site's own first instruction */
    p[n++] = 0x49;
    p[n++] = 0xbb;
    memcpy(p + n, &own, 8);
    n += 8; /* mov r11,&judge cell */
    p[n++] = 0x49;
    p[n++] = 0x8b;
    p[n++] = 0x03; /* mov rax,[r11]: this client's own player */
    p[n++] = 0x49;
    p[n++] = 0xbb;
    memcpy(p + n, &at, 8);
    n += 8; /* mov r11,&counts */
    memcpy(p + n, judge, sizeof(judge));
    n += (unsigned)sizeof(judge);
    memcpy(p + n, &to, 8);
    n += 8;
    p[n++] = 0xff;
    p[n++] = 0xe0; /* jmp rax: X4's reset returns past the site's call */
    return n;
}
/* Every site's bytes (one digest each for 9.00 and its hotfix) and both calls' target, in the image at m. */
static int hown_tele_pins(const unsigned char *m) {
    return hash_ok(X4B(m, HOWN_TELE), HOWN_TELE_SIZE, HOWN_TELE_SHA) &&
           hash_ok(X4B(m, HOWN_STAND), HOWN_STAND_SIZE, HOWN_STAND_SHA) &&
           hash_ok(X4B(m, HOWN_EXT), HOWN_EXT_SIZE, HOWN_EXT_SHA) &&
           hash_ok(X4B(m, HOWN_WATCH), HOWN_WATCH_SIZE, HOWN_WATCH_SHA) &&
           !memcmp(X4B(m, HOWN_TELE_SITE), hown_tele_head, 3) &&
           !memcmp(X4B(m, HOWN_STAND_SITE), hown_tele_head, 3) &&
           !memcmp(X4B(m, HOWN_EXT_SITE), hown_ext_load[0], HOWN_TELE_SITE_SIZE) &&
           !memcmp(X4B(m, HOWN_WATCH_SITE), hown_ext_load[1], HOWN_TELE_SITE_SIZE) &&
           hash_ok(X4B(m, HOWN_STREAM), HOWN_STREAM_SIZE, HOWN_STREAM_SHA) &&
           !memcmp(X4B(m, HOWN_STREAM_SITE), hown_stream_load, HOWN_TELE_SITE_SIZE) &&
           hash_ok(X4B(m, HOWN_ACTIVATE), HOWN_ACTIVATE_SIZE, HOWN_ACTIVATE_SHA) &&
           !memcmp(X4B(m, HOWN_ACTIVATE_SITE), hown_stream_load, HOWN_TELE_SITE_SIZE) &&
           !memcmp(X4B(m, HOWN_STREAM_ZOOM_SET), hown_stream_zoom, sizeof(hown_stream_zoom));
}
/* The call that ends at `past` is the zoom's, the stub's skip away from its site. */
static int hown_zoom_call_ok(const unsigned char *m, uint32_t site, uint32_t call, uint32_t past) {
    int32_t rel;
    memcpy(&rel, X4B(m, call) + 1, 4);
    return X4B(m, call)[0] == HOWN_CALL && call + 5u == past &&
           past - (site + 5u) == HOWN_STREAM_RESUME_SKIP && X4REL(past, rel) == HOWN_STREAM_ZOOM;
}
static int hown_tele_target(const unsigned char *m) {
    static const uint32_t calls[HOWN_TELE_CALLS] = {HOWN_TELE_CALL, HOWN_STAND_CALL};
    int ok = 1;
    for (unsigned i = 0; i < HOWN_TELE_CALLS; i++) {
        int32_t rel;
        memcpy(&rel, X4B(m, calls[i]) + 1, 4);
        ok = ok && calls[i] == hown_tele_sites[i] + 2u && X4REL(calls[i] + 5u, rel) == HOWN_JUDGE_RESET;
    }
    return ok && hown_zoom_call_ok(m, HOWN_STREAM_SITE, HOWN_STREAM_CALL, HOWN_STREAM_PAST) &&
           hown_zoom_call_ok(m, HOWN_ACTIVATE_SITE, HOWN_ACTIVATE_CALL, HOWN_ACTIVATE_PAST);
}
/* Site i's original seven bytes as the image holds them (the call's rel32 is the image's). */
static void hown_tele_original(unsigned i, unsigned char out[HOWN_TELE_SITE_SIZE]) {
    memcpy(out, X4B(pnat_base, hown_tele_sites[i]), HOWN_TELE_SITE_SIZE);
}
