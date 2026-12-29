/* Pilot stock, part: this client's input dispatch in stock mode, from the local run on (kept C). */

/* X4's view keys: cockpit, outside and back, target, free camera, the pad's change of view (0x122c070). */
static int pstk_view_key(unsigned kind, int id) {
    return kind == PSTK_ACTION && (id == 0xb4 || id == 0xb5 || id == 0xb6 || id == 0x106 || id == 0x13e);
}
/* X4's direct mouse steering (key 0x144 turns it on): ranges 0x1d yaw, 0x1e pitch, 0x1f roll and 0x20, the adaptive one,
 * leave the mouse's way at 0x2f4b744..74c, and X4's cursor read uses it up. A presenting client's handler runs in the scope,
 * which puts those bytes back (they are a device's): without this copy players 2..N steered with a mouse that never moved.
 * kept: ranges taken out of a scope; read: this client's cursor reads in direct mode with a way to turn. */
static float pstk_direct[3];
static volatile LONG64 pstk_direct_kept, pstk_direct_read;
static void pstk_direct_swap(void) {
    volatile float *way = PNAT_F32(0x2f4b744);
    for (unsigned i = 0; i < 3; i++) {
        const float was = way[i];
        way[i] = pstk_direct[i];
        pstk_direct[i] = was;
    }
}
static void pstk_local_walk(unsigned kind, unsigned char *map, int id, uint32_t value, int scoped) {
    const int direct = scoped && kind == PSTK_RANGE && id >= 0x1d && id <= 0x20;
    if (direct) {
        pstk_direct_swap();
    }
    pstk_walk(map + 0x40 * kind, kind, id, value);
    if (direct) {
        pstk_direct_swap();
        InterlockedIncrement64(&pstk_direct_kept);
    }
}
/* A presentation id through every handler X4 holds for it, as this client's own (in a presenting
 * client's scope). */
static void pstk_local_run(unsigned kind, unsigned char *map, int id, uint32_t value) {
    int presented = pres_local_enter();
    const int fly = kind == PSTK_ACTION && id == PSTK_KEY_AUTO_ROLL;
    if (fly) {
        pstk_fly_show(); /* X4's handler turns this PC's own choice and says what it is now */
    }
    LONG volatile *talk = NULL; /* another player's conversation does not keep this player's view */
    const LONG state = pstk_view_key(kind, id)
                               ? cvo_talk_aside_view(pstk_capturing ? pstk_capture_slot : 1u, &talk)
                               : 0;
    InterlockedIncrement(&uirep_dispatch_depth);
    pstk_local_walk(kind, map, id, value, presented);
    InterlockedDecrement(&uirep_dispatch_depth);
    cvo_talk_back(talk, state);
    if (fly) {
        pstk_fly_shown(); /* at once: the ships are flown behind this in the same step */
    }
    pres_local_leave(presented);
}
/* Same, skipping one simulation-only handler (e.g. X4's walking range handler on mouselook). */
static void pstk_local_run_without(unsigned kind, unsigned char *map, int id, uint32_t value,
                                   const void *skip) {
    int presented = pres_local_enter();
    pnat_node *upper = NULL, *n = pnat_first((pnat_node *)(map + 0x40 * kind), id, &upper);
    InterlockedIncrement(&uirep_dispatch_depth);
    while (n && n != upper) {
        pnat_node *next = pnat_next(n);
        if (n->handler != skip) {
            pstk_call(n->handler, kind, id, value);
        }
        n = next;
    }
    InterlockedDecrement(&uirep_dispatch_depth);
    pres_local_leave(presented);
}

/* ---- Mouselook while walking ---- */

/* Mouselook with pilot_foot live: presentation handlers run locally without X4's walking range handler
 * (which writes X4's global walking bank even with FIRST_PERSON off); the walking part rides the replay. */
