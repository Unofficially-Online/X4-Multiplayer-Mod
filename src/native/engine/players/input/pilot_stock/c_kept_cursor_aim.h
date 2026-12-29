/* Pilot stock, part: cursor steering and the guns' aim from the replayed record, inside X4's own calls. */

/* ---- Cursor steering ---- */

/* X4's cursor steering in stock mode, every client, inside this frame's PlayerController update: X4's body
 * runs (the capturing client keeps its outputs for the record), then the update reads this tick's replayed
 * values (zero before the first replayed record). With adaptive mouse steering the body asks the ship's
 * steering mode and the player's axis toggle: a client of slot 2..N gets its own slot's for the call. */
static void pfresh_note(void *controller); /* players/input/pilot_fresh.h */
/* X4's direct mouse steering is what its cursor read does now (0xdd240, and cursor steering, 0xdd200, is not). */
static int pstk_direct_mode(void) {
    unsigned char *input = NULL, b[0x10], over = 0; /* b: +0x9053..+0x9062 */
    return read_local(X4B(pnat_base, PNAT_INPUT), &input, 8) && input &&
           read_local(input + 0x9053, b, sizeof(b)) && read_local(input + 0x9128, &over, 1) && !b[3] &&
           !b[4] && b[5] && b[0xf] && (!b[6] || over);
}
static void pstk_cursor_run(void *controller, unsigned scope) {
    volatile unsigned char *flight = PNAT_U8(PNAT_FLIGHT);
    unsigned char was = *flight;
    int window = pstk_capturing && pstk_local_active == 1 && !was && !scope;
    if (window) {
        *flight = 1;
    }
    unsigned char *player = NULL, mode = 0, toggle = 0, mode_was = 0, toggle_was = 0;
    const int own = pstk_capturing && pstk_capture_slot >= 2 && !scope &&
                    pslot_bank_u8(pstk_capture_slot, PSTK_STEER_MODE, &mode) &&
                    (player = pnat_player()) != NULL &&
                    read_local(player + PSTK_STEER_TOGGLE, &toggle_was, 1);
    if (own) {
        pstk_steer_own(pstk_capture_slot, &mode, &toggle);
        mode_was = *PNAT_U8(PSTK_STEER_MODE);
        *PNAT_U8(PSTK_STEER_MODE) = mode;
        player[PSTK_STEER_TOGGLE] = toggle;
        if (mode != mode_was || toggle != toggle_was) {
            InterlockedIncrement64(&pstk_cursor_own);
        }
    }
    /* Direct mouse steering, in the read the record takes: from this client's own way of the mouse, and X4's ramp goes on
     * from its own last value (there stands what the last step replayed: six steps old, or another player's). */
    const int direct = pstk_capturing &&
                       (!scope || (scope == pstk_capture_slot && !pstk_cursor_live_set)) && pstk_direct_mode();
    const int kept = direct && pstk_capture_slot >= 2;
    if (kept) {
        pstk_direct_swap();
    }
    if (direct) {
        volatile float *out = PNAT_F32(0x2f4b738), *way = PNAT_F32(0x2f4b744);
        for (unsigned i = 0; i < 3; i++) {
            out[i] = pstk_cursor_live[i];
        }
        if (way[0] != 0.0f || way[1] != 0.0f || way[2] != 0.0f) {
            InterlockedIncrement64(&pstk_direct_read);
        }
    }
    __try {
        pnat_fn.cursor_original(controller);
    } __finally {
        if (kept) {
            pstk_direct_swap();
        }
        if (window) {
            *flight = was;
        }
        if (own) {
            *PNAT_U8(PSTK_STEER_MODE) = mode_was;
            player[PSTK_STEER_TOGGLE] = toggle_was;
        }
    }
}
static void pstk_cursor(void *controller) {
    InterlockedIncrement64(&pstk_cursor_calls);
    unsigned scope = pstk_scope_slot;
    pstk_cursor_run(controller, scope);
    if (!scope) {
        pfresh_note(controller);
    }
    volatile float *out = PNAT_F32(0x2f4b738);
    /* The local device: in the canonical update, with the focus only (else neutral); with no canonical update
     * this tick (slot 1 walking or between ships), in this client's own slot's scope. */
    if (pstk_capturing && (!scope || (scope == pstk_capture_slot && !pstk_cursor_live_set))) {
        const int focused = pstk_focused();
        for (unsigned i = 0; i < 3; i++) {
            pstk_cursor_live[i] = focused ? out[i] : 0.0f;
        }
        pstk_cursor_live_set = 1;
        itime_mark(ITIME_MOUSE, stats.issued);
        if (!focused) {
            InterlockedIncrement64(&pstk_cursor_unfocused);
        }
    }
    int replay;
    const float *source;
    if (scope >= 2) {
        const pstk_slot_frame *f = &pstk_slot_frames[scope - 1];
        replay = f->tick && f->tick == stats.issued && (f->r.flags & PSTK_FLAG_CURSOR);
        source = f->r.cursor;
    } else {
        replay = pstk_cursor_tick && pstk_cursor_tick == stats.issued;
        source = pstk_cursor_replay;
    }
    for (unsigned i = 0; i < 3; i++) {
        out[i] = replay ? source[i] : 0.0f;
    }
}

