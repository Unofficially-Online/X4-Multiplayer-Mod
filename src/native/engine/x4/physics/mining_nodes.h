/* Mining nodes at a load: no PC makes any before the first step, then each rock makes them from its dice.
 * In a late join every PC takes them off before the save and makes them anew behind it. Always on in a
 * session. History: docs/native/history/join_world.md */

/* How it works.
 * An asteroid right beside a player who pilots has mining nodes, small objects at random places. X4 makes
 * them in the asteroid's own step at attention 9 and above and takes them off there otherwise; a save has
 * none. So the player who came in had none where the others had fifteen (a test of 27 December), and made its
 * own at other places. While the join is quiet (mt_quiet: from six steps before the save to two behind it) the
 * asteroid is told that nobody pilots: X4 takes the nodes off itself, and in the first step behind the quiet
 * all PCs make them, from the same numbers. A joiner's asteroids are told so from its load on: X4's loading
 * frames made them there (80 before the admission in one test game).
 * A load of all PCs together (a start, a Resync, a safe join) is no better: with player 1 in the seat beside
 * a field X4 made the nodes in its loading frames, from the thread's dice, and two PCs came to step 1 with
 * seven and six nodes on one rock (a test of 28 December). So nobody pilots there until the first step.
 * How much of the rock each node holds, and so whether seven or eight hold it all, X4 draws from the thread's
 * dice, one rock behind the other: another order of the rocks at a joiner, or one draw more before them, and
 * the numbers part (101 and 100 nodes in one step of a test game). So each rock draws from its own. */

/* Entry points.
 *   mnode_load()                gate.load_requested: the load of a session comes next; the call is ours
 *   mnode_arm()                 a joiner's load comes next (session/join/join_load/hold.h): the call is ours
 *   mnode_hold(tick)            the quiet is set for the join of `tick`: the call is ours from here on
 *   mnode_restore()             the stop: X4's bytes back
 *   mnode_pilots(player)        called by X4 through the page's stub, in place of its own question
 *   mnode_make(asteroid)        the same, in place of X4's making of one rock's nodes
 *   mnode_step(tick, &order)    how many rocks got nodes in this step and in which order (look.h)
 *   Crash note NODES, once a load: the first step with new nodes, its rocks, their order; held: the questions
 *   answered no before it. */

#define MNODE_DOMAIN 0x4d4e4f4445533031ULL /* ASCII "MNODES01" */
#define MNODE_MAKE_AT 0x20u                /* the second stub's place in the page */
typedef char (*mnode_pilots_fn)(void *player);
typedef void (*mnode_make_fn)(void *asteroid);
typedef struct {
    x4_patch_site site, make;
    unsigned char *page;
    const char *why;
    volatile LONG64 held; /* asteroids told so while somebody piloted */
    uint64_t tick, order; /* the step that last made nodes; its rocks' names, one behind the other */
    uint32_t made, unnamed;
    volatile LONG told; /* 0: the NODES row of this load is still to come */
} mnode_state;
static mnode_state *mnode_self(void) {
    static mnode_state state = {.why = "-"};
    return &state;
}

static void crash_note_write(const char *text, int length); /* diagnostics/crash_note.h */
/* Behind the first step that made nodes: which, how many rocks, in which order. */
static void mnode_tell(mnode_state *n) {
    char row[160];
    if (!n->made || n->tick >= stats.issued || InterlockedCompareExchange(&n->told, 1, 0)) {
        return;
    }
    const int length = snprintf(row, sizeof(row),
                                "[X4LAN] NATIVE_GATE NODES tick=%llu rocks=%u order=%016llx held=%lld "
                                "unnamed=%u\r\n",
                                (unsigned long long)n->tick, n->made, (unsigned long long)n->order,
                                (long long)n->held, n->unnamed);
    if (length > 0 && (size_t)length < sizeof(row)) {
        crash_note_write(row, length);
    }
}
/* Any thread that steps an asteroid. */
static __attribute__((noinline)) char mnode_pilots(void *player) {
    const char yes = ((mnode_pilots_fn)(void *)X4P(X4_RVA_PLAYER_PILOTS_ITS_SHIP))(player);
    const int loading = InterlockedCompareExchange(&region_rest()->on, 0, 0) != 0 || /* until the admission */
                        (stats.active && !stats.issued); /* a common load: until the first step */
    mnode_tell(mnode_self());
    if (!yes || (!loading && (!stats.active || !mt_quiet(stats.issued)))) {
        return yes;
    }
    InterlockedIncrement64(&mnode_self()->held);
    return 0;
}

