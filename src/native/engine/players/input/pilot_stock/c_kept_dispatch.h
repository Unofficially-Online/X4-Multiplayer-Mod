/* Pilot stock, part: this client's input dispatch in stock mode: X4's handlers of an id (kept C; the focus
 * rule and the local keys are in focus_keys.h, the rest of the dispatch in c_kept_dispatch_run.h). */

/* ---- X4's handlers of an id ---- */

static void pstk_async_fail(const char *why) {
    pnat_async_fail(why);
}
static int cvc_dialog_key(const void *handler, int id);
/* One handler of an id, called with the value the way X4's dispatcher of its kind passes it. */
static void pstk_call(void *handler, unsigned kind, int id, uint32_t value) {
    if (kind == PSTK_ACTION) {
        if (cvc_dialog_key(handler, id) || uics_comm_key(handler, id) || uics_repeat_key(handler, id) ||
            uics_wing_key(handler, id) || uics_go_key(handler, id)) {
            return;
        }
        ((void (*)(int))handler)(id);
    } else if (kind == PSTK_STATE) {
        ((void (*)(int, unsigned char))handler)(id, (unsigned char)value);
    } else {
        float f;
        memcpy(&f, &value, 4);
        ((void (*)(int, float))handler)(id, f);
    }
}
/* Normalize the axis at capture. A replay sees two-way values even on a one-way lever. */
#define PSTK_THROTTLE_AXIS 4
#define PSTK_THROTTLE_TWO_WAY X4_OFF_INPUT_THROTTLE_AXIS_MODE
static volatile LONG64 pstk_throttle_one_way;
static unsigned char *pstk_throttle_input(unsigned char *mode) {
    unsigned char *input = NULL;
    if (!pnat_base || !read_local(X4B(pnat_base, PNAT_INPUT), &input, 8) || !input ||
        !x4_input_read_throttle_axis_mode_at(input, mode, 1)) {
        return NULL;
    }
    return input;
}
static uint32_t pstk_throttle_record(uint32_t value) {
    unsigned char two_way = 1;
    float f;
    memcpy(&f, &value, 4);
    if (!pstk_throttle_input(&two_way) || two_way || !isfinite(f)) {
        return value;
    }
    InterlockedIncrement64(&pstk_throttle_one_way);
    return pstk_one_way_bits(value);
}
static unsigned char *pstk_throttle_two_way(unsigned kind, int id, unsigned char *was) {
    if (kind != PSTK_RANGE || id != PSTK_THROTTLE_AXIS) {
        return NULL;
    }
    unsigned char *input = pstk_throttle_input(was);
    if (input) {
        input[PSTK_THROTTLE_TWO_WAY] = 1;
    }
    return input;
}
/* Weapon groups handler (0xaf1db0 / 634655 0xaf1ed0) skips when a local UI menu is open:
 *   +0x12: mov rbx, [rip + disp32] -> mov r8, [rbx + 8] -> test r8, r8 -> je +0xb -> cmp byte [r8 + 0x74], 0 -> jne.
 * Decode the UI-open flag address dynamically from the handler's own instructions so both 611726 and 634655 work. */
static unsigned char *pstk_wgroup_ui_flag_from(const void *handler) {
    if (!handler) {
        return NULL;
    }
    unsigned char code[23];
    if (!read_local((const unsigned char *)handler + 0x12, code, sizeof(code))) {
        return NULL;
    }
    if (code[0] != 0x48 || code[1] != 0x8b || code[2] != 0x1d || code[7] != 0x4c || code[8] != 0x8b ||
        code[9] != 0x43 || code[10] != 0x08 || code[11] != 0x4d || code[12] != 0x85 || code[13] != 0xc0 ||
        code[14] != 0x74 || code[15] != 0x0b || code[16] != 0x41 || code[17] != 0x80 || code[18] != 0x78 ||
        code[19] != 0x74 || code[20] != 0x00 || code[21] != 0x0f || code[22] != 0x85) {
        return NULL;
    }
    int32_t disp = 0;
    memcpy(&disp, code + 3, 4);
    const unsigned char *slot = (const unsigned char *)handler + 0x19 + disp;
    unsigned char *rbx = NULL, *r8 = NULL, probe = 0;
    if (!read_local(slot, &rbx, 8) || !rbx || !read_local(rbx + 8, &r8, 8) || !r8 ||
        !read_local(r8 + 0x74, &probe, 1)) {
        return NULL;
    }
    return r8 + 0x74;
}
static unsigned char *pstk_wgroup_ui_flag(void) {
    return pstk_wgroup_ui_flag_from(pstk_handler_ptrs[PSTK_WGROUP_HANDLER]);
}
/* Every handler X4 holds for one id, in X4's order. */
static void pstk_walk(unsigned char *header, unsigned kind, int id, uint32_t value) {
    pnat_node *upper = NULL, *n = pnat_first((pnat_node *)header, id, &upper);
    if (!n) {
        return;
    }
    unsigned char was = 1, *input = pstk_throttle_two_way(kind, id, &was);
    while (n != upper) {
        pnat_node *next = pnat_next(n);
        pstk_call(n->handler, kind, id, value);
        n = next;
    }
    if (input) {
        input[PSTK_THROTTLE_TWO_WAY] = was;
    }
}
/* A replayed id: every handler, except the camera's under slot 1's walking mouselook; X4's walking state
 * handler runs with the session's clock as its real time (pilot_foot). */
