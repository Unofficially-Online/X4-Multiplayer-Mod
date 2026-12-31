/* UI replay, Lua surface: arming (gate.ui_replay_pins, gate.ui_replay), the section queue (take, stage, push,
 * lua, result), references (ref, resolve, saved), the queue editor (queue_run, queue_seen, queue_index), and
 * local, bypass, frame, status, refusals, fail, missile_hold, ship_refused.
 * Callers: the probe at arming; native_gate_ui_replay_core.lua and the family cores every frame.
 * Turn on: native_gate_ui_replay (every family, on in every session). Every call runs on X4's UI thread.
 * History: docs/native/history/ui_replay.md */

/* Entry points: Lua methods registered in core/gate.c; Lua files in tools/dev/.
 *   pins, replay                     native_gate_probe.lua: the pin check, then after gate.pilot_stock and
 *                                    gate.pilot_present, before the first admitted tick
 *   take, stage, lua, result, fail   native_gate_ui_replay_core.lua every tick; fail also from the build and
 *                                    inventory cores
 *   push, local, bypass              the capture wrappers of the replay, build and inventory cores
 *   ref, resolve, saved              the probe and the replay core; saved for scripted runs
 *   queue_run, queue_seen,           native_gate_ui_replay_core.lua: the queue editor and the orders family
 *   queue_index, ship_refused
 *   frame, status, refusals          native_gate_ui_replay_core.lua: its rows and the info line
 *   missile_hold                     scripted bots only (native_gate_bot_*.lua) */

/* ---- Arming ---- */

/* gate.ui_replay_pins(): 1, or 0 and the first pin that differs from the pinned build.
 * gate.ui_replay answers later from this cached check. */
static int lua_ui_replay_pins(lua_State *L) {
    char why[32];
    int ok = accept_ui() && uirep_pins();
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    snprintf(why, sizeof(why), "pins_ui_replay:%x", pin_failed_rva);
    p_lua_pushlstring(L, why, strlen(why));
    return 2;
}
/* gate.ui_replay(families): a bit mask, 1 travel, 2 target, 4 orders. 1, or 0 and the reason.
 * An identical rerun after a reload answers 1. */
static int lua_ui_replay(lua_State *L) {
    double families = p_lua_tonumber(L, 1);
    uirep_refuse("arguments");
    int ok = isfinite(families) && floor(families) == families && families >= 1 &&
             families <= UIREP_FAMILIES && accept_ui() && uirep_arm((unsigned)families);
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, uirep_arm_why, strlen(uirep_arm_why));
    return 2;
}

/* ---- Sections: capture, stage, Lua-run events ---- */

/* gate.ui_replay_take(tick, budget bytes[, mode]): this tick's section from the queue in hex, nil when none
 * fits. mode 1: its build parts grow into the budget (the mux's last pass); mode 2: only the size of the
 * section mode 0 would take, a number, and nothing is taken (the mux's first pass). */
static int lua_ui_replay_take(lua_State *L) {
    double tick = p_lua_tonumber(L, 1), budget = p_lua_tonumber(L, 2), mode = p_lua_tonumber(L, 3);
    unsigned char section[UIREP_SECTION_MAX];
    char hex[2 * UIREP_SECTION_MAX + 1];
    const int ok = accept_ui() && uirep_armed && isfinite(tick) && tick >= 1 && floor(tick) == tick &&
                   isfinite(budget) && budget >= 0 && budget <= 255;
    if (mode == 2) {
        p_lua_pushnumber(L, ok ? uirep_take_room((uint64_t)tick, (unsigned)budget) : 0);
        return 1;
    }
    unsigned n = !ok         ? 0
                 : mode == 1 ? uirep_take_fill((uint64_t)tick, (unsigned)budget, section)
                             : uirep_take((uint64_t)tick, (unsigned)budget, section);
    if (!n) {
        p_lua_pushnil(L);
        return 1;
    }
    pilot_hex(section, n, hex);
    p_lua_pushlstring(L, hex, 2 * n);
    return 1;
}
/* gate.ui_replay_stage(slot, hex): stage an admitted section, on every client. 1, or 0 and why.
 * A refusal stops the session (UIREP_STOP_REASON). */
