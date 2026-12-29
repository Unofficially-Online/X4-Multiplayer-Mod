/* Pilot slots, part: X4's calls through C_k's vtable copy: entries run in slot k's scope, answers from slot
 * k's last values outside it, a call that comes from another slot's scope, and the authority test (C twin of
 * wrapped_calls.rs; C build only; its state: wrapped_calls_state.h). */

/* ---- Refusals ---- */

static inline void pslot_record_call(pslot_call_record *record, unsigned k, const char *why, int refused) {
    void *frames[16];
    USHORT got = 0;
    __try {
        got = pslot_capture_test ? pslot_capture_test(1, 16, frames, NULL)
                                 : unwind_capture(1, 16, frames, NULL);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        got = 0;
    }
    record->tick = stats.issued;
    record->slot = k;
    if (refused) {
        record->scope = pstk_scope_slot;
        record->frame = (unsigned)pslot_frame_thread();
        record->thread = GetCurrentThreadId();
    } else {
        record->why = why;
    }
    record->frames = 0;
    for (USHORT i = 0; i < got && record->frames < 6; i++) {
        const uintptr_t at = (uintptr_t)frames[i], base = (uintptr_t)image;
        if (base && at > base && X4RB(base, at) < 0x8000000u) {
            record->rva[record->frames++] = (uint32_t)(X4RB(base, at));
        }
    }
}
static void pslot_note_refusal(unsigned k, const char *why) {
    InterlockedIncrement64(&pslot_refusals);
    if (pslot_refusal.why) {
        return;
    }
    pslot_record_call(&pslot_refusal, k, why, 1);
    pslot_refusal.why = why;
}
static int pslot_scope_begin(unsigned k, pslot_slot *s, const char *why) {
    if (pstk_scope_slot || !pslot_frame_thread()) {
        InterlockedIncrement64(&s->refused);
        pslot_note_refusal(k, why);
        pslot_async(why);
        return 0;
    }
    if (!pslot_enter(k)) {
        pslot_note_refusal(k, why);
        pslot_async(why);
        return 0;
    }
    return 1;
}

/* ---- A call from another slot's scope (its state and the test hooks: wrapped_calls_state.h) ---- */

static int pslot_call_begin(unsigned k, pslot_slot *s, const char *why, unsigned *outer) {
    *outer = 0;
    const unsigned j = pstk_scope_slot;
    /* A local presentation call has no counterpart in the simulation on the other clients. */
    if (!j && pres_open && pslot_frame_thread()) {
        if (InterlockedIncrement64(&pslot_present_skips) == 1) {
            pslot_record_call(&pslot_present_first, k, why, 0);
        }
        return 0;
    }
    if (!pslot_frame_thread() || (j && (!pslot_switch_on || j < 2 || j > PILOT_SLOTS || j == k))) {
        InterlockedIncrement64(&s->refused);
        pslot_note_refusal(k, why);
        pslot_async(why);
        return 0;
    }
    if (j) {
        if (!pslot_switch_leave(j)) {
            InterlockedIncrement64(&s->refused);
            pslot_note_refusal(k, why);
            pslot_async(why);
            return 0;
        }
        *outer = j;
        InterlockedIncrement64(&pslot_switches);
    }
    if (!pslot_switch_enter(k)) {
        InterlockedIncrement64(&s->refused);
        if (*outer && !pslot_switch_enter(*outer)) {
            InterlockedIncrement64(&pslot_switch_back_fails);
        }
        *outer = 0;
        pslot_note_refusal(k, why); /* the row names the scope the call came from */
        pslot_async(why);
        return 0;
    }
    return 1;
}
static void pslot_call_end(unsigned k, unsigned outer, const char *why) {
    if (!pslot_switch_leave(k)) {
        pslot_async(why);
    }
    if (outer && !pslot_switch_enter(outer)) {
        InterlockedIncrement64(&pslot_switch_back_fails);
        pslot_async("switch_back");
    }
}
/* The stop row's part (pilot_why_text): switches and the first refusal. */
static int pslot_refusal_text(char *out, size_t capacity) {
    int n = snprintf(out, capacity, " slot_switches=%lld/%lld slot_refusals=%lld slot_highway=%llu/%u/%lld",
                     (long long)pslot_switches, (long long)pslot_switch_back_fails, (long long)pslot_refusals,
                     (unsigned long long)pilot_highway_first, pilot_highway_slot,
                     (long long)pilot_highway_ticks);
    if (n < 0 || (size_t)n >= capacity || !pslot_refusal.why) {
        return n < 0 ? 0 : n;
    }
    int more = snprintf(out + n, capacity - (size_t)n, " slot_refusal=%llu/%u/%u/%u/%lx/%s/",
                        (unsigned long long)pslot_refusal.tick, pslot_refusal.slot, pslot_refusal.scope,
                        pslot_refusal.frame, pslot_refusal.thread, pslot_refusal.why);
    if (more < 0) {
        return 0;
    }
    n += more;
    for (unsigned i = 0; i < pslot_refusal.frames && (size_t)n < capacity; i++) {
        more = snprintf(out + n, capacity - (size_t)n, "%s%x", i ? "," : "", pslot_refusal.rva[i]);
        if (more < 0) {
            return 0;
        }
        n += more;
    }
    if (!pslot_refusal.frames && (size_t)n < capacity) {
        more = snprintf(out + n, capacity - (size_t)n, "-");
        if (more < 0) {
            return 0;
        }
        n += more;
    }
    return n;
}

