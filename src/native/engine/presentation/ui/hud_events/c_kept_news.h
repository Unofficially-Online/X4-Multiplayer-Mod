/* HUD events, kept in C in both builds: another player's new objective is not announced on this screen.
 * X4 tells its HUD 'the mission info has changed' when its active mission's objective changes. Each player's
 * mission stands in that place while their scripts run, on every client, and the event names no mission:
 * every HUD then blinked its own, unchanged objective as new. Where X4 hands the event to the HUD's
 * listener it is held back when another player's scripts raised it and this client's own mission is as it
 * was at the last one. Only the HUD's scripts listen to these two events.
 * Turn on: native_gate_missions_per_player (on by default). Limits: this screen only; no Linux twin.
 * History: docs/native/history/hud_events.md */

/* Entry points.
 *   hudev_news_install()          where missions per player are armed (players/missions/mission_owners.h)
 *   hudev_news_restore()          mpp_restore_hook: at the session's end
 *   hudev_news_status(out, cap)   the MPP row: amw_status' part, then " news=on/passed/held/changed/why" */

#define HUDEV_NEWS_INFO 0x974e30u /* U::MissionInfoUpdateEvent: its Dispatch to a listener */
#define HUDEV_NEWS_INFO_SHA "05a752c19b0fe81fc7b44c8654e4183786b28eeb108d1be4270eea9beb03568d"
#define HUDEV_NEWS_BAR 0x974e70u /* U::MissionObjectiveBarUpdateEvent: the same */
#define HUDEV_NEWS_BAR_SHA "ea50b3c2a74a4d84602322d681a6779cf24b5db8bf5cc3b734cb34f7beaa1f2e"
#define HUDEV_NEWS_SIZE 0x13u
#define HUDEV_NEWS_ENTRY 0x2c0u /* a mission entry's bytes before its targets: objective, steps, progress */

static struct {
    int on, known; /* known: `shown` holds this client's mission at the last announcement */
    const char *why;
    unsigned char *page;
    unsigned char original[2][5], ours[2][5];
    uint64_t shown;
    volatile LONG64 passed, held, changed;
    unsigned char *manager_test; /* tests: in place of X4's mission manager */
} hudev_news = {.why = "off"};

/* ---- Whose news ---- */

/* The player whose scripts run now; 0 this client's own HUD, menus or plotted course. Outside every script X4
 * refreshes the mission that stands in the manager: player 1's on a client of slot 2..N. */
static unsigned hudev_news_owner(void) {
    if (pres_open) {
        return 0;
    }
    if (pstk_scope_slot >= 2 && pstk_scope_slot <= PILOT_SLOTS) {
        return pstk_scope_slot;
    }
    return mpp_a1_open && mpp_a1_guidance ? 0u : 1u;
}
/* This client's own mission as its entry stands now: the mission's ID and the entry's bytes, 0 none. */
static uint64_t hudev_news_own(unsigned local, int in_own_frame) {
    unsigned char *m = hudev_news.manager_test, *at = NULL, *end = NULL, entry[HUDEV_NEWS_ENTRY];
    uint64_t id = 0, each = 0;
    if (!m && !(m = uimis_manager(UIMIS_MISSION_MANAGER))) {
        return 0;
    }
    /* In the player's own frame the manager holds their mission; the slot's value follows behind it. */
    if (in_own_frame ? !sample_read(m + MPP_MGR_ACTIVE, &id, 8) : !mpp_active_of(local, &id)) {
        return 0;
    }
    if (!id || !sample_read(m + UIMIS_MISSIONS, &at, 8) || !sample_read(m + UIMIS_MISSIONS + 8, &end, 8)) {
        return 0;
    }
    for (; at && at < end; at += UIMIS_MISSION_SIZE) {
        if (!sample_read(at, &each, 8)) {
            return 0;
        }
        if (each == id) {
            uint64_t h = lockstep_mix(id);
            if (!sample_read(at, entry, sizeof(entry))) {
                return 0;
            }
            for (unsigned i = 0; i < sizeof(entry); i += 8) {
                memcpy(&each, entry + i, 8);
                h = lockstep_mix(h ^ each);
            }
            return h | 1u;
        }
    }
    return 0;
}
/* Called from the page, in place of the two events' Dispatch: 1 the HUD's listener gets the event. */
__attribute__((noinline)) static int hudev_news_pass(void) {
    if (!mpp_armed || !pslot_frame_thread()) {
        return 1;
    }
    const unsigned local = mpp_local_slot(), owner = hudev_news_owner();
    const int own = !owner || owner == local;
    const int framed = own && owner && (pstk_scope_slot == local || (local == 1 && mpp_a1_open));
    const uint64_t now = hudev_news_own(local, framed);
    if (!own && (!hudev_news.known || now == hudev_news.shown)) {
        hudev_news.shown = now; /* the first of a session: the own mission as it stands is the known one */
        hudev_news.known = 1;
        InterlockedIncrement64(&hudev_news.held);
        return 0;
    }
    /* Another player's news while the own mission has changed unannounced: it passes, so nothing is lost. */
    InterlockedIncrement64(own ? &hudev_news.passed : &hudev_news.changed);
    hudev_news.shown = now;
    hudev_news.known = 1;
    return 1;
}

/* ---- The page and the two jumps ---- */

static unsigned hudev_news_rva(unsigned i) {
    return i ? HUDEV_NEWS_BAR : HUDEV_NEWS_INFO;
}
/* One stub: asks hudev_news_pass, then X4's own 19 bytes (a jump to the listener, so the caller's stack
 * arguments reach it) or the return. */