static int lua_ui_replay_stage(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    size_t length = 0;
    const char *text = p_lua_tolstring(L, 2, &length);
    unsigned char section[UIREP_SECTION_MAX];
    unsigned n = 0;
    const char *why = "ui_section";
    int ok = accept_ui() && uirep_armed && stats.active && boot_phase == 3 && isfinite(slot) &&
             floor(slot) == slot && slot >= 1 && slot <= PILOT_SLOTS &&
             pstk_unhex(text, length, section, sizeof(section), &n) &&
             uirep_stage((unsigned)slot, section, n, stats.issued, &why);
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    if (uirep_armed) {
        uirep_async_fail(why);
    }
    p_lua_pushlstring(L, why, strlen(why));
    return 2;
}
/* gate.ui_replay_push(op, hex): an event Lua captured from a wrapped Lua C function.
 * Lua runs it again at apply. */
static int lua_ui_replay_push(lua_State *L) {
    double op = p_lua_tonumber(L, 1);
    size_t length = 0;
    const char *text = p_lua_tolstring(L, 2, &length);
    unsigned char data[UIREP_EVENT_MAX];
    unsigned n = 0;
    int queue = (op == UIREP_OP_QUEUE_PARAM || op == UIREP_OP_QUEUE_LIST) &&
                (uirep_families & UIREP_FAMILY_QUEUE);
    int events = op == UIREP_OP_LUA_GLOBAL && (uirep_families & UIREP_FAMILY_EVENTS) &&
                 (pstk_capture_slot == 1 || mpp_armed); /* slot 1, every slot with missions per player */
    int trade = op == UITRADE_OP_LUA &&
                (uirep_families & UIREP_FAMILY_TRADE); /* any slot: its own faction pays */
    int inventory = op == UIINV_OP_CLICK && (uirep_families & UIREP_FAMILY_INVENTORY) &&
                    (pstk_capture_slot == 1 || mpp_armed); /* a slot's own scope */
    if (!accept_ui() || !uirep_armed ||
        (op != UIREP_OP_LUA_CALL && !queue && !events && !trade && !inventory)) {
        p_lua_pushnumber(L, 0);
        return 1;
    }
    if (length > 2 * UIREP_EVENT_MAX) {
        uirep_note_refusal(uirep_op_name((unsigned)op), "too_long");
        p_lua_pushnumber(L, 0);
        return 1;
    }
    if (!pstk_unhex(text, length, data, sizeof(data), &n)) {
        uirep_note_refusal(uirep_op_name((unsigned)op), "encoding");
        p_lua_pushnumber(L, 0);
        return 1;
    }
    p_lua_pushnumber(L, uirep_push((unsigned)op, data, n));
    return 1;
}
/* gate.ui_replay_lua(tick): the Lua-run events due now, "slot:op:hex;...", nil when none. */
static int lua_ui_replay_lua(lua_State *L) {
    static char out[PILOT_SLOTS * UIREP_EVENTS_MAX * 32 + 4096];
    double tick = p_lua_tonumber(L, 1);
    int n = accept_ui() && uirep_armed && isfinite(tick) && tick >= 1 && floor(tick) == tick
                    ? uirep_lua_events((uint64_t)tick, out, sizeof(out))
                    : 0;
    if (n < 0) {
        uirep_async_fail("ui_lua_overflow");
        n = 0;
    }
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* gate.ui_replay_local(): 1 when a call now is this client's own UI, which the Lua core's wrappers capture.
 * 0 when the call runs as it is: the simulation, the probe's own frame, a replay at apply. */
static int lua_ui_replay_local(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() && uirep_armed && uirep_capture_now() &&
                                !InterlockedCompareExchange(&rid_probe_frame, 0, 0));
    return 1;
}
/* gate.ui_replay_bypass(1|0): the probe's own calls of stock functions at apply reach them unchanged. */
static int lua_ui_replay_bypass(lua_State *L) {
    double on = p_lua_tonumber(L, 1);
    if (accept_ui() && uirep_armed) {
        InterlockedExchange(&uirep_replaying, on == 1);
    }
    return 0;
}
#ifdef X4_RUST_BRIDGE
/* perf/sector_owner/compared.rs: one PC works out the place player `slot` is in; what is compared of that player: 0 nothing, else
 * *target is the number every PC knows the soft target by */