/* ---- The guns' aim ---- */

/* Own options (pstk_own_options): around X4's aim the options it reads are the record's
 * decisions, not this PC's (each player's own): the aim assist words both 1 or 0 by the record's
 * assist bit, the fire-at-cursor byte by its manual bit, "shoot at the cursor" off; the PC's own
 * values are put back after the call. */
enum { PSTK_OWN_BYTES = 10 };
static void pstk_own_place(unsigned char **words, unsigned char **fire_cursor, unsigned char **force) {
    *words = X4B(pnat_base, X4_RVA_OPTIONS_OPTION_AIM_ASSIST);
    *fire_cursor = X4B(pnat_base, X4_RVA_PLAYER_CONTROLLER_INPUT_FIRE_AT_CURSOR);
    *force = X4B(pnat_base, X4_RVA_OPTIONS_OPTION_FORCE_SHOOT_AT_CURSOR);
}
static void pstk_own_scope(unsigned char bits, unsigned char saved[PSTK_OWN_BYTES]) {
    unsigned char *words, *fire_cursor, *force;
    pstk_own_place(&words, &fire_cursor, &force);
    memcpy(saved, words, 8);
    saved[8] = *fire_cursor;
    saved[9] = *force;
    const uint32_t mode = (bits & PAIM_STEER_ASSIST) ? 1u : 0u, both[2] = {mode, mode};
    memcpy(words, both, 8);
    *fire_cursor = (bits & PAIM_STEER_MANUAL) ? 1u : 0u;
    *force = 0;
}
static void pstk_own_scope_end(const unsigned char saved[PSTK_OWN_BYTES]) {
    unsigned char *words, *fire_cursor, *force;
    pstk_own_place(&words, &fire_cursor, &force);
    memcpy(words, saved, 8);
    *fire_cursor = saved[8];
    *force = saved[9];
}

/* PlayerShootController's aim (vtable slot 21) on every client, from the first pass to stop+1: X4's call runs
 * on this tick's replayed aim (or the neutral one) and the four camera fields are put back after it. A call
 * from another thread (a presentation reader) or inside a slot scope gets X4's own result, counted. */