static int pslot_present_text(char *out, size_t capacity) {
    int n = snprintf(out, capacity, " slot_present_skips=%lld", (long long)pslot_present_skips);
    if (n < 0 || (size_t)n >= capacity) {
        return 0;   /* 0: it did not fit */
    }
    if (!pslot_present_first.why) {
        return n;
    }
    int more = snprintf(out + n, capacity - (size_t)n, "/%llu/%u/%s/",
                        (unsigned long long)pslot_present_first.tick, pslot_present_first.slot,
                        pslot_present_first.why);
    if (more < 0) {
        return 0;
    }
    n += more;
    for (unsigned i = 0; i < pslot_present_first.frames && (size_t)n < capacity; i++) {
        more = snprintf(out + n, capacity - (size_t)n, "%s%x", i ? "," : "", pslot_present_first.rva[i]);
        if (more < 0) {
            return 0;
        }
        n += more;
    }
    if (!pslot_present_first.frames && (size_t)n < capacity) {
        more = snprintf(out + n, capacity - (size_t)n, "-");
        if (more < 0) {
            return 0;
        }
        n += more;
    }
    return (size_t)n < capacity ? n : 0;
}

/* ---- Answers outside the scope ---- */

/* Slots 49, 50, 14, 23: pure reads of slot state (assist, flight control, autopilot, highway, the smoothed
 * throttle), which scripts reach too. Outside the scope they answer slot k's last values. */