extern int32_t x4sown_player_apart(uint32_t slot);
extern int32_t x4sown_compares(uint32_t slot, uint64_t *target);
#else
#ifndef X4SOWN_PLAYER_APART_IS_HERE /* players/on_foot/pilot_foot/receipt.h */
static int32_t x4sown_player_apart(uint32_t slot) {
    (void)slot;
    return 0;
}
#endif
static int32_t x4sown_compares(uint32_t slot, uint64_t *target) {
    (void)slot;
    (void)target;
    return 1;
}
#endif
/* gate.ui_replay_mute(slot|0|-1, first, nobodys): this client's calls are that slot's PC's to make (a mod's
 * one answer); how many so far, and how many rules this client's pages have made. -1: this client gives the
 * answer, its own calls count; before its window opens they wait. first: the answer has run already, and
 * this is the number of the first rule it made: the creates here are told that one and the next. nobodys 1:
 * the word is no player's (uirep_owners_word). The third number: how many rules the calls taken here would
 * have made. */
static int lua_ui_replay_mute(lua_State *L) {
    const double slot = p_lua_tonumber(L, 1);
    const int on = slot == -1 || (slot >= 1 && slot <= PILOT_SLOTS) ? (int)slot : 0;
    const double number = p_lua_tonumber(L, 2);
    const unsigned first = on > 0 && number >= 1 && number <= UINT32_MAX ? (unsigned)number : 0u;
    uirep_owners_word = on > 0 && p_lua_tonumber(L, 3) == 1;
    p_lua_pushnumber(L, accept_ui() && uirep_armed ? (double)uirep_mute(on, first) : 0);
    p_lua_pushnumber(L, (double)uifac_token_seq);
    p_lua_pushnumber(L, (double)uirep_mute_creates());
    return 3;
}
/* gate.ui_replay_result(tick, ok, slot): what X4 made of player slot's Lua-run event; joins the receipt, but not where one PC
 * works out that player's place: a person or a crate of there may be on that PC alone, and 'gone' on the others. */
static int lua_ui_replay_result(lua_State *L) {
    double tick = p_lua_tonumber(L, 1), ok = p_lua_tonumber(L, 2), slot = p_lua_tonumber(L, 3);
    if (accept_ui() && uirep_armed && isfinite(tick) && tick >= 1) {
        if (slot >= 1 && slot <= PILOT_SLOTS && x4sown_player_apart((uint32_t)slot)) {
            if (ok != 1) {
                InterlockedIncrement64(&uirep_lua_errors);
            }
        } else {
            uirep_result((uint64_t)tick, ok == 1);
        }
    }
    return 0;
}
/* gate.ui_replay_fail(why): Lua found a section it cannot apply; the next pass stops (UIREP_STOP_REASON).
 * why is static: the stop keeps the pointer. */
static int lua_ui_replay_fail(lua_State *L) {
    size_t length = 0;
    const char *text = p_lua_tolstring(L, 1, &length);
    static char why[64];
    if (accept_ui() && uirep_armed) {
        snprintf(why, sizeof(why), "%.*s", (int)(length < sizeof(why) - 1 ? length : sizeof(why) - 1),
                 text ? text : "ui_lua");
        uirep_async_fail(why);
    }
    return 0;
}
/* gate.ui_replay_split('apart'|'in_sync'|nil): Lua's split verdict (the probe, every frame); in a game
 * known apart a reference that differs refuses its action instead of stopping (apply.h's uirep_split).
 * Answers the state:
 * "apart=<0|1> sections=<n> refs=<n> last=<tick>:<slot>:<kind>". */
static int lua_ui_replay_split(lua_State *L) {
    size_t length = 0;
    const char *text = p_lua_tolstring(L, 1, &length);
    char out[160];
    if (accept_ui() && text && (!strcmp(text, "apart") || !strcmp(text, "in_sync"))) {
        InterlockedExchange(&uirep_split.apart, text[0] == 'a');
        gate_split_set(text[0] == 'a'); /* every stop of the split class (core/gate/split_hold.h) */
    }
    int n = snprintf(out, sizeof(out), "apart=%ld sections=%lld refs=%lld last=%llu:%u:%s",
                     (long)InterlockedCompareExchange(&uirep_split.apart, 0, 0),
                     (long long)InterlockedCompareExchange64(&uirep_split.sections, 0, 0),
                     (long long)InterlockedCompareExchange64(&uirep_split.refs, 0, 0),
                     (unsigned long long)uirep_split.tick, uirep_split.slot, uirep_split.kind);
    p_lua_pushlstring(L, out, n > 0 && (size_t)n < sizeof(out) ? (size_t)n : 0);
    return 1;
}
/* gate.stop_held(): the stops held out of sync (core/gate/split_hold.h):
 * "apart=<0|1> held=<n> reasons=<k> last=<reason>:<why>:<tick>"; gate.stop_held('row'): the next pending
 * STOP_HELD row ("reason= why= tick= count= held="), nil when none (the probe drains them every frame). */
