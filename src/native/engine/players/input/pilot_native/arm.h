/* Pilot native, part: arming, in 'native' mode and in stock mode. */

/* ---- Arming with the functions in place (tests set their own) ---- */

/* 'native' mode: needs the parked pilot and no device sampler. */
static int pnat_arm_using(int requests) {
    if (pnat_armed) {
        return pnat_mode == PNAT_MODE_NATIVE &&
               requests == pnat_capture_requests; /* identical rerun after a loading-UI reload */
    }
    if (!pilot_armed || !pilot_suppress || !pnat_base || !pnat_fn.refresh) {
        return 0;
    }
    pnat_tables();
    pnat_mode = PNAT_MODE_NATIVE;
    pnat_capture_requests = requests != 0;
    pnat_armed = 1;
    pnat_stage = "armed";
    pnat_restored = 1;
    return 1;
}
/* Why gate.pilot_stock or gate.pilot_stock_pins refused, returned to the probe: a stage name, and for a pin
 * table the RVA of its first failing pin. */
static int pstk_arm_refuse(const char *why) {
    snprintf(pstk_arm_why, sizeof(pstk_arm_why), "%s", why);
    return 0;
}
static int pstk_arm_refuse_pin(const char *table) {
    snprintf(pstk_arm_why, sizeof(pstk_arm_why), "%s:%x", table, pin_failed_rva);
    return 0;
}
/* Stock mode, on every client of a wire session with parked controls. slots: the stock slots, bit s-1, always
 * with slot 1, the ship every client sits in. capture = 1 on the client whose own slot is a stock slot: it
 * uses X4's own input, no device sampler. Every other client samples its own slot. Slots 2..N fly in slot
 * scopes (players/slots/pilot_slots.h). */
static int pslot_arm_using(unsigned mask); /* players/slots/pilot_slots.h */
static int pnat_arm_stock_using(int capture, unsigned slots) {
    if (pnat_armed) {
        if (pnat_mode != PNAT_MODE_STOCK) {
            return pstk_arm_refuse("rerun_mode");
        }
        if ((capture != 0) != pstk_capturing) {
            return pstk_arm_refuse("rerun_capture");
        }
        return slots == pstk_slot_mask ? 1 : pstk_arm_refuse("rerun_slots");
    }
    unsigned all =
            pilot_slot_count >= 1 && pilot_slot_count <= PILOT_SLOTS ? (1u << pilot_slot_count) - 1u : 0u;
    int mine = stats.slot >= 1 && stats.slot <= pilot_slot_count && (slots >> (stats.slot - 1) & 1u);
    if (!pilot_armed) {
        return pstk_arm_refuse("pilot_not_armed");
    }
    if (!pilot_suppress) {
        return pstk_arm_refuse("no_suppress");
    }
    if (pilot_source != PILOT_SOURCE_WIRE) {
        return pstk_arm_refuse("not_wire");
    }
    if (!pnat_base || !pnat_fn.refresh || !pstk_fn.handoff) {
        return pstk_arm_refuse("no_functions");
    }
    if (!(slots & 1u)) {
        return pstk_arm_refuse("slots_without_1");
    }
    if (slots & ~all) {
        return pstk_arm_refuse("slots_range");
    }
    if ((capture != 0) != mine) {
        return pstk_arm_refuse(capture ? "capture_not_a_stock_slot" : "stock_slot_not_capturing");
    }
    if ((slots & ~1u) && !pslot_arm_using(slots)) {
        return 0;
    }
    pnat_tables();
    pnat_mode = PNAT_MODE_STOCK;
    pnat_capture_requests = 0;
    pstk_capturing = capture != 0;
    pstk_slot = 1;
    pilot_stock_slots = slots;
    pstk_slot_mask = slots;
    pstk_capture_slot = capture ? stats.slot : 0;
    pstk_scope_slot = 0;
    memset(&pstk_build, 0, sizeof(pstk_build));
    memset(pstk_ring, 0, sizeof(pstk_ring));
    memset(pstk_locals, 0, sizeof(pstk_locals));
    memset(pstk_axis_drives, 0, sizeof(pstk_axis_drives));
    pstk_held_set = 0;
    pstk_held_back = 0;
    pstk_held_last = "-";
    pstk_fly_start();
    memset(pstk_held_states, 0, sizeof(pstk_held_states));
    memset(pstk_held_ranges, 0, sizeof(pstk_held_ranges));
    pstk_releases = pstk_released_events = 0;
    memset(pstk_slot_frames, 0, sizeof(pstk_slot_frames));
    pstk_capture_start = pstk_first_apply = pstk_cursor_tick = 0;
    pstk_flight = 0;
    pstk_flight_known = 0;
    pstk_local_active = -1;
    pstk_cursor_live_set = 0;
    pnat_armed = 1;
    pnat_stage = "armed";
    pnat_restored = 1;
    return 1;
}

/* ---- Arming on the loaded image: thread, CPU and pins checked first ---- */

static int pnat_arm(int requests) {
    if (!pnat_armed && (stats.issued || GetCurrentThreadId() != ui_thread ||
                        !IsProcessorFeaturePresent(PF_COMPARE_EXCHANGE128) || !pnat_pins())) {
        return 0;
    }
    if (!pnat_armed) {
        pnat_use_image();
    }
    return pnat_arm_using(requests);
}
static int pslot_pins(void);
static void pslot_use_image(void); /* players/slots/pilot_slots.h */
/* Every pin table stock piloting needs, the first failure named. Cached per table: the probe calls this early
 * (gate.pilot_stock_pins), before other modules patch X4, and gate.pilot_stock's arming later reuses it. */
static int pnat_stock_pins(unsigned slots) {
    if (!pnat_pins()) {
        return pstk_arm_refuse_pin("pins_native");
    }
    if (!pstk_pins()) {
        return pstk_arm_refuse_pin("pins_stock");
    }
    if (!(slots & ~1u)) {
        return 1;
    }
    if (!pslot_pins()) {
        return pstk_arm_refuse_pin("pins_slots");
    }
    if (!vps_pins()) {
        return pstk_arm_refuse_pin("pins_construct");
    }
    if (!vpl_pins()) {
        return pstk_arm_refuse_pin("pins_players");
    }
    return 1;
}
static int pnat_arm_stock(int capture, unsigned slots) {
    if (!pnat_armed) {
        if (stats.issued) {
            return pstk_arm_refuse("after_first_tick");
        }
        if (GetCurrentThreadId() != ui_thread) {
            return pstk_arm_refuse("thread");
        }
        if (!IsProcessorFeaturePresent(PF_COMPARE_EXCHANGE128)) {
            return pstk_arm_refuse("cx16");
        }
        if (!pnat_stock_pins(slots)) {
            return 0;
        }
    }
    if (!pnat_armed) {
        pnat_use_image();
        if (slots & ~1u) {
            pslot_use_image();
        }
    }
    return pnat_arm_stock_using(capture, slots);
}