static void pslot_note_caller(unsigned slot, void *address) {
    if (pstk_scope_slot) {
        InterlockedIncrement64(&pslot_getter_in[slot]);
        return;
    }
    if (render_rng_in_slot) {
        InterlockedIncrement64(&pslot_getter_render[slot]);
        return;
    }
    InterlockedIncrement64(&pslot_getter_out[slot]);
    unsigned at = (unsigned)InterlockedIncrement(&pslot_caller_head) - 1u;
    at &= PSLOT_CALLER_RING - 1u;
    pslot_caller_ring[at].address = (uint64_t)(uintptr_t)address;
    pslot_caller_ring[at].slot = slot;
}
static int pslot_in_own_scope(unsigned k) {
    return pstk_scope_slot == k && pslot_frame_thread();
}
static unsigned char pslot_vf49(void *controller, unsigned char argument) {
    unsigned k = pslot_of(controller);
    pslot_note_caller(49, __builtin_return_address(0));
    if (!k || pslot_in_own_scope(k)) {
        return ((unsigned char (*)(void *, unsigned char))pslot_getter_orig[49])(controller, argument);
    }
    return pslots[k].assist[argument != 0];
}
static unsigned char pslot_vf50(void *controller) {
    unsigned k = pslot_of(controller);
    pslot_note_caller(50, __builtin_return_address(0));
    if (!k || pslot_in_own_scope(k)) {
        return ((unsigned char (*)(void *))pslot_getter_orig[50])(controller);
    }
    return pslots[k].agent_mode;
}
static float pslot_vf14(void *controller) {
    unsigned k = pslot_of(controller);
    pslot_note_caller(14, __builtin_return_address(0));
    if (!k || pslot_in_own_scope(k)) {
        return ((float (*)(void *))pslot_getter_orig[14])(controller);
    }
    return pslots[k].throttle;
}
static unsigned char pslot_vf23(void *controller) {
    unsigned k = pslot_of(controller);
    pslot_note_caller(23, __builtin_return_address(0));
    if (!k || pslot_in_own_scope(k)) {
        return ((unsigned char (*)(void *))pslot_getter_orig[23])(controller);
    }
    return pslots[k].no_highway;
}

/* ---- Entries run in the scope ---- */

static void pslot_vf33(void *controller, double now) {
    unsigned k = pslot_of(controller);
    if (!k && pslot_is_retired(controller)) {
        return;
    }
    if (!k) {
        pslot_async("upkeep_unknown");
        return;
    }
    pslot_slot *s = &pslots[k];
    InterlockedIncrement64(&s->upkeep);
    if (pstk_scope_slot == k && pslot_frame_thread()) {
        pslot_fn.upkeep(controller, now);
        return;
    }
    unsigned outer = 0;
    if (!pslot_call_begin(k, s, "upkeep_scope", &outer)) {
        return;
    }
    __try {
        pslot_fn.upkeep(controller, now);
    } __finally {
        pslot_call_end(k, outer, "upkeep_leave");
    }
}
static void pslot_vf34(void *controller, void *a, void *b) {
    unsigned k = pslot_of(controller);
    if (!k && pslot_is_retired(controller)) {
        return;
    }
    if (!k) {
        pslot_async("environment_unknown");
        return;
    }
    pslot_slot *s = &pslots[k];
    InterlockedIncrement64(&s->environment);
    if (pstk_scope_slot == k && pslot_frame_thread()) {
        pslot_fn.environment(controller, a, b);
        return;
    }
    unsigned outer = 0;
    if (!pslot_call_begin(k, s, "environment_scope", &outer)) {
        return;
    }
    __try {
        pslot_fn.environment(controller, a, b);
    } __finally {
        pslot_call_end(k, outer, "environment_leave");
    }
}
static void pslot_vf35(void *controller, void *a, void *b, void *c) {
    unsigned k = pslot_of(controller);
    if (!k && pslot_is_retired(controller)) {
        return;
    }
    if (!k) {
        pslot_async("owner_unknown");
        return;
    }
    pslot_slot *s = &pslots[k];
    InterlockedIncrement64(&s->owner);
    if (pstk_scope_slot == k && pslot_frame_thread()) {
        pslot_fn.owner(controller, a, b, c);
        return;
    }
    unsigned outer = 0;
    if (!pslot_call_begin(k, s, "owner_scope", &outer)) {
        return;
    }
    __try {
        pslot_fn.owner(controller, a, b, c);
    } __finally {
        pslot_call_end(k, outer, "owner_leave");
    }
}
static void pslot_vf36(void *controller, void *a, void *b, char c) {
    unsigned k = pslot_of(controller);
    if (!k && pslot_is_retired(controller)) {
        return;
    }
    if (!k) {
        pslot_async("change_unknown");
        return;
    }
    pslot_slot *s = &pslots[k];
    InterlockedIncrement64(&s->environment);
    if (pstk_scope_slot == k && pslot_frame_thread()) {
        pslot_fn.change(controller, a, b, c);
        return;
    }
    unsigned outer = 0;
    if (!pslot_call_begin(k, s, "change_scope", &outer)) {
        return;
    }
    __try {
        pslot_fn.change(controller, a, b, c);
    } __finally {
        pslot_call_end(k, outer, "change_leave");
    }
}

