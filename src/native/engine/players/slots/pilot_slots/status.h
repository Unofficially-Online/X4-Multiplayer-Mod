/* Pilot slots, part: the near page, X4's call sites in and out, and the take-1 seat pass that installs them
 * (C twin of hooks.rs; C build only; the neighbours' prototypes: hooks_state.h). */

/* ---- A slot's controller end: its site (the hook: controller_end.h, or its Rust shell) ---- */

static void pslot_ctl_end_install(void) {
    DWORD old, ignored;
    int32_t rel = 0;
    if (pslot_ctl_end_installed || !pslot_page ||
        !hash_ok(X4B(pnat_base, PSLOT_CTL_END), PSLOT_CTL_END_SIZE, PSLOT_CTL_END_SHA) ||
        memcmp(X4B(pnat_base, PSLOT_CTL_END), pslot_ctl_end_head, sizeof(pslot_ctl_end_head))) {
        return;
    }
    if (!VirtualProtect(pslot_page, PVIEW_PAGE, PAGE_READWRITE, &old)) {
        return;
    }
    pview_abs_jump(pslot_page + PSLOT_CTL_END_STUB, (void *)pslot_ctl_end);
    memcpy(pslot_page + PSLOT_CTL_END_TRAMPOLINE, pslot_ctl_end_head, sizeof(pslot_ctl_end_head));
    pview_abs_jump(pslot_page + PSLOT_CTL_END_TRAMPOLINE + sizeof(pslot_ctl_end_head),
                   X4B(pnat_base, PSLOT_CTL_END) + sizeof(pslot_ctl_end_head));
    if (!VirtualProtect(pslot_page, PVIEW_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        return;
    }
    FlushInstructionCache(GetCurrentProcess(), pslot_page, PVIEW_PAGE);
    rel = (int32_t)((intptr_t)(pslot_page + PSLOT_CTL_END_STUB) -
                    (intptr_t)(X4B(pnat_base, PSLOT_CTL_END) + 5));
    pslot_ctl_end_patched[0] = 0xe9;
    memcpy(pslot_ctl_end_patched + 1, &rel, 4);
    if (pview_cas(PSLOT_CTL_END, pslot_ctl_end_head, pslot_ctl_end_patched, 5)) {
        pslot_ctl_end_installed = 1;
    }
}
static int pslot_ctl_end_restore(void) {
    if (pslot_ctl_end_installed && pview_cas(PSLOT_CTL_END, pslot_ctl_end_patched, pslot_ctl_end_head, 5)) {
        pslot_ctl_end_installed = 0;
    }
    return !pslot_ctl_end_installed;
}

/* ---- The near page ---- */
static unsigned char *pslot_alloc_page(void) {
    uintptr_t at = (uintptr_t)(X4B(pnat_base, PSLOT_CALL_SITE)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            unsigned char *p = VirtualAlloc((void *)(sign < 0 ? at - distance : at + distance), PVIEW_PAGE,
                                            MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            intptr_t d = (intptr_t)p - (intptr_t)(X4B(pnat_base, PSLOT_CALL_SITE) + 5);
            if (d > INT32_MIN + 0x10000 && d < INT32_MAX - 0x10000) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}

/* ---- Xenon / holographic cockpit activation: its site (the hook: cockpit_active.h) ---- */

static void pslot_cockpit_install(void) {
    DWORD old, ignored;
    if (pslot_cockpit_installed || !pnat_base ||
        !hash_ok(X4B(pnat_base, PSLOT_COCKPIT_RVA), PSLOT_COCKPIT_SIZE, PSLOT_COCKPIT_SHA) ||
        memcmp(X4B(pnat_base, PSLOT_COCKPIT_RVA), pslot_cockpit_head, sizeof(pslot_cockpit_head))) {
        return;
    }
    if (!pslot_cockpit_page && !(pslot_cockpit_page = pslot_alloc_page())) {
        return;
    }
    const intptr_t d = (intptr_t)(pslot_cockpit_page + PSLOT_COCKPIT_STUB) -
                       (intptr_t)(X4B(pnat_base, PSLOT_COCKPIT_RVA) + 5);
    if (d < INT32_MIN || d > INT32_MAX) {
        return;
    }
    if (!VirtualProtect(pslot_cockpit_page, PVIEW_PAGE, PAGE_READWRITE, &old)) {
        return;
    }
    memset(pslot_cockpit_page, 0xcc, 64);
    pview_abs_jump(pslot_cockpit_page + PSLOT_COCKPIT_STUB, (void *)pslot_cockpit_active);
    memcpy(pslot_cockpit_page + PSLOT_COCKPIT_TRAMPOLINE, pslot_cockpit_head, sizeof(pslot_cockpit_head));
    pview_abs_jump(pslot_cockpit_page + PSLOT_COCKPIT_TRAMPOLINE + sizeof(pslot_cockpit_head),
                   X4B(pnat_base, PSLOT_COCKPIT_RVA) + sizeof(pslot_cockpit_head));
    if (!VirtualProtect(pslot_cockpit_page, PVIEW_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        return;
    }
    FlushInstructionCache(GetCurrentProcess(), pslot_cockpit_page, PVIEW_PAGE);
    const int32_t rel = (int32_t)d;
    pslot_cockpit_patched[0] = 0xe9;
    memcpy(pslot_cockpit_patched + 1, &rel, 4);
    if (pview_cas(PSLOT_COCKPIT_RVA, pslot_cockpit_head, pslot_cockpit_patched, 5)) {
        pslot_cockpit_installed = 1;
    }
}
static int pslot_cockpit_restore(void) {
    if (pslot_cockpit_installed &&
        pview_cas(PSLOT_COCKPIT_RVA, pslot_cockpit_patched, pslot_cockpit_head, 5)) {
        pslot_cockpit_installed = 0;
    }
    return !pslot_cockpit_installed;
}

/* ---- Call sites ---- */
static int pslot_hook_install(void) {
    if (pslot_hook_installed) {
        return 1;
    }
    int32_t rel = (int32_t)((intptr_t)(X4B(pnat_base, PSLOT_UPDATE_RVA)) -
                            (intptr_t)(X4B(pnat_base, PSLOT_CALL_SITE) + 5));
    pslot_site_original[0] = 0xe8;
    memcpy(pslot_site_original + 1, &rel, 4);
    if (memcmp(X4B(pnat_base, PSLOT_CALL_SITE), pslot_site_original, 5)) {
        return 0;
    }
    if (!pslot_page && !(pslot_page = pslot_alloc_page())) {
        return 0;
    }
    DWORD old, ignored;
    if (!VirtualProtect(pslot_page, PVIEW_PAGE, PAGE_READWRITE, &old)) {
        return 0;
    }
    memset(pslot_page, 0xcc, 64);
    pview_abs_jump(pslot_page, (void *)pslot_update);
    if (!VirtualProtect(pslot_page, PVIEW_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), pslot_page, PVIEW_PAGE);
    rel = (int32_t)((intptr_t)pslot_page - (intptr_t)(X4B(pnat_base, PSLOT_CALL_SITE) + 5));
    pslot_site_patched[0] = 0xe8;
    memcpy(pslot_site_patched + 1, &rel, 4);
    if (!pview_cas(PSLOT_CALL_SITE, pslot_site_original, pslot_site_patched, 5)) {
        return 0;
    }
    pslot_hook_installed = 1;
    /* The lookup before it (update.h): where its site is this image's; else the pass's fallback as before. */
    pslot_lookup_installed = pnat_fn.controller == (void *(*)(void *))(X4B(pnat_base, PSLOT_LOOKUP_RVA)) &&
                             pres_site_install(PSLOT_LOOKUP_SITE, PSLOT_LOOKUP_RVA, PSLOT_LOOKUP_STUB,
                                               (void *)pslot_lookup, pslot_lookup_patched);
    /* The bank reset's read of this client's input object (update.h): this image only (the lookup tells). */
    pslot_flag_installed =
            pslot_lookup_installed && pview_cas(PSLOT_FLAG_SITE, pslot_flag_original, pslot_flag_patched, 2);
    /* The HUD's flight control events (hud_events.h): this image only, pinned. */
    if (pslot_lookup_installed) {
        (void)phud_install();
    }
    /* A slot's docking ship (controller_end.h) and holographic cockpit activation (cockpit_active.h):
     * this image only, pinned. */
    if (pslot_lookup_installed) {
        pslot_ctl_end_install();
        pslot_cockpit_install();
    }
    /* A slot's player's room at inroom (players/slots/pilot_room_attention.h): with its option, pinned. */
    prat_install();
    /* The mines' pilot test for a seated slot's ship (mine_pilot.h): this image's call site only. */
    pmine_install();
    return 1;
}
static int pslot_hook_uninstall(void) {
    if (!pslot_hook_installed) {
        return 1;
    }
    if (!pslot_cockpit_restore()) {
        return 0;
    }
    if (!prat_restore()) {
        return 0;
    }
    if (!pmine_uninstall()) {
        return 0;
    }
    if (!pslot_ctl_end_restore()) {
        return 0;
    }
    if (!phud_uninstall()) {
        return 0;
    }
    if (pslot_flag_installed) {
        if (!pview_cas(PSLOT_FLAG_SITE, pslot_flag_patched, pslot_flag_original, 2)) {
            return 0;
        }
        pslot_flag_installed = 0;
    }
    if (pslot_lookup_installed) {
        if (!pres_site_uninstall(PSLOT_LOOKUP_SITE, PSLOT_LOOKUP_RVA, pslot_lookup_patched)) {
            return 0;
        }
        pslot_lookup_installed = 0;
    }
    if (!pview_cas(PSLOT_CALL_SITE, pslot_site_patched, pslot_site_original, 5)) {
        return 0;
    }
    pslot_hook_installed = 0;
    return 1;
}
static int pslot_hook_intact(void) {
    unsigned char jump[14];
    if (!pslot_hook_installed || !pslot_page ||
        memcmp(X4B(pnat_base, PSLOT_CALL_SITE), pslot_site_patched, 5)) {
        return 0;
    }
    if (pslot_lookup_installed && memcmp(X4B(pnat_base, PSLOT_LOOKUP_SITE), pslot_lookup_patched, 5)) {
        return 0;
    }
    if (pslot_flag_installed && memcmp(X4B(pnat_base, PSLOT_FLAG_SITE), pslot_flag_patched, 2)) {
        return 0;
    }
    if (pslot_ctl_end_installed && memcmp(X4B(pnat_base, PSLOT_CTL_END), pslot_ctl_end_patched, 5)) {
        return 0;
    }
    if (pslot_cockpit_installed &&
        memcmp(X4B(pnat_base, PSLOT_COCKPIT_RVA), pslot_cockpit_patched, 5)) {
        return 0;
    }
    if (!prat_intact()) {
        return 0;
    }
    if (phud_installed && (*(void *volatile *)(X4B(pnat_base, PHUD_STARTED_EVENT) + PHUD_DISPATCH_SLOT) !=
                                   (void *)phud_started ||
                           *(void *volatile *)(X4B(pnat_base, PHUD_STOPPED_EVENT) + PHUD_DISPATCH_SLOT) !=
                                   (void *)phud_stopped)) {
        return 0;
    }
    pview_abs_jump(jump, (void *)pslot_update);
    return !memcmp(pslot_page, jump, 14);
}

/* ---- The take-1 seat pass ---- */

#include "players/slots/pilot_slots/seat/seat_settle.h"

/* The throttles of the save, to the slots whose player is here: nobody is at the controls of a parked
 * slot, and no ship goes into travel mode without its player (pilot_start). */
static void pslot_throttles(uint64_t take) {
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (pslot_start_throttled[k] && pilot_slot_enrolled(k, take) && !pilot_slot_dropped(k, take) &&
            pslot_throttle_open(k, pslot_start_throttle[k])) {
            InterlockedIncrement64(&pslot_start_throttles);
        } else if (pslot_start_throttled[k] && pstart[k].kind == PSTART_TRAVEL) {
            memset(&pstart[k], 0, sizeof(pstart[k]));
        }
        pslot_start_throttled[k] = 0;
    }
}
static int pslot_seat_all(uint64_t take) {
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if ((pslot_mask >> (k - 1) & 1u) && pilot_slot_enrolled(k, take) && !pslot_seat_start(k)) {
            return 0;
        }
    }
    pslot_throttles(take);
    /* an absent slot's first store now, as the present ones' */
    for (unsigned k = 2; pslot_first_stores && k <= PILOT_SLOTS; k++) {
        pslot_slot *s = &pslots[k];
        if (!(pslot_mask >> (k - 1) & 1u) || pilot_slot_enrolled(k, take) || s->first_length) {
            continue;
        }
        if (!(s->first_length = pslot_store_init(s->first))) {
            return pslot_fail("first_store");
        }
        ++pslot_first_absent;
    }
    if (!pslot_hook_install()) {
        return pslot_fail("hook_install");
    }
    pslot_stage = "seated";
    return 1;
}

/* Pilot slots, part: the seats' end, the caller table, the checks of every pass, the pass and the replay,
 * arming and the stop (C twin of lifecycle.rs; C build only; its state: lifecycle_state.h); the slots' part
 * of the stock piloting's status row. */

/* ---- Release ---- */
static int pslot_release(unsigned k) {
    if (k >= 2 && k <= PILOT_SLOTS) {
        pslot_post_drop(k, &pslots[k]); /* a held pilot post entry goes back with the seat */
    }
    pslot_slot *s = &pslots[k];
    if (!s->seated) {
        return 1;
    }
    /* On foot (pilot_foot_slots), docked, or shipless: no controller; only the seat's pointers go back. */
    if (s->walking || s->docked || !s->ship) {
        pslot_store_release_pointers(s->store, s->length);
        pslot_unseat_player(s);
        s->seated = 0;
        s->released = 1;
        s->walking = 0;
        s->docked = 0;
        s->at_post = 0;
        s->aboard = NULL;
        s->ship = NULL;
        s->runtime = 0;
        return 1;
    } /* docked: X4 took it at the dock */
    void **vtable = NULL, *release = NULL;
    int fault = 0;
    if (!read_local(s->ship, &vtable, 8) || !vtable || !read_local(vtable + PSLOT_RELEASE, &release, 8) ||
        release != (void *)pslot_fn.release) {
        return pslot_fail("release_vtable");
    }
    if (!pslot_enter(k)) {
        return pslot_fail("release_scope");
    }
    int restored =
            InterlockedCompareExchangePointer((void *volatile *)s->controller, X4B(pnat_base, PSLOT_VTABLE),
                                              &s->vt.slots[0]) == (void *)&s->vt.slots[0];
    if (restored) {
        ++pslot_own_release;
        __try {
            ((void (*)(void *))release)(s->ship);
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
            fault = 1;
        }
        --pslot_own_release;
        s->controller = NULL;
    }
    int left = pslot_leave(k);
    if (!restored) {
        return pslot_fail("release_vtable_lost");
    }
    pslot_store_release_pointers(s->store, s->length);
    pslot_unseat_player(s);
    s->seated = 0;
    s->released = 1;
    s->ship = NULL;
    s->runtime = 0;
    if (fault) {
        return pslot_fail("release_fault");
    }
    return left ? 1 : pslot_fail("release_leave");
}
/* The ship is already being killed: the controller stays with it, under this vtable copy, until X4
 * deletes it. Readers get the last answers; what would run in a scope does nothing. */
static void pslot_retire(unsigned k) {
    if (k >= 2 && k <= PILOT_SLOTS) {
        pslot_post_drop(k, &pslots[k]); /* a held pilot post entry goes back with the seat */
    }
    pslot_slot *s = &pslots[k];
    s->retired[s->retired_next++ % PSLOT_RETIRED] = s->controller;
    s->controller = NULL;
    s->seated = 0;
    s->released = 1;
    s->docked = 0;
    s->at_post = 0;
    s->aboard = NULL;
    pslot_store_release_pointers(s->store, s->length);
    pslot_unseat_player(s);
    s->room = NULL;
    s->ship = NULL;
    s->runtime = 0;
}
static int pslot_release_all(void) {
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (!pslot_release(k)) {
            return 0;
        }
    }
    if (!pslot_hook_uninstall()) {
        return pslot_fail("hook_restore");
    }
    pslot_stage = "released";
    return 1;
}

/* ---- Callers outside the scope ---- */

/* The caller ring into the table (frame thread, every pass); out of order is fine for counts. */
static void pslot_callers_drain(void) {
    unsigned head = (unsigned)InterlockedCompareExchange(&pslot_caller_head, 0, 0);
    if (head - pslot_caller_tail > PSLOT_CALLER_RING) {
        pslot_caller_dropped += head - pslot_caller_tail - PSLOT_CALLER_RING;
        pslot_caller_tail = head - PSLOT_CALLER_RING;
    }
    for (; pslot_caller_tail != head; pslot_caller_tail++) {
        unsigned at = pslot_caller_tail & (PSLOT_CALLER_RING - 1u),
                 slot = (unsigned)pslot_caller_ring[at].slot;
        uintptr_t address = (uintptr_t)pslot_caller_ring[at].address, base = (uintptr_t)pnat_base;
        unsigned rva = address >= base && X4RB(base, address) < VPL_IMAGE_SPAN
                               ? (unsigned)(X4RB(base, address))
                               : 0xffffffffu,
                 i = 0;
        for (; i < pslot_callers; i++) {
            if (pslot_caller_table[i].slot == slot && pslot_caller_table[i].rva == rva) {
                break;
            }
        }
        if (i == pslot_callers) {
            if (pslot_callers == PSLOT_CALLER_TABLE) {
                ++pslot_caller_dropped;
                continue;
            }
            pslot_caller_table[i].slot = slot;
            pslot_caller_table[i].rva = rva;
            pslot_caller_table[i].count = 0;
            ++pslot_callers;
        }
        ++pslot_caller_table[i].count;
    }
}
/* slot:caller rva:count of the stock entries called outside the scope while simulating. */
static int pslot_callers_text(char *out, size_t capacity) {
    int n = snprintf(out, capacity, "callers=%u dropped=%llu", pslot_callers,
                     (unsigned long long)pslot_caller_dropped);
    for (unsigned s = 0; n > 0 && (size_t)n < capacity && s < PSLOT_VT_SLOTS; s++) {
        for (unsigned i = 0; n > 0 && (size_t)n < capacity && i < pslot_callers; i++) {
            if (pslot_caller_table[i].slot == s) {
                int more =
                        snprintf(out + n, capacity - (size_t)n, " %u:%x:%llu", s, pslot_caller_table[i].rva,
                                 (unsigned long long)pslot_caller_table[i].count);
                if (more < 0) {
                    return 0;
                }
                n += more;
            }
        }
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}

/* ---- Checks ---- */

/* Every live pass: the call site and every seat as installed, last frame's updates done. */
static int pslot_check(uint64_t tick) {
    unsigned char *universe = NULL, *now = NULL;
    if (!pslot_hook_intact()) {
        return pslot_fail("hook_lost");
    }
    if (pslot_update_tick + 1 != tick) {
        /* X4 skips the call when its player has no PlayerController (9fe2b4): a dead slot 1 can be there, on
         * every client, as it is simulation state. Slots 2..N then update here, the frame after. */
        double now = 0;
        if (!pilot_slots[0].dead && !pfoot_walking()) {
            return pslot_fail("update_missing"); /* or walking (players/on_foot/pilot_foot.h) */
        }
        if (!pnat_fn.time(&now)) {
            return pslot_fail("update_time");
        }
        memcpy(&pslot_pass_now, &now, 8);
        pslot_pass_tick = tick;
        pslot_update_slots(now);
    }
    if (!read_local(X4B(pnat_base, VPL_UNIVERSE), &universe, 8) || !universe ||
        !read_local(universe + VPS_SINGLETON, &now, 8) || now != pslot_p1) {
        return pslot_fail("singleton_changed");
    }
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        pslot_slot *s = &pslots[k];
        void *vtable = NULL;
        int refs = 0;
        if (!s->seated) {
            continue;
        }
        if (s->walking) {
            continue; /* on foot: no controller to check (pilot_foot_slots checks its FPC and parent) */
        }
        /* Docked (pslot_ctl_end): X4 ended its controller. The first pass after checks it was a docking. */
        if (s->docked) {
            if (!s->dock_checked) {
                if (!pilot_slots[k - 1].dead && pilot_slots[k - 1].found &&
                    pilot_slots[k - 1].found != s->ship) {
                    return pslot_fail("ship_lost");
                }
                if (!pfoot_ship_docks(s->ship)) {
                    return pslot_fail("controller_lost");
                }
                s->dock_checked = 1;
            }
            continue;
        }
        /* Seated while dead: in its suit (players/slots/pilot_death.h), which is not the slot's ship. */
        if (!pilot_slots[k - 1].dead &&
            (!pilot_slots[k - 1].resolved || pilot_slots[k - 1].object != s->ship)) {
            return pslot_fail("ship_lost");
        }
        if (pslot_controller_has(s->ship, 0, s->controller) != 1 || !read_local(s->controller, &vtable, 8) ||
            vtable != (void *)&s->vt.slots[0]) {
            return pslot_fail("controller_lost");
        }
        if (!read_local(s->player + 0x40, &refs, 4) || refs < 1) {
            return pslot_fail("player_lost");
        }
    }
    return 1;
}

/* ---- The pass and the replay ---- */

/* The slots' part of a pass (pnat_pass, every tick): 0 stops with 161. */
static int pslot_pass(uint64_t tick) {
    if (!pslot_armed) {
        return 1;
    }
    uint64_t take = pilot_start - PILOT_SUPPRESS_LEAD;
    if (pslot_failed) {
        return pslot_fail(pslot_why);
    }
    if (tick + 2 == take) {
        return pslot_construct_all(take);
    }
    if (tick + 1 == take) {
        return pslot_seat_all(take) &&
               pslot_enroll_late(tick, take); /* one enrolled at take+1: its player now */
    }
    if (tick >= take && tick <= pilot_stop) {
        if (!pslot_enroll_late(tick, take)) {
            return 0;
        }
        pslot_callers_drain();
        if (!pslot_check(tick)) {
            return 0;
        }
        prat_pass(); /* a seated slot's room below inroom: X4 recomputes it (pilot_room_attention) */
        ppat_pass();
        amw_pass(tick); /* every player's mission waypoint from its active mission (mission_waypoint) */
        ofd_pass(tick); /* every player's mission offers discovered alike on every client (offer_discovery) */
        eev_pass(tick, take); /* ships whose engine-parameter refresh was lost get it back (engine_event) */
        pslot_stage = "live";
        return 1;
    }
    if (tick == pilot_stop + 1) {
        return pslot_release_all();
    }
    return 1;
}
/* After slot 1's replay (pstk_frame), every seated slot's events of this tick. */
static int pslot_replay(uint64_t tick) {
    double now = 0;
    if (!pslot_armed) {
        return 1;
    }
    if (!pnat_fn.time(&now)) {
        return pslot_fail("replay_time");
    }
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        pslot_slot *s = &pslots[k];
        if (!s->seated || pilot_slots[k - 1].dead) {
            continue; /* a dead slot's records are consumed and ignored, in a suit too */
        }
        /* neutral while enrolled until its records at H+delay (hot join), and after a drop release frame */
        if (pilot_slot_silent(k, tick, pilot_delay) && pstk_slot_frames[k - 1].tick != tick) {
            continue;
        }
        if (pstk_slot_frames[k - 1].tick != tick) {
            return pslot_fail("replay_missing");
        }
        if (!pslot_enter(k)) {
            return pslot_fail("replay_scope");
        }
        int replayed = 0, left = 0;
        __try {
            replayed = pstk_slot_replay(k, now);
            if (replayed && scl_armed) {
                scl_frame_slot(k, now);
            }
            if (replayed && scm_armed) {
                scm_frame_slot(k, now);
            }
            if (replayed) {
                uirep_target_sweep(s->player);
            }
        } __finally {
            left = pslot_leave(k);
        }
        if (!left) {
            return pslot_fail("replay_leave");
        }
        if (!phelm_flush(k)) {
            return 0; /* the NPC pilot's signals of this replay, outside the scope (stop 225) */
        }
        if (!replayed) {
            return pslot_fail("replay_refused");
        }
        InterlockedIncrement64(&s->replays);
    }
    return 1;
}

