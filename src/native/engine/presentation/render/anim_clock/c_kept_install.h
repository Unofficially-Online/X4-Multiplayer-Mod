/* Anim clock, kept C part: the stubs, the pins, install, the per-tick check, restore and arming. It stays C
 * with the stubs' targets (c_kept_advance.h): the stubs carry those C functions' addresses, and arming makes
 * the hold lock the advance takes. The C module includes it here, the Rust module's shell at its end. */

/* ---- X4 code and pins ---- */

/* The site's defines stay above its original bytes: the build table takes the bytes' address from them. */
#define ANIMC_SITE 0x1165f91u /* xor r8d,r8d; mov dl,1 before call [rax+0x30] at 0x1165f96 */
#define ANIMC_BACK 0x1165f99u /* after that call: test al,al */
#define ANIMC_PAGE 0x1000u
/* The stub leaves no frame of its own, so a stack walk from inside the advance sees exactly X4's frames. */
#define ANIMC_STUB_AT 0x20u
static const unsigned char animc_site_original[5] = {0x45, 0x33, 0xc0, 0xb2, 0x01};
static const struct {
    unsigned rva, size;
    const char *sha;
} animc_pins_list[] = {
        {0x1169f40u, 0x11fu,
         "11c942560e4ed48c37359c5a7ad7a2f1ec93fc2d6e3f84adf0897e0e004626bc"}, /* SequenceControlUnit slot 6 */
        {0x116a1f0u, 0xf0u,
         "da33857741236e436b681519d58ec49f58a6c48f3a9ec4e6b7ff220cf7b9db61"}, /* set-state */
        {0x1165930u, 0x130u,
         "f18898aa0c4f3b552327df91ccb5c146719c394d3c5d1052e9523bde14c5a151"}}; /* the stage queue */

/* ---- The patches' state: UI thread at arming, the stop ---- */

static int animc_armed;
static unsigned char *animc_page;
static unsigned char animc_patched[5];

/* ---- Stubs, install, check, restore ---- */

/* mov rdx,rdi; mov r8,r14; mov rax,handler; jmp rax (18 bytes): a pick call's stub, the unit as second
 * argument, and as third X4's word that it may pick again. */
