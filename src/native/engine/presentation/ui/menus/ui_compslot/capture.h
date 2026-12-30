/* UI compslot, part: what a peeked click becomes: refused, the slot's own seat, or a UICS_OP event.
 * Also the clicks that stay on this client: a transporter terminal's menu, the scan's start, a control
 * panel's question, a person to talk to. */

/* ---- Capture ---- */

/* The guard's refusal (its row and info line) where its group is armed, else refused here. */
static int uics_refuse(unsigned index, uint64_t *ret) {
    InterlockedIncrement64(&uics_refused);
    *ret = 0;
    return index < uiguard_count && uiguard_selected(&uiguard_tab[index]) ? 0 : 1;
}
/* Slot k's click on its own seat into its stock record (header, seat): GET_UP marked as the seat's, never the
 * key. The value carries the seat's control position, plus one, above the low byte (0: the pilot's seat), so
 * a secondary post's seat sits the slot at that post (players/on_foot/pilot_foot_slots.h pfslot_sit_down).
 * With sector loading on the pilot's seat goes as this PC has it (c_kept_seat.h). carried: a seat of the ship that
 * carries the slot's own (uics_seat_carried). */
static int uics_seat_record_at(int position, int fallback, int carried) {
    if (!pnat_is_live()) {
        return 0;
    }
    const int walked = uics_seat_walked(position, fallback, carried); /* another ship: an event of its own */
    if (walked) {
        return walked > 0;
    }
    const uint32_t value = PFOOT_SEAT_CLICK | (uics_seat_word(position, carried) << 8);
    /* The target action and the pick can arrive in either order in this record.
     * A real action takes priority over a fallback. A plain GET_UP is a key. */
    for (unsigned i = 0; i < pstk_build.count; i++) {
        pstk_event *e = &pstk_build.events[i];
        if (e->kind != PSTK_ACTION || e->id != PFOOT_GET_UP || (e->value & 0xffu) != PFOOT_SEAT_CLICK) {
            continue;
        }
        if (fallback) {
            return 0;
        }
        e->value = value;
        return 1;
    }
    return pstk_record_event(PSTK_ACTION, PFOOT_GET_UP, value);
}
static int uics_seat_record(int carried) {
    return uics_seat_record_at(uics_seen_position, 0, carried);
}
/* What a peeked action of this client's slot becomes: slot k's own seat its sit-down, an allowed class the
 * event. ok is the caller's answer for "done": the export's true, the Lua function's no results. */
static int uics_capture(unsigned index, uint64_t *ret, uint64_t ok, uint64_t component_id, const char *name,
                        size_t length, unsigned action, uint32_t klass) {
    uics_last = klass;
    if (pstk_capture_slot >= 2 && klass == UICS_CLASS_CONTROL) {
        const unsigned char *component = uirep_component(component_id);
        const char *term = uics_seat_term(pstk_capture_slot, klass, component);
        if (!term && uics_seat_record(uics_seat_carried(pstk_capture_slot, component))) {
            uiguard_detail[0] = 0;
            InterlockedIncrement64(&uics_seat_clicks);
            *ret = ok;
            return 1;
        }
        uics_seat_note(term ? term : "record", pstk_capture_slot, component);
        return uics_refuse(index, ret); /* no other verdict of this class for a slot 2..N */
    }
    if (!uics_verdict(pstk_capture_slot, klass)) {
        return uics_refuse(index, ret);
    }
    /* Slot 1 on a seat of another player's ship: a secondary post while it is on foot is X4's own
     * ControlPositionAction (header, post aboard). The pilot's seat there stays refused: X4 does not see slot
     * k's player as that ship's pilot, and the seat would adopt slot k's ship. */
    if (pstk_capture_slot == 1 && klass == UICS_CLASS_CONTROL &&
        uics_other_slot_seat(uirep_component(component_id)) && !uics_post_aboard_ok()) {
        InterlockedIncrement64(&uics_other_seats);
        return uics_refuse(index, ret);
    }
    /* A slot 2..N: its ship's airlock, or the transporter's command to a place (uics_transport_decide). */
    if (pstk_capture_slot >= 2 && klass != UICS_CLASS_TRANSPORT && !uics_slot_performs(klass) &&
        !((uics_is_part(klass) || klass == UICS_CLASS_CRATE) && pfslot_own_walking()) &&
        !uics_slot_airlock(pstk_capture_slot, klass, uirep_component(component_id))) {
        return uics_refuse(index, ret);
    }
    action = uics_seat_tell(klass, action, uirep_component(component_id));
    if (!length || length > UICS_NAME_MAX || action > 255u) {
        return uics_refuse(index, ret);
    }
    unsigned char data[UIREP_REF + 1 + 4 + 1 + UICS_NAME_MAX];
    unsigned n = 0;
    uirep_put_ref(data, component_id);
    n = UIREP_REF;
    data[n++] = (unsigned char)action;
    for (unsigned i = 0; i < 4; i++) {
        data[n++] = (unsigned char)(klass >> (8 * i));
    }
    data[n++] = (unsigned char)length;
    memcpy(data + n, name, length);
    n += (unsigned)length;
    if (!uirep_push(UICS_OP, data, n)) {
        return uics_refuse(index, ret);
    }
    InterlockedIncrement64(&uics_captured);
    *ret = ok;
    return 1;
}
/* A connection's name out of X4's memory: its length; 0 unreadable, empty or longer than an event carries. */
static size_t uics_text(const char *from, char *name, size_t limit) {
    size_t length = 0;
    for (; from && length <= limit; length++) {
        char c = 0;
        if (!read_local(from + length, &c, 1)) {
            return 0;
        }
        name[length] = c;
        if (!c) {
            return length;
        }
    }
    return 0;
}
static size_t uics_name(const char *from, char name[UICS_NAME_MAX + 1]) {
    return uics_text(from, name, UICS_NAME_MAX);
}
/* A transporter terminal whose menu this client may open: slot 1's, X4's own player and its own tests; or
 * slot k's at any transporter while it walks (header, terminal: X4's own action check decides the rest). */
