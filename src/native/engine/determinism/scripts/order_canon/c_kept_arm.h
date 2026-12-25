/* Order canon, kept C part (included by order_canon.h in the C build and by rust.h in the Rust build): the
 * code written onto the page, the less stub's unwind entry, the arming, the per-tick ownership and check.
 * They read and write the Rust state by its C names. RESHAPE CORE-REQUESTS: order_canon. */

static void oc_write_code(void) {
    oc_write_pick_stub(oc_page + OC_STUB_PICK);
    oc_write_less_stub(oc_page + OC_STUB_LESS, X4P(OC_LESS_BACK));
    oc_prod_write_code();
    oc_patch_write_code();
    oc_orgsub_write_code();
}
/* The less stub's unwind entry (x4/unwind.h): it runs in the sort's frame, jumped to from OC_LESS_SITE,
 * and its moves are followed by sub rsp,0x20. */
static int oc_unwind(void) {
    static const unwind_op_t ops[1] = {UNWIND_ALLOC(10, 0x20)};
    return unwind_stub_add("order_canon", oc_page + OC_STUB_LESS, 0x40, OC_LESS_SITE, ops, 1) != NULL;
}
/* Before the snapshot load and the first admitted frame, on the MoveWorker; a rerun with the same mode is
 * accepted. */
static int oc_arm(int mode) {
    if (oc_installed) {
        return stats.active && oc_mode == mode;
    }
    if (mode != OC_OBSERVE && mode != OC_CANONICAL) {
        oc_stage = "mode";
        return 0;
    }
    if (!stats.active || !boot_mode || boot_phase || stats.issued || GetCurrentThreadId() != ui_thread) {
        return 0;
    }
    for (unsigned i = 0; i < OC_PICKS; i++) {
        if (oc_pick_state(i) != 0) {
            oc_stage = "pins";
            return 0;
        }
    }
    if (oc_less_state() != 0 || !oc_pins()) {
        oc_stage = "pins";
        return 0;
    }
    if (!oc_ring) {
        oc_ring = VirtualAlloc(NULL, sizeof(oc_row_t) * OC_RING, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        SESSION_BUFFER(oc_ring);
    }
    if (!oc_page) {
        oc_page = oc_alloc_page();
    }
    if (!oc_ring || !oc_page) {
        oc_stage = "page";
        return 0;
    }
    DWORD old, ignored;
    if (!VirtualProtect(oc_page, 0x1000, PAGE_READWRITE, &old)) {
        oc_stage = "page";
        return 0;
    }
    oc_write_code();
    if (!VirtualProtect(oc_page, 0x1000, PAGE_EXECUTE_READ, &ignored)) {
        oc_stage = "page";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), oc_page, 0x1000);
    if (!oc_unwind()) {
        oc_stage = "unwind";
        return 0;
    }
    oc_picks_seen = oc_moved = oc_less_ware = oc_less_macro = oc_inverted_ware = oc_inverted_macro = 0;
    oc_rows = 0;
    oc_failures = 0;
    oc_restored = 0;
    oc_mode = mode;
    oc_installed = 1;
    for (unsigned i = 0; i < OC_PICKS; i++) {
        if (!oc_pick_cas(i, oc_pick_rel(i, X4P(OC_TARGET)), oc_pick_rel(i, oc_page + OC_STUB_PICK))) {
            oc_stage = "cas";
            oc_restore();
            oc_installed = 0;
            oc_mode = OC_OFF;
            return 0;
        }
        oc_done |= 1u << i;
    }
    unsigned char patch[5] = {0xe9};
    int32_t d = oc_less_rel();
    memcpy(patch + 1, &d, 4);
    if (!view_cas_bytes(OC_LESS_SITE, oc_less_orig, patch, 5)) {
        oc_stage = "cas";
        oc_restore();
        oc_installed = 0;
        oc_mode = OC_OFF;
        return 0;
    }
    oc_done |= 1u << OC_PICKS;
    oc_prod_arm();
    oc_patch_arm();
    oc_orgsub_arm();
    oc_stage = "armed";
    return 1;
}
static int oc_owned(void) {
    for (unsigned i = 0; i < OC_PICKS; i++) {
        if ((oc_done >> i) & 1u && oc_pick_state(i) != 1) {
            return 0;
        }
    }
    if ((oc_done >> OC_PICKS) & 1u && oc_less_state() != 1) {
        return 0;
    }
    if (oc_done) {
        unsigned char pick[14], less[0x40];
        oc_write_pick_stub(pick);
        oc_write_less_stub(less, X4P(OC_LESS_BACK));
        if (memcmp(oc_page + OC_STUB_PICK, pick, 14) || memcmp(oc_page + OC_STUB_LESS, less, 0x40)) {
            return 0;
        }
    }
    if (!oc_prod_owned() || !oc_patch_owned() || !oc_orgsub_owned()) {
        return 0;
    }
    return 1;
}
static int oc_check(void) {
    if (InterlockedCompareExchange64(&oc_failures, 0, 0)) {
        return 0;
    }
    const char *why = !oc_owned() ? "site_changed" : !oc_pins() ? "block_changed" : NULL;
    if (why) {
        oc_stage = why;
        InterlockedIncrement64(&oc_failures);
        return 0;
    }
    return 1;
}