static void pstk_dispatch_split(unsigned char *map, int id, uint32_t value) {
    if (!pfoot_split_now()) { /* no FIRST_PERSON context active: presentation only, never dirty PFOOT_BANK */
        if (pstk_engages(PSTK_RANGE, value) && !pstk_takes(PSTK_RANGE)) {
            InterlockedIncrement64(&pstk_local_unfocused);
            return;
        }
        pstk_local_note(PSTK_RANGE, id, 0);
        if (pres_slot && pilot_slots[pres_slot - 1].dead && !pres_has_seat()) {
            InterlockedIncrement64(&pstk_dropped);
            return;
        }
        pstk_local_run_without(PSTK_RANGE, map, id, value, pfoot_handler_ptrs[1]);
        return;
    }
    if (pstk_engages(PSTK_RANGE, value) && !pstk_takes(PSTK_RANGE)) {
        InterlockedIncrement64(&pstk_local_unfocused); /* the camera's part: focus rule */
    } else {
        pstk_local_run_without(PSTK_RANGE, map, id, value, pfoot_handler_ptrs[1]);
    }
    InterlockedIncrement64(&pfoot_split_local);
    /* slot 1's, or this client's own walking slot's */
    if (pstk_capturing && (pstk_capture_slot == 1 || pfoot_own_walking())) {
        float f;
        memcpy(&f, &value, 4);
        if (!isfinite(f)) {
            InterlockedIncrement64(&pstk_dropped);
            return;
        }
        if (pstk_engages(PSTK_RANGE, value) && !pstk_takes(PSTK_RANGE)) {
            InterlockedIncrement64(&pstk_unfocused);
            return;
        }
        if (pstk_engages(PSTK_RANGE, value) && !pfoot_look_record()) {
            return; /* its own device state decides here, not in the update */
        }
        if (pflook_note((unsigned)id, value) || pstk_record_event(PSTK_RANGE, (unsigned)id, value)) {
            InterlockedIncrement64(&pfoot_split_recorded);
        }
    }
}

/* ---- The pad's steering axis ---- */

/* The steering axis a pad sends: X4's handler makes STEERING_PRIMARY (0x15) or SECONDARY (0x16) the yaw or
 * the roll axis by the player's settings and the ship's steering mode. The owner's client makes the same
 * choice and records the axis it gives (STEERING_YAW 1 or STEERING_ROLL 3), so every client replays it as it
 * is. Slot k's mode is its stored bank's and its toggle its own player's. */