/* ---- The docking's questions ---- */

/* Slots 51, 52, 53: what X4's docking asks of the ship's controller (the dock's state changed, how the ship
 * docks, the reference object). They read the player's flight bank, so for C_k they run in slot k's scope. A
 * scope that cannot open leaves X4's call as it is, counted (status dockq=scoped/plain). */
static unsigned pslot_dockq_begin(void *controller) {
    const unsigned k = pslot_of(controller);
    if (!k || pslot_in_own_scope(k)) {
        return 0;
    }
    if (!pslot_enter(k)) {
        InterlockedIncrement64(&pslot_dockq_plain);
        return 0;
    }
    InterlockedIncrement64(&pslot_dockq_scoped);
    return k;
}
static void pslot_vf51(void *controller, int state) {
    const unsigned k = pslot_dockq_begin(controller);
    ((void (*)(void *, int))pslot_getter_orig[51])(controller, state);
    if (k && !pslot_leave(k)) {
        pslot_async("dock_state_leave");
    }
}
static int pslot_vf52(void *controller) {
    const unsigned k = pslot_dockq_begin(controller);
    const int mode = ((int (*)(void *))pslot_getter_orig[52])(controller);
    if (k && !pslot_leave(k)) {
        pslot_async("dock_mode_leave");
    }
    return mode;
}
static void *pslot_vf53(void *controller, void *out) {
    const unsigned k = pslot_dockq_begin(controller);
    void *answer = ((void *(*)(void *, void *))pslot_getter_orig[53])(controller, out);
    if (k && !pslot_leave(k)) {
        pslot_async("dock_reference_leave");
    }
    return answer;
}

/* ---- A contact of the ship ---- */

/* Slot 22: a contact of the controller's ship. PlayerController's answer is X4's own player's (a hard contact
 * ends that player's travel), so for C_k it runs in slot k's scope, as 51..53 do (status contact=). */
static void pslot_vf22(void *controller, void *contact, void *out) {
    const unsigned k = pslot_of(controller);
    unsigned entered = 0;
    if (k && !pslot_in_own_scope(k)) {
        entered = pslot_enter(k) ? k : 0;
        InterlockedIncrement64(entered ? &pslot_contact_scoped : &pslot_contact_plain);
    }
    __try {
        ((void (*)(void *, void *, void *))pslot_getter_orig[22])(controller, contact, out);
    } __finally {
        if (entered && !pslot_leave(entered)) {
            pslot_async("contact_leave");
        }
    }
}

/* ---- The authority test ---- */

/* d8dd50 (pnat's authority patch): C_k outside its own scope answers from its
 * snapshot; the canonical controller from its own while a slot scope is open. */
static int pslot_authority(void *controller, unsigned char *answer) {
    unsigned k = pslot_of(controller);
    unsigned char *ship = NULL, flag = 0, global;
    if (!pslot_armed || !controller) {
        return 0;
    }
    if (!k && pslot_is_retired(controller)) {
        *answer = 1;
        return 1;
    }
    if (k) {
        if (pstk_scope_slot == k && pslot_frame_thread()) {
            return 0;
        }
        global = pslots[k].authority;
    } else if (controller == pnat_controller && pstk_scope_slot) {
        global = pslot_g1;
    } else {
        return 0;
    }
    if (global) {
        *answer = 1;
        return 1;
    }
    *answer = !read_local((unsigned char *)controller + 0x28, &ship, 8) || !ship ||
              !read_local(ship + 0xd1, &flag, 1) || !flag;
    return 1;
}

