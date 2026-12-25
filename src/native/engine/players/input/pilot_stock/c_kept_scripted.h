/* Pilot stock, part: scripted input for runs without people: record ids and local keys. */

/* ---- Record ids ---- */

/* tests: in place of X4's range dispatcher */
static void (*pstk_range_entry)(unsigned char *map, int id, float value);
/* Scripted input for the capturing client (runs without people): one control id of the replay set, recorded
 * as if X4 had dispatched it. */
static int pstk_inject(unsigned kind, unsigned id, uint32_t value) {
    /* A pad's steering axis goes in where X4's own input does: the range dispatcher (this gate's entry). */
    if (kind == PSTK_RANGE && (id == PSTK_AXIS_PRIMARY || id == PSTK_AXIS_SECONDARY)) {
        float f;
        memcpy(&f, &value, 4);
        if (!pstk_capturing || !pnat_is_live() || !pnat_input || !isfinite(f)) {
            return 0;
        }
        const int forced = pstk_focus_forced;
        const LONG64 before = pstk_axis_recorded;
        pstk_focus_forced = 1;
        (pstk_range_entry ? pstk_range_entry
                          : (void (*)(unsigned char *, int, float))(X4B(pnat_base, 0x1255ee0u)))(
                pnat_input + 0x63e0, (int)id, f);
        pstk_focus_forced = forced;
        if (pstk_axis_recorded == before) {
            return 0;
        }
        InterlockedIncrement64(&pstk_injected);
        return 1;
    }
    if (!pstk_capturing || !pnat_is_live() || kind > PSTK_RANGE || pstk_key_closed(kind, (int)id) ||
        pstk_verdict_slot(kind, (int)id, pstk_capture_slot) != PSTK_REPLAY) {
        return 0;
    }
    if (kind == PSTK_ACTION && value) {
        return 0;
    }
    if (kind == PSTK_STATE && value > 1) {
        return 0;
    }
    if (kind == PSTK_RANGE) {
        float f;
        memcpy(&f, &value, 4);
        if (!isfinite(f)) {
            return 0;
        }
    }
    if (kind == PSTK_RANGE && id == PSTK_THROTTLE_AXIS) {
        value = pstk_throttle_record(value);
    }
    if (kind == PSTK_ACTION && cvo_key_kept(pstk_capture_slot, id)) {
        return 1; /* pressed, and kept as a person's key */
    }
    if (kind == PSTK_ACTION && id == PSTK_ACTION_SETA && seta_start_kept()) {
        return 1; /* the same */
    }
    if (!pstk_record_event(kind, id, value)) {
        return 0;
    }
    InterlockedIncrement64(&pstk_injected);
    return 1;
}

/* ---- Local keys ---- */

/* Scripted local input for runs without people (gate.pilot_stock_local, native_gate_pilot_local_script): one
 * presentation id of this client, as if its own key had dispatched it. Queued in the probe's frame (X4's
 * handlers must not run inside a Lua call); the next pass runs it on the frame thread through a real key's
 * local path. */
static pstk_local_queued_key pstk_local_queue[PSTK_LOCAL_QUEUE];
static unsigned pstk_local_queued;
static int pstk_local_press(unsigned kind, unsigned id, uint32_t value) {
    if (!pnat_is_live() || GetCurrentThreadId() != ui_thread || kind > PSTK_RANGE || id >= 512 ||
        pstk_local_queued >= PSTK_LOCAL_QUEUE || pstk_key_closed(kind, (int)id)) {
        return 0;
    }
    if (pstk_verdict_slot(kind, (int)id, pstk_capturing ? pstk_capture_slot : 1) != PSTK_LOCAL &&
        !mfs_key_replayed(kind, (int)id) && !(pfoot_armed && pfoot_id(kind, (int)id) == PFOOT_SPLIT_ID)) {
        return 0; /* mouse look: split in the drain (below) */
    }
    if ((kind == PSTK_ACTION && value) || (kind == PSTK_STATE && value > 1)) {
        return 0;
    }
    if (kind == PSTK_RANGE) {
        float f;
        memcpy(&f, &value, 4);
        if (!isfinite(f)) {
            return 0;
        }
    }
    pstk_local_queue[pstk_local_queued].kind = kind;
    pstk_local_queue[pstk_local_queued].id = id;
    pstk_local_queue[pstk_local_queued].value = value;
    ++pstk_local_queued;
    return 1;
}
/* The pass (pnat_pass, stock mode, live): every queued key once, in order. */
static void pstk_local_drain(void) {
    const unsigned n = pstk_local_queued;
    pstk_local_queued = 0;
    if (!pnat_input) {
        return;
    }
    for (unsigned i = 0; i < n; i++) {
        /* A presenting client whose slot is dead and not in a suit has no player to act as (as
         * pstk_dispatch). */
        if (pres_slot && pilot_slots[pres_slot - 1].dead && !pres_has_seat()) {
            InterlockedIncrement64(&pstk_dropped);
            continue;
        }
        /* a cutscene's key, as this client's own */
        if (mfs_key_replayed(pstk_local_queue[i].kind, (int)pstk_local_queue[i].id)) {
            (void)mfs_key_local(pnat_input + 0x63e0, (int)pstk_local_queue[i].id, 1);
            InterlockedIncrement64(&pstk_local_pressed);
            continue;
        }
        /* A mouse look (MOUSELOOK_YAW/PITCH 7/8) goes the way a person's does (pstk_dispatch_split while
         * walking), with the window's focus and the device state taken as a person's at the controls. */
        if (pfoot_armed &&
            pfoot_id(pstk_local_queue[i].kind, (int)pstk_local_queue[i].id) == PFOOT_SPLIT_ID) {
            const int focus = pstk_focus_forced;
            pstk_focus_forced = 1;
            pfoot_look_scripted = 1;
            pstk_dispatch_split(pnat_input + 0x63e0, (int)pstk_local_queue[i].id, pstk_local_queue[i].value);
            pstk_focus_forced = focus;
            pfoot_look_scripted = 0;
            InterlockedIncrement64(&pstk_local_pressed);
            continue;
        }
        pstk_local_note(pstk_local_queue[i].kind, (int)pstk_local_queue[i].id, 1);
        pstk_local_run(pstk_local_queue[i].kind, pnat_input + 0x63e0, (int)pstk_local_queue[i].id,
                       pstk_local_queue[i].value);
        InterlockedIncrement64(&pstk_local_pressed);
    }
}
