/* Pilot present, part: the sites, the start, the stop, the pass, arming and the restore (frame thread unless
 * named). */

/* ---- A failure, the UI entry, the re-pointed calls ---- */

static int pres_fail(const char *why) {
    pres_stage = "failed";
    if (!strcmp(pres_why, "-")) {
        pres_why = why;
    }
    pres_failed = 1;
    return 0;
}
static int pres_entry_swap(void *expected, void *value) {
    return pnat_swap8(X4B(pnat_base, PRES_UI_ENTRY), expected, value, 1);
}
/* A call in UniverseFrameUpdate re-pointed through the slots' near page. */
static int pres_site_install(unsigned site, unsigned target, unsigned stub_offset, void *wrapper,
                             unsigned char patched[5]) {
    int32_t rel = (int32_t)((intptr_t)(X4B(pnat_base, target)) - (intptr_t)(X4B(pnat_base, site) + 5));
    unsigned char original[5] = {0xe8, 0, 0, 0, 0};
    memcpy(original + 1, &rel, 4);
    if (memcmp(X4B(pnat_base, site), original, 5) || !pslot_page) {
        return 0;
    }
    DWORD old, ignored;
    unsigned char *stub = pslot_page + stub_offset;
    if (!VirtualProtect(pslot_page, PVIEW_PAGE, PAGE_READWRITE, &old)) {
        return 0;
    }
    pview_abs_jump(stub, wrapper);
    if (!VirtualProtect(pslot_page, PVIEW_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), pslot_page, PVIEW_PAGE);
    rel = (int32_t)((intptr_t)stub - (intptr_t)(X4B(pnat_base, site) + 5));
    patched[0] = 0xe8;
    memcpy(patched + 1, &rel, 4);
    return pview_cas(site, original, patched, 5);
}
static int pres_site_uninstall(unsigned site, unsigned target, const unsigned char patched[5]) {
    int32_t rel = (int32_t)((intptr_t)(X4B(pnat_base, target)) - (intptr_t)(X4B(pnat_base, site) + 5));
    unsigned char original[5] = {0xe8, 0, 0, 0, 0};
    memcpy(original + 1, &rel, 4);
    return pview_cas(site, patched, original, 5);
}
static int pres_refill_install(void) {
    if (!pres_site_install(PRES_REFILL_CALL, PRES_REFILL, PRES_STUB_OFFSET, (void *)pres_refill_call,
                           pres_site_patched)) {
        return 0;
    }
    pres_refill_installed = 1;
    return 1;
}
static void pres_refill_uninstall(void) {
    if (pres_refill_installed && pres_site_uninstall(PRES_REFILL_CALL, PRES_REFILL, pres_site_patched)) {
        pres_refill_installed = 0;
    }
}
static int pres_pick_install(void) {
    if (!pres_site_install(PRES_PICK_CALL, PRES_PICK, PRES_PICK_STUB, (void *)pres_pick_call,
                           pres_pick_patched)) {
        return 0;
    }
    pres_pick_installed = 1;
    return 1;
}
static void pres_pick_uninstall(void) {
    if (pres_pick_installed && pres_site_uninstall(PRES_PICK_CALL, PRES_PICK, pres_pick_patched)) {
        pres_pick_installed = 0;
    }
}

/* ---- Slot 1's ship and room against slot k's ---- */

/* What a player's presence set on a ship and its room: the words of slot 1's and slot k's where one is
 * zero or both are small and differ (pointers and floats that merely differ say nothing). */