/* ---- Arming and the stop ---- */

/* Arming (Lua, before the first admitted tick; pins checked by the caller). */
static int pslot_arm_using(unsigned mask) {
    if (pslot_armed) {
        return pslot_mask == (mask & ~1u) ? 1 : pstk_arm_refuse("slots_rerun");
    }
    if (!(mask & ~1u)) {
        return pstk_arm_refuse("slots_none");
    }
    if (pilot_start < PILOT_SUPPRESS_LEAD + 3) {
        return pstk_arm_refuse("slots_window"); /* the player needs take-2 >= 1 */
    }
    if (!vps_create || !vps_rng_word) {
        return pstk_arm_refuse("slots_factory");
    }
    if (!pslot_fn.update) {
        return pstk_arm_refuse("slots_fns");
    }
    memset(pslots, 0, sizeof(pslots));
    memset(pslot_getter_orig, 0, sizeof(pslot_getter_orig));
    pslot_mask = mask & ~1u;
    pslot_failed = 0;
    pslot_stage = "armed";
    pslot_why = "-";
    pslot_p1 = NULL;
    pslot_update_tick = 0;
    pslot_hook_installed = 0;
    memset(&pslot_refusal, 0, sizeof(pslot_refusal));
    pslot_refusals = pslot_switches = pslot_switch_back_fails = 0;
    pslot_callers = 0;
    pslot_caller_tail = (unsigned)pslot_caller_head;
    pslot_caller_dropped = 0;
    pslot_stop_waits = 0;
    pslot_canonical_gone = 0;
    pslot_leave_last = NULL;
    pslot_leave_fails = 0;
    pslot_leave_seatless = 0;
    pslot_leave_slot = 0;
    pslot_leave_parent_id = pslot_leave_at_id = 0;
    pslot_unseat_kept = 0;
    pslot_absent_lost_mask = 0;
    pslot_late_lost = 0;
    memset(pslot_start_throttled, 0, sizeof(pslot_start_throttled));
    prat_reset();
    ppat_reset();
    pslot_armed = 1;
    return 1;
}
/* An abnormal stop: release on the frame thread outside any scope, else leave the
 * seats working (their scopes stay correct) and say so. */
