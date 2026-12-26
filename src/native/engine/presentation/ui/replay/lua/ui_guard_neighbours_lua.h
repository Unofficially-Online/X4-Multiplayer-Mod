/* The arming calls of two neighbours the probe makes right after gate.ui_guard: gate.ui_compslot,
 * gate.ui_compslot_talk (presentation/ui/menus/ui_compslot.h) and gate.ui_reload_hold
 * (players/ui_reload_hold.h). Included by presentation/ui/replay/ui_guard/ui_guard_lua.h at the spot
 * they stood, so they stay C when the guard is in Rust. Every call runs on X4's UI thread. */

/* gate.ui_compslot(parts, suit): the interact menu's PerformCompSlotPlayerAction, captured and replayed by the
 * action's class; suit 1: the map's Teleport from a spacesuit (native_gate_suit_teleport). 1, or 0 and the
 * reason. */
static int lua_ui_compslot(lua_State *L) {
    uirep_refuse("arguments");
    uics_lua_number = (double (*)(
            void *, int))p_lua_tonumber; /* PerformAction's arguments (the instant action's claim) */
    uics_parts_wanted = p_lua_tonumber(L, 1) == 1.0;
    uics_goto_suit_on = p_lua_tonumber(L, 2) == 1.0;
    const int ok = accept_ui() && !stats.issued && uics_arm();
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, uirep_arm_why, strlen(uirep_arm_why));
    return 2;
}
/* gate.pilot_suited(slot): 1 while that slot's player may take the map's Teleport from its own spacesuit
 * (presentation/ui/menus/ui_compslot/decide.h uics_goto_suited), else 0. Simulation state: the same answer on every
 * client at the same tick. */
static int lua_pilot_suited(lua_State *L) {
    const double slot = p_lua_tonumber(L, 1);
    int suited = 0;
    if (accept_ui() && isfinite(slot) && floor(slot) == slot && slot >= 1 && slot <= PILOT_SLOTS) {
        suited = uics_goto_suited((unsigned)slot);
    }
    p_lua_pushnumber(L, suited);
    return 1;
}
/* The local camera pick passed the pilot seat checks. */
static int lua_ui_compslot_seat_hint(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() && uics_seat_hint_take());
    return 1;
}
/* A walking guest could not go straight to the slot ship. */
static int lua_ui_compslot_picker(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() && ptele_picker_take());
    return 1;
}
/* gate.ui_compslot_talk(): the person this client's player clicked on foot, or called by the comm key, since the last
 * call: its runtime ID in decimal, nil for none; then the wing key it pressed: 1 attack, 2 resume, 0 none; then
 * where a teleport key asked to go, as the first. */
