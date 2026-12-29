/* Mission owners, part: root instances and the MD scheduler's calls. */

/* ---- New root instances follow their slot: the constructor's hook ---- */

/* X4's two calls that make root instances go through mpp_create_hook. A frame's cue is the static cue
 * while it makes an instance, so the frame rule never sees the instance being made: the constructor does. */
static const uint32_t mpp_create_site[MPP_CREATE_SITES] = {0x111c472u, 0x111cc68u};
/* The hooks' page and sites: written at install and uninstall, on the frame thread. */
static unsigned char *mpp_page;
static unsigned char mpp_site_original[MPP_CREATE_SITES][5], mpp_site_patched[MPP_CREATE_SITES][5];
static int mpp_site_installed[MPP_CREATE_SITES], mpp_hook_restored;
static const char *mpp_hook_why = "-";
static unsigned char mpp_remove_notify_original[5], mpp_remove_notify_patched[5];
static int mpp_remove_notify_installed;
static volatile LONG64 mpp_remove_notify_held;
static unsigned char mpp_faction_expr_original[MPP_FACTION_EXPR_BYTES],
        mpp_faction_expr_patched[MPP_FACTION_EXPR_BYTES];
static int mpp_faction_expr_installed;
static unsigned char mpp_faction_const_original[5], mpp_faction_const_patched[5];
static int mpp_faction_const_installed;
static int mpp_remove_notify_keep(const void *mission);
static uintptr_t mpp_faction_literal(uintptr_t value);
static void mpp_pay_install(void);
static void mpp_pay_uninstall(void);
static __attribute__((noinline)) void mpp_remove_notify_hook(void *mission, uint32_t kind, void *text,
                                                             unsigned char is_active) {
    if (!mpp_remove_notify_keep(mission)) {
        InterlockedIncrement64(&mpp_remove_notify_held);
        return;
    }
    ((mpp_remove_notify_fn)(X4P(MPP_REMOVE_NOTIFY)))(mission, kind, text, is_active);
}
static __attribute__((noinline)) uintptr_t mpp_faction_literal_hook(uintptr_t value) {
    return mpp_faction_literal(value);
}
static __attribute__((noinline)) void mpp_faction_const_copy_hook(void *out, void *src) {
    ((mpp_value_copy_fn)(X4P(MPP_FACTION_CONST_TARGET)))(out, src);
    if (out) {
        uint32_t tag = 0;
        memcpy(&tag, out, 4);
        if (tag == MPP_FACTION_VALUE_TAG) {
            uintptr_t current = 0;
            memcpy(&current, (unsigned char *)out + 8, 8);
            const uintptr_t resolved = mpp_faction_literal(current);
            if (resolved != current) {
                memcpy((unsigned char *)out + 8, &resolved, 8);
            }
        }
    }
}
/* A boarding call can post its event from inside the call. Record the issuing slot first.
 * Its root arrives within the same tick, so this queue does not belong in a join snapshot. */
