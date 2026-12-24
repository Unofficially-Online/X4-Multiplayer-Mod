/* Execute the original setup and resolve the controller used when the conversation ends. */
static void cvo_mode_setup(void *manager, char again) {
    const cvo_setup_fn original = (cvo_setup_fn)X4P(CVO_SETUP);
    const unsigned k = cvo_mode_slot();
    int entered = 0;
    InterlockedIncrement64(&cvo_mode_calls);
    if (k >= 2 && k <= PILOT_SLOTS && GetCurrentThreadId() == ui_thread) {
        if (pstk_scope_slot == k) {
            InterlockedIncrement64(&cvo_mode_inside);
        } else if (!pstk_scope_slot && mpp_call_enter(k)) {
            entered = 1;
            InterlockedIncrement64(&cvo_mode_scoped);
        } else {
            InterlockedIncrement64(&cvo_mode_unscoped);
        }
    }
    cvo_turn_slot = cvo_turn_owner(k, entered, pstk_scope_slot);
    original(manager, again);
    cvo_turn_slot = 0;
    if (entered && !mpp_call_leave(k)) {
        InterlockedIncrement64(&cvo_leave_failed);
    }
    int mode = -1;
    if (manager) {
        read_local((unsigned char *)manager + CVO_MODE_FIELD, &mode, 4);
    }
    cvo_mode_last = mode;
    cvo_mode_owner = k;
}
static const unsigned char cvo_mode_jump[6] = {0xff, 0x25, 0, 0, 0, 0};
#define CVO_KIND_JUMP 96u /* the page's fourth jump (the end's is at 64) */
/* The choice's call, pinned by cvo_mode_pins. */
static int cvo_kind_install(void) {
    unsigned char want[5];
    cvo_rel_call(CVO_CHOOSER_CALL, CVO_CHOOSER, want);
    const int32_t rel =
            (int32_t)((intptr_t)(cvo_mode_page + CVO_KIND_JUMP) - (intptr_t)(X4P(CVO_CHOOSER_CALL) + 5));
    cvo_kind.patched[0] = want[0];
    memcpy(cvo_kind.patched + 1, &rel, 4);
    return cvo_kind.installed = pview_cas(CVO_CHOOSER_CALL, want, cvo_kind.patched, 5);
}
static void cvo_kind_restore(void) {
    unsigned char original[5];
    cvo_rel_call(CVO_CHOOSER_CALL, CVO_CHOOSER, original);
    if (cvo_kind.installed && pview_cas(CVO_CHOOSER_CALL, cvo_kind.patched, original, 5)) {
        cvo_kind.installed = 0;
    }
}
static int cvo_mode_install(void) {
    if (!cvo_mode_pins()) {
        return 0;
    }
    if (!cvo_mode_page && !(cvo_mode_page = pview_alloc_page())) {
        return 0;
    }
    int32_t rel[2];
    if (!cvo_pair_reach(cvo_mode_sites, 0, rel)) {
        return 0;
    }
    DWORD old, ignored;
    if (!VirtualProtect(cvo_mode_page, PVIEW_PAGE, PAGE_READWRITE, &old)) {
        return 0;
    }
    const cvo_setup_fn target = cvo_mode_setup;
    const cvo_offset_fn turn = cvo_turn_offset;
    const cvo_chooser_fn choose = cvo_choose;
    memset(cvo_mode_page, CVO_PAD, 64);
    memcpy(cvo_mode_page, cvo_mode_jump, 6);
    memcpy(cvo_mode_page + 6, &target, 8);
    memcpy(cvo_mode_page + 32, cvo_mode_jump, 6);
    memcpy(cvo_mode_page + 38, &turn, 8); /* the turn's call (below) */
    memset(cvo_mode_page + CVO_KIND_JUMP, CVO_PAD, 32);
    memcpy(cvo_mode_page + CVO_KIND_JUMP, cvo_mode_jump, 6);
    memcpy(cvo_mode_page + CVO_KIND_JUMP + 6, &choose, 8);
    if (!VirtualProtect(cvo_mode_page, PVIEW_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), cvo_mode_page, PVIEW_PAGE);
    const int ready = cvo_pair_install(&cvo_mode.setup, cvo_mode_sites, CVO_SETUP, rel) && cvo_kind_install();
    { /* the turn's call: only when it is X4's call of GetOffset (else the camera, as before: turn=-) */
        unsigned char want[5];
        cvo_rel_call(CVO_TURN_SITE, CVO_CAMERA_OFFSET, want);
        if (!memcmp(X4P(CVO_TURN_SITE), want, 5)) {
            const int32_t turn_rel =
                    (int32_t)((intptr_t)(cvo_mode_page + 32) - (intptr_t)(X4P(CVO_TURN_SITE) + 5));
            cvo_turn_patched[0] = want[0];
            memcpy(cvo_turn_patched + 1, &turn_rel, 4);
            cvo_turn_installed = pview_cas(CVO_TURN_SITE, want, cvo_turn_patched, 5);
        }
    }
    return ready;
}
static void cvo_mode_restore(void) {
    cvo_kind_restore();
    if (cvo_turn_installed) {
        unsigned char original[5];
        cvo_rel_call(CVO_TURN_SITE, CVO_CAMERA_OFFSET, original);
        if (pview_cas(CVO_TURN_SITE, cvo_turn_patched, original, 5)) {
            cvo_turn_installed = 0;
        }
    }
    cvo_pair_restore(&cvo_mode.setup, cvo_mode_sites, CVO_SETUP);
}
static int cvo_mode_intact(void) {
    if (!cvo_pair_intact(&cvo_mode.setup, cvo_mode_sites)) {
        return 0;
    }
    if (cvo_turn_installed && memcmp(X4P(CVO_TURN_SITE), cvo_turn_patched, 5)) {
        return 0;
    }
    if (cvo_kind.installed && memcmp(X4P(CVO_CHOOSER_CALL), cvo_kind.patched, 5)) {
        return 0;
    }
    return 1;
}

