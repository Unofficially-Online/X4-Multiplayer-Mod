/* UI replay, part: travel: activity starts and stops, the adapter for slots 2..N, the menu hold. */

#ifndef X4MP_RUST_UI_REPLAY /* this part's C; Rust: src/native/rust/engine/presentation/ui/replay */
/* ---- Travel: the two functions every activity start and stop ends in ---- */

/* StartPlayerActivity, StopPlayerActivity and the action handler d86c80 all end in 0x9fd120 / 0x9fd330. */

static int uirep_activity_valid(unsigned slot, int activity, int stop) {
    if (activity == UIREP_ACTIVITY_TRAVEL) {
        return 1;
    }
    /* SETA starts only with session/seta.h (every player asks, the gate sets one speed); else nobody's */
    if (activity == UIREP_ACTIVITY_SETA && !stop && !seta_armed) {
        return 0;
    }
    /* slots 2+: the adapter below has travel, the long-range scan with presentation/ui/scan_long.h, the scan
     * mode with presentation/ui/scan_mode.h, SETA with session/seta.h */
    if (slot >= 2) {
        return (activity == 2 && scl_armed) || (activity == 3 && scm_armed) ||
               (activity == UIREP_ACTIVITY_SETA && seta_armed);
    }
    return activity >= (stop ? 0 : 1) && activity <= UIREP_ACTIVITY_MAX;
}
/* Diagnostics: the last activity starts and stops this client captured (c), let X4 run at once (s), or the
 * autopilot's (a: 0x51 start, 0x52 stop), with the scope slot and the image return addresses above the hook.
 * UI_REPLAY_STATUS act=tick:kind:op*16+activity:scope:frames;... (only what fits). */
static uirep_act_row uirep_act_rows[UIREP_ACT_ROWS];
static unsigned uirep_act_head;
static unsigned uirep_route_unwind(CONTEXT *c, const unsigned char *base, uint32_t *frames,
                                   unsigned capacity);