static void pslot_restore(void) {
    if (!pslot_armed) {
        return;
    }
    int seated = 0;
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        seated |= pslots[k].seated;
    }
    if (seated && pslot_frame_thread() && !pstk_scope_slot) {
        for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
            if (pslots[k].seated) {
                pslot_release(k);
            }
        }
        seated = 0;
        for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
            seated |= pslots[k].seated;
        }
    }
    if (!seated) {
        pslot_hook_uninstall();
    } else {
        pslot_stage = "left_seated";
    }
}
/* A failure found outside the pass (a fault in a presentation entry, a record refused): the seats
 * are the frame thread's to release, and stopping from the tick gate leaves them seated. Its next
 * pass stops instead (path_release), this gate lets the frames run for that long at most. */
static int pslot_stop_deferred(void) {
    int seated = 0;
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        seated |= pslots[k].seated;
    }
    return pslot_armed && seated && GetCurrentThreadId() != ui_thread &&
           ++pslot_stop_waits <= PSLOT_STOP_WAIT;
}

/* ---- Slot k's objects for other modules ---- */

/* For the local-player work (presentation of slot k on client k): slot k's player,
 * ship and PlayerController while seated (NULL otherwise; slot 1's are the singleton's). */
__attribute__((unused)) static void *vpl_slot_player(unsigned k) {
    return k >= 2 && k <= PILOT_SLOTS && pslots[k].seated ? pslots[k].player : NULL;
}
__attribute__((unused)) static void *vpl_slot_ship(unsigned k) {
    return k >= 2 && k <= PILOT_SLOTS && pslots[k].seated ? pslots[k].ship : NULL;
}
__attribute__((unused)) static void *vpl_slot_controller(unsigned k) {
    return k >= 2 && k <= PILOT_SLOTS && pslots[k].seated ? pslots[k].controller : NULL;
}
__attribute__((unused)) static int vpl_slot_seated(unsigned k) {
    return k >= 2 && k <= PILOT_SLOTS && pslots[k].seated;
}