static int lua_stop_held(lua_State *L) {
    size_t length = 0;
    const char *text = p_lua_tolstring(L, 1, &length);
    char out[SPLIT_HOLD_ROW_BYTES];
    int n = text && !strcmp(text, "row") ? gate_split_next_row(out, sizeof(out))
                                         : gate_split_status(out, sizeof(out));
    if (n <= 0) {
        p_lua_pushnil(L);
        return 1;
    }
    p_lua_pushlstring(L, out, (size_t)n);
    return 1;
}

/* ---- References ---- */

/* gate.ui_replay_ref(decimal runtime ID): its reference (hex), nil when it names no component. */
static int lua_ui_replay_ref(lua_State *L) {
    size_t length = 0;
    const char *text = p_lua_tolstring(L, 1, &length);
    unsigned char ref[UIREP_REF];
    char hex[2 * UIREP_REF + 1];
    uint64_t runtime = text && length && length < 21 ? strtoull(text, NULL, 10) : 0;
    if (!accept_ui() || !uirep_armed || !runtime || !uirep_component(runtime)) {
        p_lua_pushnil(L);
        return 1;
    }
    uirep_put_ref(ref, runtime);
    pilot_hex(ref, UIREP_REF, hex);
    p_lua_pushlstring(L, hex, 2 * UIREP_REF);
    return 1;
}
/* gate.ui_replay_resolve(hex): the decimal runtime ID. nil,'gone' is the same everywhere.
 * nil,'mismatch' stops the session. */
static int lua_ui_replay_resolve(lua_State *L) {
    size_t length = 0;
    const char *text = p_lua_tolstring(L, 1, &length);
    unsigned char ref[UIREP_REF];
    unsigned n = 0;
    uint64_t runtime = 0;
    unsigned char *component = NULL;
    if (!accept_ui() || !uirep_armed || !pstk_unhex(text, length, ref, sizeof(ref), &n) || n != UIREP_REF) {
        p_lua_pushnil(L);
        p_lua_pushlstring(L, "encoding", 8);
        return 2;
    }
    int resolved = uirep_resolve(ref, &runtime, &component);
    if (resolved < 0) {
        uirep_async_fail("ui_ref_mismatch");
        p_lua_pushnil(L);
        p_lua_pushlstring(L, "mismatch", 8);
        return 2;
    }
    if (!resolved) {
        InterlockedIncrement64(&uirep_stale);
        p_lua_pushnil(L);
        p_lua_pushlstring(L, "gone", 4);
        return 2;
    }
    char decimal[24];
    int m = snprintf(decimal, sizeof(decimal), "%llu", (unsigned long long)runtime);
    p_lua_pushlstring(L, decimal, (size_t)m);
    return 1;
}
/* gate.ui_replay_saved(16 hex): the decimal runtime ID of a saved object, nil when not exactly one.
 * For scripted runs. */
static int lua_ui_replay_saved(lua_State *L) {
    size_t length = 0;
    const char *text = p_lua_tolstring(L, 1, &length);
    uint64_t saved = text && length == 16 ? strtoull(text, NULL, 16) : 0, runtime = 0;
    if (accept_ui() && uirep_armed && saved) {
        runtime = pilot_reverse(saved);
    }
    if (!runtime) {
        p_lua_pushnil(L);
        return 1;
    }
    char decimal[24];
    int m = snprintf(decimal, sizeof(decimal), "%llu", (unsigned long long)runtime);
    p_lua_pushlstring(L, decimal, (size_t)m);
    return 1;
}

/* ---- The queue editor ---- */

/* gate.ui_replay_queue_run(slot, hex): one queue editor event, every client in the probe's frame.
 * 1 and X4's answer, or 0 and why nothing ran, the same everywhere. A decode error or references that differ
 * stop the session (UIREP_STOP_REASON). */