static void uirep_act_note(char kind, unsigned op, int activity) {
    uirep_act_row *r = &uirep_act_rows[uirep_act_head++ % UIREP_ACT_ROWS];
    r->tick = stats.issued;
    r->kind = kind;
    r->what = op * 16u + (unsigned)(activity & 15);
    r->scope = pstk_scope_slot;
    r->count = 0;
    if (!pnat_base) {
        return;
    }
    __try {
        CONTEXT c;
        RtlCaptureContext(&c);
        r->count = uirep_route_unwind(&c, pnat_base, r->frames, UIREP_ACT_FRAMES);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        r->count = 0;
    }
}
static int uirep_act_text(char *out, size_t capacity) {
    int n = 0;
    const unsigned first = uirep_act_head > UIREP_ACT_ROWS ? uirep_act_head - UIREP_ACT_ROWS : 0;
    for (unsigned i = first; i < uirep_act_head && n >= 0 && (size_t)n < capacity; i++) {
        const uirep_act_row *r = &uirep_act_rows[i % UIREP_ACT_ROWS];
        int more = snprintf(out + n, capacity - (size_t)n, "%s%llu:%c:%x:%u:", i == first ? " act=" : ";",
                            (unsigned long long)r->tick, r->kind, r->what, r->scope);
        if (more < 0) {
            return 0;
        }
        n += more;
        for (unsigned j = 0; j < r->count && j < UIREP_ACT_FRAMES && (size_t)n < capacity; j++) {
            more = snprintf(out + n, capacity - (size_t)n, "%s%x", j ? "," : "", r->frames[j]);
            if (more < 0) {
                return 0;
            }
            n += more;
        }
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}
#ifdef X4_RUST_BRIDGE
extern void x4sown_menu_pressed(uint32_t on); /* perf/sector_owner/menu_word.rs: a menu right behind it knows of it */
#else
static void x4sown_menu_pressed(uint32_t on) {
    (void)on;
}
#endif
static void uirep_activity_capture(unsigned op, int activity, unsigned char flag) {
    uirep_act_note('c', op, activity);
    if (!uirep_activity_valid(stats.slot, activity, op == UIREP_OP_ACTIVITY_STOP)) {
        uirep_note_refusal(uirep_op_name(op), "activity");
        return;
    }
    if (op == UIREP_OP_ACTIVITY_START && activity == UIREP_ACTIVITY_SETA && seta_start_kept()) {
        return; /* sector loading on: X4 refuses the start for something in this PC's world */
    }
    if (activity == UIREP_ACTIVITY_TRAVEL) {
        x4sown_menu_pressed(op == UIREP_OP_ACTIVITY_START);
    }
    unsigned char data[2] = {(unsigned char)activity, flag != 0};
    uirep_push(op, data, 2);
}
static int uirep_drive_active(void *ship) {
    void *drive = NULL;
    unsigned char active = 0;
    uirep_fn.drive(ship, &drive);
    return drive && read_local((unsigned char *)drive + UIREP_DRIVE_ACTIVE, &active, 1) && active;
}
/* players/input/pilot_stock.h's menu hold: slot k sits at its controls (seated, not on foot, its ship and
 * player there) with the travel activity or its ship's travel drive running. Read inside slot k's scope (its
 * SPACE edge's replay). */
static int (*uirep_menu_hold_test)(unsigned k);
static int uirep_menu_hold_travel(unsigned k) {
    if (uirep_menu_hold_test) {
        return uirep_menu_hold_test(k);
    }
    if (k < 2 || k > PILOT_SLOTS) {
        return 0;
    }
    const pslot_slot *s = &pslots[k];
    int activity = 0;
    if (!s->seated || s->walking || !s->ship || !s->player || pilot_slots[k - 1].dead) {
        return 0;
    }
    if (!read_local(s->player + UIREP_PLAYER_ACTIVITY, &activity, 4)) {
        return 0;
    }
    return activity == UIREP_ACTIVITY_TRAVEL || (uirep_fn.drive && uirep_drive_active(s->ship));
}
/* The setter's own teardown comes back into the adapter through X4's activity stop: what the setter causes is
 * the setter's, counted and ignored. */
static int uirep_setter_depth;
/* The setter's ChangedPlayerActivityEvent reaches slot k's own listeners only; scripts nobody owns listen on
 * player 1. The same event goes to them as slot k's (players/slots/pilot_death.h pvehk_forward): slot k's
 * notices. Counted in PILOT_TRAVEL (activity=). */
static volatile LONG64 uirep_activity_told;
static void (*uirep_activity_tell_test)(unsigned k, const unsigned char *event);
static void uirep_activity_tell(pslot_slot *s, int before, int activity) {
    const unsigned k = (unsigned)(s - pslots);
    if (k < 2 || k > PILOT_SLOTS || activity == before || activity < 0 || activity >= 5 ||
        pstk_scope_slot != k || GetCurrentThreadId() != ui_thread) {
        return;
    }
    int now_activity = 0;
    memcpy(&now_activity, s->player + UIREP_PLAYER_ACTIVITY, 4);
    if (now_activity != activity) {
        return; /* the setter refused it: no event */
    }
    _Alignas(16) unsigned char event[0x20];
    void *vt = X4B(pnat_base, UIREP_ACTIVITY_EVENT);
    double now = 0.0;
    memset(event, 0, sizeof(event));
    memcpy(event, &vt, 8);
    memcpy(event + 0x18, &activity, 4);
    memcpy(event + 0x1c, &before, 4);
    void **slots = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    if (slots && slots[0]) {
        read_local((unsigned char *)slots[0] + 0x300, &now, 8);
    }
    InterlockedIncrement64(&uirep_activity_told);
    if (uirep_activity_tell_test) {
        uirep_activity_tell_test(k, event);
    } else {
        pvehk_forward(k, event, now);
    }
}
static void uirep_set_activity(pslot_slot *s, int activity) {
    int before = 0;
    memcpy(&before, s->player + UIREP_PLAYER_ACTIVITY, 4);
    ++uirep_setter_depth;
    __try {
        uirep_fn.set_activity(s->player, activity);
    } __finally {
        --uirep_setter_depth;
    }
    uirep_activity_tell(s, before, activity);
}
/* md/modes.xml for travel on slot k's player: its check, then its set_player_activity. */
/* X4's travel start of slot k's ship (players/slots/pilot_travel.h) comes back here before it has finished.
 * The start waits for the routine's end, where pilot_travel hands it back (uirep_travel_resume): the setter
 * at once would start the drive a second time. */
static int uirep_travel_defer;
#endif /* X4MP_RUST_UI_REPLAY */
/* The slot whose travel start waits (players/slots/pilot_travel hands it back): C in both builds. */
static pslot_slot *uirep_travel_held;
#ifndef X4MP_RUST_UI_REPLAY
static volatile LONG64 uirep_travel_deferred;
static void uirep_adapter_start(pslot_slot *s, int activity) {
    if (uirep_setter_depth) {
        InterlockedIncrement64(&uirep_scope_nested);
        return;
    }
    if (activity == UIREP_ACTIVITY_TRAVEL && uirep_travel_defer) {
        uirep_travel_held = s;
        InterlockedIncrement64(&uirep_travel_deferred);
        return;
    }
    int current = 0;
    memcpy(&current, s->player + UIREP_PLAYER_ACTIVITY, 4);
    if (activity == current) {
        return;
    }
    if (activity == 2 &&
        scl_armed) { /* md/modes.xml's long-range scan: X4's own "can scan" test, then the activity */
        if (!scl_may_start(s->player)) {
            InterlockedIncrement64(&uirep_unavailable);
            return;
        }
        if (current) {
            uirep_set_activity(s, 0);
        }
        uirep_set_activity(s, activity);
        InterlockedIncrement64(&uirep_scope_start);
        return;
    }
    if (activity == 3 &&
        scm_armed) { /* md/modes.xml's scan mode: its one check is a ship the player sits in, or a suit */
        if (!s->ship || !s->runtime || s->walking) {
            InterlockedIncrement64(&uirep_unavailable);
            ++scm_unavailable;
            return;
        }
        if (current) {
            uirep_set_activity(s, 0);
        }
        uirep_set_activity(s, activity);
        scm_ship[s - pslots] = s->runtime;
        InterlockedIncrement64(&uirep_scope_start);
        ++scm_starts;
        return;
    }
    if (activity == UIREP_ACTIVITY_SETA &&
        seta_armed) { /* md/modes.xml's SETA: in control position, SETA available */
        if (!seta_may_start(s->player)) {
            InterlockedIncrement64(&uirep_unavailable);
            return;
        }
        if (current) {
            uirep_set_activity(s, 0);
        }
        uirep_set_activity(s, activity);
        InterlockedIncrement64(&uirep_scope_start);
        return;
    }
    if (activity != UIREP_ACTIVITY_TRAVEL) {
        InterlockedIncrement64(&uirep_scope_refused);
        return;
    }
    const int driving = uirep_drive_active(s->ship);
    if (!uirep_fn.can_travel(s->ship) && !driving) {
        InterlockedIncrement64(&uirep_unavailable);
        return;
    }
    uint64_t id = 0, autopilot = 0;
    if (read_local(s->ship + UIREP_ID, &id, 8)) {
        memcpy(s->player + UIREP_PLAYER_LAST_SHIP, &id, 8);
    }
    uirep_set_activity(s, activity);
    /* A drive running with no activity and no autopilot is a stopped autopilot's leftover: the player's key
     * ends it (travel_left=). X4 leaves it to the autopilot script, which slot k's ship may never run. */
    if (driving && !current && read_local(X4B(pnat_base, UIREP_AUTOPILOT), &autopilot, 8) && !autopilot) {
        uirep_set_activity(s, 0);
        InterlockedIncrement64(&uirep_travel_left);
        return;
    }
    InterlockedIncrement64(&uirep_scope_start);
}
static void uirep_adapter_stop(pslot_slot *s, int activity) {
    if (uirep_setter_depth) {
        InterlockedIncrement64(&uirep_scope_nested);
        return;
    }
    int current = 0;
    memcpy(&current, s->player + UIREP_PLAYER_ACTIVITY, 4);
    if (!current || activity != current) {
        return;
    }
    uirep_set_activity(s, 0);
    if (activity == 3 && scm_armed) {
        scm_ship[s - pslots] = 0;
        ++scm_stops;
    }
    InterlockedIncrement64(&uirep_scope_stop);
}
static pslot_slot *uirep_scope_of_thread(void) {
    return pstk_scope_slot >= 2 && GetCurrentThreadId() == ui_thread ? &pslots[pstk_scope_slot] : NULL;
}
static void uirep_activity_start(void *a, int activity, unsigned char flag) {
    pslot_slot *s = uirep_scope_of_thread();
    if (s) {
        uirep_adapter_start(s, activity);
        return;
    }
    if (uirep_capture_now()) {
        uirep_activity_capture(UIREP_OP_ACTIVITY_START, activity, flag);
        return;
    }
    if (!InterlockedCompareExchange(&uirep_replaying, 0, 0)) {
        uirep_act_note('s', UIREP_OP_ACTIVITY_START, activity);
    }
    InterlockedIncrement64(&uirep_passed);
    uirep_fn.start(a, activity, flag);
}
static void uirep_activity_stop(void *a, int activity, unsigned char flag) {
    pslot_slot *s = uirep_scope_of_thread();
    if (s) {
        uirep_adapter_stop(s, activity);
        return;
    }
    if (uirep_capture_now()) {
        uirep_activity_capture(UIREP_OP_ACTIVITY_STOP, activity, flag);
        return;
    }
    if (!InterlockedCompareExchange(&uirep_replaying, 0, 0)) {
        uirep_act_note('s', UIREP_OP_ACTIVITY_STOP, activity);
    }
    InterlockedIncrement64(&uirep_passed);
    uirep_fn.stop(a, activity, flag);
}
#endif /* X4MP_RUST_UI_REPLAY */