#define MPP_EXPECT_MAX 8u
static struct {
    unsigned slots[MPP_EXPECT_MAX], count;
    uint64_t tokens[MPP_EXPECT_MAX], seq;
    volatile LONG64 pushed, claimed, dropped;
} mpp_expect;
#define mpp_expect_count mpp_expect.count
#define mpp_expect_slots mpp_expect.slots
#define mpp_expect_seq mpp_expect.seq
#define mpp_expect_pushed mpp_expect.pushed
#define mpp_expect_claimed mpp_expect.claimed
#define mpp_expect_dropped mpp_expect.dropped
static uint64_t mpp_expect_push(unsigned k, const char *call) {
    if (!mpp_armed || !k || k > PILOT_SLOTS || !call || strcmp(call, "CreateBoardingOperation")) {
        return 0;
    }
    if (mpp_expect_count >= MPP_EXPECT_MAX) {
        InterlockedIncrement64(&mpp_expect_dropped);
        return 0;
    }
    mpp_expect_slots[mpp_expect_count] = k;
    mpp_expect.tokens[mpp_expect_count++] = ++mpp_expect_seq;
    InterlockedIncrement64(&mpp_expect_pushed);
    return mpp_expect_seq;
}
static unsigned mpp_expect_remove(unsigned i) {
    const unsigned slot = mpp_expect_slots[i];
    --mpp_expect_count;
    for (; i < mpp_expect_count; ++i) {
        mpp_expect_slots[i] = mpp_expect_slots[i + 1];
        mpp_expect.tokens[i] = mpp_expect.tokens[i + 1];
    }
    return slot;
}
static void mpp_expect_cancel(uint64_t token) {
    for (unsigned i = 0; token && i < mpp_expect_count; ++i) {
        if (mpp_expect.tokens[i] == token) {
            mpp_expect_remove(i);
            InterlockedIncrement64(&mpp_expect_dropped);
            return;
        }
    }
}
static unsigned mpp_expect_take(void) {
    const script_rng_frame *f = script_rng_current;
    if (!mpp_expect_count || !f || f->id.kind != SCRIPT_RNG_MD ||
        strcmp(f->id.name, "Boarding.OperationCreated")) {
        return 0;
    }
    return mpp_expect_remove(0);
}
/* A root instance was made: while slot k's own work runs in its scope (its offers' generation, or a frame of
 * a cue it owns further up the MD stack), the new instance is slot k's. */
static void mpp_created_root(const unsigned char *made) {
    const unsigned scope = pstk_scope_slot;
    uint64_t id = 0;
    if (!mpp_armed || !made || GetCurrentThreadId() != ui_thread) {
        return;
    }
    const unsigned expected = mpp_expect_take();
    if (expected) {
        if (!mpp_slot_of(made) && x4_cue_read_id_at(made, &id, 8) && id && !mpp_owner_of(id) &&
            mpp_claim_id(expected, id)) {
            InterlockedIncrement64(&mpp_expect_claimed);
        }
        return;
    }
    mpp_leak_opened(made);
    /* Slot 1's own work: a frame of a cue slot 1 owns, outside every scope. */
    const unsigned k = scope ? scope : (mpp_notices_on || mpp_gen1_depth) && mpp_depth1 ? 1u : 0u;
    if (k < 1 || k > PILOT_SLOTS || (k >= 2 && !(mpp_generating == k || mpp_depth))) {
        return;
    }
    InterlockedIncrement64(&mpp_created);
    if (mpp_slot_of(made) == k) {
        return; /* already slot k's through its parents (an instantiating sub-cue of an owned tree) */
    }
    if (x4_cue_read_id_at(made, &id, 8) && id && !mpp_owner_of(id) && mpp_room_for_made() &&
        mpp_claim_id(k, id)) {
        InterlockedIncrement64(&mpp_generated);
        if (mpp_notice_depth && mpp_notice_open == k) {
            InterlockedIncrement64(&mpp_notice_claims);
        }
        if (k == 1 && mpp_gen1_depth) {
            InterlockedIncrement64(&mpp_gen1_claims);
        }
    }
}
static __attribute__((noinline)) void *mpp_create_hook(void *self, void *model, void *parent) {
    void *made = ((mpp_create_fn)(X4P(MPP_CREATE)))(self, model, parent);
    if (!parent) {
        mpp_created_root(made);
    }
    return made;
}

/* ---- The MD scheduler's own calls ---- */

/* Three kinds of the scheduler's due entries ran in no frame of anybody: a cue's delayed actions, a
 * pending state and a forced cue. They now go through mpp_frame_enter and mpp_frame_leave. Kinds 3 and 4
 * by re-pointing their calls; kind 2 by a stub at the branch that leads to its call, whose bytes another
 * module exchanges. Armed after the modules that pin the whole scheduler routine; a build that differs
 * keeps X4's calls. */
static const struct {
    uint32_t site, target;
} mpp_sched_site[MPP_SCHED_SITES] = {
        {MPP_SCHED_BRANCH, 0}, {0x1122071u, 0x111e0a0u}, {0x1122064u, 0x111cbe0u}};
