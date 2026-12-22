/* Nav local hold on Native Linux ELF64 (611726 & 634655): the Linux twin of
 * determinism/navigation/nav_local_hold.h (native_gate_nav_local_hold).
 * Prevents client-local phases (UI, presentation, render) from refreshing a ship's navigation state
 * outside the step walk, and holds LinearFlightControlModel::step preview calls in local phases.
 *
 * Verified ELF64 611726 sites (all mapped in build_table_linux.h for 634655):
 *   RefreshFromPathingState (LX_PATH_REFRESH_VA = 0x14498d0, delta +256 on 634655):
 *     10-byte prologue inside aligned 16B line 0x14498d0..0x14498e0:
 *       41 57 41 56 41 55 41 54 55 53  (push r15; push r14; push r13; push r12; push rbp; push rbx)
 *     Controller fields: +0x20 owner component*, +0xc0 double stamp, +0xc8 uint32 cursor.
 *     Bank read selector: LX_BANK_READ_VA = 0x3e4fea8.
 *   LinearFlightControlModel::step:
 *     vtable slot 0x3b62558 (delta 0) -> 0x13ed050 (delta +256).
 *
 * Stop reason 198 on site tampering. Included by gate_linux.c after gate_pilot_present.h and gate_ui_replay.h. */

#define LX_NRW_STOP_REASON 198u
#define LX_NRW_PROLOGUE 10u
#define LX_NRW_STAMP 0xc0u
#define LX_NRW_CURSOR 0xc8u
#define LX_NRW_OWNER 0x20u
#define LX_NRW_STUB 0x00u
#define LX_NRW_TRAMP 0x20u
#define LX_NLH_ROWS 32u

#define LX_NLH_STEP_SLOT_VA 0x3b62558u
#define LX_NLH_STEP_VA 0x13ed050u

enum {
    LX_NLH_NONE = 0,
    LX_NLH_UI = 1,
    LX_NLH_DISPATCH = 2,
    LX_NLH_PRESENT = 3,
    LX_NLH_RENDER = 4,
    LX_NLH_VIEW = 5
};

typedef uint64_t (*lx_nrw_fn)(void *, void *, void *, void *);
typedef void (*lx_nlh_step_fn)(void *, const void *, float, double);

static const unsigned char lx_nrw_original[LX_NRW_PROLOGUE] = {
        0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x55, 0x53,
};
static const unsigned char lx_nlh_step_head[12] = {
        0x41, 0x57, 0x49, 0x89, 0xf7, 0x41, 0x56, 0x49, 0x89, 0xfe, 0x41, 0x55,
};

static int lx_nrw_installed, lx_nrw_restored;
static unsigned char *lx_nrw_page;
static unsigned char lx_nrw_patched[LX_NRW_PROLOGUE];
static volatile LONG lx_nlh_on;
static uint64_t lx_nlh_held, lx_nlh_ticks, lx_nlh_tick_last, lx_nlh_first_tick, lx_nlh_first_owner,
        lx_nlh_last_owner;
static uint64_t lx_nlh_scopes[5];
static uint64_t lx_nlh_pair_owner[LX_NLH_ROWS];
static uintptr_t lx_nlh_pair_caller[LX_NLH_ROWS];
static unsigned lx_nlh_pairs;
static char lx_nlh_text[LX_NLH_ROWS * 384u];
static size_t lx_nlh_text_used;
static const char *lx_nlh_stage = "idle";
static volatile LONG64 lx_nrw_failures;

static lx_nlh_step_fn lx_nlh_step_native;
static int lx_nlh_step_installed;
static uint64_t lx_nlh_steps_held, lx_nlh_step_tick;
static lx_nrw_fn lx_nrw_original_override; /* tests */

static const char *const lx_nlh_scope_names[6] = {"-", "ui", "dispatch", "present", "render", "view"};