/* ---- Status ---- */
static int pslot_status(char *out, size_t capacity) {
    int n = snprintf(
            out, capacity,
            " slots=%s slots_why=%s slots_mask=%x hook=%d updates=%lld/%lld routes=%lld/%lld/%lld canonical_gone=%lld"
            " seat_live=%d:%lld:%lld first_stores=%d:%lld:%lld post=%d:%lld:%lld:%lld:%lld:%lld"
            " seat_vector=%d:%lld bare=%lld start_posts=%lld start_throttles=%lld made=%lld"
            " seat_settle=%d/%lld/%lld/%lld late_lost=%lld p1_held=%d/%d/%llu",
            pslot_stage, pslot_why, pslot_mask, pslot_hook_installed, (long long)pslot_updates,
            (long long)pslot_hook_calls, (long long)pslot_route_hits[0], (long long)pslot_route_hits[1],
            (long long)pslot_route_hits[2], (long long)pslot_canonical_gone, pslot_seat_live_pose,
            (long long)pslot_seat_live_seats, (long long)pslot_seat_live_cleared, pslot_first_stores,
            (long long)pslot_first_absent, (long long)pslot_take_flags, pslot_post_on,
            (long long)pslot_post_swaps, (long long)pslot_post_same, (long long)pslot_post_taken,
            (long long)pslot_post_unreadable, (long long)pslot_post_lost, pslot_vector_on,
            (long long)pslot_vector_restored, (long long)pilot_bare, (long long)pslot_start_posts,
            (long long)pslot_start_throttles, (long long)pilot_slots_made, pslot_seat_settle,
            (long long)pslot_settled,
            (long long)pslot_settle_restamped, (long long)pslot_settle_left, (long long)pslot_late_lost,
            vps_refs_before, vps_refs_after, (unsigned long long)vps_refs_unlike);
    /* each slot's last resolve ("-" resolved, else where it stopped), then what a bare hull lacked */
    for (unsigned i = 0; n > 0 && (size_t)n < capacity && i < pilot_slot_count && i < PILOT_SLOTS; i++) {
        n += snprintf(out + n, capacity - (size_t)n, "%s%u:%s%s%s", i ? "," : " resolve=", i + 1,
                      pilot_slots[i].why ? pilot_slots[i].why : "?", pilot_slots[i].bare ? "/" : "",
                      pilot_slots[i].bare ? (pilot_slots[i].bare_why ? pilot_slots[i].bare_why : "?") : "");
    }
    if (n <= 0 || (size_t)n >= capacity) {
        return 0;
    }
    for (unsigned k = 2; n > 0 && (size_t)n < capacity && k <= PILOT_SLOTS; k++) {
        pslot_slot *s = &pslots[k];
        if (!(pslot_mask >> (k - 1) & 1u)) {
            continue;
        }
        uint32_t first = 2166136261u;
        for (unsigned i = 0; i < s->first_length; i++) {
            first = (first ^ s->first[i]) * 16777619u;
        }
        int more = snprintf(
                out + n, capacity - (size_t)n, " s%u=%d/%u/%d/%lld/%lld/%lld/%lld/%lld/%lld/%lld/%x/%08x", k,
                s->seated, s->authority, !s->roomless, (long long)s->scopes, (long long)s->updates,
                (long long)s->upkeep, (long long)s->environment, (long long)s->owner, (long long)s->replays,
                (long long)s->refused, s->auth_parts, s->first_length ? first : 0u);
        if (more < 0) {
            return 0;
        }
        n += more;
        {
            uint32_t bits = 0;
            memcpy(&bits, &s->throttle, 4); /* diagnostics: its smoothed throttle and its stored input bank */
            more = n > 0 && (size_t)n < capacity ? snprintf(out + n, capacity - (size_t)n, " u%u=%08x/%08x",
                                                            k, bits, pslot_bank_fnv(s))
                                                 : -1;
            if (more < 0) {
                return 0;
            }
            n += more;
        }
        if (pslot_pq_checks[k] || pslot_pq_state[k]) {
            if (n <= 0 || (size_t)n >= capacity) {
                return 0;
            }
            more = snprintf(out + n, capacity - (size_t)n, " pq%u=%x/%x/%lld", k, pslot_pq_state[k],
                            pslot_pq_miss[k], (long long)pslot_pq_checks[k]);
            if (more < 0) {
                return 0;
            }
            n += more;
        }
    }
    {
        int more =
                n > 0 && (size_t)n < capacity
                        ? snprintf(
                                  out + n, capacity - (size_t)n,
                                  " upd=%016llx/%016llx/%llu lookup=%d/%lld takeflag=%d hud=%d/%lld/%lld/%lld/%lld ctl_end=%d/%lld/%lld dockq=%lld/%lld contact=%lld/%lld ctl_inside=%lld",
                                  (unsigned long long)pslot_hook_now, (unsigned long long)pslot_pass_now,
                                  (unsigned long long)pslot_pass_tick, pslot_lookup_installed,
                                  (long long)pslot_lookup_empty, pslot_flag_installed, phud_installed,
                                  (long long)phud_seen, (long long)phud_kept, (long long)phud_delivered,
                                  (long long)phud_faults, pslot_ctl_end_installed,
                                  (long long)pslot_ctl_ends_scoped, (long long)pslot_ctl_ends_plain,
                                  (long long)pslot_dockq_scoped, (long long)pslot_dockq_plain,
                                  (long long)pslot_contact_scoped, (long long)pslot_contact_plain,
                                  (long long)pslot_ctl_ends_inside)
                        : -1;
        if (more < 0) {
            return 0;
        }
        n += more;
    }
    { /* the HUD's last deliveries, newest first (diagnostic) and the own slot's last edge (-1 none) */
        int more = n > 0 && (size_t)n < capacity
                           ? snprintf(out + n, capacity - (size_t)n, " hud_last=%d", phud_state)
                           : -1;
        if (more < 0) {
            return 0;
        }
        n += more;
        for (unsigned i = 0; i < PHUD_RECENT && i < phud_recent_n; i++) {
            const unsigned at = (phud_recent_n - 1u - i) % PHUD_RECENT;
            more = (size_t)n < capacity
                           ? snprintf(out + n, capacity - (size_t)n, ",%u@%llu", phud_recent[at].which,
                                      (unsigned long long)phud_recent[at].tick)
                           : -1;
            if (more < 0) {
                return 0;
            }
            n += more;
        }
    }
    { /* failed leaves/the last check/its slot/the parent's ID and the seat's; seats that kept P_k's parent;
         * leaves of a player without a seat */
        int more = n > 0 && (size_t)n < capacity
                           ? snprintf(out + n, capacity - (size_t)n,
                                      " leave=%lld/%s/%u/%llx/%llx unseat_kept=%lld leave_seatless=%lld",
                                      (long long)pslot_leave_fails, pslot_leave_last ? pslot_leave_last : "-",
                                      pslot_leave_slot, (unsigned long long)pslot_leave_parent_id,
                                      (unsigned long long)pslot_leave_at_id, (long long)pslot_unseat_kept,
                                      (long long)pslot_leave_seatless)
                           : -1;
        if (more < 0) {
            return 0;
        }
        n += more;
    }
    if (n > 0 && (size_t)n < capacity) {
        const int written = pslot_present_text(out + n, capacity - (size_t)n);
        if (written > 0) {
            n += written;
        } else {
            out[n] = 0;
        }
    }
    n = prat_status(out, capacity, n);
    n = pmine_status(out, capacity, n);
    n = ppat_status(out, capacity, n);
    for (unsigned i = 0, first = 1; n > 0 && (size_t)n < capacity && i < PSLOT_VT_SLOTS; i++) {
        if (!pslot_getter_out[i]) {
            continue;
        }
        int more = snprintf(out + n, capacity - (size_t)n, "%s%u:%lld", first ? " getters_out=" : ",", i,
                            (long long)pslot_getter_out[i]);
        if (more < 0) {
            return 0;
        }
        n += more;
        first = 0;
    }
    for (unsigned i = 0, first = 1; n > 0 && (size_t)n < capacity && i < PSLOT_VT_SLOTS; i++) {
        if (!pslot_getter_render[i]) {
            continue;
        }
        int more = snprintf(out + n, capacity - (size_t)n, "%s%u:%lld", first ? " getters_render=" : ",", i,
                            (long long)pslot_getter_render[i]);
        if (more < 0) {
            return 0;
        }
        n += more;
        first = 0;
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}
