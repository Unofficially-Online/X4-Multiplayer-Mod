/* Install and restore the controller calls. The page holds jumps only. */
/* The stub (deterministic bytes): mov rcx,rsi; jmp [fpcx_entry] (rsp as at the call:
 * fpcx_entry returns to X4). */
static unsigned fpcx_stub_write(unsigned char *p) {
    static const unsigned char head[3] = {0x48, 0x8b, 0xce};
    memset(p, 0xcc, 0x20);
    memcpy(p, head, 3);
    return 3 + pview_abs_jump(p + 3, (void *)fpcx_entry);
}
static int fpcx_site_ok(unsigned char *base, unsigned i) {
    int32_t rel = 0;
    const unsigned char *at = X4B(base, fpcx_sites[i].site);
    if (at[0] != 0xe8) {
        return 0;
    }
    memcpy(&rel, at + 1, 4);
    return X4REL(fpcx_sites[i].site + 5u, rel) == FPCX_FN &&
           !memcmp(X4B(base, fpcx_sites[i].pin),
                   X4EXPECT(fpcx_sites[i].pin, fpcx_sites[i].bytes, fpcx_sites[i].size), fpcx_sites[i].size);
}
static int fpcx_pins(unsigned char *base) {
    return hash_ok(X4B(base, FPCX_FN), FPCX_FN_SIZE, FPCX_FN_SHA) &&
           !memcmp(X4B(base, FPCX_RSI), fpcx_rsi_bytes, 3) && fpcx_site_ok(base, 0) && fpcx_site_ok(base, 1);
}
/* One call's rel32 to `target` (1) or back to X4's function (0); each rel32 lies in one
 * aligned 16-byte block. */
static int fpcx_site_set(unsigned i, const unsigned char *target, int to_target) {
    const unsigned char *const next = X4B(pnat_base, fpcx_sites[i].site) + 5;
    const int32_t x4 = (int32_t)((intptr_t)(X4B(pnat_base, FPCX_FN)) - (intptr_t)next),
                  ours = (int32_t)((intptr_t)target - (intptr_t)next);
    return pview_cas(fpcx_sites[i].site + 1u, (const unsigned char *)(to_target ? &x4 : &ours),
                     (const unsigned char *)(to_target ? &ours : &x4), 4);
}
/* The site still calls X4's function (rel32 of the running build), and its pin holds. */
static int fpcs_site_ok(unsigned char *base, unsigned i) {
    int32_t rel = 0;
    if (X4B(base, fpcs_sites[i].site)[0] != 0xe8) {
        return 0;
    }
    memcpy(&rel, X4B(base, fpcs_sites[i].site) + 1, 4);
    return X4REL(fpcs_sites[i].site + 5u, rel) == FPCS_FN &&
           hash_ok(X4B(base, fpcs_sites[i].pin), fpcs_sites[i].size, fpcs_sites[i].sha);
}
static int fpcs_pins(unsigned char *base) {
    return hash_ok(X4B(base, FPCS_FN), FPCS_FN_SIZE, FPCS_FN_SHA) && fpcs_site_ok(base, 0) &&
           fpcs_site_ok(base, 1);
}
/* One site's call to `target` (1) or back to X4's function (0). The patch is the call's rel32
 * alone (the 4 bytes at site+1; the opcode stays): vfunc 33's call starts on the last byte of
 * a 16-byte block, so its 5 bytes cross a block line, and pview_cas writes inside one aligned
 * block: it refuses them. Each rel32 lies in one block (the image test checks it). */