static unsigned lx_nlh_scope(void) {
    if (GetCurrentThreadId() != ui_thread) {
        return LX_NLH_NONE;
    }
    if (InterlockedCompareExchange(&lx_pres_open, 0, 0)) {
        return LX_NLH_PRESENT;
    }
    if (InterlockedCompareExchange(&lx_rrng_in_slot, 0, 0)) {
        return LX_NLH_RENDER;
    }
    if (InterlockedCompareExchange(&lx_uirep_ui_depth, 0, 0) > 0) {
        return LX_NLH_UI;
    }
    return LX_NLH_NONE;
}

static int lx_nrw_thread_now(double *out) {
    unsigned char *base = gate_tls_self();
    double *t = base ? gate_tls_time(base) : NULL;
    if (!t) {
        return 0;
    }
    memcpy(out, t, 8);
    return isfinite(*out);
}

static int lx_nlh_hold(const unsigned char *nav, unsigned scope, uint32_t sel, int have_now, double now,
                       uint64_t tick, uintptr_t caller) {
    if (!nav || !scope || scope > LX_NLH_VIEW || !have_now) {
        return 0;
    }
    double stamp = 0.0;
    uint32_t cursor = 0;
    unsigned char *owner_ptr = NULL;
    uint64_t owner_id = 0;
    if (!gate_read_local(nav + LX_NRW_STAMP, &stamp, 8) ||
        !gate_read_local(nav + LX_NRW_CURSOR, &cursor, 4)) {
        return 0;
    }
    if (!(now > stamp && sel != cursor)) {
        return 0;
    }
    if (gate_read_local(nav + LX_NRW_OWNER, &owner_ptr, 8) && owner_ptr) {
        gate_read_local(owner_ptr + 8, &owner_id, 8);
    }
    if (!lx_nlh_held++) {
        lx_nlh_first_tick = tick;
        lx_nlh_first_owner = owner_id;
    }
    if (!lx_nlh_ticks || tick != lx_nlh_tick_last) {
        ++lx_nlh_ticks;
        lx_nlh_tick_last = tick;
    }
    lx_nlh_last_owner = owner_id;
    ++lx_nlh_scopes[scope - 1u];

    unsigned i = 0;
    while (i < lx_nlh_pairs && !(lx_nlh_pair_owner[i] == owner_id && lx_nlh_pair_caller[i] == caller)) {
        ++i;
    }
    if (i == lx_nlh_pairs && lx_nlh_pairs < LX_NLH_ROWS) {
        lx_nlh_pair_owner[lx_nlh_pairs] = owner_id;
        lx_nlh_pair_caller[lx_nlh_pairs] = caller;
        ++lx_nlh_pairs;
        uint64_t sb = 0, nb = 0;
        memcpy(&sb, &stamp, 8);
        memcpy(&nb, &now, 8);
        char row[320];
        int n = snprintf(row, sizeof(row),
                         "NAV_LOCAL_HOLD tick=%llu thread=%u ui=1 caller=%llx nav=%016llx sel=%u "
                         "cursor_before=%u t_before=%016llx now=%016llx won=0 held=1 scope=%s\n",
                         (unsigned long long)tick, (unsigned)GetCurrentThreadId(),
                         (unsigned long long)caller, (unsigned long long)owner_id, sel, cursor,
                         (unsigned long long)sb, (unsigned long long)nb, lx_nlh_scope_names[scope]);
        if (n > 0 && lx_nlh_text_used + (size_t)n <= sizeof(lx_nlh_text)) {
            memcpy(lx_nlh_text + lx_nlh_text_used, row, (size_t)n);
            lx_nlh_text_used += (size_t)n;
        }
    }
    return 1;
}