/* Pilot slots, part: the seated slots' updates, run where X4 runs its own player's in the frame. Their state
 * and the two sites' numbers: update_state.h. */

/* ---- The slots' updates ---- */

/* The seat's ship died earlier in this frame (pilot_death): gone from the registry, its hull at zero, or its
 * life byte no longer 0 (a script's destroy order leaves the hull whole), the same frame on every client.
 * What would run in the seat's frame skips it; the next pass ends the seat or the walk. */
static int pslot_ship_dying(const pslot_slot *s) {
    double hull = 1.0;
    unsigned char gone = 0;
    if (!pdeath_armed) {
        return 0;
    }
    if (!s->ship) {
        unsigned char life = 1, in = 0;
        const unsigned char *at = pslot_at(s);
        if (!s->seated || !s->walking) {
            return 0;
        }
        return !at || !x4_component_read_lifecycle_at(at, &life, 1) || life ||
               !x4_component_read_in_universe_at(at, &in, 1) || !in;
    }
    return !pdeath_find || pdeath_find(pdeath_map, s->runtime, 4) != s->ship ||
           (x4_component_read_lifecycle_at(s->ship, &gone, 1) && gone) ||
           (read_local(s->ship + PDEATH_HULL, &hull, 8) && fabs(hull) < PDEATH_HULL_EPSILON);
}
static int pslot_controller_has(unsigned char *ship, int cls, const void *which);
static void pslot_update_slots(double now) {
    pt_parked_moves(); /* sector loading on: the Moves of the players whose body is not in the tree */
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        pslot_slot *s = &pslots[k];
        if (!s->seated || s->walking || s->docked || !s->controller) {
            continue; /* on foot: no PlayerController, its FPC updates at 9fe604; docked: none either */
        }
        if (pslot_ship_dying(s)) {
            continue; /* its ship died earlier in this frame: the next pass ends the seat */
        }
        /* X4 ended the seat earlier in this frame (its controller deleted): the next pass sees to it. */
        if (pslot_controller_has(s->ship, 0, s->controller) != 1) {
            InterlockedIncrement64(&pslot_update_orphans);
            continue;
        }
        if (!pslot_enter(k)) {
            pslot_async("update_scope");
            return;
        }
        InterlockedIncrement64(&s->updates);
        int left = 0;
        __try {
            pslot_fn.update(s->controller, now);
        } __finally {
            left = pslot_leave(k);
        }
        if (!left) {
            pslot_async("update_leave");
            return;
        }
    }
}
/* The call at 9fe2d7: the canonical update, then every seated slot in its scope. */
static void pslot_update(void *controller, double now) {
    pslot_fn.update(controller, now);
    memcpy(&pslot_hook_now, &now, 8);
    InterlockedIncrement64(&pslot_hook_calls);
    if (!pslot_frame_thread() || pstk_scope_slot) {
        pslot_async("update_outside_frame");
        return;
    }
    pslot_update_tick = stats.issued;
    InterlockedIncrement64(&pslot_updates);
    pslot_update_slots(now);
}

/* ---- The lookup before the update ---- */

/* The re-pointed lookup (update_state.h): X4's answer; when it is none, the slots' updates with the frame's
 * time. */
static void *pslot_lookup(void *key) {
    void *controller = pnat_fn.controller(key);
    if (!controller && pslot_frame_thread() && !pstk_scope_slot) {
        double now = 0;
        if (pnat_fn.time(&now)) {
            pslot_update_tick = stats.issued;
            InterlockedIncrement64(&pslot_lookup_empty);
            memcpy(&pslot_hook_now, &now, 8);
            pslot_update_slots(now);
        }
    }
    return controller;
}