static void lua_push_runtime_id(lua_State *L, uint64_t id) {
    char text[24];
    if (id) {
        const int n = snprintf(text, sizeof(text), "%llu", (unsigned long long)id);
        p_lua_pushlstring(L, text, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
}
static int lua_ui_compslot_talk(lua_State *L) {
    const int on = accept_ui() && uics_armed;
    lua_push_runtime_id(L, on ? uics_talk_take() : 0);
    p_lua_pushnumber(L, on ? uics_wing_take() : 0);
    lua_push_runtime_id(L, on ? uics_go_take() : 0);
    return 3;
}
/* gate.ui_reload_hold(): X4's UI reloads wait for the session's end. 1, or 0 and the reason. */
static int lua_ui_reload_hold(lua_State *L) {
    const int ok = accept_ui() && uirh_arm();
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, uirh_why, strlen(uirh_why));
    return 2;
}

#define UICS_MESSAGE_TABLE 0x6cf2768u
#define UICS_MESSAGE_BANKS 88u
static const char *uics_message_part(uint32_t id, uint64_t *component, unsigned char **record,
                                     uint32_t *klass, char *name) {
    uics_message_details details;
    unsigned char *message = NULL, *container = NULL, *action = NULL;
    int fault = 0, kind = -1;
    if (!uics_message_fn || !uics_details_fn) {
        return "unpinned";
    }
    memset(&details, 0, sizeof(details));
    __try {
        message = uics_message_fn(id);
        if (message) {
            (void)uics_details_fn(&details, id);
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    if (fault || !message || !details.component) {
        return "message";
    }
    if (!x4_ui_message_read_action_container_at(message, &container, 8) || !container ||
        (kind = uics_container_kind(container)) < 0) {
        return "container";
    }
    action = uics_action(container, 0, kind);
    *klass = uics_action_class(action);
    *component = details.component;
    if (!uics_name(details.connection, name)) {
        name[0] = 0;
    }
    if (!action || !read_local(action + UICS_TRIGGER_RECORD, record, 8)) {
        *record = NULL;
    }
    return NULL;
}

/* Test fixture. Enumerate live messages by bank, index and generation. */
static int lua_ui_compslot_parts(lua_State *L) {
    const double want = p_lua_tonumber(L, 1);
    char text[600];
    int n = 0;
    unsigned char *table = NULL;
    if (!accept_ui() || !uics_armed || !pnat_base || !isfinite(want) || want < 1 ||
        want >= 9007199254740992.0 || !read_local(X4B(pnat_base, UICS_MESSAGE_TABLE), &table, 8) || !table) {
        p_lua_pushnil(L);
        return 1;
    }
    text[0] = 0;
    for (unsigned bank = 0; bank < 8; bank++) {
        unsigned char *blocks = NULL;
        if (!read_local(table + UICS_MESSAGE_BANKS + bank * 8u, &blocks, 8) || !blocks) {
            continue;
        }
        for (unsigned i = 0; i < 32768u; i++) {
            const unsigned j = i % 3u;
            uint32_t used = 0, generation = 0;
            unsigned char *block = blocks + (i / 3u) * 32u;
            if (!read_local(block + 28u, &used, 4) || !((used >> (j * 4u + 16u)) & 1u) ||
                !read_local(block + 24u + (j >> 1) * 4u, &generation, 4)) {
                continue;
            }
            const uint32_t id = ((bank << 15 | i) + 1u) | (((generation >> ((j & 1u) * 16u)) & 8191u) << 18);
            uint64_t component = 0;
            unsigned char *record = NULL;
            uint32_t klass = 0;
            char name[UICS_NAME_MAX + 1];
            if (uics_message_part(id, &component, &record, &klass, name) || component != (uint64_t)want ||
                !uics_is_part(klass)) {
                continue;
            }
            const int m =
                    snprintf(text + n, sizeof(text) - (size_t)n, "%s%u:%s:%x", n ? " " : "", id, name, klass);
            if (m <= 0 || (size_t)(n + m) >= sizeof(text)) {
                i = 32768u;
                bank = 8;
                break;
            }
            n += m;
        }
    }
    p_lua_pushlstring(L, text, (size_t)n);
    return 1;
}

/* Report every slot’s state by message ID or by simulation component and connection. */
static int lua_ui_compslot_part(lua_State *L) {
    const double id = p_lua_tonumber(L, 1);
    char text[160], name[UICS_NAME_MAX + 1];
    int n = 0;
    uint64_t component = 0;
    unsigned char *record = NULL;
    uint32_t klass = 0;
    const char *connection = p_lua_tolstring(L, 2, NULL);
    if (connection && accept_ui() && uics_armed && isfinite(id) && id >= 1 && id < 9007199254740992.0) {

        component = (uint64_t)id;
        record = uics_part_record(uirep_component(component), connection);
        klass = record ? UICS_CLASS_TRIGGER : 0;
        if (!record) {
            p_lua_pushnil(L);
            return 1;
        }
    } else if (!accept_ui() || !uics_armed || !isfinite(id) || id < 1 || id >= 4294967296.0 ||
               uics_message_part((uint32_t)id, &component, &record, &klass, name)) {
        p_lua_pushnil(L);
        return 1;
    }
    n = snprintf(text, sizeof(text), "class=%x", klass);
    unsigned char *const at = uirep_component(component);
    if (uics_is_part(klass) && record && at) {
        for (unsigned k = 1; k <= PILOT_SLOTS && n > 0 && (size_t)n < sizeof(text); k++) {
            unsigned char *const player = uics_slot_player(k), *const entry =
                                                                       player ? uics_part_entry(player, at,
                                                                                                record)
                                                                              : NULL;
            if (k > 1 && !player) {
                continue;
            }
            n += entry ? snprintf(text + n, sizeof(text) - (size_t)n, " %s%u=%d", k == 1 ? "p" : "s", k,
                                  uics_entry_int(entry, UICS_ENTRY_STATE))
                       : snprintf(text + n, sizeof(text) - (size_t)n, " %s%u=-", k == 1 ? "p" : "s", k);
        }
    }
    if (n <= 0 || (size_t)n >= sizeof(text)) {
        n = (int)strlen(text);
    }
    p_lua_pushlstring(L, text, (size_t)n);
    return 1;
}

/* Inspect both lists for every player without changing any entries. */
static int lua_ui_compslot_group(lua_State *L) {
    const double id = p_lua_tonumber(L, 1);
    const char *connection = p_lua_tolstring(L, 2, NULL);
    char text[1600];
    if (!connection || !accept_ui() || !uics_armed || !isfinite(id) || id < 1 || id >= 9007199254740992.0) {
        p_lua_pushnil(L);
        return 1;
    }
    unsigned char *const component = uirep_component((uint64_t)id);
    unsigned char *const record = component ? uics_part_record(component, connection) : NULL;
    const int n = record ? uics_group_text(component, record, text, sizeof(text)) : 0;
    if (n <= 0) {
        p_lua_pushnil(L);
        return 1;
    }
    p_lua_pushlstring(L, text, (size_t)n);
    return 1;
}

/* Control runs send both choices at the same tick on every client. */
static int lua_ui_compslot_group_rest(lua_State *L) {
    char text[16];
    if (!accept_ui()) {
        p_lua_pushnil(L);
        return 1;
    }
    uics_group_after_on = p_lua_tonumber(L, 1) != 0.0;
    uics_group_update_on = p_lua_tonumber(L, 2) != 0.0;
    const int n = snprintf(text, sizeof(text), "%d:%d", uics_group_after_on, uics_group_update_on);
    p_lua_pushlstring(L, text, (size_t)(n > 0 ? n : 0));
    return 1;
}

/* gate.ui_compslot_walk_back(slot), test scripts only: 'M A/B/C'. M 1 that slot's walker was put back into its own ship
 * on this PC alone (presentation/ui/menus/ui_compslot/c_kept_seat.h), 0 it was in no other one or slot 0 (read only).
 * A/B/C the status row's seat_walked. */
static int lua_ui_compslot_walk_back(lua_State *L) {
    const double k = p_lua_tonumber(L, 1);
    char text[96];
    if (!accept_ui()) {
        p_lua_pushnil(L);
        return 1;
    }
    const int moved = k >= 2 && k <= PILOT_SLOTS && uics_seat_walk_back((unsigned)k);
    const int n = snprintf(text, sizeof(text), "%d %lld/%lld/%lld", moved, uics_walked_count(0),
                           uics_walked_count(1), uics_walked_count(2));
    p_lua_pushlstring(L, text, (size_t)(n > 0 ? n : 0));
    return 1;
}

/* Announce the leave and return the hold status on the UI thread. */
static int lua_ui_reload_leave(lua_State *L) {
    char out[160];
    const int n = accept_ui() ? uirh_leave_now(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

/* Keep the reason and tick in this copy across a UI reload. A fresh probe can
 * query the note to restore the ended page. */
static struct {
    char cause[24];
    int reason;
    uint64_t tick;
} end_note;
static int lua_ended_note(lua_State *L) {
    if (!accept_ui()) {
        p_lua_pushnil(L);
        return 1;
    }
    size_t size = 0;
    const char *cause = p_lua_tolstring(L, 1, &size);
    if (cause) {
        if (!size || size >= sizeof(end_note.cause)) {
            p_lua_pushnumber(L, 0);
            return 1;
        }
        memcpy(end_note.cause, cause, size);
        end_note.cause[size] = 0;
        end_note.reason = (int)p_lua_tonumber(L, 2);
        end_note.tick = stats.issued;
        p_lua_pushnumber(L, 1);
        return 1;
    }
    if (!end_note.cause[0]) {
        p_lua_pushnil(L);
        return 1;
    }
    p_lua_pushlstring(L, end_note.cause, strlen(end_note.cause));
    p_lua_pushnumber(L, end_note.reason);
    p_lua_pushnumber(L, (double)end_note.tick);
    return 3;
}