static int lua_ui_replay_queue_run(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    size_t length = 0;
    const char *text = p_lua_tolstring(L, 2, &length);
    unsigned char data[UIREP_EVENT_MAX];
    unsigned n = 0;
    char what[96] = "refused";
    int r = -1;
    if (accept_ui() && uirep_armed && (uirep_families & UIREP_FAMILY_QUEUE) &&
        InterlockedCompareExchange(&uirep_replaying, 0, 0) && isfinite(slot) && floor(slot) == slot &&
        slot >= 1 && slot <= PILOT_SLOTS && text && pstk_unhex(text, length, data, sizeof(data), &n)) {
        r = uirep_queue_run((unsigned)slot, data, n, what, sizeof(what));
    }
    if (r < 0) {
        uirep_async_fail(!strcmp(what, "ref_mismatch") ? "ui_ref_mismatch" : "ui_queue");
    }
    p_lua_pushnumber(L, r > 0);
    p_lua_pushlstring(L, what, strlen(what));
    return 2;
}
/* gate.ui_replay_queue_seen([decimal controllable, index]): this client's slot's applied creates, carried by its
 * queue events; where the order at that index has a name (queue.h) a text "<seen>:<name, 16 hex digits>". */
static int lua_ui_replay_queue_seen(lua_State *L) {
    const uint32_t seen = accept_ui() && uirep_armed ? uirep_q_own_applied() : 0;
#ifndef X4MP_RUST_UI_REPLAY /* the Rust twin has no names yet */
    size_t length = 0;
    const char *text = p_lua_tolstring(L, 1, &length);
    double index = p_lua_tonumber(L, 2);
    uint64_t ctl = text && length && length < 21 ? strtoull(text, NULL, 10) : 0;
    uint64_t name = accept_ui() && uirep_armed && ctl && isfinite(index) && index >= 1 && index <= 65535 &&
                                    floor(index) == index
                            ? uirep_q_name(ctl, (uint64_t)index)
                            : 0;
    if (name) {
        char out[40];
        int n = snprintf(out, sizeof(out), "%u:%016llx", seen, (unsigned long long)name);
        p_lua_pushlstring(L, out, (size_t)n);
        return 1;
    }
#endif
    p_lua_pushnumber(L, (double)seen);
    return 1;
}
/* gate.ui_replay_queue_index(slot, decimal controllable, index, seen[, name]): the order index a Lua-run event
 * meant; -1: that order is over. */
static int lua_ui_replay_queue_index(lua_State *L) {
    double slot = p_lua_tonumber(L, 1), index = p_lua_tonumber(L, 3), seen = p_lua_tonumber(L, 4);
    size_t length = 0;
    const char *text = p_lua_tolstring(L, 2, &length);
    uint64_t ctl = text && length && length < 21 ? strtoull(text, NULL, 10) : 0;
    if (!accept_ui() || !uirep_armed || !isfinite(slot) || slot < 1 || slot > PILOT_SLOTS ||
        !isfinite(index) || index < 0 || index > 4294967295.0 || floor(index) != index || !isfinite(seen) ||
        seen < 0 || seen > 65535) {
        p_lua_pushnumber(L, isfinite(index) ? index : 0.0);
        return 1;
    }
#ifdef X4MP_RUST_UI_REPLAY
    p_lua_pushnumber(L, (double)uirep_q_map((unsigned)slot, ctl, (uint32_t)index, (uint32_t)seen));
#else
    size_t digits = 0;
    const char *hex = p_lua_tolstring(L, 5, &digits);
    int over = 0;
    uint32_t place = uirep_q_place((unsigned)slot, ctl, (uint32_t)index, (uint32_t)seen,
                                   hex && digits == 16 ? strtoull(hex, NULL, 16) : 0, &over);
    if (over) {
        InterlockedIncrement64(&uirep_q_over);
    }
    p_lua_pushnumber(L, over ? -1.0 : (double)place);
#endif
    return 1;
}
/* gate.ui_replay_ship_refused(decimal runtime ID, slot[, apply]): 1 when no order of that slot may change the ship.
 * That is another player's ship, or one a player holds a post on (uirep_slot_ship_for). With apply 1 also a ship of
 * another player's company: 2 (uirep_friends_ship). The Lua core's orders and queue families ask it. */
