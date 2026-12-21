/* Pilot foot, part: K1: the walk flag, get-up and undock keys, message manager. */

/* ---- K1: the UI's walk flag, the get-up key, the message manager, the undock key ---- */

/* The UI's first-person flag (X4's soft target manager) follows this client's own slot: on while it walks or
 * its SPACE context is on, else off, through X4's own two functions. Pinned; else left to X4. */
static void (*pfoot_fp_ui[2])(
        void); /* [0] off 70ed50, [1] on 70ecf0; NULL: left to X4 (tests set their own) */
static void (*pfoot_getup_request)(void); /* 730f30, or a test's; NULL: left to X4 */
static void (*pfoot_context_withdraw)(void *, int, int); /* 1252850 */
static volatile LONG64 pfoot_k1_getup_asked, pfoot_k1_getup_withdrawn, pfoot_k1_getup_unreadable;
static unsigned char *pfoot_input(void);
static int
vpl_slot_seated(unsigned k); /* players/slots/pilot_slots.h: slot k has a seat (sitting or walking) */
/* 1: the set holds (context, requester); 0: not; -1: unreadable or not the shape this reads. */
static int pfoot_context_held(unsigned context, unsigned requester) {
    unsigned char *input = pfoot_input(), *set = NULL, *root = NULL, *stack[PFOOT_CONTEXT_WALK],
                  *seen[PFOOT_CONTEXT_WALK];
    unsigned top = 0, count = 0;
    uint64_t total = 0;
    if (!input) {
        return -1;
    }
    set = input + PFOOT_CONTEXT_SET;
    if (!read_local(set + 0x28, &total, 8) || total > PFOOT_CONTEXT_WALK) {
        return -1;
    }
    if (!total) {
        return 0;
    }
    if (!read_local(set + 8, &root, 8) || !root) {
        return -1;
    }
    stack[top++] = root;
    while (top) {
        unsigned char *node = stack[--top], *link[3];
        uint32_t value[2];
        int again = 0;
        if (!node || node == set) {
            continue;
        }
        for (unsigned i = 0; i < count; i++) {
            if (seen[i] == node) {
                again = 1;
                break;
            }
        }
        if (again) {
            continue;
        }
        if (count >= PFOOT_CONTEXT_WALK) {
            return -1;
        }
        seen[count++] = node;
        if (!read_local(node, link, sizeof(link)) ||
            !read_local(node + PFOOT_CONTEXT_VALUE, value, sizeof(value))) {
            return -1;
        }
        if (value[0] == context && value[1] == requester) {
            return 1;
        }
        for (unsigned i = 0; i < 3; i++) {
            if (link[i] && link[i] != set && top < PFOOT_CONTEXT_WALK) {
                stack[top++] = link[i];
            }
        }
    }
    return 0;
}
static void (*pfoot_ui_set_player)(void *, void *); /* aea500, or a test's; NULL: left to X4 */
static volatile LONG64 pfoot_k1_manager_fixed, pfoot_k1_manager_faults;
static void pfoot_k1_manager(void) {
    unsigned char *root = NULL, *holder = NULL, *controller = NULL, *manager = NULL, *now = NULL,
                  *universe = NULL, *player = NULL;
    int fault = 0;
    if (!pfoot_ui_set_player || pstk_scope_slot) {
        return;
    }
    if (!read_local(X4B(pnat_base, PFOOT_UI_ROOT), &root, 8) || !root ||
        !read_local(root + PFOOT_UI_HOLDER, &holder, 8) || !holder || !read_local(holder, &controller, 8) ||
        !controller || !read_local(controller + PFOOT_UI_MANAGER, &manager, 8) || !manager ||
        !read_local(manager + PFOOT_UI_MANAGER_PLAYER, &now, 8)) {
        return;
    }
    if (!read_local(X4B(pnat_base, 0x3d198f8u), &universe, 8) || !universe ||
        !read_local(universe + 0x230, &player, 8) || !player || now == player) {
        return;
    }
    __try {
        pfoot_ui_set_player(manager, player);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    if (fault) {
        InterlockedIncrement64(&pfoot_k1_manager_faults);
        pfoot_ui_set_player = NULL;
        return;
    }
    InterlockedIncrement64(&pfoot_k1_manager_fixed);
}
/* Every pass outside any scope: the get-up key's context as this client's own slot's seat wants it. */
static void pfoot_k1_getup(void) {
    const unsigned k = pstk_capture_slot;
    unsigned char *input = pfoot_input();
    if (!pfoot_getup_request || !pfoot_context_withdraw || !input || pstk_scope_slot || k < 1 || k > PILOT_SLOTS) {
        return;
    }
    int want;
    if (k == 1) {
        if (pfoot_state == PFOOT_LEAVING) {
            return;
        }
        want = pfoot_state == PFOOT_SEATED || pfoot_state == PFOOT_DOCKED || pfoot_state == PFOOT_POST;
    } else {
        want = vpl_slot_seated(k) != 0;
    }
    const int held = pfoot_context_held(PFOOT_GETUP_CONTEXT, 6u);
    int fault = 0;
    if (held < 0) {
        InterlockedIncrement64(&pfoot_k1_getup_unreadable);
        return;
    }
    if (want == held) {
        return;
    }
    __try {
        if (want) {
            pfoot_getup_request();
        } else {
            pfoot_context_withdraw(input + 0x10, (int)PFOOT_GETUP_CONTEXT, 6);
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    if (fault) {
        pfoot_getup_request = NULL;
        InterlockedIncrement64(&pfoot_k1_getup_unreadable);
        return;
    }
    InterlockedIncrement64(want ? &pfoot_k1_getup_asked : &pfoot_k1_getup_withdrawn);
}
static void (*pfoot_undock_set)(void *player,
                                unsigned char withdraw); /* 730df0, or a test's; NULL: left to X4 */
static void *
vpl_slot_player(unsigned k); /* players/slots/pilot_slots.h: slot k's player while it has a seat */
static volatile LONG64 pfoot_k1_undock_changed, pfoot_k1_undock_faults, pfoot_k1_undock_stale;
static void pfoot_k1_undock(void) {
    const unsigned k = pstk_capture_slot;
    unsigned char *universe = NULL;
    void *player = NULL;
    int fault = 0;
    if (!pfoot_undock_set || pstk_scope_slot || !pnat_base || k < 1 || k > PILOT_SLOTS) {
        return;
    }
    if (k >= 2) {
        player = vpl_slot_player(k);
    } else if (!read_local(X4B(pnat_base, 0x3d198f8u), &universe, 8) || !universe ||
               !read_local(universe + 0x230, &player, 8)) {
        player = NULL;
    }
    if (!player) {
        return;
    }
    const int before = pfoot_context_held(PFOOT_UNDOCK_CONTEXT, 6u);
    {
        unsigned char known = 1, *input = pfoot_input();
        if (before == 1 && pfoot_context_withdraw && input &&
            read_local(X4B(pnat_base, PFOOT_UNDOCK_FLAG), &known, 1) && !known) {
            __try {
                pfoot_context_withdraw(input + 0x10, (int)PFOOT_UNDOCK_CONTEXT, 6);
                InterlockedIncrement64(&pfoot_k1_undock_stale);
            } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                         : EXCEPTION_CONTINUE_SEARCH) {
                fault = 1;
            }
            if (fault) {
                pfoot_undock_set = NULL;
                InterlockedIncrement64(&pfoot_k1_undock_faults);
                return;
            }
        }
    }
    __try {
        pfoot_undock_set(player, 0);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    if (fault) {
        pfoot_undock_set = NULL;
        InterlockedIncrement64(&pfoot_k1_undock_faults);
        return;
    }
    if (before >= 0 && pfoot_context_held(PFOOT_UNDOCK_CONTEXT, 6u) != before) {
        InterlockedIncrement64(&pfoot_k1_undock_changed);
    }
}
static volatile LONG64 pfoot_k1_ui_fixed, pfoot_k1_ui_faults;
static int pfoot_own_walking(void);
static void pres_plan_canon(void); /* players/slots/pilot_present.h: client 1's game plan */
/* Every pass: the UI's first-person flag as this client's own slot wants it. */
static int pfoot_walk_controls(void) {
    return pfoot_own_walking() && !cvo_own_choices(pstk_capture_slot);
}
static void pfoot_k1_ui(void) {
    unsigned char *root = NULL, *holder = NULL, *controller = NULL, flag = 0;
    if (!pfoot_fp_ui[0] || !pfoot_fp_ui[1]) {
        return;
    }
    if (!read_local(X4B(pnat_base, PFOOT_UI_ROOT), &root, 8) || !root ||
        !read_local(root + PFOOT_UI_HOLDER, &holder, 8) || !holder || !read_local(holder, &controller, 8) ||
        !controller || !read_local(controller + PFOOT_UI_FP_FLAG, &flag, 1)) {
        return;
    }
    /* Client 1 as well: a slot 2..N's edges run X4's two functions on this process's one UI too. */
    const int walks = pstk_capture_slot >= 2 ? pfoot_walk_controls() : pfoot_walking();
    const int want = walks || pstk_local_active == 1;
    int fault = 0;
    if ((flag != 0) == want) {
        return;
    }
    __try {
        pfoot_fp_ui[want]();
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    if (fault) {
        InterlockedIncrement64(&pfoot_k1_ui_faults);
        pfoot_fp_ui[0] = pfoot_fp_ui[1] = NULL;
        return;
    }
    InterlockedIncrement64(&pfoot_k1_ui_fixed);
}
