/* UI replay, part: the orders' clear calls; the generic calls (capture, AutopilotStart's place, length);
 * the UI's move. */

/* Refusals and the physics census use the same portable component names. */
static size_t uirep_macro_name(const unsigned char *component, char *out, size_t cap) {
    unsigned char *macro = NULL, s[0x20];
    uint64_t size = 0, capacity = 0, p = 0;
    out[0] = 0;
    if (!component || !read_local(component + 0x60, &macro, 8) || !macro ||
        !read_local(macro + 0x20, s, sizeof(s))) {
        return 0;
    }
    memcpy(&p, s, 8);
    memcpy(&size, s + 0x10, 8);
    memcpy(&capacity, s + 0x18, 8);
    if (!size || capacity < size) {
        return 0;
    }
    size_t n = size < cap - 1 ? (size_t)size : cap - 1;
    if (capacity < 16) {
        if (size > 15) {
            return 0;
        }
        memcpy(out, s, n);
    } else if (!read_local((const void *)(uintptr_t)p, out, n)) {
        out[0] = 0;
        return 0;
    }
    out[n] = 0;
    for (size_t i = 0; i < n; i++) {
        if (out[i] == ',' || out[i] == ':' || out[i] == ' ') {
            out[i] = '_';
        }
    }
    return n;
}

#ifndef X4MP_RUST_UI_REPLAY /* this part's C; Rust: src/native/rust/engine/presentation/ui/replay */
/* ---- Orders: the FFI side (Lua runs them, in order with the Lua calls) ---- */

static uint64_t uirep_orders_clear(uint64_t id, uint64_t a, uint64_t b, uint64_t c, uint64_t d, uint64_t e,
                                   uint64_t f, uint64_t g) {
    if (!uirep_capture_now()) {
        InterlockedIncrement64(&uirep_passed);
        return uirep_fn.forward[UIREP_H_CLEAR](id, a, b, c, d, e, f, g);
    }
    unsigned char data[UIREP_REF];
    uirep_put_ref(data, id);
    return (uint64_t)uirep_push(UIREP_OP_ORDERS_CLEAR, data, sizeof(data));
}
static uint64_t uirep_orders_clear2(uint64_t id, uint64_t a, uint64_t b, uint64_t c, uint64_t d, uint64_t e,
                                    uint64_t f, uint64_t g) {
    if (!uirep_capture_now()) {
        InterlockedIncrement64(&uirep_passed);
        return uirep_fn.forward[UIREP_H_CLEAR2](id, a, b, c, d, e, f, g);
    }
    unsigned char data[UIREP_REF + 1];
    uirep_put_ref(data, id);
    data[UIREP_REF] = (unsigned char)(((a & 0xff) != 0) | (((b & 0xff) != 0) << 1));
    return (uint64_t)uirep_push(UIREP_OP_ORDERS_CLEAR2, data, sizeof(data));
}

/* ---- Generic calls ---- */

static unsigned char *uirep_component(uint64_t runtime);
/* A component the other clients cannot name: every refusal of a component argument says why after the reason
 * (UI_REPLAY_REFUSED_NATIVE tick:what:unmapped:null | no_runtime_id/... |
 * no_portable/id=.../class=.../macro=...). AutopilotStart to a component with no portable identity is sent as
 * its sector and the place in the sector's frame: the form X4's own course to a place in empty space takes
 * (ap_place=placed/rotated/unnamed, last_ap=). */