static void cvo_mode_reset(void) {
    cvo_mode_last = -1;
    cvo_mode_owner = 0;
    cvo_mode_calls = cvo_mode_scoped = cvo_mode_inside = cvo_mode_unscoped = 0;
    cvo_turn_slot = 0;
    cvo_turn_ours = cvo_turn_x4 = cvo_turn_failed = 0;
    cvo_kind_camera = 0;
    cvo_turn_last[0] = cvo_turn_last[1] = 0.0f;
}

/* A menu can cancel a talk outside the owner's scope. Undo the setup on the same controller.
 * The two pinned calls use the third jump of the setup page. */
#define CVO_END_LOOK 0x117bef0u
#define CVO_LOOK_TARGET 0x260u
typedef void (*cvo_end_fn)(unsigned char *);
static const unsigned cvo_end_sites[2] = {0x117c04au, 0x117c293u};
static struct {
    cvo_end_fn original;
    cvo_call_pair pair;
    volatile LONG64 calls, scoped, inside, unscoped, stale;
    unsigned slot;
    unsigned char *(*fpc_of)(unsigned char *);
} cvo_end = {.fpc_of = pfslot_fpc_of};
#define cvo_end_original cvo_end.original
#define cvo_end_installed cvo_end.pair.installed
#define cvo_end_calls cvo_end.calls
#define cvo_end_scoped cvo_end.scoped
#define cvo_end_inside cvo_end.inside
#define cvo_end_unscoped cvo_end.unscoped
#define cvo_look_stale cvo_end.stale
#define cvo_look_slot cvo_end.slot
#define cvo_fpc_of cvo_end.fpc_of

static void cvo_end_reset(void) {
    cvo_end_calls = cvo_end_scoped = cvo_end_inside = cvo_end_unscoped = 0;
    cvo_look_stale = 0;
    cvo_look_slot = 0;
}
static int cvo_target_live(unsigned k) {
    unsigned char *fpc = NULL;
    uint64_t target = 0;
    if (!pslots[k].player) {
        return 0;
    }
    __try {
        fpc = cvo_fpc_of(pslots[k].player);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        return 0;
    }
    return fpc && read_local(fpc + CVO_LOOK_TARGET, &target, sizeof(target)) && target;
}
static void cvo_record_stale(unsigned k) {
    InterlockedIncrement64(&cvo_look_stale);
    cvo_look_slot = k;
}
