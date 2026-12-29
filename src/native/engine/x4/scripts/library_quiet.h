/* Library quiet: blueprints and research given without the news of it, for a player who joins.
 * X4 tells its scripts of every blueprint and research a player gets. A joiner is given what the others got
 * long ago: its scripts alone would hear of it and act, and its world would leave theirs. X4's own load adds
 * silently (the last argument of both adds); LearnBlueprint and AddResearch always pass 0. Their two calls go
 * through this module, which passes 1 while the thread that asked for quiet is the caller.
 * Turn on: with the joined library (native_gate_ui_inventory_core.lua, S.library_give). History:
 * docs/native/history/research_owner.md */

/* Entry points (gate.library_quiet, x4/lua/library_quiet_lua.h).
 *   libq_open()                 quiet from here on, on this thread; the first call puts the two places in
 *   libq_close()                X4's own answer again
 *   libq_restore()              the stop: X4's bytes back
 *   libq_status(out, size) */

enum {
    LIBQ_BLUEPRINT,
    LIBQ_RESEARCH,
    LIBQ_SITES
};
#define LIBQ_STUB 32u

typedef void (*libq_blueprint_fn)(void *player, void *item, char known, char silent);
typedef void (*libq_research_fn)(void *player, void *item, char silent);
typedef struct {
    x4_patch_site site[LIBQ_SITES];
    unsigned char *page;
    const char *why;
    volatile LONG thread; /* the thread that asked for quiet, 0 none */
    volatile LONG64 given[LIBQ_SITES]; /* added without the news */
} libq_state;
static libq_state *libq_self(void) {
    static libq_state state = {.why = "-"};
    return &state;
}

/* ---- Called by X4 in place of its two adds ---- */

static char libq_silent(unsigned what, char silent) {
    libq_state *q = libq_self();
    if (q->thread != (LONG)GetCurrentThreadId()) {
        return silent;
    }
    InterlockedIncrement64(&q->given[what]);
    return 1;
}
static __attribute__((noinline)) void libq_blueprint(void *player, void *item, char known, char silent) {
    const libq_blueprint_fn x4 = (libq_blueprint_fn)(void *)X4P(X4_RVA_PLAYER_ADD_BLUEPRINT);
    x4(player, item, known, libq_silent(LIBQ_BLUEPRINT, silent));
}
static __attribute__((noinline)) void libq_research(void *player, void *item, char silent) {
    const libq_research_fn x4 = (libq_research_fn)(void *)X4P(X4_RVA_PLAYER_ADD_RESEARCH_BLUEPRINTS);
    x4(player, item, libq_silent(LIBQ_RESEARCH, silent));
}

/* ---- In and out ---- */

static int libq_installed(void) {
    const libq_state *q = libq_self();
    return x4_patch_owned(&q->site[LIBQ_BLUEPRINT]) + x4_patch_owned(&q->site[LIBQ_RESEARCH]);
}
static int libq_known(void) {
    static const x4_function *const needs[] = {
            &x4_fn_player_learn_blueprint, &x4_fn_player_add_research, &x4_fn_player_add_blueprint,
            &x4_fn_player_add_research_blueprints};
    static unsigned char copy[0xc00];
    return x4_require(needs, sizeof(needs) / sizeof(needs[0]), copy, sizeof(copy));
}
static int libq_stubs(unsigned char *page) {
    DWORD old, ignored;
    if (!VirtualProtect(page, PVIEW_PAGE, PAGE_READWRITE, &old)) {
        return 0;
    }
    pview_abs_jump(page, (const unsigned char *)(uintptr_t)libq_blueprint);
    pview_abs_jump(page + LIBQ_STUB, (const unsigned char *)(uintptr_t)libq_research);
    if (!VirtualProtect(page, PVIEW_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), page, PVIEW_PAGE);
    return 1;
}
/* The stop, or an arming that failed half way: X4's bytes back. 1: both. */
static int libq_restore(void) {
    int back = 1;
    libq_self()->thread = 0;
    for (unsigned i = 0; i < LIBQ_SITES; i++) {
        x4_patch_site *site = &libq_self()->site[i];
        back &= !site->installed || x4_patch_restore(site);
    }
    return back;
}
static int libq_arm(void) {
    static const char owner[] = "library_quiet";
    libq_state *q = libq_self();
    if (libq_installed() == LIBQ_SITES) {
        return 1;
    }
    q->why = !pnat_base ? "no_image" : !libq_known() ? "pins" : "-";
    if (q->why[0] != '-') {
        return 0;
    }
    if (!q->page && !(q->page = pslot_alloc_page())) {
        q->why = "page";
        return 0;
    }
    if (!libq_stubs(q->page)) {
        q->why = "protect";
        return 0;
    }
    x4_patch_aim_call(&q->site[LIBQ_BLUEPRINT], &x4_site_player_learn_blueprint_add_call, owner, q->page);
    x4_patch_aim_call(&q->site[LIBQ_RESEARCH], &x4_site_player_add_research_add_call, owner,
                      q->page + LIBQ_STUB);
    for (unsigned i = 0; i < LIBQ_SITES; i++) {
        x4_patch_site *site = &q->site[i];
        if (!site->aimed || !x4_patch_reaches(site, q->page) || !x4_patch_install(site)) {
            q->why = "site";
            (void)libq_restore();
            return 0;
        }
    }
    return 1;
}
/* 1: this thread's adds are silent until libq_close. */
static int libq_open(void) {
    const int in = libq_arm();
    libq_self()->thread = in ? (LONG)GetCurrentThreadId() : 0;
    return in;
}
static void libq_close(void) {
    libq_self()->thread = 0;
}
/* sites: ours of both; blueprints, research: added without the news. */
static int libq_status(char *out, size_t capacity) {
    const libq_state *q = libq_self();
    const int n = snprintf(out, capacity, "sites=%d/%d blueprints=%lld research=%lld why=%s",
                           libq_installed(), (int)LIBQ_SITES, (long long)q->given[LIBQ_BLUEPRINT],
                           (long long)q->given[LIBQ_RESEARCH], q->why);
    return n > 0 && (size_t)n < capacity ? n : 0;
}