static int pres_diff_words(char *out, size_t capacity, int n, const char *name, const unsigned char *a,
                           const unsigned char *b, unsigned size) {
    static unsigned char left[PRES_DIFF_SHIP], right[PRES_DIFF_SHIP];
    if (size > PRES_DIFF_SHIP || !read_local(a, left, size) || !read_local(b, right, size)) {
        return n;
    }
    for (unsigned at = 0; at + 8 <= size && n > 0 && (size_t)n + 40 < capacity; at += 8) {
        uint64_t x, y;
        memcpy(&x, left + at, 8);
        memcpy(&y, right + at, 8);
        if (x == y || !((!x) != (!y) || (x < 0x10000 && y < 0x10000))) {
            continue;
        }
        int more = snprintf(out + n, capacity - (size_t)n, " %s+%x:%llx/%llx", name, at,
                            (unsigned long long)x, (unsigned long long)y);
        if (more < 0) {
            break;
        }
        n += more;
    }
    return n;
}
static void pres_diff_build(const pslot_slot *s) {
    unsigned char *ship1 = pilot_slots[0].object, *room1 = NULL;
    int n = snprintf(pres_diff_text, sizeof(pres_diff_text), "slot=%u", pres_slot);
    if (!ship1 || !read_local(ship1 + PSLOT_ROOM, &room1, 8)) {
        return;
    }
    n = pres_diff_words(pres_diff_text, sizeof(pres_diff_text), n, "ship", ship1, s->ship, PRES_DIFF_SHIP);
    if (room1 && !s->roomless) {
        pres_diff_words(pres_diff_text, sizeof(pres_diff_text), n, "room", room1, s->room, PRES_DIFF_ROOM);
    }
    pres_diff_ready = 1;
}

/* ---- Start and stop ---- */

/* The UI entry and the re-pointed calls back (compare-and-swap, from any thread once no scope is open). */
static void pres_unhook(void) {
    pres_refill_uninstall();
    pres_pick_uninstall();
    pres_sound_uninstall();
    pres_source_uninstall();
    pres_play_uninstall();
    ptran_uninstall();
    pres_cockpit_uninstall();
    psctx_installed = 0;
    psctx_ship_id = 0; /* pres_stop ended the own ship's set on the frame thread first */
    if (pres_ui_installed && pres_entry_swap((void *)pres_ui_move, (void *)pres_fn.ui_move)) {
        pres_ui_installed = 0;
    }
    pres_restored = !pres_ui_installed && !pres_refill_installed && !pres_pick_installed &&
                    !pres_sound_installed && !pres_source_installed && !pres_play_installed &&
                    !ptran_installed && !pres_cockpit_installed_mask;
}
static int pres_start(uint64_t tick) {
    pslot_slot *s = &pslots[pres_slot];
    unsigned char *universe = NULL;
    uint64_t want = 0;
    if (!s->seated || !s->player) {
        return pres_fail("slot_not_seated");
    }
    if (!read_local(X4B(pnat_base, VPL_UNIVERSE), &universe, 8) || !universe ||
        !read_local(universe + PRES_CAMERA, &pres_camera, 8) || !pres_camera) {
        return pres_fail("no_camera");
    }
    if (!read_local(s->ship + PRES_ID, &want, 8) || !want) {
        return pres_fail("ship_id");
    }
    pres_restored = 0;
    if (!pres_entry_swap((void *)pres_fn.ui_move, (void *)pres_ui_move)) {
        return pres_fail("ui_entry");
    }
    pres_ui_installed = 1;
    if (!pres_refill_install()) {
        return pres_fail("refill_site");
    }
    if (!pres_pick_install()) {
        return pres_fail("pick_site");
    }
    if (pres_sound && !pres_sound_install()) {
        return pres_fail("sound_entry"); /* the sound update in the scope (sound.h) */
    }
    if (pres_source && !pres_source_install()) {
        return pres_fail("sound_source"); /* this slot's own sounds at X4's player (the sound's source) */
    }
    if (pres_play && !pres_play_install()) {
        /* a voice started outside the scope plays in it (a sound's first play) */
        return pres_fail("sound_play");
    }
    if (ptran_on && !ptran_install()) {
        return pres_fail("transit_site"); /* a gate this slot passed: the player's cockpit effect */
    }
    (void)pres_cockpit_install();
    psctx_installed = psctx;
    psctx_ship_id = 0;
    psctx_why = "-"; /* the own ship's sound set (followed by pres_pass) */
    pres_diff_build(s);
    peye_update(s);
    pres_active = 1;
    if (!pres_enter()) {
        pres_active = 0;
        return pres_fail("start_scope");
    }
    int fault = 0;
    uint64_t word = 0, *rng = pres_rng_hold(&word);
    void *up = NULL;
    __try {
        /* X4 itself says whose ship this is now, before any UI runs in the scope. */
        pres_asked_ship = pres_fn.occupied();
        pres_asked_controlled = pres_fn.controlled();
        pres_asked_zone = pres_fn.zone();
        if (!s->roomless) {
            pres_fn.ancestor(pslot_p1, &up, PSLOT_ROOM_CLASS, 0);
            if (up) {
                /* the lookup's reference */
                InterlockedDecrement((volatile LONG *)((unsigned char *)up + 0x40));
            }
        }
        if (pres_hud && pres_asked_ship == want && !pres_anchor_placed(universe, s)) {
            pres_fn.anchors(universe);
            InterlockedIncrement64(&pres_anchor_moves);
            pres_anchor_moved = 1;
        }
    } __except (pres_fault_filter(GetExceptionInformation(), "start")) {
        fault = 1;
        InterlockedIncrement64(&pres_faults);
    }
    pres_rng_back(rng, word);
    pres_leave();
    if (fault) {
        pres_active = 0;
        return pres_fail(pres_fault_text);
    }
    if (pres_asked_ship != want) {
        pres_active = 0;
        return pres_fail("identity_occupied");
    }
    if (!s->roomless && up != (void *)s->room) {
        pres_active = 0;
        return pres_fail("identity_view_parent");
    }
    pres_started_tick = tick;
    pres_stage = "presenting";
    return 1;
}
/* Everything back, as the canonical player, on the frame thread. */
static void pres_stop(void) {
    if (pres_open) {
        pres_leave();
        if (hud_here()) { /* a stop inside the UI move on its helper: the scope it shares with slot 10 (pres_ui_share)
                           * is closed, and slot 10's own exit must not close it again */
            pres_opens[0] = 0;
            fpres_opens[0] = 0;
        }
    }
    psctx_end();
    pres_plan_home();
    pres_active = 0;
    peye_on = 0;
    pres_anchor_home();
    pres_camera = NULL;
    pres_target_set = 0;
    pres_local_target = 0;
    pview_slot_target = 0;
    pres_unhook();
    if (strcmp(pres_stage, "failed")) {
        pres_stage = "stopped";
    }
}