static unsigned hudev_news_stub(unsigned char *p, const unsigned char *x4) {
    static const unsigned char before[] = {
            0x51, 0x52, 0x41, 0x50, 0x41, 0x51, /* push rcx, rdx, r8, r9 */
            0x48, 0x83, 0xec, 0x38, /* sub rsp, 0x38 */
            0x0f, 0x11, 0x5c, 0x24, 0x20, /* movups [rsp+0x20], xmm3 */
            0x48, 0xb8}; /* mov rax, ... */
    static const unsigned char after[] = {
            0xff, 0xd0, /* call rax */
            0x0f, 0x10, 0x5c, 0x24, 0x20, /* movups xmm3, [rsp+0x20] */
            0x48, 0x83, 0xc4, 0x38, /* add rsp, 0x38 */
            0x41, 0x59, 0x41, 0x58, 0x5a, 0x59, /* pop r9, r8, rdx, rcx */
            0x85, 0xc0, 0x75, 0x01, 0xc3}; /* test eax, eax; jnz over the ret */
    const void *ask = (const void *)hudev_news_pass;
    unsigned n = sizeof(before);
    memcpy(p, before, sizeof(before));
    memcpy(p + n, &ask, 8);
    n += 8;
    memcpy(p + n, after, sizeof(after));
    n += sizeof(after);
    memcpy(p + n, x4, HUDEV_NEWS_SIZE);
    return n + HUDEV_NEWS_SIZE;
}
/* A page within a 32-bit jump's reach of both functions. */
static unsigned char *hudev_news_page(void) {
    const uintptr_t at = (uintptr_t)(X4P(HUDEV_NEWS_INFO)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            void *const want = (void *)(sign < 0 ? at - distance : at + distance);
            unsigned char *p = VirtualAlloc(want, 0x1000, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            const intptr_t d = p ? (intptr_t)p - (intptr_t)at : 0;
            if (p && d > INT32_MIN / 2 && d < INT32_MAX / 2) {
                return p;
            }
            if (p) {
                VirtualFree(p, 0, MEM_RELEASE);
            }
        }
    }
    return NULL;
}
static int hudev_news_refuse(const char *why) {
    hudev_news.why = why;
    return 0;
}
static int hudev_news_install(void) {
    DWORD old;
    if (hudev_news.on) {
        return 1;
    }
    if (!image || !hash_ok(X4P(HUDEV_NEWS_INFO), HUDEV_NEWS_SIZE, HUDEV_NEWS_INFO_SHA) ||
        !hash_ok(X4P(HUDEV_NEWS_BAR), HUDEV_NEWS_SIZE, HUDEV_NEWS_BAR_SHA)) {
        return hudev_news_refuse("pins");
    }
    if (!hudev_news.page && !(hudev_news.page = hudev_news_page())) {
        return hudev_news_refuse("page");
    }
    if (!VirtualProtect(hudev_news.page, 0x1000, PAGE_READWRITE, &old)) {
        return hudev_news_refuse("page");
    }
    memset(hudev_news.page, 0xcc, 0x1000);
    for (unsigned i = 0; i < 2; i++) {
        unsigned char *const stub = hudev_news.page + 0x80 * i, *const site = X4P(hudev_news_rva(i));
        const int32_t rel = (int32_t)((intptr_t)stub - (intptr_t)(site + 5));
        (void)hudev_news_stub(stub, site);
        memcpy(hudev_news.original[i], site, 5);
        hudev_news.ours[i][0] = 0xe9;
        memcpy(hudev_news.ours[i] + 1, &rel, 4);
    }
    if (!VirtualProtect(hudev_news.page, 0x1000, PAGE_EXECUTE_READ, &old)) {
        return hudev_news_refuse("page");
    }
    FlushInstructionCache(GetCurrentProcess(), hudev_news.page, 0x1000);
    hudev_news.known = 0;
    hudev_news.passed = hudev_news.held = hudev_news.changed = 0;
    if (!view_cas_bytes(HUDEV_NEWS_INFO, hudev_news.original[0], hudev_news.ours[0], 5)) {
        return hudev_news_refuse("site");
    }
    if (!view_cas_bytes(HUDEV_NEWS_BAR, hudev_news.original[1], hudev_news.ours[1], 5)) {
        (void)view_cas_bytes(HUDEV_NEWS_INFO, hudev_news.ours[0], hudev_news.original[0], 5);
        return hudev_news_refuse("site");
    }
    hudev_news.on = 1;
    hudev_news.why = "-";
    return 1;
}
static void hudev_news_restore(void) {
    if (!hudev_news.on) {
        return;
    }
    int back = 1;
    for (unsigned i = 0; i < 2; i++) {
        back &= view_cas_bytes(hudev_news_rva(i), hudev_news.ours[i], hudev_news.original[i], 5);
    }
    hudev_news.on = !back;
    hudev_news.why = back ? "off" : "restore";
}

/* ---- Status ---- */

static int hudev_news_status(char *out, size_t cap) {
    const int before = amw_status(out, cap);
    if (before < 0 || (size_t)before >= cap) {
        return before;
    }
    status_row row = status_continue(out + before, cap - (size_t)before);
    status_key(&row, "news");
    status_append_int(&row, hudev_news.on);
    status_append_text(&row, "/");
    status_append_i64(&row, hudev_news.passed);
    status_append_text(&row, "/");
    status_append_i64(&row, hudev_news.held);
    status_append_text(&row, "/");
    status_append_i64(&row, hudev_news.changed);
    status_append_text(&row, "/");
    status_append_text(&row, hudev_news.why);
    return before + status_length(&row);
}
