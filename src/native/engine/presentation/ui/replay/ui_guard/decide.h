/* UI guard, part: the rows' view of a call's arguments, and the decision on every guarded call. */

/* ---- Rows: the call's arguments ---- */

static uint64_t uiguard_arg(const uint64_t *frame, unsigned i);
/* UI-only AddUITriggeredEvent calls, screen and control: no MD cue listens for them, so they run where they
 * are made. The list is tools/dev/ui_guard_inventory.py UI_ONLY_EVENTS and native_gate_ui_replay_core.lua
 * K.UI_ONLY. */
static const struct {
    const char *screen, *control;
} uiguard_ui_only[] = {{"TopLevelMenu", ""}};
static const char *(*uiguard_lua_string)(void *L, int index,
                                         size_t *length); /* lua_tolstring, set at the arming */
static unsigned char uiguard_args_kind[UIGUARD_MAX];
static volatile LONG64 uiguard_allowed;
/* Which entries' rows name their Lua arguments: AddUITriggeredEvent and SignalObject. */
static void uiguard_kinds(void) {
    for (unsigned i = 0; i < uiguard_count && i < UIGUARD_MAX; i++) {
        const uiguard_entry *e = &uiguard_tab[i];
        uiguard_args_kind[i] = e->kind != UIGUARD_LUA                    ? UIGUARD_ARGS_NONE
                               : !strcmp(e->name, "AddUITriggeredEvent") ? UIGUARD_ARGS_UI_EVENT
                               : !strcmp(e->name, "SignalObject")        ? UIGUARD_ARGS_SIGNAL
                                                                         : UIGUARD_ARGS_NONE;
    }
}
/* The call's arguments into out ("screen/control" or "signal"); 1 when it is a UI-only
 * AddUITriggeredEvent. */
static int uiguard_args_of(unsigned kind, void *L, char out[UIGUARD_ARGS_TEXT]) {
    size_t n1 = 0, n2 = 0;
    const char *a = NULL, *b = NULL;
    char ta[UIGUARD_ARG_TEXT + 1], tb[UIGUARD_ARG_TEXT + 1];
    out[0] = '-';
    out[1] = 0;
    if (!kind || !L || !uiguard_lua_string) {
        return 0;
    }
    if (kind == UIGUARD_ARGS_UI_EVENT) {
        a = uiguard_lua_string(L, 1, &n1);
    }
    b = uiguard_lua_string(L, 2, &n2);
    uiguard_text(a, a ? n1 : 0, UIGUARD_ARG_TEXT, ta);
    uiguard_text(b, b ? n2 : 0, UIGUARD_ARG_TEXT, tb);
    if (kind == UIGUARD_ARGS_UI_EVENT) {
        snprintf(out, UIGUARD_ARGS_TEXT, "%s/%s", ta, tb);
    } else {
        snprintf(out, UIGUARD_ARGS_TEXT, "%s", tb);
    }
    if (kind != UIGUARD_ARGS_UI_EVENT || !a || !b) {
        return 0;
    }
    for (unsigned i = 0; i < UIGUARD_UI_ONLY; i++) {
        if (strlen(uiguard_ui_only[i].screen) == n1 && !memcmp(a, uiguard_ui_only[i].screen, n1) &&
            strlen(uiguard_ui_only[i].control) == n2 && !memcmp(b, uiguard_ui_only[i].control, n2)) {
            return 1;
        }
    }
    return 0;
}
/* Argument i of the hooked call as the shared routine saved it: frame = r10, r9, r8, rdx, rcx, return
 * address, home space, then the stack arguments. */
static uint64_t uiguard_arg(const uint64_t *frame, unsigned i) {
    static const unsigned slot[4] = {4, 3, 2, 1};
    return i < 4 ? frame[slot[i]] : frame[6 + i];
}

/* ---- The decision ---- */

/* The answer of a function that writes a struct (its first argument, hidden) and is not run: zeros, and the empty text in
 * every word that is one. */
static uint64_t uiguard_empty_record(unsigned index, const uint64_t *frame) {
    const uiguard_entry *e = &uiguard_tab[index];
    unsigned char *out = (unsigned char *)(uintptr_t)uiguard_arg(frame, 0);
    if (out) {
        memset(out, 0, e->size);
        for (unsigned s = 0; s < 8; s++) {
            if ((e->strings >> s) & 1u) {
                const char *empty = uiguard_empty;
                memcpy(out + 8 * s, &empty, 8);
            }
        }
    }
    return (uint64_t)(uintptr_t)out;
}
/* The answer a refused call gets: 0, the empty text, or the empty record. */
static uint64_t uiguard_empty_answer(unsigned index, const uint64_t *frame) {
    const uiguard_entry *e = &uiguard_tab[index];
    if (e->ret == UIGUARD_RET_STRING) {
        return (uint64_t)(uintptr_t)uiguard_empty;
    }
    return e->ret == UIGUARD_RET_STRUCT ? uiguard_empty_record(index, frame) : 0;
}
/* The question in the wait before the first step, on the thread that runs X4's Lua in it. The world is loading, and nothing
 * captures the Lua's calls yet: a deed would be done on this PC alone. Every call is counted by name, those of the wait's
 * groups are refused. Checks and X4's readers run. */