/* ---- The pass ---- */

/* The tick presenting starts: the window's start, or for an absent slot (this client is the joiner) its
 * seat's take+3 as for the others, never before its handover. A slot that was dropped, rejoinable or come
 * late itself, presents not before its new handover H, and from H+3: its enrollment stays the first one, and
 * a second join that began there would be past its beginning in its first step (stop 162, ui_entry_lost). */
static uint64_t pres_begin(void) {
    if (!pilot_slot_absent(pres_slot)) {
        return pilot_start;
    }
    const unsigned i = pres_slot - 1;
    if (pilot_until[i] != UINT64_MAX) {
        return UINT64_MAX;
    }
    const uint64_t e = pilot_from[i];
    if (e == UINT64_MAX) {
        return UINT64_MAX;
    }
    return e + PILOT_SUPPRESS_LEAD > pilot_start ? e + PILOT_SUPPRESS_LEAD : pilot_start;
}
/* The presentation's part of a pass (pnat_pass, every tick, before the slots' part). */
static int pres_pass(uint64_t tick) {
    if (!pres_armed || !pres_slot) {
        return 1;
    }
    if (pres_failed) {
        return pres_fail(pres_why);
    }
    const uint64_t begin = pres_begin();
    if (begin <= pilot_stop && tick == begin) {
        return pres_start(tick);
    }
    if (tick > begin && tick <= pilot_stop) {
        if (pres_open) {
            return pres_fail("scope_left_open");
        }
        if (*(void *volatile *)(X4B(pnat_base, PRES_UI_ENTRY)) != (void *)pres_ui_move) {
            return pres_fail("ui_entry_lost");
        }
        if (memcmp(X4B(pnat_base, PRES_REFILL_CALL), pres_site_patched, 5)) {
            return pres_fail("refill_site_lost");
        }
        if (memcmp(X4B(pnat_base, PRES_PICK_CALL), pres_pick_patched, 5)) {
            return pres_fail("pick_site_lost");
        }
        if (!pres_cockpit_intact()) {
            return pres_fail("cockpit_vtable_lost");
        }
        peye_update(&pslots[pres_slot]);
        if (!pres_anchor_check()) {
            return pres_fail(pres_fault_text);
        }
        pres_plan_follow(&pslots[pres_slot]);
        pres_plan_kick(&pslots[pres_slot], tick);
        psctx_follow(&pslots[pres_slot]);
        return 1;
    }
    if (tick == pilot_stop + 1) {
        pres_stop();
    }
    return 1;
}