static void pstk_replay_walk(unsigned char *header, unsigned kind, int id, uint32_t value) {
    if (mfs_key_replayed(kind, id)) { /* a cutscene's key: X4's handler once, on every client */
        mfs_key_apply(id);
        return;
    }
    if (pcov_key_replayed(kind, id)) { /* the cover and stance keys, per slot */
        pcov_key_walk(header, kind, id, value);
        return;
    }
    pnat_node *upper = NULL, *n = pnat_first((pnat_node *)header, id, &upper);
    if (!n) {
        return;
    }
    pkey_press press;
    if (!pkey_begin(kind, id, &press)) {
        return; /* flares pressed again too early */
    }
    unsigned char was = 1, *input = pstk_throttle_two_way(kind, id, &was);
    while (n != upper) {
        pnat_node *next = pnat_next(n);
        if (pfoot_replay_skips(kind, id, n->handler)) {
        } else if (pfoot_replay_clock(kind, n->handler)) {
            pfoot_replay_state(n->handler, id, (unsigned char)value);
        } else if (pmag_key_walk(n->handler, kind, id, value)) {
            /* another player's magnet key: X4's case without the notice */
        } else if (n->handler && n->handler == pstk_handler_ptrs[PSTK_WGROUP_HANDLER]) {
            /* Weapon-group replay must execute even when this client has a local UI menu open. */
            unsigned char *ui_flag = pstk_wgroup_ui_flag_from(n->handler);
            unsigned char was_ui = ui_flag ? *ui_flag : 0;
            if (was_ui) {
                *ui_flag = 0;
            }
            pstk_call(n->handler, kind, id, value);
            if (was_ui) {
                *ui_flag = was_ui;
            }
        } else {
            pstk_call(n->handler, kind, id, value);
        }
        n = next;
    }
    pkey_end(&press);
    if (input) {
        input[PSTK_THROTTLE_TWO_WAY] = was;
    }
}
/* Every handler a replayed id reaches must be a stock one (or the camera's, skipped above). */
static int pstk_replay_handlers_ok(unsigned char *map, const pstk_event *x) {
    if (mfs_key_replayed(x->kind, x->id)) {
        return 1; /* not walked: its handler alone (pstk_replay_walk) */
    }
    pnat_node *upper = NULL, *n = pnat_first((pnat_node *)(map + 0x40 * x->kind), x->id, &upper);
    for (; n && n != upper; n = pnat_next(n)) {
        if (!pstk_handler_ok(n->handler) && !pfoot_handler_ok(x->kind, x->id, n->handler) &&
            !pfoot_replay_skips(x->kind, x->id, n->handler)) {
            return 0;
        }
    }
    return 1;
}
static int pres_local_enter(void);
static void pres_local_leave(int entered); /* players/slots/pilot_present.h */
static int pslot_bank_u8(unsigned slot, unsigned rva, unsigned char *out);
static unsigned char *pslot_own_player(unsigned slot); /* players/slots/pilot_slots.h */
static void pdeath_note(const pstk_event *x); /* players/slots/pilot_death.h */
#ifndef X4MP_RUST_PILOT_PRESENT
static unsigned pres_slot;
#else /* the Rust state as players/slots/pilot_present/rust.h declares it, needed before it */
unsigned *x4pres_state_pres_slot(void);
#define pres_slot (*x4pres_state_pres_slot())
#endif
static int pres_has_seat(void);