static unsigned char pstk_axis_drives[2]; /* the axis each range drives now */
/* pstk_cursor_own: cursor calls that had the own slot's mode or toggle in place of player 1's other one */
static volatile LONG64 pstk_axis_recorded, pstk_axis_zeroed, pstk_cursor_own;
static unsigned pstk_axis_of(int id, int adaptive, unsigned char toggle, unsigned char mode) {
    const int yaw = adaptive ? mode != toggle : !toggle;
    return yaw == (id == PSTK_AXIS_PRIMARY) ? PSTK_AXIS_YAW : PSTK_AXIS_ROLL;
}
static int pstk_axis_inverted(const unsigned char *input, int axis) {
    unsigned char *node = NULL;
    int id = 0, found = 0;
    if (!read_local(input + PSTK_STEER_INVERTED + 8, &node, 8)) {
        return 0;
    }
    for (unsigned steps = 0; node && steps < 64; steps++) {
        if (!read_local(node + 0x1c, &id, 4)) {
            return 0;
        }
        if (id == axis) {
            found = 1;
        }
        if (!read_local(node + (id < axis ? 0x10 : 8), &node, 8)) {
            return found;
        }
    }
    return found;
}
/* Slot's own steering mode and axis toggle (player 1's: the image's bank and X4's player). */
static void pstk_steer_own(unsigned slot, unsigned char *mode, unsigned char *toggle) {
    unsigned char *player = slot >= 2 ? pslot_own_player(slot) : pnat_player();
    if (slot < 2 || !pslot_bank_u8(slot, PSTK_STEER_MODE, mode)) {
        *mode = *PNAT_U8(PSTK_STEER_MODE);
    }
    if (!player || !read_local(player + PSTK_STEER_TOGGLE, toggle, 1)) {
        *toggle = 0;
    }
}
static void pstk_axis_dispatch(int id, uint32_t value) {
    unsigned char *input = NULL, adaptive[3] = {0}, mode = 0, toggle = 0;
    float f;
    memcpy(&f, &value, 4);
    if (!pstk_capturing) {
        InterlockedIncrement64(&pstk_dropped);
        return;
    }
    if (!isfinite(f) || !read_local(X4B(pnat_base, PNAT_INPUT), &input, 8) || !input ||
        !read_local(input + 0x9129, adaptive, 3)) {
        InterlockedIncrement64(&pstk_dropped);
        return;
    }
    if (pstk_engages(PSTK_RANGE, value) && !pstk_takes(PSTK_RANGE)) {
        InterlockedIncrement64(&pstk_unfocused);
        return;
    }
    pstk_steer_own(pstk_capture_slot, &mode, &toggle);
    const unsigned i = id == PSTK_AXIS_SECONDARY,
                   axis = pstk_axis_of(id, adaptive[0] || adaptive[2], toggle, mode),
                   was = pstk_axis_drives[i];
    if (was && was != axis && pstk_axis_drives[!i] != was && pstk_record_event(PSTK_RANGE, was, 0)) {
        InterlockedIncrement64(&pstk_axis_zeroed);
    }
    pstk_axis_drives[i] = (unsigned char)axis;
    if (f != 0.0f && pstk_axis_inverted(input, (int)axis)) {
        f = -f;
    }
    memcpy(&value, &f, 4);
    if (pstk_record_event(PSTK_RANGE, axis, f == 0.0f ? 0 : value)) {
        InterlockedIncrement64(&pstk_axis_recorded);
    }
}

/* ---- The dispatch ---- */

/* Normalize a captured lever before deciding whether the input engages and requires focus. */
static void pstk_dispatch_record(unsigned kind, int id, uint32_t value) {
    if (pstk_capturing && kind == PSTK_RANGE) {
        float f;
        memcpy(&f, &value, 4);
        if (!isfinite(f)) {
            InterlockedIncrement64(&pstk_dropped);
            return;
        }
        if (id == PSTK_THROTTLE_AXIS) {
            value = pstk_throttle_record(value);
        }
    }
    if (pstk_capturing && pstk_engages(kind, value) && !pstk_takes(kind)) {
        InterlockedIncrement64(&pstk_unfocused);
        return;
    }
    if (pstk_capturing && kind == PSTK_ACTION && cvo_key_kept(pstk_capture_slot, (unsigned)id)) {
        return; /* sector loading on: this PC's conversation keeps the player seated */
    }
    if (pstk_capturing && kind == PSTK_ACTION && id == (int)PSTK_ACTION_SETA && seta_start_kept()) {
        return; /* sector loading on: X4 refuses the start for something in this PC's world */
    }
    if (pstk_capturing) {
        itime_mark(ITIME_KEYS, stats.issued);
        pstk_record_event(kind, (unsigned)id, value);
    } else {
        InterlockedIncrement64(&pstk_dropped);
    }
}

/* True when every handler X4 holds for (kind, id) is the weapon-groups handler (0xaf1db0). */
static int pstk_wgroup_only(unsigned char *map, unsigned kind, int id) {
    const void *wg = pstk_handler_ptrs[PSTK_WGROUP_HANDLER];
    if (!wg || !map) {
        return 0;
    }
    pnat_node *upper = NULL, *n = pnat_first((pnat_node *)(map + 0x40 * kind), id, &upper);
    if (!n || n == upper) {
        return 0;
    }
    for (; n != upper; n = pnat_next(n)) {
        if (n->handler != wg) {
            return 0;
        }
    }
    return 1;
}
/* The last key or button X4 handed over, taken or not, never which letter: a report tells 'nothing was pressed' from
 * 'the key got lost' by it. In text mode X4 drops nearly every key before this (X4's window procedure). */