static const unsigned char mpp_sched_branch[5] = {0x74, 0x42, 0x83, 0xe9, 0x01};
static unsigned char mpp_sched_original[MPP_SCHED_SITES][5], mpp_sched_patched[MPP_SCHED_SITES][5];
static int mpp_sched_installed[MPP_SCHED_SITES];
static volatile LONG64 mpp_sched_calls[MPP_SCHED_SITES];
/* X4's call of kind i as a frame of the cue. */
static void mpp_sched_run(unsigned i, void *cue) {
    if (!i && mpp_hold_back(2u, cue)) {
        return; /* behind a load, its player does not sit yet: the next step */
    }
    InterlockedIncrement64(&mpp_sched_calls[i]);
    const unsigned code = mpp_frame_enter(cue);
    ((void (*)(void *))(X4P((i ? mpp_sched_site[i].target : MPP_SCHED_ACTIONS))))(cue);
    mpp_frame_leave(code); /* the cue may be gone by now: the code alone says what to leave */
}
static __attribute__((noinline)) void mpp_sched_actions(void *cue) {
    mpp_sched_run(0, cue);
}
static __attribute__((noinline)) void mpp_sched_state(void *cue) {
    mpp_sched_run(1, cue);
}
static __attribute__((noinline)) void mpp_sched_force(void *cue) {
    mpp_sched_run(2, cue);
}
/* The dispatch block as X4 has it, the branch, and each call as `mov rcx,rsi; call <its routine>`. */
static int mpp_sched_pins(void) {
    static const unsigned char cue_arg[3] = {0x48, 0x8b, 0xce};
    if (!hash_ok(X4P(MPP_SCHED_BLOCK), MPP_SCHED_BLOCK_SIZE, MPP_SCHED_BLOCK_SHA) ||
        memcmp(X4P(MPP_SCHED_BRANCH), mpp_sched_branch, 5)) {
        return 0;
    }
    for (unsigned i = 1; i < MPP_SCHED_SITES; i++) {
        unsigned char bytes[5], before[3];
        int32_t rel;
        if (!read_local(X4P(mpp_sched_site[i].site), bytes, 5) || bytes[0] != 0xe8 ||
            !read_local(X4P(mpp_sched_site[i].site) - 3, before, 3) || memcmp(before, cue_arg, 3)) {
            return 0;
        }
        memcpy(&rel, bytes + 1, 4);
        if (X4REL(mpp_sched_site[i].site + 5u, rel) != mpp_sched_site[i].target) {
            return 0;
        }
    }
    return 1;
}
static int mpp_write_bytes(unsigned char *at, const unsigned char *bytes, size_t n) {
    DWORD old, ignored;
    if (!VirtualProtect(at, n, PAGE_EXECUTE_READWRITE, &old)) {
        return 0;
    }
    memcpy(at, bytes, n);
    VirtualProtect(at, n, old, &ignored);
    FlushInstructionCache(GetCurrentProcess(), at, n);
    return 1;
}
static int mpp_write5(unsigned char *at, const unsigned char *bytes) {
    return mpp_write_bytes(at, bytes, 5);
}
/* X4's three calls back, each only where our bytes are still there. */
static void mpp_sched_uninstall(void) {
    for (unsigned i = 0; i < MPP_SCHED_SITES; i++) {
        if (mpp_sched_installed[i] && !memcmp(X4P(mpp_sched_site[i].site), mpp_sched_patched[i], 5) &&
            mpp_write5(X4P(mpp_sched_site[i].site), mpp_sched_original[i])) {
            mpp_sched_installed[i] = 0;
        }
    }
}
/* Kind 2's stub: kind 2 calls the hook, then the loop; any other kind does X4's next test and goes back. */
static void mpp_sched_branch_stub(unsigned char *at) {
    const void *hook = (void *)mpp_sched_actions;
    at[0] = 0x75;
    at[1] = 0x1e;
    at[2] = 0x48;
    at[3] = 0x8b;
    at[4] = 0xce;
    at[5] = 0x48;
    at[6] = 0xb8;
    memcpy(at + 7, &hook, 8);
    at[15] = 0xff;
    at[16] = 0xd0;
    at[17] = 0x90; /* nop: x4/unwind.h, Wine */
    pview_abs_jump(at + 18, X4P(MPP_SCHED_LOOP));
    at[32] = 0x83;
    at[33] = 0xe9;
    at[34] = 0x01;
    pview_abs_jump(at + 35, X4P(MPP_SCHED_BRANCH_BACK));
}
/* Kind 2's stub calls in the scheduler's frame, so it needs an unwind entry; the other two only jump. */
static int mpp_sched_unwind(void) {
    return unwind_stub_add("mission_owners schedule", mpp_page + MPP_SCHED_STUBS, 64, MPP_SCHED_BRANCH, NULL,
                           0) != NULL;
}
/* Installs the three calls, all or none; returns how many are in. */
static int mpp_sched_arm(void) {
    DWORD old, ignored;
    if (mpp_sched_installed[0]) {
        return (int)MPP_SCHED_SITES;
    }
    if (!mpp_armed || !mpp_page || GetCurrentThreadId() != ui_thread || !mpp_sched_pins()) {
        return 0;
    }
    if (!VirtualProtect(mpp_page, PVIEW_PAGE, PAGE_READWRITE, &old)) {
        return 0;
    }
    memset(mpp_page + MPP_SCHED_STUBS, 0xcc, 64 + 32 * 2);
    mpp_sched_branch_stub(mpp_page + MPP_SCHED_STUBS);
    pview_abs_jump(mpp_page + MPP_SCHED_STUBS + 64, (void *)mpp_sched_state);
    pview_abs_jump(mpp_page + MPP_SCHED_STUBS + 96, (void *)mpp_sched_force);
    if (!VirtualProtect(mpp_page, PVIEW_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), mpp_page, PVIEW_PAGE);
    if (!mpp_sched_unwind()) {
        return 0;
    }
    for (unsigned i = 0; i < MPP_SCHED_SITES; i++) {
        const unsigned char *stub = mpp_page + MPP_SCHED_STUBS + (i ? 32u + 32u * i : 0u);
        const int32_t rel = (int32_t)((intptr_t)stub - (intptr_t)(X4P(mpp_sched_site[i].site) + 5));
        memcpy(mpp_sched_original[i], X4P(mpp_sched_site[i].site), 5);
        mpp_sched_patched[i][0] = i ? 0xe8 : 0xe9;
        memcpy(mpp_sched_patched[i] + 1, &rel, 4);
    }
    for (unsigned i = 0; i < MPP_SCHED_SITES; i++) {
        if (!mpp_write5(X4P(mpp_sched_site[i].site), mpp_sched_patched[i])) {
            mpp_sched_uninstall();
            return 0;
        }
        mpp_sched_installed[i] = 1;
    }
    return (int)MPP_SCHED_SITES;
}