static void uirep_class_name(uint64_t id, char *out, size_t cap) {
    snprintf(out, cap, "-");
    if (!id || !uirep_fn.class_of) {
        return;
    }
    __try {
        const char *name = uirep_fn.class_of(id);
        char text[32] = {0};
        if (name && read_local(name, text, sizeof(text) - 1)) {
            text[sizeof(text) - 1] = 0;
            snprintf(out, cap, "%s", text[0] ? text : "-");
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        snprintf(out, cap, "fault");
    }
}
static uint64_t uirep_sector_of(uint64_t id) {
    uint64_t sector = 0;
    if (!id || !uirep_fn.context) {
        return 0;
    }
    __try {
        sector = uirep_fn.context(id, "sector", 0);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        sector = 0;
    }
    return sector;
}
/* null | no_runtime_id/class=..../macro=... | no_portable/id=.../class=.../macro=.../sector=<id>|none */
static void uirep_describe(const unsigned char *component, uint64_t id, char *out, size_t cap) {
    if (!component && !id) {
        status_row row = status_begin(out, cap);
        status_word(&row, "null");
        return;
    }
    char macro[40], klass[32];
    if (!uirep_macro_name(component, macro, sizeof(macro))) {
        snprintf(macro, sizeof(macro), "-");
    }
    uirep_class_name(id, klass, sizeof(klass));
    if (!id) {
        status_row row = status_begin(out, cap);
        status_key(&row, "no_runtime_id/class");
        status_append_text(&row, klass);
        status_append_text(&row, "/macro=");
        status_append_text(&row, macro);
        return;
    }
    const uint64_t sector = uirep_sector_of(id);
    if (!component) {
        status_row row = status_begin(out, cap);
        status_hex_u64(&row, "gone/id", id);
    } else if (sector && uirep_check_of(sector)) {
        status_row row = status_begin(out, cap);
        status_key(&row, "no_portable/id");
        status_append_hex_u64(&row, id);
        status_append_text(&row, "/class=");
        status_append_text(&row, klass);
        status_append_text(&row, "/macro=");
        status_append_text(&row, macro);
        status_append_text(&row, "/sector=");
        status_append_hex_u64(&row, sector);
    } else {
        status_row row = status_begin(out, cap);
        status_key(&row, "no_portable/id");
        status_append_hex_u64(&row, id);
        status_append_text(&row, "/class=");
        status_append_text(&row, klass);
        status_append_text(&row, "/macro=");
        status_append_text(&row, macro);
        status_append_text(&row, "/sector=none");
    }
}
/* AutopilotStart (PCVbbbk): a target with a runtime ID and no portable one becomes its sector, the offset the
 * place in the sector's frame (args 1 and 2 rewritten to the sector and `place`). 0 = as it was (nameable, or
 * refused by the generic rule with the reason), else the refusal's reason. */
static const char *uirep_ap_place(uint64_t a[UIREP_ARGS], float place[4], char *detail, size_t cap) {
    const unsigned char *target = (const unsigned char *)(uintptr_t)a[1];
    const uint64_t id = uirep_component_id(target);
    if (!target || !id || uirep_check_of(id)) {
        return NULL;
    }
    uirep_describe(target, id, detail, cap);
    const uint64_t sector_id = uirep_sector_of(id);
    unsigned char *sector = sector_id ? uirep_component(sector_id) : NULL;
    float offset[4] = {0, 0, 0, 0};
    if (!sector || !uirep_check_of(sector_id) || !uirep_fn.position || !a[2] ||
        !read_local((const void *)(uintptr_t)a[2], offset, 16)) {
        InterlockedIncrement64(&uirep_ap_unnamed);
        return NULL; /* the generic rule refuses it: unmapped, with the detail */
    }
    uirep_posrot at;
    int fault = 0;
    memset(&at, 0, sizeof(at));
    __try {
        at = uirep_fn.position(id, sector_id);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    if (fault) {
        InterlockedIncrement64(&uirep_ap_unnamed);
        return "position";
    }
    const int offset_moved = offset[0] != 0.0f || offset[1] != 0.0f || offset[2] != 0.0f;
    const int rotated = fabsf(at.yaw) > 1e-4f || fabsf(at.pitch) > 1e-4f || fabsf(at.roll) > 1e-4f;
    if (offset_moved && rotated) {
        InterlockedIncrement64(&uirep_ap_rotated);
        return "rotated";
    }
    place[0] = at.x + offset[0];
    place[1] = at.y + offset[1];
    place[2] = at.z + offset[2];
    place[3] = offset[3];
    a[1] = (uint64_t)(uintptr_t)sector;
    a[2] = (uint64_t)(uintptr_t)place;
    InterlockedIncrement64(&uirep_ap_placed);
    snprintf(uirep_ap_last, sizeof(uirep_ap_last), "%llu:%s/at=%.0f/%.0f/%.0f",
             (unsigned long long)stats.issued, detail, place[0], place[1], place[2]);
    return NULL;
}
/* Another player's ship (below): a slot ship that is not slot `slot`'s own. */
static int uirep_other_slot_ship(uint64_t runtime, unsigned slot);
/* Another player holds a post on that ship now (queue.h): the coop crew claims' rule. */
static int uirep_ship_held_other(uint64_t runtime, unsigned slot);
static volatile LONG64 uirep_other_ship_refused, uirep_other_ship_skipped;
/* The generic calls whose component arguments (I, i) are the calling player's own objects: all but a dock
 * request's container. Naming another player's ship, such a call is refused at capture and skipped at the
 * apply, the same on every client (the menus grey it out: native_gate_ui_replay_core.lua
 * K.other_ship_menus). */
static int uirep_call_own_objects(unsigned hook) {
    return hook != UIREP_H_DOCKAT && hook != UIREP_H_DOCKREASON;
}
static int uirep_call_other_ship(const char *spec, unsigned hook, const uint64_t a[UIREP_ARGS],
                                 unsigned slot) {
    if (!uirep_call_own_objects(hook)) {
        return 0;
    }
    for (unsigned i = 0; spec[i] && i < UIREP_ARGS; i++) {
        if ((spec[i] == 'I' || spec[i] == 'i') && a[i] && uirep_other_slot_ship(a[i], slot)) {
            return 1;
        }
    }
    return 0;
}
#ifdef X4_RUST_BRIDGE
extern uint64_t x4sown_lays(uirep_forward_fn call, const uint64_t *a); /* perf/sector_owner/laid_out.rs */
#else
static uint64_t x4sown_lays(uirep_forward_fn call, const uint64_t *a) {
    return call(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7]);
}
#endif
/* The ship lays something out: from the same place on every client, also where one of them works that place out. */
static int uirep_call_lays(unsigned hook) {
    return hook == UIREP_H_LAUNCH_LASERTOWER || hook == UIREP_H_LAUNCH_MINE ||
           hook == UIREP_H_LAUNCH_NAVBEACON || hook == UIREP_H_LAUNCH_PROBE ||
           hook == UIREP_H_LAUNCH_SATELLITE;
}
static uint64_t uirep_forward(unsigned hook, const uint64_t a[UIREP_ARGS]) {
    if (uirep_call_lays(hook)) {
        return x4sown_lays(uirep_fn.forward[hook], a);
    }
    return uirep_fn.forward[hook](a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7]);
}
/* The cinematic camera's target and location: the cutscene manager may set them again and again while a
 * camera runs; only a change is captured (per hook, this client's own: its slot is the local one). An
 * activate or deactivate starts over. */