static __attribute__((noinline)) uint64_t lx_nrw_hook(void *nav, void *a2, void *a3, void *a4) {
    if (GetCurrentThreadId() == ui_thread && InterlockedCompareExchange(&lx_nlh_on, 0, 0)) {
        unsigned scope = lx_nlh_scope();
        if (scope) {
            double now = 0.0;
            uint32_t sel = 0;
            int have_now = lx_nrw_thread_now(&now);
            gate_read_local(LX(LX_BANK_READ_VA), &sel, 4);
            uintptr_t caller = (uintptr_t)__builtin_return_address(0);
            uintptr_t rel = caller >= (uintptr_t)image ? (uintptr_t)X4R((void *)caller) : 0u;
            if (lx_nlh_hold((const unsigned char *)nav, scope, sel, have_now, now, stats.issued, rel)) {
                return 0;
            }
        }
    }
    lx_nrw_fn orig = lx_nrw_original_override ? lx_nrw_original_override
                                              : (lx_nrw_fn)(void *)(lx_nrw_page + LX_NRW_TRAMP);
    return orig(nav, a2, a3, a4);
}

static void *lx_nrw_walk_refresh(void) {
    if (!lx_nrw_installed || !lx_nrw_page) {
        return NULL;
    }
    if (InterlockedCompareExchange(&lx_nlh_on, 0, 0) && lx_nlh_scope() != LX_NLH_NONE) {
        return NULL;
    }
    return lx_nrw_page + LX_NRW_TRAMP;
}

static void lx_nlh_step(void *model, const void *pose, float dt, double time) {
    if (GetCurrentThreadId() == ui_thread && InterlockedCompareExchange(&lx_nlh_on, 0, 0) &&
        stats.active && boot_phase == 3 && stats.issued && lx_nlh_scope() != LX_NLH_NONE) {
        ++lx_nlh_steps_held;
        lx_nlh_step_tick = stats.issued;
        return;
    }
    lx_nlh_step_native(model, pose, dt, time);
}

static int lx_nrw_swap_entry(const unsigned char expected[LX_NRW_PROLOGUE],
                             const unsigned char desired[LX_NRW_PROLOGUE]) {
    unsigned char cur[16], want[16];
    if (!gate_read_local(LX(LX_PATH_REFRESH_VA), cur, 16) || memcmp(cur, expected, LX_NRW_PROLOGUE)) {
        return 0;
    }
    memcpy(want, cur, 16);
    memcpy(want, desired, LX_NRW_PROLOGUE);
    unsigned __int128 e, v;
    memcpy(&e, cur, 16);
    memcpy(&v, want, 16);
    return gate_code_swap128(LX(LX_PATH_REFRESH_VA), e, v);
}

static int lx_nlh_step_swap(void *expected, void *value) {
    unsigned char *slot = LX(LX_NLH_STEP_SLOT_VA);
    uintptr_t page_base = (uintptr_t)slot & ~(uintptr_t)(GATE_PAGE - 1u);
    if (mprotect((void *)page_base, GATE_PAGE, PROT_READ | PROT_WRITE)) {
        return 0;
    }
    void *cur = expected;
    int ok = __atomic_compare_exchange_n((void **)slot, &cur, value, 0, __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST);
    mprotect((void *)page_base, GATE_PAGE, PROT_READ);
    return ok;
}

static int lx_nlh_step_owned(void) {
    if (!lx_nlh_step_installed) {
        return 1;
    }
    void *cur = NULL;
    return gate_read_local(LX(LX_NLH_STEP_SLOT_VA), &cur, 8) && cur == (void *)lx_nlh_step;
}

static int lx_nlh_step_arm(int enabled) {
    if (lx_nlh_step_installed) {
        return lx_nlh_step_owned();
    }
    if (!enabled) {
        return 1;
    }
    void *entry = LX(LX_NLH_STEP_VA);
    void *slot_val = NULL;
    unsigned char head[sizeof(lx_nlh_step_head)];
    if (!gate_read_local(LX(LX_NLH_STEP_SLOT_VA), &slot_val, 8) || slot_val != entry ||
        !gate_read_local(entry, head, sizeof(head)) || memcmp(head, lx_nlh_step_head, sizeof(head))) {
        return 0;
    }
    lx_nlh_step_native = (lx_nlh_step_fn)entry;
    lx_nlh_steps_held = lx_nlh_step_tick = 0;
    if (!lx_nlh_step_swap(entry, (void *)lx_nlh_step)) {
        return 0;
    }
    lx_nlh_step_installed = 1;
    return 1;
}