/* ---- New root instances follow their slot: pins, install, uninstall ---- */

/* The constructor's head, and the two calls as X4 has them, each after the argument "no parent". */
static int mpp_create_pins(void) {
    static const unsigned char no_parent[3] = {0x45, 0x33, 0xc0};
    if (!hash_ok(X4P(MPP_CREATE), 101, "e8b5c180ed3f9f257feac249d4a982a0405f5ccdaca35a1fe66d986254d2bb6d")) {
        return 0;
    }
    for (unsigned i = 0; i < MPP_CREATE_SITES; i++) {
        unsigned char bytes[5], before[9];
        int32_t rel;
        if (!read_local(X4P(mpp_create_site[i]), bytes, 5) || bytes[0] != 0xe8 ||
            !read_local(X4P(mpp_create_site[i]) - 9, before, 9) || memcmp(before, no_parent, 3)) {
            return 0;
        }
        memcpy(&rel, bytes + 1, 4);
        if (X4REL(mpp_create_site[i] + 5u, rel) != MPP_CREATE) {
            return 0;
        }
    }
    return 1;
}
/* Writes 5 bytes at constructor call i. */
static int mpp_site_write(unsigned i, const unsigned char *bytes) {
    unsigned char *at = X4P(mpp_create_site[i]);
    DWORD old, ignored;
    if (!VirtualProtect(at, 5, PAGE_EXECUTE_READWRITE, &old)) {
        return 0;
    }
    memcpy(at, bytes, 5);
    VirtualProtect(at, 5, old, &ignored);
    FlushInstructionCache(GetCurrentProcess(), at, 5);
    return 1;
}
/* MissionManager::RemoveMission's notification call: optional install on mpp_page (graceful if not present). */
static void mpp_remove_notify_install(void) {
    static const unsigned char mission_arg[3] = {0x48, 0x8b, 0xcf}; /* mov rcx, rdi */
    unsigned char bytes[5], before[3];
    int32_t rel = 0;
    DWORD old, ignored;
    if (mpp_remove_notify_installed || !mpp_page) {
        return;
    }
    if (!read_local(X4P(MPP_REMOVE_NOTIFY_SITE), bytes, 5) || bytes[0] != 0xe8 ||
        !read_local(X4P(MPP_REMOVE_NOTIFY_SITE) - 3, before, 3) || memcmp(before, mission_arg, 3)) {
        return;
    }
    memcpy(&rel, bytes + 1, 4);
    if (X4REL(MPP_REMOVE_NOTIFY_SITE + 5u, rel) != MPP_REMOVE_NOTIFY) {
        return;
    }
    if (!VirtualProtect(mpp_page, PVIEW_PAGE, PAGE_READWRITE, &old)) {
        return;
    }
    memset(mpp_page + MPP_REMOVE_NOTIFY_STUB, 0xcc, 32);
    pview_abs_jump(mpp_page + MPP_REMOVE_NOTIFY_STUB, (void *)mpp_remove_notify_hook);
    if (!VirtualProtect(mpp_page, PVIEW_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        return;
    }
    FlushInstructionCache(GetCurrentProcess(), mpp_page, PVIEW_PAGE);
    rel = (int32_t)((intptr_t)(mpp_page + MPP_REMOVE_NOTIFY_STUB) -
                    (intptr_t)(X4P(MPP_REMOVE_NOTIFY_SITE) + 5));
    memcpy(mpp_remove_notify_original, bytes, 5);
    mpp_remove_notify_patched[0] = 0xe8;
    memcpy(mpp_remove_notify_patched + 1, &rel, 4);
    if (mpp_write5(X4P(MPP_REMOVE_NOTIFY_SITE), mpp_remove_notify_patched)) {
        mpp_remove_notify_installed = 1;
    }
}
static void mpp_remove_notify_uninstall(void) {
    if (mpp_remove_notify_installed && !memcmp(X4P(MPP_REMOVE_NOTIFY_SITE), mpp_remove_notify_patched, 5) &&
        mpp_write5(X4P(MPP_REMOVE_NOTIFY_SITE), mpp_remove_notify_original)) {
        mpp_remove_notify_installed = 0;
    }
}
static void mpp_faction_expr_stub_write(unsigned char *at) {
    static const unsigned char head[14] = {0x8b, 0x07, 0x41, 0x89, 0x06, 0x48, 0x8b,
                                           0x4f, 0x08, 0x83, 0xf8, 0x49, 0x74, 0x12};
    static const unsigned char fast[4] = {0x49, 0x89, 0x4e, 0x08};
    static const unsigned char store[4] = {0x49, 0x89, 0x46, 0x08};
    static const unsigned char restore_tag[5] = {0xb8, 0x49, 0x00, 0x00, 0x00};
    const void *hook = (void *)mpp_faction_literal_hook;
    memcpy(at, head, sizeof(head));
    memcpy(at + 14, fast, sizeof(fast));
    pview_abs_jump(at + 18, X4P(MPP_FACTION_EXPR_BACK));
    at[32] = 0x48;
    at[33] = 0xb8;
    memcpy(at + 34, &hook, 8);
    at[42] = 0xff;
    at[43] = 0xd0;
    memcpy(at + 44, store, sizeof(store));
    memcpy(at + 48, restore_tag, sizeof(restore_tag));
    pview_abs_jump(at + 53, X4P(MPP_FACTION_EXPR_BACK));
}
static void mpp_faction_literal_install(void) {
    static const unsigned char expr_orig[MPP_FACTION_EXPR_BYTES] = {0x8b, 0x07, 0x41, 0x89, 0x06, 0x48, 0x8b,
                                                                    0x4f, 0x08, 0x49, 0x89, 0x4e, 0x08};
    static const unsigned char const_arg[3] = {0x49, 0x8b, 0xc8}; /* mov rcx, r8 */
    DWORD old, ignored;
    if (!mpp_page) {
        return;
    }
    if (!mpp_faction_expr_installed) {
        unsigned char bytes[MPP_FACTION_EXPR_BYTES];
        if (read_local(X4P(MPP_FACTION_EXPR_SITE), bytes, sizeof(bytes)) &&
            !memcmp(bytes, expr_orig, sizeof(bytes)) &&
            VirtualProtect(mpp_page, PVIEW_PAGE, PAGE_READWRITE, &old)) {
            memset(mpp_page + MPP_FACTION_EXPR_STUB, 0xcc, MPP_FACTION_EXPR_STUB_ROOM);
            mpp_faction_expr_stub_write(mpp_page + MPP_FACTION_EXPR_STUB);
            if (VirtualProtect(mpp_page, PVIEW_PAGE, PAGE_EXECUTE_READ, &ignored)) {
                FlushInstructionCache(GetCurrentProcess(), mpp_page, PVIEW_PAGE);
                if (unwind_stub_add("mission_owners faction_expr", mpp_page + MPP_FACTION_EXPR_STUB,
                                    MPP_FACTION_EXPR_STUB_ROOM, MPP_FACTION_EXPR_SITE, NULL, 0) != NULL) {
                    const int32_t rel = (int32_t)((intptr_t)(mpp_page + MPP_FACTION_EXPR_STUB) -
                                                  (intptr_t)(X4P(MPP_FACTION_EXPR_SITE) + 5));
                    memcpy(mpp_faction_expr_original, expr_orig, sizeof(expr_orig));
                    memset(mpp_faction_expr_patched, 0x90, sizeof(mpp_faction_expr_patched));
                    mpp_faction_expr_patched[0] = 0xe9;
                    memcpy(mpp_faction_expr_patched + 1, &rel, 4);
                    if (mpp_write_bytes(X4P(MPP_FACTION_EXPR_SITE), mpp_faction_expr_patched,
                                        sizeof(mpp_faction_expr_patched))) {
                        mpp_faction_expr_installed = 1;
                    }
                }
            }
        }
    }
    if (!mpp_faction_const_installed) {
        unsigned char bytes[5], before[3];
        int32_t rel = 0;
        if (read_local(X4P(MPP_FACTION_CONST_SITE), bytes, 5) && bytes[0] == 0xe8 &&
            read_local(X4P(MPP_FACTION_CONST_SITE) - 3, before, 3) && !memcmp(before, const_arg, 3)) {
            memcpy(&rel, bytes + 1, 4);
            if (X4REL(MPP_FACTION_CONST_SITE + 5u, rel) == MPP_FACTION_CONST_TARGET &&
                VirtualProtect(mpp_page, PVIEW_PAGE, PAGE_READWRITE, &old)) {
                memset(mpp_page + MPP_FACTION_CONST_STUB, 0xcc, 32);
                pview_abs_jump(mpp_page + MPP_FACTION_CONST_STUB, (void *)mpp_faction_const_copy_hook);
                if (VirtualProtect(mpp_page, PVIEW_PAGE, PAGE_EXECUTE_READ, &ignored)) {
                    FlushInstructionCache(GetCurrentProcess(), mpp_page, PVIEW_PAGE);
                    rel = (int32_t)((intptr_t)(mpp_page + MPP_FACTION_CONST_STUB) -
                                    (intptr_t)(X4P(MPP_FACTION_CONST_SITE) + 5));
                    memcpy(mpp_faction_const_original, bytes, 5);
                    mpp_faction_const_patched[0] = 0xe8;
                    memcpy(mpp_faction_const_patched + 1, &rel, 4);
                    if (mpp_write5(X4P(MPP_FACTION_CONST_SITE), mpp_faction_const_patched)) {
                        mpp_faction_const_installed = 1;
                    }
                }
            }
        }
    }
}
static void mpp_faction_literal_uninstall(void) {
    if (mpp_faction_expr_installed &&
        !memcmp(X4P(MPP_FACTION_EXPR_SITE), mpp_faction_expr_patched, MPP_FACTION_EXPR_BYTES) &&
        mpp_write_bytes(X4P(MPP_FACTION_EXPR_SITE), mpp_faction_expr_original, MPP_FACTION_EXPR_BYTES)) {
        mpp_faction_expr_installed = 0;
    }
    if (mpp_faction_const_installed && !memcmp(X4P(MPP_FACTION_CONST_SITE), mpp_faction_const_patched, 5) &&
        mpp_write5(X4P(MPP_FACTION_CONST_SITE), mpp_faction_const_original)) {
        mpp_faction_const_installed = 0;
    }
}
/* X4's two calls back; 0 when one was not ours any more. */
static int mpp_hook_uninstall(void) {
    int ok = 1;
    mpp_pay_uninstall();
    mpp_faction_literal_uninstall();
    mpp_remove_notify_uninstall();
    for (unsigned i = 0; i < MPP_CREATE_SITES; i++) {
        if (mpp_site_installed[i]) {
            if (!memcmp(X4P(mpp_create_site[i]), mpp_site_patched[i], 5) &&
                mpp_site_write(i, mpp_site_original[i])) {
                mpp_site_installed[i] = 0;
            } else {
                ok = 0;
            }
        }
    }
    return ok;
}
/* The page near the image with the jump to mpp_create_hook, and the two calls re-pointed; 0 and why.
 * On the frame thread at the arming: MD runs on this thread, so no call is inside the two sites now. */
static int mpp_hook_install(void) {
    DWORD old, ignored;
    if (mpp_site_installed[0] && mpp_site_installed[1]) {
        return 1;
    }
    if (GetCurrentThreadId() != ui_thread) {
        mpp_hook_why = "thread";
        return 0;
    }
    if (!mpp_create_pins()) {
        mpp_hook_why = "pins";
        return 0;
    }
    if (!mpp_page) {
        const uintptr_t at = (uintptr_t)(X4P(MPP_CREATE)) & ~(uintptr_t)65535;
        for (uintptr_t distance = 65536; distance < 0x70000000 && !mpp_page; distance += 65536) {
            for (int sign = -1; sign <= 1 && !mpp_page; sign += 2) {
                unsigned char *p = VirtualAlloc((void *)(sign < 0 ? at - distance : at + distance),
                                                PVIEW_PAGE, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
                if (!p) {
                    continue;
                }
                const intptr_t d = (intptr_t)p - (intptr_t)(X4P(MPP_CREATE));
                if (d > INT32_MIN + 0x1000000 && d < INT32_MAX - 0x1000000) {
                    mpp_page = p;
                } else {
                    VirtualFree(p, 0, MEM_RELEASE);
                }
            }
        }
        if (!mpp_page) {
            mpp_hook_why = "page";
            return 0;
        }
    }
    if (!VirtualProtect(mpp_page, PVIEW_PAGE, PAGE_READWRITE, &old)) {
        mpp_hook_why = "page_protect";
        return 0;
    }
    memset(mpp_page, 0xcc, 64);
    pview_abs_jump(mpp_page, (void *)mpp_create_hook);
    if (!VirtualProtect(mpp_page, PVIEW_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        mpp_hook_why = "page_protect";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), mpp_page, PVIEW_PAGE);
    for (unsigned i = 0; i < MPP_CREATE_SITES; i++) {
        const int32_t rel = (int32_t)((intptr_t)mpp_page - (intptr_t)(X4P(mpp_create_site[i]) + 5));
        memcpy(mpp_site_original[i], X4P(mpp_create_site[i]), 5);
        mpp_site_patched[i][0] = 0xe8;
        memcpy(mpp_site_patched[i] + 1, &rel, 4);
    }
    for (unsigned i = 0; i < MPP_CREATE_SITES; i++) {
        if (!mpp_site_write(i, mpp_site_patched[i])) {
            mpp_hook_uninstall();
            mpp_hook_why = "site_write";
            return 0;
        }
        mpp_site_installed[i] = 1;
    }
    mpp_remove_notify_install();
    mpp_faction_literal_install();
    mpp_pay_install();
    return 1;
}
