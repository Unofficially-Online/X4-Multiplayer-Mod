/* Mine pilot: a mine's pilot test answers yes for a ship a player slot 2..N sits at the controls of, as for
 * X4's own player's ship (the owner's live report on 0.27.2: mines never went off for player 2+).
 * Turn on: with the pilot slots' hooks (its call site goes in and out with them, both builds).
 * Entries: pmine_install / pmine_uninstall / pmine_status (prototypes: pilot_slots/hooks_state.h);
 * pmine_has_pilot called by X4. Tests: players/slots/tests/test_pilot_slots.h (test_pilot_slots_mine). */

/* X4's mine takes a sensor's candidate as its target only if the ship has a pilot (mine.sensor_target's
 * call of ship.has_pilot). X4's own player always sits in its ship's pilot post; ship k's holds P_k only in
 * scope k, so no tracker mine went for a player 2+ ship. That one call also answers yes for a ship whose
 * slot 2..N is seated with its controller (at the controls), unless the mine is friend-or-foe: its relation
 * test judges a pilotless ship by other rules than X4's player (measured: a player 2's own friend-or-foe
 * mine went off on its ship), so those keep X4's answer. The page's stub hands the mine (rdi at the call)
 * over as the second argument. The seats follow the input stream: the same answer on every PC. Status: the
 * slots' row ' mine=installed:asked:seated mine_why=..'. */
typedef char (*pmine_fn)(x4_ship ship);
typedef uintptr_t (*pmine_defaults_fn)(uintptr_t source);
typedef struct {
    x4_patch_site site; /* the call, through the page's jump */
    unsigned char *page;
    const char *why;
    volatile LONG64 asked, seated; /* interlocked: any simulation thread */
    pmine_fn test; /* tests: in place of X4's pilot test */
    int slot_test; /* tests: slot 2 sits in test_ship, at its controls while test_controller is set */
    int fof_test; /* tests: 1 the mine is not friend-or-foe, 2 it is (0: X4's defaults) */
    unsigned char *test_ship, *test_controller;
} pmine_state;
static pmine_state *pmine(void) {
    static pmine_state state = {.why = "-"};
    return &state;
}
static int pmine_at_controls(const pmine_state *m, x4_ship ship) {
    if (!x4_ship_is_handle(ship)) {
        return 0;
    }
    if (m->slot_test) {
        return m->test_ship == x4_ship_pointer(ship) && m->test_controller;
    }
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (vpl_slot_ship(k) == x4_ship_pointer(ship) && vpl_slot_controller(k)) {
            return 1;
        }
    }
    return 0;
}
/* Whether the mine asks friend or foe (its defaults' flag, as its target check reads it next); 1 when
 * unreadable, so such a mine keeps X4's answer. */
static int pmine_friend_or_foe(const pmine_state *m, x4_mine mine) {
    uintptr_t source = 0;
    unsigned char flag = 1;
    if (m->fof_test) {
        return m->fof_test == 2;
    }
    if (!x4_mine_is_handle(mine) || !x4_mine_read_defaults_source_at(x4_mine_pointer(mine), &source, 8) ||
        !source) {
        return 1;
    }
    const uintptr_t block = ((pmine_defaults_fn)(uintptr_t)X4B(pnat_base, X4_RVA_MINE_DEFAULTS))(source);
    return !block || !x4_mine_defaults_read_friend_or_foe_at(block, &flag, 1) || flag;
}
/* Called by X4 in place of the pilot test at the mine's call (any simulation thread); the mine: the stub. */
static __attribute__((noinline)) char pmine_has_pilot(x4_ship ship, x4_mine mine) {
    pmine_state *m = pmine();
    const pmine_fn x4 = m->test ? m->test : (pmine_fn)(uintptr_t)X4B(pnat_base, X4_RVA_SHIP_HAS_PILOT);
    const char answer = x4(ship);
    InterlockedIncrement64(&m->asked);
    if (answer || !pmine_at_controls(m, ship) || pmine_friend_or_foe(m, mine)) {
        return answer;
    }
    InterlockedIncrement64(&m->seated);
    return 1;
}
/* With the slots' hooks: the call re-pointed through a page of its own; why says what refused it. */
static void pmine_install(void) {
    pmine_state *m = pmine();
    DWORD old, ignored;
    if (m->site.installed) {
        return;
    }
    if (!m->page && !(m->page = pslot_alloc_page())) {
        m->why = "page";
        return;
    }
    x4_patch_aim_call(&m->site, &x4_site_mine_sensor_target_pilot_call, "pilot_slots", m->page);
    if (!m->site.aimed || !x4_patch_reaches(&m->site, m->page) || x4_patch_state(&m->site) != X4_PATCH_X4) {
        m->why = "bytes";
        return;
    }
    if (!VirtualProtect(m->page, PVIEW_PAGE, PAGE_READWRITE, &old)) {
        m->why = "protect";
        return;
    }
    m->page[0] = 72; /* mov rdx, rdi: the mine, X4's rdi at the call, as the second argument */
    m->page[1] = 137;
    m->page[2] = 250;
    pview_abs_jump(m->page + 3, (const unsigned char *)(uintptr_t)pmine_has_pilot);
    if (!VirtualProtect(m->page, PVIEW_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        m->why = "protect";
        return;
    }
    FlushInstructionCache(GetCurrentProcess(), m->page, PVIEW_PAGE);
    m->why = x4_patch_install(&m->site) ? "-" : "write";
}
static int pmine_uninstall(void) {
    pmine_state *m = pmine();
    if (!m->site.installed) {
        return 1;
    }
    if (!x4_patch_restore(&m->site)) {
        m->why = "restore";
        return 0;
    }
    return 1;
}
/* The slots' row at n (n > 0): the new length; n when it does not fit. */
static int pmine_status(char *out, size_t capacity, int n) {
    const pmine_state *m = pmine();
    if (n <= 0 || (size_t)n >= capacity) {
        return n;
    }
    const int more = snprintf(out + n, capacity - (size_t)n, " mine=%d:%lld:%lld mine_why=%s",
                              m->site.installed, (long long)m->asked, (long long)m->seated, m->why);
    return more < 0 || (size_t)(n + more) >= capacity ? n : n + more;
}