static volatile LONG64 pstk_keys_handed;
static uint64_t pstk_key_tick;
static unsigned pstk_key_kind;
static int pstk_key_id;
static void pstk_key_note(unsigned kind, int id, uint32_t value) {
    if (kind != PSTK_RANGE && pstk_engages(kind, value) && pnat_is_live()) {
        pstk_key_tick = stats.issued;
        pstk_key_kind = kind;
        pstk_key_id = id;
        InterlockedIncrement64(&pstk_keys_handed);
    }
}
/* X4's text mode (ActivateDirectInput): a text field has the keyboard. */
static int pstk_text_mode(void) {
    unsigned char *input = NULL, is_on = 0;
    return pnat_base && read_local(X4B(pnat_base, PNAT_INPUT), (void *)&input, 8) && input &&
           read_local(input + 0x9065, &is_on, 1) && is_on;
}
/* A dispatch on this client: presentation ids run (a presenting client acts as its own slot's player), replay
 * ids are recorded (the capturing client) or dropped, refused ids are logged. map: the dispatcher's
 * argument. */
static void pstk_dispatch(unsigned kind, unsigned char *map, int id, uint32_t value) {
    pstk_key_note(kind, id, value);
    if (pstk_key_closed(kind, id) && pnat_is_live()) { /* a key this session closes */
        pnat_refuse(kind, id, 1);
        return;
    }
    if (pfoot_armed && pnat_is_live() && pfoot_id(kind, id) == PFOOT_SPLIT_ID) {
        pstk_dispatch_split(map, id, value);
        return;
    }
    if (pnat_is_live() && mfs_key_replayed(kind, id)) { /* a cutscene's key */
        (void)mfs_key_local(map, id, 0);
        return;
    }
    if (kind == PSTK_RANGE && (id == PSTK_AXIS_PRIMARY || id == PSTK_AXIS_SECONDARY) && pnat_is_live()) {
        pstk_axis_dispatch(id, value);
        return;
    }
    unsigned verdict =
            pnat_is_live() ? pstk_verdict_slot(kind, id, pstk_capturing ? pstk_capture_slot : 1) : PSTK_LOCAL;
    if (verdict == PSTK_LOCAL) {
        if (pstk_engages(kind, value) && !pstk_takes(kind)) { /* the focus rule; a release runs */
            InterlockedIncrement64(&pstk_local_unfocused);
            return;
        }
        pstk_local_note(kind, id, 0);
        /* A presenting client whose slot is dead, not in a suit: no player to act as (X4's is slot 1's). */
        if (pres_slot && pilot_slots[pres_slot - 1].dead && !pres_has_seat()) {
            InterlockedIncrement64(&pstk_dropped);
            return;
        }
        pstk_local_run(kind, map, id, value);
        return;
    }
    if (verdict == PSTK_REFUSE) {
        int shown = kind == PSTK_ACTION ? 1 : kind == PSTK_STATE ? (int)value : 0;
        if (kind == PSTK_RANGE) {
            float f;
            memcpy(&f, &value, 4);
            shown = fabsf(f) >= 0.1f ? (f > 0 ? 1 : -1) : 0;
        }
        /* Fire never runs in X4's own path here: with pilot fire its held state rides the record. */
        pnat_fire_input(kind, id, shown != 0);
        if (pfoot_armed && pfoot_id(kind, id) == PFOOT_REFUSE_ID) {
            InterlockedIncrement64(&pfoot_refused_pick);
        }
        if (pfire_armed && pstk_is_fire(kind, id)) {
            return;
        }
        pnat_refuse(kind, id, shown);
        return;
    }
    /* Do not capture weapon-group keys while a local UI menu is open: stock X4 ignores them there. */
    if (pstk_capturing && pstk_wgroup_only(map, kind, id)) {
        unsigned char *ui_flag = pstk_wgroup_ui_flag();
        if (ui_flag && *ui_flag) {
            return;
        }
    }
    pstk_dispatch_record(kind, id, value);
}