static uint64_t uirep_cine_last[2];
static int uirep_cine_have[2];
static volatile LONG64 uirep_cine_calls[5], uirep_cine_repeats;
static int uirep_cine_repeat(unsigned hook, const uint64_t a[UIREP_ARGS]) {
    if (hook < UIREP_H_CINE_ACTIVATE || hook > UIREP_H_CINE_DEACTIVATE) {
        return 0;
    }
    InterlockedIncrement64(&uirep_cine_calls[hook - UIREP_H_CINE_ACTIVATE]);
    if (hook == UIREP_H_CINE_ACTIVATE || hook == UIREP_H_CINE_LIVESTREAM || hook == UIREP_H_CINE_DEACTIVATE) {
        uirep_cine_have[0] = uirep_cine_have[1] = 0;
        return 0;
    }
    const unsigned i = hook == UIREP_H_CINE_TARGET ? 0u : 1u;
    const uint64_t value = a[1] & 0xffffffffu;
    if (uirep_cine_have[i] && uirep_cine_last[i] == value) {
        InterlockedIncrement64(&uirep_cine_repeats);
        return 1;
    }
    uirep_cine_have[i] = 1;
    uirep_cine_last[i] = value;
    return 0;
}
static uint64_t uirep_call(unsigned hook, uint64_t a[UIREP_ARGS]) {
    const uirep_call_spec *c = uirep_spec_of(hook);
    if (!c || !uirep_capture_now()) {
        InterlockedIncrement64(&uirep_passed);
        return uirep_forward(hook, a);
    }
    int k = uirep_spec_checkonly(c->spec);
    if (k >= 0 && (a[k] & 0xffu)) {
        return uirep_forward(hook, a); /* a query changes nothing */
    }
    if (uirep_cine_repeat(hook, a)) {
        return 1; /* the cutscene manager's target / location again: sent once */
    }
    unsigned char data[UIREP_EVENT_MAX];
    unsigned n = 0;
    const char *why = NULL;
    char detail[UIREP_DETAIL] = "";
    uint64_t args[UIREP_ARGS];
    memcpy(args, a, sizeof(args)); /* what goes on the wire (AutopilotStart's target may become its place) */
    __attribute__((aligned(16))) float place[4];
    if (hook == UIREP_H_AP_START) {
        why = uirep_ap_place(args, place, detail, sizeof(detail));
    }
    data[n++] = (unsigned char)hook;
    for (unsigned i = 0; c->spec[i] && !why; i++) {
        switch (c->spec[i]) {
            case 'P':
                if ((unsigned char *)(uintptr_t)args[i] != pnat_player()) {
                    why = "not_the_player";
                }
                break;
            case 'C': {
                const unsigned char *component = (const unsigned char *)(uintptr_t)args[i];
                uint64_t id = component ? uirep_component_id(component) : 0;
                if (!id || !uirep_check_of(id)) {
                    why = "unmapped";
                    if (!detail[0]) {
                        uirep_describe(component, id, detail, sizeof(detail));
                    }
                } else {
                    uirep_put_ref(data + n, id);
                    n += UIREP_REF;
                }
                break;
            }
            case 'I':
                if (!args[i] || !uirep_component(args[i]) || !uirep_check_of(args[i])) {
                    why = "unmapped";
                    uirep_describe(args[i] ? uirep_component(args[i]) : NULL, args[i], detail,
                                   sizeof(detail));
                } else {
                    uirep_put_ref(data + n, args[i]);
                    n += UIREP_REF;
                }
                break;
            case 'i': /* a component or 0 */
                if (!args[i]) {
                    memset(data + n, 0, UIREP_REF);
                    n += UIREP_REF;
                } else if (!uirep_component(args[i]) || !uirep_check_of(args[i])) {
                    why = "unmapped";
                    uirep_describe(uirep_component(args[i]), args[i], detail, sizeof(detail));
                } else {
                    uirep_put_ref(data + n, args[i]);
                    n += UIREP_REF;
                }
                break;
            case 'b':
                data[n++] = (unsigned char)args[i];
                break;
            case 'w':
                for (unsigned b = 0; b < 4; b++) {
                    data[n++] = (unsigned char)(args[i] >> (8 * b));
                }
                break;
            case 'V':
                if (!args[i] || !read_local((const void *)(uintptr_t)args[i], data + n, 16)) {
                    why = "vector";
                } else {
                    n += 16;
                }
                break;
            case 's': {
                const char *s = (const char *)(uintptr_t)args[i];
                size_t len = s ? strnlen(s, UIREP_STRING_MAX + 1) : 0;
                if (!s || len > UIREP_STRING_MAX) {
                    why = "string";
                } else {
                    data[n++] = (unsigned char)len;
                    memcpy(data + n, s, len);
                    n += (unsigned)len;
                }
                break;
            }
            default:
                break; /* k, - */
        }
    }
    if (!why && uirep_call_other_ship(c->spec, hook, args, pstk_capture_slot)) {
        why = "other_slot_ship";
        InterlockedIncrement64(&uirep_other_ship_refused);
    }
    if (why) {
        uirep_note_refusal_detail(uirep_hooks[hook].name, why, detail);
        return 0;
    }
    if (!uirep_push(UIREP_OP_CALL, data, n)) {
        return 0;
    }
    if (hook == UIREP_H_AP_START || hook == UIREP_H_AP_STOP) {
        uirep_act_note('a', UIREP_OP_CALL, hook == UIREP_H_AP_START ? 1 : 2); /* whose code asked */
    }
    if (c->returns == UIREP_RET_PREDICT && k >= 0) {
        a[k] = 1;
        return uirep_forward(hook, a);
    }
    return 1;
}
/* The bytes a call's arguments take on the wire; 0 = not a valid call. */
static unsigned uirep_call_length(const uirep_call_spec *c, const unsigned char *data, unsigned n) {
    unsigned at = 1;
    for (unsigned i = 0; c->spec[i]; i++) {
        unsigned need = c->spec[i] == 'C' || c->spec[i] == 'I' || c->spec[i] == 'i' ? UIREP_REF
                        : c->spec[i] == 'b'                                         ? 1
                        : c->spec[i] == 'w'                                         ? 4
                        : c->spec[i] == 'V'                                         ? 16
                                                                                    : 0;
        if (c->spec[i] == 's') {
            if (at >= n || data[at] > UIREP_STRING_MAX) {
                return 0;
            }
            need = 1u + data[at];
        }
        if (need > n - at) {
            return 0;
        }
        at += need;
    }
    return at;
}
static void
scf_frame_top(void); /* core/scope_flags.h: the frame thread's scope flags count from such an entry */
/* The step driver (Rust, step_driver.rs): with native_gate_step_driver the probe's step runs once at the outermost
 * Move's end, and native_gate_ui_cap leaves out a Move that comes sooner than the cap: the step runs without it. */