static void lx_nlh_step_restore(void) {
    if (lx_nlh_step_installed && lx_nlh_step_swap((void *)lx_nlh_step, (void *)lx_nlh_step_native)) {
        lx_nlh_step_installed = 0;
    }
}

static int lx_nrw_install(void) {
    if (lx_nrw_installed) {
        return 1;
    }
    unsigned char cur[LX_NRW_PROLOGUE];
    if (!gate_read_local(LX(LX_PATH_REFRESH_VA), cur, sizeof(cur)) ||
        memcmp(cur, lx_nrw_original, sizeof(cur))) {
        lx_nlh_stage = "pins";
        return 0;
    }
    if (!lx_nrw_page) {
        lx_nrw_page = gate_near_page(LX(LX_PATH_REFRESH_VA));
    }
    if (!lx_nrw_page) {
        lx_nlh_stage = "page";
        return 0;
    }
    intptr_t rel = (intptr_t)(lx_nrw_page + LX_NRW_STUB) - (intptr_t)(LX(LX_PATH_REFRESH_VA) + 5);
    if (rel != (intptr_t)(int32_t)rel) {
        lx_nlh_stage = "page";
        return 0;
    }
    if (mprotect(lx_nrw_page, GATE_PAGE, PROT_READ | PROT_WRITE)) {
        lx_nlh_stage = "page";
        return 0;
    }
    memset(lx_nrw_page, 0xcc, GATE_PAGE);
    /* Stub at +0x00: jmp [rip+0] -> lx_nrw_hook */
    static const unsigned char jmp_abs[6] = {0xff, 0x25, 0, 0, 0, 0};
    void *hook_fn = (void *)lx_nrw_hook;
    memcpy(lx_nrw_page + LX_NRW_STUB, jmp_abs, 6);
    memcpy(lx_nrw_page + LX_NRW_STUB + 6, &hook_fn, 8);
    /* Trampoline at +0x20: 10B prologue + jmp [rip+0] -> LX(RefreshFromPathingState + 10) */
    void *resume = LX(LX_PATH_REFRESH_VA + LX_NRW_PROLOGUE);
    memcpy(lx_nrw_page + LX_NRW_TRAMP, lx_nrw_original, LX_NRW_PROLOGUE);
    memcpy(lx_nrw_page + LX_NRW_TRAMP + LX_NRW_PROLOGUE, jmp_abs, 6);
    memcpy(lx_nrw_page + LX_NRW_TRAMP + LX_NRW_PROLOGUE + 6, &resume, 8);
    if (mprotect(lx_nrw_page, GATE_PAGE, PROT_READ | PROT_EXEC)) {
        lx_nlh_stage = "page";
        return 0;
    }
    /* Entry patch: e9 rel32 + 5-byte nop (0f 1f 44 00 00) */
    int32_t r32 = (int32_t)rel;
    lx_nrw_patched[0] = 0xe9;
    memcpy(lx_nrw_patched + 1, &r32, 4);
    static const unsigned char nop5[5] = {0x0f, 0x1f, 0x44, 0x00, 0x00};
    memcpy(lx_nrw_patched + 5, nop5, 5);
    if (!lx_nrw_swap_entry(lx_nrw_original, lx_nrw_patched)) {
        lx_nlh_stage = "entry";
        return 0;
    }
    lx_nrw_installed = 1;
    lx_nrw_restored = 0;
    return 1;
}

static int lx_nrw_owned(void) {
    if (!lx_nrw_installed) {
        return lx_nlh_step_owned();
    }
    unsigned char cur[LX_NRW_PROLOGUE];
    return gate_read_local(LX(LX_PATH_REFRESH_VA), cur, sizeof(cur)) &&
           !memcmp(cur, lx_nrw_patched, sizeof(cur)) && lx_nlh_step_owned();
}

static int lx_nrw_check(void) {
    if (!lx_nrw_installed && !lx_nlh_step_installed) {
        return 1;
    }
    if (!lx_nrw_owned()) {
        lx_nlh_stage = "site_lost";
        InterlockedIncrement64(&lx_nrw_failures);
        return 0;
    }
    return 1;
}