static int uics_slot_terminal(unsigned k, uint32_t klass, const unsigned char *component) {
    if (klass != UICS_CLASS_TRANSPORTER || !component) {
        return 0;
    }
    if (k == 1) {
        return 1;
    }
    return k >= 2 && k <= PILOT_SLOTS && pfslot_own_walking();
}
/* An action this client's UI runs as X4's own, with no event: the scan's start, whose only effect is the UI
 * replay's StartScan (header, scan). Any slot: the start's own tests decide at the apply. */
static int uics_local_scan(unsigned k, uint32_t klass) {
    return klass == UICS_CLASS_SCAN && k >= 1 && k <= PILOT_SLOTS;
}
/* The component is a zone: the transporter menu's spacesuit target. */
static int uics_is_zone(unsigned char *component) {
    int zone = 0;
    if (!component) {
        return 0;
    }
    if (uics_zone_test) {
        return uics_zone_test(component);
    }
    __try {
        zone = pfslot_is(component, UICS_ZONE_CLASS, 0x11e8u);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        zone = 0;
        InterlockedIncrement64(&uics_faults);
    }
    return zone;
}
/* single 0, multi 1 by the container's own perform; -1 another kind of container. */
static int uics_container_kind(unsigned char *container) {
    unsigned char *vtable = NULL, *perform = NULL;
    if (!container || !pnat_base || !read_local(container, &vtable, 8) || !vtable ||
        !read_local(vtable + UICS_CONTAINER_PERFORM, &perform, 8)) {
        return -1;
    }
    return perform == X4B(pnat_base, UICS_SINGLE_PERFORM)  ? 0
           : perform == X4B(pnat_base, UICS_MULTI_PERFORM) ? 1
                                                           : -1;
}

/* ---- Control panels (header, hack) ---- */

/* This client's slot may use a station's control panel: slot 1, X4's own player, or a slot 2..N while it
 * walks. */
static int uics_hack_may(unsigned k) {
    return k == 1 || (k >= 2 && k <= PILOT_SLOTS && pfslot_own_walking());
}
/* The panel's type is a hack, whose execute only opens the question. 0 unpinned, unreadable or no hack. */
static int uics_panel_ishack(uint64_t component, const char *connection) {
    uint64_t info[UICS_PANEL_INFO_BYTES / 8];
    const uics_slot_arg slot = {component, connection};
    int fault = 0;
    if (uics_ishack_test) {
        return uics_ishack_test(component, connection);
    }
    if (!uics_hack_pinned || !uics_panel_info_fn || !component || !connection) {
        return 0;
    }
    memset(info, 0, sizeof(info));
    __try {
        (void)uics_panel_info_fn(info, &slot);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    if (fault) {
        InterlockedIncrement64(&uics_faults);
        return 0;
    }
    return ((const unsigned char *)info)[UICS_PANEL_ISHACK] != 0;
}
/* A control panel's action asked of this client: 1 the question, X4's own on the UI; 0 refused. */
static int uics_hack_question(uint64_t component, const char *connection) {
    char name[UICS_NAME_MAX + 1];
    if (uics_hack_may(pstk_capture_slot) && uics_name(connection, name) &&
        uics_panel_ishack(component, name)) {
        return 1;
    }
    InterlockedIncrement64(&uics_hack_refused);
    return 0;
}

/* ---- People on foot (header, talk) ---- */

/* A person clicked on foot, kept for the Lua core's frame. The last click of a frame counts. */
static int uics_talk_click(unsigned slot, int walking, uint32_t klass, unsigned char *action,
                           uint64_t person) {
    unsigned char *inner = NULL;
    if (klass != UICS_CLASS_PERSON || !person || !action ||
        !(slot == 1 || (slot >= 2 && slot <= PILOT_SLOTS && walking))) {
        return 0;
    }
    if (!read_local(action + 8, &inner, 8) || !inner || uics_action_class(inner) != UICS_CLASS_COMM) {
        return 0;
    }
    uics_talk = person;
    InterlockedIncrement64(&uics_talks);
    return 1;
}
static uint64_t uics_talk_take(void) {
    const uint64_t person = uics_talk;
    uics_talk = 0;
    if (person) {
        InterlockedIncrement64(&uics_talks_taken);
    }
    return person;
}

/* Local console clicks never enter the simulation event queue. */
static int uics_local_workbench(unsigned k, uint32_t klass) {
    const int kind = uics_menu_kind(klass);
    return kind >= 0 && k >= 1 && k <= PILOT_SLOTS && (k == 1 || !kind || pfslot_own_walking());
}