static unsigned char pstk_aim(void *controller, float *first, float *second, void *space, void *weapon,
                              void *transform, float a7, float a8, unsigned char a9, unsigned char a10,
                              unsigned char a11, unsigned char a12, unsigned char a13) {
    InterlockedIncrement64(&pstk_aim_calls);
    if (!InterlockedCompareExchange(&pstk_aim_on, 0, 0)) {
        return pstk_fn.aim(controller, first, second, space, weapon, transform, a7, a8, a9, a10, a11, a12,
                           a13);
    }
    if (GetCurrentThreadId() != ui_thread) {
        InterlockedIncrement64(&pstk_aim_foreign);
        return pstk_fn.aim(controller, first, second, space, weapon, transform, a7, a8, a9, a10, a11, a12,
                           a13);
    }
    if (pstk_scope_slot) {
        InterlockedIncrement64(&pstk_aim_scoped);
        return pstk_fn.aim(controller, first, second, space, weapon, transform, a7, a8, a9, a10, a11, a12,
                           a13);
    }
    unsigned char *player = pnat_player(), *ship = pstk_ship_of(player),
                  *zone = player && pstk_fn.zone ? pstk_fn.zone(player) : NULL;
    volatile unsigned char *input = NULL;
    if (!read_local(X4B(pnat_base, PNAT_INPUT), (void *)&input, 8) || !player || !ship || !zone || !input ||
        !pstk_fn.transform) {
        /* A dying or dead slot 1: X4's player may be between ships. */
        int dying = pilot_slots[0].dead;
        double hull = 1.0;
        if (!dying && pdeath_armed && pilot_slots[0].found) {
            dying = read_local(pilot_slots[0].found + PDEATH_HULL, &hull, 8) &&
                    fabs(hull) < PDEATH_HULL_EPSILON;
        }
        /* Slot 1 off its seat (pilot_foot): no ship of the player's to aim from; X4's own answer, counted. */
        if (!dying && pfoot_walking()) {
            InterlockedIncrement64(&pfoot_aim_off_seat);
            return pstk_fn.aim(controller, first, second, space, weapon, transform, a7, a8, a9, a10, a11, a12,
                               a13);
        }
        if (!dying) {
            pstk_async_fail("stock_aim_resolve");
        }
        return pstk_fn.aim(controller, first, second, space, weapon, transform, a7, a8, a9, a10, a11, a12,
                           a13);
    }
    float p[3] = {0.0f, 0.0f, PSTK_AIM_NEUTRAL}, t[16], q[4] = {0.0f, 0.0f, 0.0f, 0.0f}, valid = 1.0f,
          saved_distance = 0.0f;
    unsigned char steer = 0, bits = 0;
    if (pstk_aim_tick && pstk_aim_tick == stats.issued && pstk_aim_valid_replay) {
        memcpy(p, pstk_aim_replay, sizeof(p));
        steer = pstk_aim_steer_replay & 1u;
        bits = pstk_aim_steer_replay;
    } else {
        InterlockedIncrement64(&pstk_aim_neutral);
    }
    pstk_identity(t);
    pstk_fn.transform(ship, t, zone, 0);
    pstk_apply(t, p, q);
    unsigned char saved_point[16], saved_picked[8], saved_steer = input[0x9053];
    memcpy(saved_point, player + 0x6c60, 16);
    memcpy(&saved_distance, player + 0x6c80, 4);
    memcpy(saved_picked, player + 0x6c88, 8);
    memcpy(player + 0x6c60, q, 16);
    memcpy(player + 0x6c80, &valid, 4);
    memcpy(player + 0x6c88, &player, 8);
    input[0x9053] = steer;
    unsigned char saved_options[PSTK_OWN_BYTES];
    const int own = pstk_own_options;
    if (own) {
        pstk_own_scope(bits, saved_options);
    }
    unsigned char result =
            pstk_fn.aim(controller, first, second, space, weapon, transform, a7, a8, a9, a10, a11, a12, a13);
    if (own) {
        pstk_own_scope_end(saved_options);
    }
    memcpy(player + 0x6c60, saved_point, 16);
    memcpy(player + 0x6c80, &saved_distance, 4);
    memcpy(player + 0x6c88, saved_picked, 8);
    input[0x9053] = saved_steer;
    InterlockedIncrement64(&pstk_aim_replaced);
    return result;
}
