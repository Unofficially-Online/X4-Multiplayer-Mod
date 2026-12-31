/* UI compslot, part: the peek and the containers' perform hooks.
 * A call of ours runs the export through the guard's trampoline. In a peek the hooks note the action's
 * class and run nothing; in an apply they run X4's perform of the expected class. */

/* ---- Peek: the containers' perform hooks and the export through the guard ---- */

/* Both the action lookup and the temporary vtable check need its current table. */
static int uics_action_table(const unsigned char *action, uint64_t **out) {
    return read_local(action, out, 8);
}

/* The action a container would perform for index; NULL unreadable or none. */
static unsigned char *uics_action(unsigned char *container, unsigned index, int multi) {
    unsigned char *action = NULL;
    if (!container) {
        return NULL;
    }
    if (multi) {
        unsigned char **begin = NULL, **end = NULL;
        if (!x4_multi_action_container_read_actions_begin_at(container, &begin, 8) ||
            !x4_multi_action_container_read_actions_end_at(container, &end, 8) || !begin || end < begin ||
            index >= (size_t)(end - begin) || !read_local(begin + index, &action, 8)) {
            return NULL;
        }
    } else if (index || !x4_single_action_container_read_action_at(container, &action, 8)) {
        return NULL;
    }
    return action;
}
/* The class of the action a container would perform for index: its vtable's RVA; 0 unreadable or none. */
static uint32_t uics_action_class(unsigned char *action) {
    uint64_t *vtable = NULL;
    if (!action || !uics_action_table(action, &vtable) || !pnat_base || (unsigned char *)vtable < pnat_base ||
        (uintptr_t)(X4RB(pnat_base, (unsigned char *)vtable)) > 0xffffffffu) {
        return 0;
    }
    return (uint32_t)(X4RB(pnat_base, (unsigned char *)vtable));
}
/* The class for a container and index. */
static uint32_t uics_class(unsigned char *container, unsigned index, int multi) {
    return uics_action_class(uics_action(container, index, multi));
}
/* The action gets its own vtable back, after the call, and again after a fault from uics_call. */
static void uics_shadow_restore(void) {
    unsigned char *const action = uics_shadow_action;
    uint64_t *now = NULL;
    if (!action) {
        return;
    }
    uics_shadow_action = NULL;
    if (uics_action_table(action, &now) && now == uics_shadow + 1) {
        *(uint64_t **)action = uics_shadow_vtable;
    }
}
/* Slot 1's seat at the apply (header, crosshair): X4's perform with the action's check answered yes. */
static unsigned char uics_perform_seat(uics_perform_fn original, unsigned char *container, unsigned index,
                                       int multi) {
    unsigned char *const action = uics_action(container, index, multi);
    uint64_t *vtable = NULL;
    unsigned char done = 0;
    if (!uics_seat_pinned || uics_shadow_action || !action || !uics_action_table(action, &vtable) ||
        !vtable || !read_local(vtable - 1, uics_shadow, sizeof(uics_shadow)) ||
        uics_shadow[2] != (uint64_t)(uintptr_t)(X4B(pnat_base, UICS_CONTROL_POSSIBLE)) ||
        uics_shadow[3] != (uint64_t)(uintptr_t)(X4B(pnat_base, UICS_CONTROL_EXECUTE))) {
        InterlockedIncrement64(&uics_seat_plain);
        return original(container, index);
    }
    uics_shadow[2] = (uint64_t)(uintptr_t)uics_possible_yes;
    uics_shadow_vtable = vtable;
    uics_shadow_action = action;
    *(uint64_t **)action = uics_shadow + 1;
    done = original(container, index);
    uics_shadow_restore();
    InterlockedIncrement64(&uics_seat_forced);
    return done;
}
/* A container's perform: X4's own outside a call of ours; in a peek the class noted and nothing run; in an
 * apply X4's perform when the class is the one the event names. */
static unsigned char uics_perform(unsigned which, unsigned char *container, unsigned index) {
    uics_perform_fn original =
            uics_perform_test[which]
                    ? uics_perform_test[which]
                    : (uics_perform_fn)(void *)uirep_stride(which ? UIREP_H_CS_MULTI : UIREP_H_CS_SINGLE);
    const LONG mode = InterlockedCompareExchange(&uics_mode, 0, 0);
    if (mode == UICS_PASS || GetCurrentThreadId() != uics_thread) {
        InterlockedIncrement64(&uics_passed);
        return original(container, index);
    }
    const uint32_t klass = uics_class(container, index, (int)which);
    uics_seen = klass;
    {
        unsigned char *action =
                klass == UICS_CLASS_CONTROL ? uics_action(container, index, (int)which) : NULL;
        int position = 0;
        uics_seen_position = action && x4_control_position_action_read_position_at(action, &position, 4) &&
                                             position > 0 && position < 0xffffff
                                     ? position
                                     : 0;
    }
    if (mode == UICS_PEEK) {
        return 0; /* asked, not done */
    }
    if (!klass || klass != uics_expected) {
        return 0; /* another action now: nothing on any client */
    }
    uics_ran = 1;
    if (klass != UICS_CLASS_CONTROL) {
        const unsigned char did = original(container, index);
        uics_did = did;
        return did;
    }
    unsigned char done = 0;
    const int way = uics_seat_way(); /* the pilot in the seat: X4's click sends him away, the hidden one seats */
    if (way & UICS_SEAT_CLICK) {
        done = uics_perform_seat(original, container, index, (int)which);
    }
    if (way & UICS_SEAT_HIDDEN && uics_seat_hide(uics_action(container, index, (int)which))) {
        done = uics_perform_seat(original, container, index, (int)which);
        uics_seat_unhide();
    }
    return done;
}
static unsigned char uics_perform_single(void *container, unsigned index) {
    return uics_perform(0, container, index);
}
static unsigned char uics_perform_multi(void *container, unsigned index) {
    return uics_perform(1, container, index);
}
/* The export through the guard's trampoline in one mode; 0 with a fault counted. */
static int uics_call(LONG mode, uint64_t component, const char *connection, uint32_t index,
                     uint32_t expected) {
    uics_export_fn f =
            uics_export_test ? uics_export_test
                             : (uics_index < UIGUARD_MAX ? (uics_export_fn)uiguard_tramp[uics_index] : NULL);
    const uics_slot_arg slot = {component, connection};
    int fault = 0;
    if (!f) {
        return 0;
    }
    uics_thread = GetCurrentThreadId();
    uics_seen = 0;
    uics_seen_position = 0;
    uics_expected = expected;
    uics_ran = 0;
    uics_did = 0;
    InterlockedExchange(&uics_mode, mode);
    __try {
        (void)f(&slot, index);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    InterlockedExchange(&uics_mode, UICS_PASS);
    uics_shadow_restore(); /* a fault inside a seat's apply: the action still has its own vtable after */
    uics_seat_unhide();
    if (fault) {
        InterlockedIncrement64(&uics_faults);
    }
    return !fault;
}