/* The step that moves the asteroids: one thread. */
static void mnode_note(uint64_t key) {
    mnode_state *n = mnode_self();
    if (n->tick != stats.issued) {
        n->tick = stats.issued;
        n->order = n->made = 0;
    }
    n->order = lockstep_mix(n->order ^ key);
    ++n->made;
}
static __attribute__((noinline)) void mnode_make(void *asteroid) {
    const mnode_make_fn original = (mnode_make_fn)(void *)X4P(X4_RVA_ASTEROID_MAKE_NODES);
    uint64_t *const word = stats.active ? brk_word_at() : NULL;
    uint64_t runtime = 0;
    unsigned klass;
    if (!word || !read_local((unsigned char *)asteroid + 8, &runtime, 8)) {
        original(asteroid);
        return;
    }
    const uint64_t key = world_identity_key(runtime, &klass), saved = *word;
    mnode_self()->unnamed += !key;
    mnode_note(key ? key : runtime);
    __try {
        *word = lockstep_seed(MNODE_DOMAIN, stats.issued, key ? key : runtime, 0, 0, 0);
        original(asteroid);
    } __finally {
        *word = saved;
    }
}
static __attribute__((unused)) uint32_t mnode_step(uint64_t tick, uint64_t *order) {
    const mnode_state *n = mnode_self();
    *order = n->tick == tick ? n->order : 0;
    return n->tick == tick ? n->made : 0;
}

/* ---- In and out ---- */

static int mnode_restore(void) {
    mnode_state *n = mnode_self();
    const int made = !n->make.installed || x4_patch_restore(&n->make);
    return (!n->site.installed || x4_patch_restore(&n->site)) && made;
}
static int mnode_stub(unsigned char *page) {
    DWORD old, ignored;
    if (!VirtualProtect(page, PVIEW_PAGE, PAGE_READWRITE, &old)) {
        return 0;
    }
    pview_abs_jump(page, (const unsigned char *)(uintptr_t)mnode_pilots);
    pview_abs_jump(page + MNODE_MAKE_AT, (const unsigned char *)(uintptr_t)mnode_make);
    if (!VirtualProtect(page, PVIEW_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), page, PVIEW_PAGE);
    return 1;
}
/* 1: the asteroid's question goes to mnode_pilots. Between two steps, on the thread that runs them. */
static int mnode_arm(void) {
    static const x4_function *const needs[] = {&x4_fn_asteroid_move};
    static unsigned char copy[0x400];
    mnode_state *n = mnode_self();
    if (x4_patch_owned(&n->site) && x4_patch_owned(&n->make)) {
        return 1;
    }
    n->why = !image ? "no_image" : !x4_require(needs, 1, copy, sizeof(copy)) ? "pins" : "-";
    if (n->why[0] != '-') {
        return 0;
    }
    if (!n->page && !(n->page = pslot_alloc_page())) {
        n->why = "page";
        return 0;
    }
    if (!mnode_stub(n->page)) {
        n->why = "protect";
        return 0;
    }
    x4_patch_aim_call(&n->site, &x4_site_asteroid_move_pilots_call, "mining_nodes", n->page);
    x4_patch_aim_call(&n->make, &x4_site_asteroid_move_make_nodes_call, "mining_nodes_dice",
                      n->page + MNODE_MAKE_AT);
    if (!n->site.aimed || !n->make.aimed || !x4_patch_reaches(&n->site, n->page) ||
        !x4_patch_reaches(&n->make, n->page + MNODE_MAKE_AT) || !x4_patch_install(&n->site) ||
        !x4_patch_install(&n->make)) {
        n->why = "site";
        (void)mnode_restore();
        return 0;
    }
    return 1;
}
/* A session's load comes next (gate.load_requested, UI thread): the NODES row counts from here. */
static int mnode_load(void) {
    mnode_state *n = mnode_self();
    const int in = mnode_arm();
    char row[96];
    InterlockedExchange64(&n->held, 0);
    n->tick = n->order = n->made = n->unnamed = 0;
    InterlockedExchange(&n->told, 0);
    const int length =
            snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE LOAD_NODES in=%d why=%s\r\n", in, n->why);
    if (length > 0 && (size_t)length < sizeof(row)) {
        crash_note_write(row, length);
    }
    return in;
}
static int mnode_hold(uint64_t tick) {
    char row[128];
    const int in = mnode_arm();
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_NODES tick=%llu in=%d held=%lld why=%s unnamed=%u\r\n",
                           (unsigned long long)tick, in, (long long)mnode_self()->held, mnode_self()->why,
                           mnode_self()->unnamed);
    if (n > 0 && (size_t)n < sizeof(row)) {
        crash_note_write(row, n);
    }
    return in;
}
