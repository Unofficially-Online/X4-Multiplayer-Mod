/* UI compslot, part: the five guard entries this module claims, each one's decision at a click.
 * PerformAction (the target system), TransportPlayerToTarget, TeleportPlayerTo with its apply,
 * PerformCompSlotPlayerAction and StartControlPanelHack. */

/* ---- The target system's instant action and the transporter menu ---- */

/* The Lua global PerformAction(messageID, n) of the target system (header, instant): frame argument 0 is the
 * lua_State. */
static int uics_action_decide(unsigned index, const uint64_t *frame, uint64_t *ret) {
    *ret = 0;
    if (!uics_armed || index != uics_action_index) {
        return 0;
    }
    void *L = (void *)(uintptr_t)uiguard_arg(frame, 0);
    char name[UICS_NAME_MAX + 1];
    InterlockedIncrement64(&uics_instant);
    /* How far a refused call came, for the guard's row. */
    snprintf(uiguard_detail, sizeof(uiguard_detail), "action/state");
    if (!uirep_capture_now() || !pstk_capturing || !L || !uics_lua_number || !uics_message_fn ||
        !uics_details_fn) {
        return uics_refuse(index, ret);
    }
    const double id = uics_lua_number(L, 1), number = uics_lua_number(L, 2);
    snprintf(uiguard_detail, sizeof(uiguard_detail), "action/message");
    if (!(id >= 1.0 && id < 4294967296.0) || !(number >= 1.0 && number <= 256.0)) {
        return uics_refuse(index, ret);
    }
    unsigned char *message = NULL, *container = NULL;
    uics_message_details details;
    int fault = 0;
    memset(&details, 0, sizeof(details));
    __try {
        message = uics_message_fn((uint32_t)id);
        if (message) {
            (void)uics_details_fn(&details, (uint32_t)id);
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    if (fault) {
        InterlockedIncrement64(&uics_faults);
        return uics_refuse(index, ret);
    }
    if (!message || !details.component || !x4_ui_message_read_action_container_at(message, &container, 8) ||
        !container) {
        return uics_refuse(index, ret);
    }
    const int kind = uics_container_kind(container);
    const unsigned action = (unsigned)number - 1u;
    if (kind < 0) {
        snprintf(uiguard_detail, sizeof(uiguard_detail), "action/container");
        return uics_refuse(index, ret);
    }
    InterlockedIncrement64(&uics_peeks);
    const uint32_t klass = uics_class(container, action, kind);
    snprintf(uiguard_detail, sizeof(uiguard_detail), "action/class%x", klass);
    {
        unsigned char *act = klass == UICS_CLASS_CONTROL ? uics_action(container, action, kind) : NULL;
        int position = 0; /* as the peek notes it */
        uics_seen_position = act && x4_control_position_action_read_position_at(act, &position, 4) &&
                                             position > 0 && position < 0xffffff
                                     ? position
                                     : 0;
    }
    if (klass == UICS_CLASS_PERSON) {
        uics_last = klass;
        return uics_talk_click(pstk_capture_slot, pstk_capture_slot >= 2 && pfslot_own_walking(), klass,
                               uics_action(container, action, kind), details.component)
                       ? 1
                       : uics_refuse(index, ret);
    }
    if (klass == UICS_CLASS_HACK && !uics_hack_question(details.component, details.connection)) {
        uics_last = klass;
        return uics_refuse(index, ret);
    }
    /* The menu or the scan's start: X4's own, this client's. */
    if (klass == UICS_CLASS_HACK || uics_local_scan(pstk_capture_slot, klass) ||
        uics_local_workbench(pstk_capture_slot, klass) ||
        uics_slot_terminal(pstk_capture_slot, klass, uirep_component(details.component))) {
        int (*original)(void *) =
                uics_lua_original ? uics_lua_original
                                  : (index < UIGUARD_MAX ? (int (*)(void *))uiguard_tramp[index] : NULL);
        int results = 0;
        uics_last = klass;
        if (!original) {
            return uics_refuse(index, ret);
        }
        __try {
            results = original(L);
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
            fault = 1;
        }
        if (fault) {
            InterlockedIncrement64(&uics_faults);
            return uics_refuse(index, ret);
        }
        InterlockedIncrement64(uics_local_counter(klass));
        *ret = (uint64_t)(int64_t)results;
        return 1;
    }
    return uics_capture(index, ret, 0, details.component, name, uics_name(details.connection, name), action,
                        klass);
}
/* The transporter menu's TransportPlayerToTarget(UIComponentSlot target) (header, terminal): the struct by
 * reference. */
static int uics_transport_decide(unsigned index, const uint64_t *frame, uint64_t *ret) {
    *ret = 0;
    if (!uics_armed || index != uics_transport_index) {
        return 0;
    }
    uics_slot_arg target = {0, NULL};
    const unsigned k = pstk_capture_slot;
    const unsigned char *arg = (const unsigned char *)(uintptr_t)uiguard_arg(frame, 0);
    if (!uirep_capture_now() || !pstk_capturing || !arg || !read_local(arg, &target, sizeof(target)) ||
        !target.component) {
        return uics_refuse(index, ret);
    }
    /* X4's own player: the command itself, on every client (header, terminal). */
    if (k == 1) {
        /* A zone is "Use Spacesuit". Any other target the menu offers is a place to travel to: a station's
         * dock area from a docked ship, a room, back to the ship. That is a component and the name of its
         * transporter connection: the same command with that name, X4's own transport of its own player on
         * every client. */
        if (!uics_is_zone(uirep_component(target.component))) {
            char name[UICS_NAME_MAX + 1];
            const size_t length = target.connection ? uics_name(target.connection, name) : 0;
            if (!length || length > UICS_NAME_MAX) {
                return uics_refuse(index, ret);
            }
            InterlockedIncrement64(&uics_transports);
            InterlockedIncrement64(&uics_travels);
            return uics_capture(index, ret, 0, target.component, name, length, 0, UICS_CLASS_TRANSPORT);
        }
        InterlockedIncrement64(&uics_transports);
        return uics_capture(index, ret, 0, target.component, UICS_TRANSPORT_NAME,
                            sizeof(UICS_TRANSPORT_NAME) - 1, 0, UICS_CLASS_TRANSPORT);
    }
    /* A walking slot 2..N and a place: the same command as slot 1's, with the transporter connection's name.
     * players/on_foot/pilot_foot_transport.h carries the slot's player at the apply. */
    if (k >= 2 && k <= PILOT_SLOTS && pftr_installed && pfslot_own_walking() &&
        !uics_is_zone(uirep_component(target.component))) {
        char name[UICS_NAME_MAX + 1];
        const size_t length = target.connection ? uics_name(target.connection, name) : 0;
        if (!length || length > UICS_NAME_MAX) {
            return uics_refuse(index, ret);
        }
        InterlockedIncrement64(&uics_transports);
        InterlockedIncrement64(&uics_travels);
        return uics_capture(index, ret, 0, target.component, name, length, 0, UICS_CLASS_TRANSPORT);
    }
    if (k < 2 || k > PILOT_SLOTS || !pfslot_own_walking() || !pvehk_may(k) || !pslots[k].runtime ||
        !uics_is_zone(uirep_component(target.component))) {
        return uics_refuse(index, ret);
    }
    InterlockedIncrement64(&uics_transports);
    return uics_capture(index, ret, 0, pslots[k].runtime, UICS_TRANSPORT_NAME,
                        sizeof(UICS_TRANSPORT_NAME) - 1, 0, UICS_CLASS_AIRLOCK);
}

/* ---- "Go to Ship" (header, go to) ---- */

/* X4's own player holds a control position (slot 1 sits). */
static int uics_canon_seated(void) {
    return uics_canon_seated_test ? uics_canon_seated_test() : pfslot_canon_seated();
}
/* May slot k's player go to another ship this way now: on foot. Slot 1: X4's player at no control position.
 * Slot k: walking, the teleport module live, whose entry puts P_k into the ship's room. The capture asks it
 * of this client's slot, the apply of the event's slot: the same simulation state on every client. */
/* ...or in its own spacesuit (the map's Teleport from a suit, release line ec5a20107; native_gate_suit_teleport,
 * gate.ui_compslot's second argument). X4 grants it to its own player there and its TeleportEvent handler ends the
 * suit as at the suit's dock-in. Slot 1: X4's own handler on every client. Slot k: its event goes to the teleport
 * module's board (players/slots/pilot_teleport.h), so the board's way must be live and no board already due; the
 * board seats into the ship the slot left when alive or shipless in the destination room. Simulation state
 * only: the same answer on every client. Status: goto=...:<applied from a spacesuit>:<on>. */
static int uics_goto_suit_on = 1;
static volatile LONG64 uics_goto_suits;
static int uics_goto_suited(unsigned k) {
    if (!uics_goto_suit_on) {
        return 0;
    }
    if (k == 1) {
        return pdeath_armed && pveh_in_suit && !pilot_slots[0].dead;
    }
    return k >= 2 && k <= PILOT_SLOTS && pvehk_suited(k) && ptele_board_on() && !ptele_slots[k].board;
}
static int uics_goto_may(unsigned k, int capture) {
    if (k == 1) {
        return pslot_p1 && (!uics_canon_seated() || uics_goto_suited(1));
    }
    if (k < 2 || k > PILOT_SLOTS || !ptele_armed || !ptele_installed || ptele_failed) {
        return 0;
    }
    if (capture) {
        return pfslot_own_walking() || (pstk_capturing && pstk_capture_slot == k && uics_goto_suited(k));
    }
    return pfslot_walking_fpc(k) != NULL || uics_goto_suited(k);
}
/* The export's call: TeleportPlayerTo(UniverseID ship, bool allowcontrolling, bool instant, bool force). */
static int uics_teleport_decide(unsigned index, const uint64_t *frame, uint64_t *ret) {
    *ret = 0;
    if (!uics_armed || index != uics_teleport_index) {
        return 0;
    }
    const uint64_t ship = uiguard_arg(frame, 0);
    const unsigned char allow = (unsigned char)uiguard_arg(frame, 1),
                        instant = (unsigned char)uiguard_arg(frame, 2),
                        force = (unsigned char)uiguard_arg(frame, 3);
    uics_last = UICS_CLASS_TELEPORT;
    /* The open map's teleport key: X4's fade would run on this PC only, so the menu's way
     * (c_kept_teleport.h). */
    if (uirep_capture_now() && ship && !allow && !instant && !force) {
        uics_go_ask(ship);
        *ret = 1;
        return 1;
    }
    if (!uirep_capture_now() || !pstk_capturing || !ship || allow || !instant ||
        !uics_goto_may(pstk_capture_slot, 1)) {
        InterlockedIncrement64(&uics_goto_refused);
        return uics_refuse(index, ret);
    }
    unsigned char data[UIREP_REF + 6 + sizeof(UICS_TELEPORT_NAME) - 1];
    unsigned n = 0;
    uirep_put_ref(data, ship);
    n = UIREP_REF;
    data[n++] = force ? 1u : 0u;
    for (unsigned i = 0; i < 4; i++) {
        data[n++] = (unsigned char)(UICS_CLASS_TELEPORT >> (8 * i));
    }
    data[n++] = (unsigned char)(sizeof(UICS_TELEPORT_NAME) - 1);
    memcpy(data + n, UICS_TELEPORT_NAME, sizeof(UICS_TELEPORT_NAME) - 1);
    n += (unsigned)(sizeof(UICS_TELEPORT_NAME) - 1);
    if (!uirep_push(UICS_OP, data, n)) {
        InterlockedIncrement64(&uics_goto_refused);
        return uics_refuse(index, ret);
    }
    InterlockedIncrement64(&uics_captured);
    InterlockedIncrement64(&uics_goto_captured);
    *ret = 1;
    return 1;
}
/* A teleport into a sector one PC works out for all waits until everybody does (perf/sector_owner/arrivals.rs says
 * when): uics_arrivals_go does it again every step, as a click of that step. The newest one counts; after a minute it
 * is over. */
#ifdef X4_RUST_BRIDGE
extern int32_t x4sown_arrives(uint32_t slot, uint64_t object); /* 1: now; 0: not yet; -1: the ship is not here */
#else
static int32_t x4sown_arrives(uint32_t slot, uint64_t object) {
    (void)slot;
    (void)object;
    return 1;
}
#endif
#define UICS_ARRIVAL_STEPS 1800u
typedef struct {
    uint64_t ship, until; /* 0: none waits; the last step */
    unsigned char force;
} uics_arrival;
static uics_arrival uics_arrivals[PILOT_SLOTS + 1];
static int32_t (*uics_arrival_test)(uint32_t, uint64_t); /* tests: in place of x4sown_arrives */
/* Slot `slot` may go to `ship` now; 0: it waits, or never will. */
static int uics_arrival_opens(unsigned slot, uint64_t ship, unsigned char force) {
    uics_arrival *a = &uics_arrivals[slot];
    const int32_t opens = (uics_arrival_test ? uics_arrival_test : x4sown_arrives)(slot, ship);
    const uint64_t until = a->ship == ship ? a->until : stats.issued + UICS_ARRIVAL_STEPS;
    const int waits = !opens && stats.issued < until;
    if (opens < 1 && !waits) {
        InterlockedIncrement64(&uics_stale);
        InterlockedIncrement64(&uics_goto_stale);
    }
    *a = waits ? (uics_arrival){ship, until, force} : (uics_arrival){0};
    return opens == 1;
}
/* The apply: X4's export, slot 1 canonical, slot k inside its scope; a slot that sits by then: stale. */
static int uics_goto_run(unsigned slot, uint64_t runtime, unsigned char force, const char **why) {
    uics_teleport_fn go = uics_teleport_test ? uics_teleport_test
                                             : (uics_teleport_index < UIGUARD_MAX
                                                        ? (uics_teleport_fn)uiguard_tramp[uics_teleport_index]
                                                        : NULL);
    int fault = 0;
    if (!go || !uics_goto_may(slot, 0) || (slot >= 2 && pstk_scope_slot != slot)) {
        InterlockedIncrement64(&uics_stale);
        InterlockedIncrement64(&uics_goto_stale);
        uics_arrivals[slot] = (uics_arrival){0};
        return 1;
    }
    if (!uics_arrival_opens(slot, runtime, force)) {
        return 1;
    }
    /* The walking way first, as uics_goto_may. */
    const int suited = (slot == 1 && !uics_canon_seated()) ? 0 : uics_goto_suited(slot);
    __try {
        (void)go(runtime, 0, 1, force ? 1 : 0);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    if (fault) {
        InterlockedIncrement64(&uics_faults);
        *why = "ui_compslot_fault";
        return 0;
    }
    InterlockedIncrement64(&uics_applied);
    InterlockedIncrement64(&uics_goto_applied);
    if (suited) {
        InterlockedIncrement64(&uics_goto_suits);
    }
    return 1;
}

/* Every step, after the slots' own clicks: the teleports that wait. 1, or 0 and `*why`. */
static int uics_arrivals_go(const char **why) {
    for (unsigned k = 1; k <= PILOT_SLOTS; k++) {
        const uics_arrival a = uics_arrivals[k];
        if (!a.ship) {
            continue;
        }
        if (pdeath_armed && (pdeath_dead >> (k - 1) & 1u)) {
            uics_arrivals[k] = (uics_arrival){0};
            continue;
        }
        if (k >= 2 && !uirep_fn.enter(k)) {
            *why = "ui_scope";
            return 0;
        }
        InterlockedExchange(&uirep_replaying, 1);
        const int ran = uics_goto_run(k, a.ship, a.force, why);
        InterlockedExchange(&uirep_replaying, 0);
        if (k >= 2 && !uirep_fn.leave(k)) {
            *why = "ui_scope_leave";
            return 0;
        }
        if (!ran) {
            return 0;
        }
    }
    return 1;
}

/* ---- The interact menu's export and the question's Yes ---- */

/* PerformCompSlotPlayerAction(UIComponentSlot *slot, uint32_t index): its class peeked, then the menu, the
 * scan, or the event. */
static int uics_claim_decide(unsigned index, const uint64_t *frame, uint64_t *ret) {
    *ret = 0;
    if (!uics_armed || index != uics_index) {
        return 0;
    }
    uics_slot_arg slot = {0, NULL};
    char name[UICS_NAME_MAX + 1];
    size_t length = 0;
    const unsigned char *arg = (const unsigned char *)(uintptr_t)uiguard_arg(frame, 0);
    const uint64_t action = uiguard_arg(frame, 1) & 0xffffffffu;
    if (!uirep_capture_now() || !pstk_capturing || !arg || !read_local(arg, &slot, sizeof(slot)) ||
        !slot.component || !slot.connection || action > 255u) {
        return uics_refuse(index, ret);
    }
    length = uics_name(slot.connection, name);
    if (!length) {
        return uics_refuse(index, ret);
    }
    /* The class, asked of X4 itself: the export as a peek (nothing is performed). */
    InterlockedIncrement64(&uics_peeks);
    if (!uics_call(UICS_PEEK, slot.component, name, (uint32_t)action, 0)) {
        return uics_refuse(index, ret);
    }
    snprintf(uiguard_detail, sizeof(uiguard_detail), "action/class%x", uics_seen);
    if (uics_seen == UICS_CLASS_HACK && !uics_hack_question(slot.component, name)) {
        uics_last = uics_seen;
        return uics_refuse(index, ret);
    }
    /* The menu or the scan's start: X4's own, this client's. */
    if (uics_seen == UICS_CLASS_HACK || uics_local_scan(pstk_capture_slot, uics_seen) ||
        uics_local_workbench(pstk_capture_slot, uics_seen) ||
        uics_slot_terminal(pstk_capture_slot, uics_seen, uirep_component(slot.component))) {
        const uint32_t klass = uics_seen;
        uics_last = klass;
        if (!uics_call(UICS_PASS, slot.component, name, (uint32_t)action, 0)) {
            return uics_refuse(index, ret);
        }
        InterlockedIncrement64(uics_local_counter(klass));
        *ret = 1;
        return 1;
    }
    return uics_capture(index, ret, 1, slot.component, name, length, (unsigned)action, uics_seen);
}
/* The question's Yes: StartControlPanelHack(UIComponentSlot *target, const char *paneltypeid) (header, hack).
 * The event: the panel's reference, 0, the class, the connection's name, then the type's id (length,
 * bytes). */
static int uics_hack_decide(unsigned index, const uint64_t *frame, uint64_t *ret) {
    *ret = 0;
    if (!uics_armed || index != uics_hack_index) {
        return 0;
    }
    uics_slot_arg target = {0, NULL};
    char name[UICS_NAME_MAX + 1], type[UICS_TYPE_MAX + 1];
    size_t length = 0, typed = 0;
    const unsigned char *arg = (const unsigned char *)(uintptr_t)uiguard_arg(frame, 0);
    const char *kind = (const char *)(uintptr_t)uiguard_arg(frame, 1);
    if (!uirep_capture_now() || !pstk_capturing || !arg || !read_local(arg, &target, sizeof(target)) ||
        !target.component || !target.connection || !kind || !uics_hack_may(pstk_capture_slot)) {
        InterlockedIncrement64(&uics_hack_refused);
        return uics_refuse(index, ret);
    }
    length = uics_name(target.connection, name);
    typed = uics_text(kind, type, UICS_TYPE_MAX);
    if (!length || !typed) {
        InterlockedIncrement64(&uics_hack_refused);
        return uics_refuse(index, ret);
    }
    unsigned char data[UIREP_REF + 6 + UICS_NAME_MAX + 1 + UICS_TYPE_MAX];
    unsigned n = 0;
    uirep_put_ref(data, target.component);
    n = UIREP_REF;
    data[n++] = 0;
    for (unsigned i = 0; i < 4; i++) {
        data[n++] = (unsigned char)(UICS_CLASS_HACK >> (8 * i));
    }
    data[n++] = (unsigned char)length;
    memcpy(data + n, name, length);
    n += (unsigned)length;
    data[n++] = (unsigned char)typed;
    memcpy(data + n, type, typed);
    n += (unsigned)typed;
    uics_last = UICS_CLASS_HACK;
    if (!uirep_push(UICS_OP, data, n)) {
        InterlockedIncrement64(&uics_hack_refused);
        return uics_refuse(index, ret);
    }
    InterlockedIncrement64(&uics_captured);
    InterlockedIncrement64(&uics_hack_captured);
    return 1;
}