static int (*uiguard_wait_asks)(uint64_t caller); /* c_kept.h: 1 or 2 where X4's Lua calls while a world loads */
static int uiguard_decide_wait(unsigned index, const uint64_t *frame) {
    const uiguard_entry *e = &uiguard_tab[index];
    if (e->group == UIGUARD_G_READS ||
        (e->checkonly >= 0 && (uiguard_arg(frame, (unsigned)e->checkonly) & 0xffu))) {
        return 0;
    }
    InterlockedIncrement64(&uiguard_wait_calls[index]);
    if (!((uiguard_wait_groups >> e->group) & 1u)) {
        return 0;
    }
    uiguard_ret = uiguard_empty_answer(index, frame);
    InterlockedIncrement64(&uiguard_wait_refused[index]);
    return 1;
}
/* The shared routine's question, any thread: 0 = run X4's function, 1 = refused (uiguard_ret is the answer).
 * Only in a local phase, outside the probe's frame and the replay's apply: simulation callers pass. */
static int uiguard_decide(uint64_t index, const uint64_t *frame) {
    if (index >= uiguard_count) {
        return 0;
    }
    if (uiguard_wait == UIGUARD_WAIT_ON) { /* every other call is the load's or asks for it: X4's */
        const int asks = uiguard_wait_asks(frame[5]);
        if (asks) {
            if (asks == 2) {
                InterlockedIncrement64(&uiguard_wait_late);
            }
            return uiguard_decide_wait((unsigned)index, frame);
        }
        InterlockedIncrement64(&uiguard_passed);
        return 0;
    }
    const uiguard_entry *e = &uiguard_tab[index];
    if (!uiguard_live || uirep_stopped || InterlockedCompareExchange(&uirep_replaying, 0, 0) ||
        InterlockedCompareExchange(&rid_probe_frame, 0, 0) || !uirep_local_phase()) {
        InterlockedIncrement64(&uiguard_passed);
        return 0;
    }
    if (e->checkonly >= 0 && (uiguard_arg(frame, (unsigned)e->checkonly) & 0xffu)) {
        InterlockedIncrement64(&uiguard_queries);
        return 0;
    }
    uiguard_detail[0] = 0;
    {
        uiguard_claim_handler claim =
                index < UIGUARD_MAX && uiguard_claimed[index] ? uiguard_claim_by[index] : NULL;
        uint64_t v = 0;
        if (claim && claim((unsigned)index, frame, &v)) {
            uiguard_ret = v;
            return 1;
        }
    }
    if (!uiguard_selected(e)) {
        InterlockedIncrement64(&uiguard_passed);
        return 0;
    } /* installed for a claim only */
    char args[UIGUARD_ARGS_TEXT];
    int ui_only = uiguard_args_of(uiguard_args_kind[index], (void *)(uintptr_t)uiguard_arg(frame, 0), args);
    if (args[0] == '-' && !args[1] && uiguard_detail[0]) {
        memcpy(args, uiguard_detail, sizeof(args));
    }
    if (ui_only) { /* runs here, as X4's own; one row */
        InterlockedIncrement64(&uiguard_allowed);
        if (uiguard_ring_head - uiguard_ring_tail < UIGUARD_RING) {
            uiguard_refusal *r = &uiguard_ring[uiguard_ring_head % UIGUARD_RING];
            r->tick = stats.issued;
            r->index = (unsigned)index;
            r->ui_only = 1;
            memcpy(r->args, args, sizeof(args));
            ++uiguard_ring_head;
        } else {
            InterlockedIncrement64(&uiguard_ring_lost);
        }
        return 0;
    }
    uiguard_ret = uiguard_empty_answer((unsigned)index, frame);
    InterlockedIncrement64(&uiguard_refused);
    const LONG64 times = InterlockedIncrement64(&uiguard_refused_by[index]);
    if (e->group == UIGUARD_G_MODS) { /* one row a function and run of X4, with the page that called */
        if (times > 1) {
            return 1;
        }
        uiguard_page_name(e->kind == UIGUARD_LUA ? (void *)(uintptr_t)uiguard_arg(frame, 0) : uiguard_lua,
                          args);
    }
    if (uiguard_ring_head - uiguard_ring_tail < UIGUARD_RING) {
        uiguard_refusal *r = &uiguard_ring[uiguard_ring_head % UIGUARD_RING];
        r->tick = stats.issued;
        r->index = (unsigned)index;
        r->ui_only = 0;
        memcpy(r->args, args, sizeof(args));
        ++uiguard_ring_head;
    } else {
        InterlockedIncrement64(&uiguard_ring_lost);
    }
    return 1;
}