static int fpcs_site_set(unsigned i, const unsigned char *target, int to_target) {
    const unsigned char *const next = X4B(pnat_base, fpcs_sites[i].site) + 5;
    const int32_t x4 = (int32_t)((intptr_t)(X4B(pnat_base, FPCS_FN)) - (intptr_t)next),
                  ours = (int32_t)((intptr_t)target - (intptr_t)next);
    return pview_cas(fpcs_sites[i].site + 1u, (const unsigned char *)(to_target ? &x4 : &ours),
                     (const unsigned char *)(to_target ? &ours : &x4), 4);
}
static void fpcs_unpatch(void) {
    for (unsigned i = 0; i < 2; i++) {
        if (fpcs.patched[i][0] && fpcs_site_set(i, fpcs.page + FPCS_STUB, 0)) {
            memset(fpcs.patched[i], 0, 5);
        }
    }
    for (unsigned i = 0; i < 2; i++) {
        if (fpcx.patched[i][0] && fpcx_site_set(i, fpcs.page + FPCX_STUB, 0)) {
            memset(fpcx.patched[i], 0, 5);
        }
    }
}
static void fpcs_bind(void) {
    fpcs.x4 = (fpcs_fn)(void *)(X4B(pnat_base, FPCS_FN));
    fpcs.universe = (unsigned char *const volatile *)(void *)(X4B(pnat_base, VPL_UNIVERSE));
    fpcs.none = (const int *)(void *)(X4B(pnat_base, PEYE_POSITION_NONE));
    fpcs.back_update = (uintptr_t)(X4B(pnat_base, FPCS_SITE_UPDATE)) + 5u;
    fpcx.x4 = (fpcs_fn)(void *)(X4B(pnat_base, FPCX_FN));
    fpcx.back_walk = (uintptr_t)(X4B(pnat_base, FPCX_SITE_WALK)) + 5u;
    fpcx.cutscene = (unsigned char *const volatile *)(void *)(X4B(pnat_base, FPCX_CUTSCENE));
    fpcx.calls = fpcx.yes = fpcx.local = fpcx.apart = fpcx.look = fpcx.walk = fpcx.scope = fpcx.last =
            fpcx.cut = 0;
    fpcx.slot = fpcx.cut_mask = 0;
    fpcx.cut_tick = UINT64_MAX;
}
static int fpcs_prepare_page(void) {
    DWORD old, ignored;
    if (!fpcs.page && !(fpcs.page = pslot_alloc_page())) {
        fpcs.why = "page";
        return 0;
    }
    if (!VirtualProtect(fpcs.page, PVIEW_PAGE, PAGE_READWRITE, &old)) {
        fpcs.why = "protect";
        return 0;
    }
    pview_abs_jump(fpcs.page + FPCS_STUB, (void *)fpcs_answer);
    fpcx_stub_write(fpcs.page + FPCX_STUB);
    if (!VirtualProtect(fpcs.page, PVIEW_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        fpcs.why = "protect";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), fpcs.page, PVIEW_PAGE);
    return 1;
}
/* gate.fpc_seat(1) on, (2) observe: before the first tick, on the frame thread. */
static int fpcs_arm(int mode) {
    if (fpcs.installed) {
        if (mode == FPCS_ON || mode == FPCS_OBSERVE) {
            fpcs.mode = mode;
        }
        return fpcs.mode == mode;
    }
    if (mode != FPCS_ON && mode != FPCS_OBSERVE) {
        fpcs.why = "mode";
        return 0;
    }
    if (stats.issued || !pnat_base) {
        fpcs.why = stats.issued ? "late" : "no_image";
        return 0;
    }
    if (!fpcs_pins(pnat_base)) {
        fpcs.why = "pins";
        return 0;
    }
    if (!fpcx_pins(pnat_base)) {
        fpcs.why = "ext_pins";
        return 0;
    }
    if (!fpcs_prepare_page()) {
        return 0;
    }
    fpcs_bind();
    fpcs.mode = mode;
    for (unsigned i = 0; i < 2; i++) {
        const int32_t rel = (int32_t)((intptr_t)(fpcs.page + FPCS_STUB) -
                                      (intptr_t)(X4B(pnat_base, fpcs_sites[i].site) + 5));
        if (!fpcs_site_set(i, fpcs.page + FPCS_STUB, 1)) {
            fpcs_unpatch();
            fpcs.mode = FPCS_OFF;
            fpcs.why = "site";
            return 0;
        }
        fpcs.patched[i][0] = 0xe8;
        memcpy(fpcs.patched[i] + 1, &rel, 4);
    }
    for (unsigned i = 0; i < 2; i++) {
        const int32_t rel = (int32_t)((intptr_t)(fpcs.page + FPCX_STUB) -
                                      (intptr_t)(X4B(pnat_base, fpcx_sites[i].site) + 5));
        if (!fpcx_site_set(i, fpcs.page + FPCX_STUB, 1)) {
            fpcs_unpatch();
            fpcs.mode = FPCS_OFF;
            fpcs.why = "ext_site";
            return 0;
        }
        fpcx.patched[i][0] = 0xe8;
        memcpy(fpcx.patched[i] + 1, &rel, 4);
    }
    fpcs.installed = 1;
    fpcs.why = "-";
    return 1;
}
/* All four sites still call us. */
static int fpcs_intact(void) {
    return !fpcs.installed || (!memcmp(X4B(pnat_base, FPCS_SITE_UPDATE), fpcs.patched[0], 5) &&
                               !memcmp(X4B(pnat_base, FPCS_SITE_START), fpcs.patched[1], 5) &&
                               !memcmp(X4B(pnat_base, FPCX_SITE_LOOK), fpcx.patched[0], 5) &&
                               !memcmp(X4B(pnat_base, FPCX_SITE_WALK), fpcx.patched[1], 5));
}
static void fpcs_restore(void) {
    if (fpcs.installed) {
        fpcs_unpatch();
        if (!fpcs.patched[0][0] && !fpcs.patched[1][0] && !fpcx.patched[0][0] && !fpcx.patched[1][0]) {
            fpcs.installed = 0;
        }
    }
    fpcs.mode = FPCS_OFF;
}