#ifdef X4_RUST_BRIDGE
extern int x4step_move_begin(void);
extern int x4step_move_skip(void);
extern void x4step_move_finish(int skipped);
extern void x4step_move_cancel(void);
extern void x4step_move_reset(void);
extern uint64_t x4step_count(int which);
extern int x4mprof_enter(int outer);
extern void x4mprof_leave(void);
#else /* a C build has no driver: every Move runs and the step stays in onUpdate */
static int x4step_move_begin(void) {
    return 0;
}
static int x4step_move_skip(void) {
    return 0;
}
static void x4step_move_finish(int skipped) {
    (void)skipped;
}
static void x4step_move_cancel(void) {
}
static void x4step_move_reset(void) {
}
static uint64_t x4step_count(int which) {
    (void)which;
    return 0;
}
static int x4mprof_enter(int outer) {
    (void)outer;
    return 0;
}
static void x4mprof_leave(void) {
}
#endif
/* X4's UI move; what its menus ask of a container's needs lies in copies of their own until it ends. */
static void uirep_x4_move(void *self, int outer) {
    if (!outer) {
        uirep_fn.ui_move(self);
        return;
    }
    ul_need_ui(1);
    __try {
        uirep_fn.ui_move(self);
    } __finally {
        ul_need_ui(0);
    }
}
static void uirep_ui_move(void *self) {
    if (ppar_ui_thread_move(self)) {
        return;
    }
    const int outer = InterlockedIncrement(&uirep_ui_depth) == 1;
    if (outer) {
        uicons_cid_ui(1);
        uicode_ui(1);
        scf_frame_top();
    } /* the station editor's ID draws stay local (presentation/ui/menus/ui_construct.h) */
    const int driver = outer && x4step_move_begin();
    int profiled = 0;
    __try {
        const int skipped = driver && x4step_move_skip();
        if (!skipped) {
            profiled = x4mprof_enter(outer);
            uirep_x4_move(self, outer);
            if (profiled) {
                profiled = 0;
                x4mprof_leave();
            }
        }
        if (driver) {
            x4step_move_finish(skipped);
        }
    } __finally {
        if (profiled) {
            x4mprof_leave();
        }
        if (driver) {
            x4step_move_cancel();
        }
        if (!InterlockedDecrement(&uirep_ui_depth)) {
            uicons_cid_ui(0);
            uicode_ui(0);
        }
    }
}
#endif /* X4MP_RUST_UI_REPLAY */