/* ---- Arming and the restore ---- */

/* Arming (Lua, before the first tick, after gate.pilot_stock): client 1 presents slot 1 as X4 always does. */
static int pres_arm_using(int hud) {
    if (pres_armed) {
        return pres_hud == hud;
    }
    pres_hud = hud;
    if (!pnat_armed || pnat_mode != PNAT_MODE_STOCK) {
        return pstk_arm_refuse("present_without_stock");
    }
    pres_slot = stats.slot >= 2 && (pstk_slot_mask >> (stats.slot - 1) & 1u) ? stats.slot : 0;
    if (stats.slot >= 2 && !pres_slot) {
        return pstk_arm_refuse("present_slot_not_stock");
    }
    if (pres_slot && !pslot_armed) {
        return pstk_arm_refuse("present_without_slots");
    }
    if (pres_slot && !render_rng_installed) {
        return pstk_arm_refuse("present_without_render_split");
    }
    if (pres_slot &&
        (!pres_fn.ui_move || !pres_fn.refill || !pres_fn.anchors || !pres_fn.occupied ||
         !pres_fn.controlled || !pres_fn.zone || !pres_fn.ancestor || !pres_fn.pick || !pres_fn.click)) {
        return pstk_arm_refuse("present_functions");
    }
    peye_reset();
    pwcam_reset();
    pres_failed = 0;
    pres_active = 0;
    pres_stage = pres_slot ? "armed" : "own_player";
    pres_why = "-";
    pres_refused_region = "-";
    pres_fault_detail[0] = 0;
    pres_restored = 1;
    pres_anchor_moved = 0;
    pres_armed = 1;
    return 1;
}
static int pres_arm(int hud) {
    if (!pres_armed && stats.issued) {
        return pstk_arm_refuse("present_after_first_tick");
    }
    if (!pres_armed && stats.slot >= 2) {
        if (!pres_pins()) {
            snprintf(pstk_arm_why, sizeof(pstk_arm_why), "pins_present:%x", pin_failed_rva);
            return 0;
        }
        pres_use_image();
    } else if (!pres_armed) {
        pres_plan_bind(); /* client 1: the game plan's handlers alone (pres_plan_canon) */
    }
    return pres_arm_using(hud);
}
static void pres_restore(void) {
    if (!pres_armed || !pres_slot) {
        return;
    }
    if (GetCurrentThreadId() == ui_thread && !pstk_scope_slot) {
        pres_stop();
        return;
    }
    /* Off the frame thread (a stop at the session's end): nothing presents from here on, the entry and
     * the call go back once the frame thread is out of its scope. The anchor stays where it is: only
     * the frame thread may connect it, and the session is over. */
    pres_active = 0;
    for (unsigned i = 0; i < 200 && pres_open; i++) {
        Sleep(1);
    }
    if (pres_open) {
        if (strcmp(pres_stage, "failed")) {
            pres_stage = "left_open";
        }
        return;
    }
    pres_unhook();
    if (strcmp(pres_stage, "failed")) {
        pres_stage = pres_anchor_moved ? "stopped_anchor_left" : "stopped";
    }
}
/* gate.pilot_present_diff: the text once, nil before and after. */
static const char *pres_diff_take(void) {
    if (!pres_diff_ready) {
        return NULL;
    }
    pres_diff_ready = 0;
    return pres_diff_text;
}