static void lx_nrw_restore(void) {
    InterlockedExchange(&lx_nlh_on, 0);
    lx_nlh_step_restore();
    if (!lx_nrw_installed) {
        return;
    }
    if (lx_nrw_swap_entry(lx_nrw_patched, lx_nrw_original)) {
        lx_nrw_installed = 0;
        lx_nrw_restored = 1;
    } else {
        lx_nlh_stage = "restore";
    }
}

static int lx_nlh_arm(int preview) {
    if (InterlockedCompareExchange(&lx_nlh_on, 0, 0)) {
        return stats.active && lx_nrw_owned();
    }
    if (!stats.active || stats.issued || (boot_mode && boot_phase) || GetCurrentThreadId() != ui_thread) {
        lx_nlh_stage = "state";
        return 0;
    }
    lx_nlh_held = lx_nlh_ticks = lx_nlh_tick_last = lx_nlh_first_tick = lx_nlh_first_owner =
            lx_nlh_last_owner = 0;
    lx_nlh_pairs = 0;
    lx_nlh_text_used = 0;
    memset(lx_nlh_scopes, 0, sizeof(lx_nlh_scopes));
    lx_nrw_failures = 0;
    if (!lx_nrw_install()) {
        return 0;
    }
    const char *env = getenv("X4LS_PREVIEW_HOLD");
    int want_preview = preview && !(env && !strcmp(env, "0"));
    if (!lx_nlh_step_arm(want_preview)) {
        lx_nrw_restore();
        lx_nlh_stage = "preview_step";
        return 0;
    }
    InterlockedExchange(&lx_nlh_on, 1);
    lx_nlh_stage = "armed";
    return 1;
}

static size_t lx_nlh_take_rows(char *out, size_t capacity) {
    size_t n = lx_nlh_text_used <= capacity ? lx_nlh_text_used : 0;
    if (n) {
        memcpy(out, lx_nlh_text, n);
    }
    lx_nlh_text_used = 0;
    return n;
}

static int lx_nlh_status(char *out, size_t capacity) {
    int n = snprintf(
            out, capacity,
            "on=%ld stage=%s installed=%d held=%llu ticks=%llu first=%llu:%016llx last=%llu:%016llx "
            "ui=%llu dispatch=%llu present=%llu render=%llu view=%llu pairs=%u preview_step=%d "
            "blocked=%llu at=%llu",
            (long)InterlockedCompareExchange(&lx_nlh_on, 0, 0), lx_nlh_stage, lx_nrw_installed,
            (unsigned long long)lx_nlh_held, (unsigned long long)lx_nlh_ticks,
            (unsigned long long)lx_nlh_first_tick, (unsigned long long)lx_nlh_first_owner,
            (unsigned long long)lx_nlh_tick_last, (unsigned long long)lx_nlh_last_owner,
            (unsigned long long)lx_nlh_scopes[0], (unsigned long long)lx_nlh_scopes[1],
            (unsigned long long)lx_nlh_scopes[2], (unsigned long long)lx_nlh_scopes[3],
            (unsigned long long)lx_nlh_scopes[4], lx_nlh_pairs, lx_nlh_step_installed,
            (unsigned long long)lx_nlh_steps_held, (unsigned long long)lx_nlh_step_tick);
    return n > 0 && (size_t)n < capacity ? n : 0;
}

static int lua_nav_local_hold(lua_State *L) {
    double arg = p_lua_tonumber(L, 1);
    int preview = (!isfinite(arg) || arg != 0.0) ? 1 : 0;
    p_lua_pushnumber(L, accept_ui() && lx_nlh_arm(preview) ? 1 : 0);
    return 1;
}

static int lua_nav_local_hold_status(lua_State *L) {
    char out[512];
    int n = accept_ui() ? lx_nlh_status(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

static int lua_nav_local_hold_rows(lua_State *L) {
    static char out[sizeof(lx_nlh_text)];
    size_t n = accept_ui() ? lx_nlh_take_rows(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