static int lua_ui_replay_ship_refused(lua_State *L) {
    size_t length = 0;
    const char *text = p_lua_tolstring(L, 1, &length);
    double slot = p_lua_tonumber(L, 2);
    uint64_t runtime = text && length && length < 21 ? strtoull(text, NULL, 10) : 0;
    int refused = !accept_ui() || !uirep_armed || !runtime || !isfinite(slot) || floor(slot) != slot || slot < 1 ||
                  slot > PILOT_SLOTS || uirep_slot_ship_for(runtime, (unsigned)slot);
    if (!refused && p_lua_tonumber(L, 3) == 1.0 && uirep_friends_ship(runtime, (unsigned)slot)) {
        refused = 2;
    }
    p_lua_pushnumber(L, refused);
    return 1;
}

/* ---- Rows ---- */

static int32_t (*uirep_compares)(uint32_t slot, uint64_t *target) = x4sown_compares; /* a test has its own */
/* `text`, a row of uirep_frame_text's with `length` characters, as the PCs compare it with sector sharing: `own` for a player
 * whose place one PC works out, and a target by the number every PC knows it by. 0: as `text` is. */
static int uirep_frame_compared(const char *text, int length, char *out, size_t capacity) {
    const char *end = text + length, *at = memchr(text, '|', (size_t)length);
    int n = at ? (int)(at - text) : 0, other = 0;
    if (!at || (size_t)n >= capacity) {
        return 0;
    }
    memcpy(out, text, (size_t)n);
    for (uint32_t k = 1; at < end; k++) { /* at: the mark in front of player k's "activity/target..." */
        const char *next = memchr(at + 1, ',', (size_t)(end - at - 1));
        next = next ? next : end;
        const char *slash = memchr(at + 1, '/', (size_t)(next - at - 1));
        char *rest = NULL;
        const uint64_t target = slash ? strtoull(slash + 1, &rest, 16) : 0;
        uint64_t same = target;
        const int all = uirep_compares(k, &same);
        int more;
        if (!all) {
            more = snprintf(out + n, capacity - (size_t)n, "%cown", *at);
        } else if (same != target) {
            more = snprintf(out + n, capacity - (size_t)n, "%.*s%llx%.*s", (int)(slash + 1 - at), at,
                            (unsigned long long)same, (int)(next - rest), rest);
        } else {
            more = snprintf(out + n, capacity - (size_t)n, "%.*s", (int)(next - at), at);
        }
        if (more < 0 || (size_t)more >= capacity - (size_t)n) {
            return 0;
        }
        other |= !all || same != target;
        n += more;
        at = next;
    }
    return other ? n : 0;
}
/* gate.ui_replay_frame(): this frame's row, nil when the replay is not armed. Behind it, with sector sharing, the row as the
 * PCs compare it, when that is another one. */
static int lua_ui_replay_frame(lua_State *L) {
    char out[512], compared[1024];
    int n = accept_ui() && uirep_armed ? uirep_frame_text(out, sizeof(out)) : 0;
    if (!n) {
        p_lua_pushnil(L);
        return 1;
    }
    p_lua_pushlstring(L, out, (size_t)n);
    n = uirep_frame_compared(out, n, compared, sizeof(compared));
    if (!n) {
        return 1;
    }
    p_lua_pushlstring(L, compared, (size_t)n);
    return 2;
}
/* gate.ui_replay_status(): the status row, nil when the replay is not armed. */
static int lua_ui_replay_status(lua_State *L) {
    char out[2048];
    int n = accept_ui() && uirep_armed ? uirep_status(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* gate.ui_replay_refusals(): "tick:what:why,..." since the last call, nil when none. */
static int lua_ui_replay_refusals(lua_State *L) {
    char out[2048];
    int n = accept_ui() && uirep_armed ? uirep_refusals_text(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

/* ---- Test runs without people ---- */

/* gate.ui_replay_missile_hold(1|0): the missile family's scripted secondary trigger, for runs without people.
 * The client's record carries it as if the button were held (players/input/pilot_stock.h PSTK_FLAG_FIRE2). */
static int lua_ui_replay_missile_hold(lua_State *L) {
    double on = p_lua_tonumber(L, 1);
    int ok = accept_ui() && uirep_armed && (uirep_families & UIREP_FAMILY_MISSILES) && pfire_armed &&
             (on == 0 || on == 1);
    if (ok) {
        pstk_fire2_scripted = on == 1;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}