static unsigned animc_write_pick_stub(unsigned char *p, const void *handler) {
    unsigned n = 0;
    p[n++] = 0x48;
    p[n++] = 0x89;
    p[n++] = 0xfa;
    p[n++] = 0x4d;
    p[n++] = 0x89;
    p[n++] = 0xf0;
    p[n++] = 0x48;
    p[n++] = 0xb8;
    memcpy(p + n, &handler, 8);
    n += 8;
    p[n++] = 0xff;
    p[n++] = 0xe0;
    return n;
}
static unsigned char animc_pick_original[2][5], animc_pick_patched[2][5];
static const unsigned animc_pick_sites[2] = {ANIMC_PICK_SITE_A, ANIMC_PICK_SITE_B};
/* A pick site's call as X4 has it: e8 rel32 to the pick (mapped). */
static int animc_pick_site_native(unsigned i, unsigned char out[5]) {
    const int32_t rel = (int32_t)((intptr_t)(X4P(ANIMC_PICK)) - (intptr_t)(X4P(animc_pick_sites[i]) + 5));
    out[0] = 0xe8;
    memcpy(out + 1, &rel, 4);
    /* the unit stays in rdi and the fourth argument, a byte, in r14 through both calls (from 0x1169de2 on:
     * movzx r14d,r9b; movzx r15d,r8b; mov rbx,rdx; mov rdi,rcx) */
    static const unsigned char keep[14] = {0x45, 0x0f, 0xb6, 0xf1, 0x45, 0x0f, 0xb6,
                                           0xf8, 0x48, 0x8b, 0xda, 0x48, 0x8b, 0xf9};
    unsigned char held[14];
    unsigned char now[5];
    return read_local(X4P(animc_pick_sites[i]), now, 5) && !memcmp(now, out, 5) &&
           read_local(X4P(0x1169de2u), held, 14) && !memcmp(held, keep, 14);
}
/* movq r9,xmm1; mov r8,[rax+0x30]; mov rdx,rdi; mov r10,back; push r10; mov rax,animc_advance; jmp rax (36 bytes, no frame) */
static unsigned animc_write_stub(unsigned char *p, const void *handler, const void *back) {
    static const unsigned char head[12] = {0x66, 0x49, 0x0f, 0x7e, 0xc9, 0x4c,
                                           0x8b, 0x40, 0x30, 0x48, 0x89, 0xfa};
    unsigned n = 0;
    memcpy(p + n, head, sizeof(head));
    n += sizeof(head);
    p[n++] = 0x49;
    p[n++] = 0xba;
    memcpy(p + n, &back, 8);
    n += 8;
    p[n++] = 0x41;
    p[n++] = 0x52;
    p[n++] = 0x48;
    p[n++] = 0xb8;
    memcpy(p + n, &handler, 8);
    n += 8;
    p[n++] = 0xff;
    p[n++] = 0xe0;
    return n;
}
/* 1 when X4's code is the pinned one; pin_failed_rva names the first that is not. */
static int animc_pins(void) {
    unsigned char copy[ANIMC_SAMPLE_SIZE];
    if (!read_local(X4P(ANIMC_SAMPLE), copy, sizeof(copy))) {
        pin_failed_rva = ANIMC_SAMPLE;
        return 0;
    }
    if (memcmp(copy + (ANIMC_SITE - ANIMC_SAMPLE), animc_site_original, sizeof(animc_site_original))) {
        pin_failed_rva = ANIMC_SITE;
        return 0;
    }
    if (!hash_ok(copy, sizeof(copy), ANIMC_SAMPLE_SHA)) {
        pin_failed_rva = ANIMC_SAMPLE;
        return 0;
    }
    for (unsigned i = 0; i < sizeof(animc_pins_list) / sizeof(*animc_pins_list); i++) {
        if (!hash_ok(X4P(animc_pins_list[i].rva), animc_pins_list[i].size, animc_pins_list[i].sha)) {
            pin_failed_rva = animc_pins_list[i].rva;
            return 0;
        }
    }
    /* the five bytes and the call after them lie in one 16-byte block */
    if (((ANIMC_SITE + 4u) & ~15u) != (ANIMC_SITE & ~15u)) {
        pin_failed_rva = ANIMC_SITE;
        return 0;
    }
    return 1;
}
/* A page within a rel32's reach of the site. */
static unsigned char *animc_alloc_page(void) {
    uintptr_t at = (uintptr_t)(X4P(ANIMC_SITE)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            unsigned char *p = VirtualAlloc((void *)(sign < 0 ? at - distance : at + distance), ANIMC_PAGE,
                                            MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            const intptr_t d = (intptr_t)p - (intptr_t)(X4P(ANIMC_SITE) + 5);
            if (d > INT32_MIN + 0x10000 && d < INT32_MAX - 0x10000) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}
/* The stub and the site (CAS of the five bytes). 0 refused, nothing written at the site. */
static int animc_install(void) {
    if (animc_installed) {
        return 1;
    }
    if (!animc_page) {
        animc_page = animc_alloc_page();
    }
    if (!animc_page) {
        animc_why = "page";
        return 0;
    }
    DWORD old, ignored;
    if (!VirtualProtect(animc_page, ANIMC_PAGE, PAGE_READWRITE, &old)) {
        animc_why = "page";
        return 0;
    }
    memset(animc_page, 0xcc, 0x200);
    animc_write_stub(animc_page + ANIMC_STUB_AT, (const void *)animc_advance, X4P(ANIMC_BACK));
    animc_write_pick_stub(animc_page + ANIMC_PICK_STUB_A, (const void *)animc_pick_a);
    animc_write_pick_stub(animc_page + ANIMC_PICK_STUB_B, (const void *)animc_pick_b);
    if (!VirtualProtect(animc_page, ANIMC_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        animc_why = "page";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), animc_page, ANIMC_PAGE);
    const int32_t rel = (int32_t)((intptr_t)(animc_page + ANIMC_STUB_AT) - (intptr_t)(X4P(ANIMC_SITE) + 5));
    animc_patched[0] = 0xe9;
    memcpy(animc_patched + 1, &rel, 4);
    for (unsigned i = 0; i < 2; i++) {
        if (!animc_pick_site_native(i, animc_pick_original[i])) {
            animc_why = "pick_site";
            return 0;
        }
        const int32_t prel = (int32_t)((intptr_t)(animc_page + (i ? ANIMC_PICK_STUB_B : ANIMC_PICK_STUB_A)) -
                                       (intptr_t)(X4P(animc_pick_sites[i]) + 5));
        animc_pick_patched[i][0] = 0xe8;
        memcpy(animc_pick_patched[i] + 1, &prel, 4);
    }
    /* The picks first (keyed wherever the step runs), then the clock's site. */
    for (unsigned i = 0; i < 2; i++) {
        if (!view_cas_bytes(animc_pick_sites[i], animc_pick_original[i], animc_pick_patched[i], 5)) {
            for (unsigned j = 0; j < i; j++) {
                (void)view_cas_bytes(animc_pick_sites[j], animc_pick_patched[j], animc_pick_original[j], 5);
            }
            animc_why = "pick_site";
            return 0;
        }
    }
    animc_installed = 1; /* before the site: a sample that reaches the stub already takes the end */
    if (!view_cas_bytes(ANIMC_SITE, animc_site_original, animc_patched, 5)) {
        for (unsigned j = 0; j < 2; j++) {
            (void)view_cas_bytes(animc_pick_sites[j], animc_pick_patched[j], animc_pick_original[j], 5);
        }
        animc_installed = 0;
        animc_why = "site";
        return 0;
    }
    char value[4];
    animc_catch_up_on =
            !(GetEnvironmentVariableA("X4MP_ANIM_CATCH_UP", value, sizeof(value)) == 1 && value[0] == '0');
    if (animc_local_rule == 3 && animc_catch_up_on) {
        animc_trigger_vt = (uintptr_t)X4P(X4_RVA_TRIGGER_ANIMATION_EVENT_VTABLE);
        event_order_catch_up = animc_catch_up;
    }
    return 1;
}
/* At the stop: X4's bytes back, by compare-and-swap. */
static void animc_uninstall(void) {
    if (!animc_installed) {
        return;
    }
    if (!view_cas_bytes(ANIMC_SITE, animc_patched, animc_site_original, 5)) {
        animc_why = "restore";
        return;
    }
    for (unsigned j = 0; j < 2; j++) {
        if (!view_cas_bytes(animc_pick_sites[j], animc_pick_patched[j], animc_pick_original[j], 5)) {
            animc_why = "restore";
        }
    }
    if (event_order_catch_up == animc_catch_up) {
        event_order_catch_up = NULL;
    }
    animc_installed = 0; /* the stub stays on its page: a thread inside it finishes there */
}
/* Every gate tick: both picks and the site still ours; 0 stops with ANIMC_STOP_REASON. */
static int animc_check(void) {
    if (!animc_installed) {
        return 1;
    }
    unsigned char now[5];
    for (unsigned i = 0; i < 2; i++) {
        if (!read_local(X4P(animc_pick_sites[i]), now, 5) || memcmp(now, animc_pick_patched[i], 5)) {
            if (!strcmp(animc_check_why, "-")) {
                animc_check_why = "pick_lost";
            }
            return 0;
        }
    }
    if (read_local(X4P(ANIMC_SITE), now, 5) && !memcmp(now, animc_patched, 5)) {
        return 1;
    }
    if (!strcmp(animc_check_why, "-")) {
        animc_check_why = "site_lost";
    }
    return 0;
}
/* Parts that turn for ever begin in one row of moments on every PC (perf/sector_owner/loops.rs): it is by this clock that each
 * round begins where the last one ended. */
#ifdef X4_RUST_BRIDGE
void x4sown_loops_arm(void);
#else
static void x4sown_loops_arm(void) {
}
#endif
/* gate.anim_clock([rule]): before the snapshot load and the first admitted frame, on the UI thread; 1 armed.
 * local_rule as animc_local_rule. */
static int animc_arm(int local_rule) {
    if (local_rule < 0 || local_rule > 3) {
        animc_why = "rule";
        return 0;
    }
    if (animc_installed) {
        return stats.active != 0 && animc_local_rule == local_rule;
    }
    animc_local_rule = local_rule;
    if (!stats.active || !boot_mode || boot_phase || stats.issued || GetCurrentThreadId() != ui_thread) {
        animc_why = "late";
        return 0;
    }
    if (!animc_pins()) {
        animc_why = "pins";
        return 0;
    }
    if (!InterlockedCompareExchange(&animc_hold_lock_ready, 0, 0)) {
        InitializeCriticalSection(&animc_hold_lock);
        InterlockedExchange(&animc_hold_lock_ready, 1);
    }
    if (!animc_hold_ring) {
        animc_hold_ring = calloc(ANIMC_HOLD_RING, sizeof(*animc_hold_ring));
    }
    if (!animc_install()) {
        return 0;
    }
    animc_armed = 1;
    x4sown_loops_arm();
    return 1;
}
