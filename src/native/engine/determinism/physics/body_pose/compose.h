/* Body pose, part: the per-call decision. On the MoveWorker in an admitted step the pose comes from
 * the simulation; X4's own answer is computed too, for the comparison. */

/* One call of site `site`: moveworker whether this thread is the MoveWorker, tls its TLS block. */
static void *bpose_call_using(unsigned site, void *a, float *out, void *b, uint64_t flag, int moveworker,
                              const unsigned char *tls, ptf_hier_fn native, ptf_gtr_fn gtr) {
    InterlockedIncrement64(&bpose_calls);
    if (site >= BPOSE_SITES) {
        site = BPOSE_SITE_CREATE;
    }
    if (!bpose_on() || !stats.active || boot_phase != 3) {
        InterlockedIncrement64(&bpose_outside);
        return native(a, out, b, flag);
    }
    /* NavCtrl::slot33 passes flag=1 (b is known ancestor) on nav_ship; compose via live chain anyway. */
    if (((flag & 0xff) && !(site == BPOSE_SITE_NAV_SHIP && (flag & 0xff) == 1)) || !a || !b || a == b ||
        !out) {
        InterlockedIncrement64(&bpose_trivial);
        return native(a, out, b, flag);
    }
    if (!moveworker) {
        InterlockedIncrement64(&bpose_other);
        void *result = native(a, out, b, flag);
        bpose_row(site, BPOSE_ROW_OTHER, a, b, 0, NULL, out);
        return result;
    }
    double time = 0;
    unsigned char ready = 0;
    if (!tls || !read_local(tls + BPOSE_TLS_INIT, &ready, 1) || !ready ||
        !read_local(tls + BPOSE_TLS_TIME, &time, 8) || !isfinite(time)) {
        bpose_stage = "tls_time";
        InterlockedIncrement64(&bpose_failures);
        return native(a, out, b, flag);
    }
    __declspec(align(16)) float sim[16];
    memcpy(sim, out, sizeof(sim));
    int ok = 1;
    __try {
        gtr(a, sim, time, b, 0);
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        ok = 0;
    }
    if (!ok) {
        bpose_stage = "compose";
        InterlockedIncrement64(&bpose_failures);
        return native(a, out, b, flag);
    }
    bpose_last_time = time;
    if (site == BPOSE_SITE_NPC && bpose_active_disagree(a, tls)) {
        InterlockedIncrement64(&bpose_active_differs);
    }
    if (bpose_mode == BPOSE_OBSERVE) {
        void *result = native(a, out, b, flag);
        if (memcmp(sim, out, sizeof(sim))) {
            InterlockedIncrement64(&bpose_differs);
            InterlockedIncrement64(&bpose_site_differs[site]);
            bpose_row(site, BPOSE_ROW_OBSERVE, a, b, time, sim, out);
        } else if ((site == BPOSE_SITE_GREET || site == BPOSE_SITE_NPC) && bpose_near(sim)) {
            bpose_row(site, BPOSE_ROW_NEAR, a, b, time, sim, out);
        }
        return result;
    }
    __declspec(align(16)) float stock[16];
    memcpy(stock, out, sizeof(stock));
    native(a, stock, b, flag);
    InterlockedIncrement64(&bpose_diverted);
    InterlockedIncrement64(&bpose_site_diverted[site]);
    memcpy(out, sim, sizeof(sim));
    if (memcmp(sim, stock, sizeof(sim))) {
        InterlockedIncrement64(&bpose_differs);
        InterlockedIncrement64(&bpose_site_differs[site]);
        bpose_row(site, BPOSE_ROW_SIM, a, b, time, sim, stock);
    } else if ((site == BPOSE_SITE_GREET || site == BPOSE_SITE_NPC) && bpose_near(sim)) {
        bpose_row(site, BPOSE_ROW_NEAR, a, b, time, sim, stock);
    }
    return out;
}
static void *bpose_hook_at(unsigned site, void *a, float *out, void *b, uint64_t flag) {
    void **slots = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    const unsigned char *tls = bpose_test_tls ? bpose_test_tls
                               : slots        ? (const unsigned char *)slots[0]
                                              : NULL;
    return bpose_call_using(site, a, out, b, flag, GetCurrentThreadId() == ui_thread, tls,
                            bpose_hier_native ? bpose_hier_native : (ptf_hier_fn)(void *)(X4P(PTF_HIER)),
                            bpose_gtr_native ? bpose_gtr_native : (ptf_gtr_fn)(void *)(X4P(PTF_GTR)));
}
static void *bpose_hook(void *a, float *out, void *b, uint64_t flag) {
    return bpose_hook_at(BPOSE_SITE_CREATE, a, out, b, flag);
}
static void *bpose_hook_greet(void *a, float *out, void *b, uint64_t flag) {
    return bpose_hook_at(BPOSE_SITE_GREET, a, out, b, flag);
}
static void *bpose_hook_npc(void *a, float *out, void *b, uint64_t flag) {
    return bpose_hook_at(BPOSE_SITE_NPC, a, out, b, flag);
}
static void *bpose_hook_mining(void *a, float *out, void *b, uint64_t flag) {
    return bpose_hook_at(BPOSE_SITE_MINING, a, out, b, flag);
}
static void *bpose_hook_nav_ship(void *a, float *out, void *b, uint64_t flag) {
    return bpose_hook_at(BPOSE_SITE_NAV_SHIP, a, out, b, flag);
}
static void *bpose_hook_nav_hit(void *a, float *out, void *b, uint64_t flag) {
    return bpose_hook_at(BPOSE_SITE_NAV_HIT, a, out, b, flag);
}
