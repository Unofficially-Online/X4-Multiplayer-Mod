/* Pilot inputs, Lua methods shared by both builds. */

/* Entry points.
 *   gate.<name>                 lua_<name>, registered in core/gate.c (METHOD). The probe calls them on the
 *                               UI thread: arming before the first tick, rows each UI frame, join records at
 *                               their tick. Bots and the UI replay's scripts call the test ones.
 *   pilot_why_text(out, size)   gate.pilot_why: every module's stage for the probe's STOP path
 *   pmag_key_walk(...)          pilot_stock's replay walk (frame thread): another slot's container magnet key
 * Each call's comment names its arguments, its answer and when it is asked. The other pilot modules' calls
 * are in their own Lua files, which core/gate.c includes right after this one. */

/* Switches: none of its own. Each call arms or reads a module with its own switches and stop reasons. */

#ifndef X4MP_RUST_PILOT_INPUTS
/* ---- Pilot inputs (players/input/pilot_inputs.h) ---- */

/* gate.pilot_inputs(manifest, source, delay, start, stop, suppress): arm piloting ('script' or 'wire'). */
static int lua_pilot_inputs(lua_State *L) {
    size_t length = 0;
    const char *manifest = p_lua_tolstring(L, 1, NULL), *source = p_lua_tolstring(L, 2, &length);
    double delay = p_lua_tonumber(L, 3), start = p_lua_tonumber(L, 4), stop = p_lua_tonumber(L, 5),
           suppress = p_lua_tonumber(L, 6);
    unsigned kind = source && !strcmp(source, "script") ? PILOT_SOURCE_SCRIPT
                    : source && !strcmp(source, "wire") ? PILOT_SOURCE_WIRE
                                                        : 0;
    int ok = kind && isfinite(delay) && floor(delay) == delay && delay >= 0 && delay <= PILOT_DELAY_MAX &&
             isfinite(start) && floor(start) == start && start >= 1 && start <= PILOT_TICK_MAX &&
             isfinite(stop) && floor(stop) == stop && stop <= PILOT_TICK_MAX &&
             (suppress == 0 || suppress == 1) &&
             pilot_arm(manifest, kind, (unsigned)delay, (uint64_t)start, (uint64_t)stop, (unsigned)suppress);
    p_lua_pushnumber(L, ok);
    return 1;
}
/* Absent slots for a hot join. gate.pilot_absent(mask[, rejoin]) before the first tick: bit s-1, never slot
 * 1; rejoin: the subset present from the start. gate.pilot_handover(k, H) and gate.pilot_abort(k): the join
 * section's HANDOVER and ABORT records, on every client at the tick they are applied. 1 accepted, 0 refused:
 * the probe stops, as a client that disagrees would part from the others. */
static int lua_pilot_absent(lua_State *L) {
    double mask = p_lua_tonumber(L, 1), rejoin = p_lua_tonumber(L, 2);   /* none: 0 */
    p_lua_pushnumber(L, accept_ui() && isfinite(mask) && floor(mask) == mask && mask > 0 &&
                                mask < (double)(1u << PILOT_SLOTS) && isfinite(rejoin) &&
                                floor(rejoin) == rejoin && rejoin >= 0 &&
                                rejoin < (double)(1u << PILOT_SLOTS) &&
                                pilot_absent_arm2((unsigned)mask, (unsigned)rejoin));
    return 1;
}
static int lua_pilot_handover(lua_State *L) {
    double slot = p_lua_tonumber(L, 1), tick = p_lua_tonumber(L, 2);
    const int ok = accept_ui() && stats.active && isfinite(slot) && floor(slot) == slot && slot >= 2 &&
                   slot <= PILOT_SLOTS && isfinite(tick) && floor(tick) == tick && tick > 0 &&
                   pilot_handover_apply((unsigned)slot, (uint64_t)tick, stats.issued);
    if (ok) {
        rrc_join_signal(0, (unsigned)slot, (uint64_t)tick + 1u);
    }
    p_lua_pushnumber(L, ok);
    return 1;
}
static int lua_pilot_abort(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    const int ok = accept_ui() && stats.active && isfinite(slot) && floor(slot) == slot && slot >= 2 &&
                   slot <= PILOT_SLOTS && pilot_abort_apply((unsigned)slot, stats.issued, wire_lookahead);
    if (ok) {
        rrc_join_signal(0, (unsigned)slot, 0);
    }
    p_lua_pushnumber(L, ok);
    return 1;
}
/* gate.pilot_absent_state() / gate.pilot_absent_restore(text): the join package's copy of the absent slots (a
 * joiner, before T+1). */
static int lua_pilot_absent_state(lua_State *L) {
    char out[512];
    int n = accept_ui() && pilot_absent ? pilot_absent_state(out, sizeof(out)) : 0; /* 7 slots of 3 ticks */
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
static int lua_pilot_absent_restore(lua_State *L) {
    const char *text = p_lua_tolstring(L, 1, NULL);
    p_lua_pushnumber(L, accept_ui() && pilot_absent_restore(text));
    return 1;
}
/* gate.pilot_inputs_status(): the PILOT_INPUTS row; stock, slots, presentation, death and foot parts together
 * can pass 4 KiB. */
static int lua_pilot_inputs_status(lua_State *L) {
    static char out
            [16384]; /* stock, slots, presentation, death and foot rows together can pass 4 KiB (nil then) */
    out[0] = 0;
    int n = srow_done("pilot_inputs_status", out, sizeof(out),
                      accept_ui() ? pilot_status(out, sizeof(out)) : 0);
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* gate.pilot_inputs_frame(): this tick's pilot frame text, or nil. */
static int lua_pilot_inputs_frame(lua_State *L) {
    char out[96];
    int n = accept_ui() && pilot_armed ? pilot_frame_text(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* gate.pilot_capture(): this tick's record of this client (hex), or nil and why. */
static int lua_pilot_capture(lua_State *L) {
    unsigned char record[PILOT_RECORD_BYTES];
    char hex[2 * PILOT_RECORD_BYTES + 1];
    const char *why = "ui";
    if (!accept_ui() || boot_phase != 3 || !stats.active || !pilot_capture(stats.issued, record, &why)) {
        p_lua_pushnil(L);
        p_lua_pushlstring(L, why, strlen(why));
        return 2;
    }
    pilot_hex(record, PILOT_RECORD_BYTES, hex);
    p_lua_pushlstring(L, hex, 2 * PILOT_RECORD_BYTES);
    return 1;
}
/* gate.pilot_apply(slot, hex): stage an admitted record (every client); a wire refusal is counted. */
static int lua_pilot_apply(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    size_t length = 0;
    const char *text = p_lua_tolstring(L, 2, &length);
    unsigned char record[PILOT_RECORD_BYTES];
    int ok = accept_ui() && stats.active && boot_phase == 3 && isfinite(slot) && floor(slot) == slot &&
             slot >= 1 && slot <= PILOT_SLOTS && pilot_unhex(text, length, record) &&
             pilot_stage_record((unsigned)slot, record, stats.issued);
    if (!ok && pilot_armed && pilot_source == PILOT_SOURCE_WIRE) {
        InterlockedIncrement64(&pilot_failures);
    }
    p_lua_pushnumber(L, ok);
    return 1;
}
/* gate.pilot_pending(): the records still pending in the local ring, or nil. */
static int lua_pilot_pending(lua_State *L) {
    char out[2 * PILOT_LOCAL_RING * (2 * PILOT_RECORD_BYTES + 48)];
    int n = accept_ui() && pilot_armed ? pilot_pending(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
#ifdef X4_RUST_BRIDGE
extern int32_t x4sown_runtime_owned(uint64_t runtime); /* perf/sector_owner/shots.rs */
/* perf/sector_owner/flown.rs: x, y, z, yaw, pitch, roll; 0: nothing */
extern int32_t x4sown_told_place(uint32_t player, uint64_t runtime, float *out);
#endif
/* gate.pilot_ship(slot): runtime ID (number) and saved ID of a resolved slot ship; behind them, in a gate with sector
 * sharing, 1 while one PC works out the place the ship is in for all, else 0. Then six numbers more once that player's
 * PC has told where the ship is: x, y, z in its sector, yaw, pitch, roll in radians, the same on every PC. */
static int lua_pilot_ship(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    char saved[17];
    if (!accept_ui() || !pilot_armed || !isfinite(slot) || floor(slot) != slot || slot < 1 ||
        slot > pilot_slot_count) {
        p_lua_pushnil(L);
        return 1;
    }
    pilot_slot *s = &pilot_slots[(unsigned)slot - 1];
    snprintf(saved, sizeof(saved), "%016llx", (unsigned long long)s->saved);
    if (s->runtime && s->runtime < (1ULL << 53)) {
        p_lua_pushnumber(L, (double)s->runtime);
    } else {
        p_lua_pushnil(L);
    }
    p_lua_pushlstring(L, saved, 16);
#ifdef X4_RUST_BRIDGE
    /* by its number: a destroyed ship's object may be gone while the slot still names it */
    p_lua_pushnumber(L, x4sown_runtime_owned(s->runtime));
    float place[6];
    if (!x4sown_told_place((uint32_t)slot, s->runtime, place)) {
        return 3;
    }
    for (int i = 0; i < 6; ++i) {
        p_lua_pushnumber(L, place[i]);
    }
    return 9;
#else
    return 2;
#endif
}
/* gate.pilot_slots_max(): how many slots the pilot modules drive (PILOT_SLOTS), for the probe's checks. */
static int lua_pilot_slots_max(lua_State *L) {
    p_lua_pushnumber(L, PILOT_SLOTS);
    return 1;
}
/* gate.pilot_native_capture(): observation only. The record the native processed channels give on this client
 * now (getters d8e5b0, b09880, ea7600, ea7650; nothing kept or written); zero while parked. */
static int lua_pilot_native_capture(lua_State *L) {
    pilot_record r;
    unsigned char record[PILOT_RECORD_BYTES];
    char hex[2 * PILOT_RECORD_BYTES + 1];
    const char *why = "ui";
    if (!accept_ui() || boot_phase != 3 || !stats.active || !pilot_armed ||
        !pilot_capture_native(stats.issued, &r, &why)) {
        p_lua_pushnil(L);
        p_lua_pushlstring(L, why, strlen(why));
        return 2;
    }
    pilot_encode(&r, record);
    pilot_hex(record, PILOT_RECORD_BYTES, hex);
    p_lua_pushlstring(L, hex, 2 * PILOT_RECORD_BYTES);
    return 1;
}

/* ---- Every pilot module's stage: gate.pilot_why ---- */

/* Every piloting module's stage and why in one short line, for the probe's STOP path: a status row is not
 * written after a stop. 0 when piloting is not armed. */
static int pilot_why_text(char *out, size_t capacity) {
    if (!pilot_armed) {
        return 0;
    }
    int n = snprintf(out, capacity, "reason=%u pilot=%s native=%s fail=%s arm_why=%s", pilot_stop_reason(),
                     pilot_stage ? pilot_stage : "-", pnat_stage ? pnat_stage : "-",
                     pnat_fail_stage ? pnat_fail_stage : "-", pstk_arm_why[0] ? pstk_arm_why : "-");
    if (n > 0 && (size_t)n < capacity && pnat_changed[0]) {
        n += snprintf(out + n, capacity - (size_t)n, " changed=%s", pnat_changed);
    }
    if (n > 0 && (size_t)n < capacity && pfoot_armed) {
        n += snprintf(out + n, capacity - (size_t)n,
                      " foot=%s foot_why=%s foot_state=%u foot_entries=%u/%lld", pfoot_stage, pfoot_why,
                      pfoot_state, pfoot_entries, (long long)pfoot_entries_late);
    }
    if (n > 0 && (size_t)n < capacity && pfbody_armed) {
        n += snprintf(out + n, capacity - (size_t)n, " bodies=%s bodies_why=%s bodies_mask=%x", pfbody_stage,
                      pfbody_why, pfbody_mask);
    }
    if (n > 0 && (size_t)n < capacity && pfslot_armed) {
        n += snprintf(out + n, capacity - (size_t)n, " foot_slots=%s foot_slots_why=%s", pfslot_stage,
                      pfslot_why);
        for (unsigned k = 2; n > 0 && (size_t)n < capacity && k <= PILOT_SLOTS; k++) {
            if (pslot_mask >> (k - 1) & 1u) {
                n += snprintf(out + n, capacity - (size_t)n, " fs%u=%d", k, pfslots[k].walking);
            }
        }
    }
    if (n > 0 && (size_t)n < capacity && ptele_armed) {
        n += snprintf(out + n, capacity - (size_t)n, " teleport=%s teleport_why=%s teleport_slot=%u",
                      ptele_stage, ptele_why, ptele_failed_slot);
    }
    if (n > 0 && (size_t)n < capacity && pslot_armed) {
        n += snprintf(out + n, capacity - (size_t)n, " slots=%s slots_why=%s leave=%s", pslot_stage,
                      pslot_why, pslot_leave_last ? pslot_leave_last : "-");
    }
    if (n > 0 && (size_t)n < capacity && pslot_armed) {
        int more = pslot_refusal_text(out + n, capacity - (size_t)n);
        if (more < 0) {
            return 0;
        }
        n += more;
    }
    if (n > 0 && (size_t)n < capacity && pslot_armed) {
        const int written = pslot_present_text(out + n, capacity - (size_t)n);
        if (written > 0) {
            n += written;
        } else {
            out[n] = 0;
        }
    }
    if (n > 0 && (size_t)n < capacity && pdeath_armed) {
        n += snprintf(out + n, capacity - (size_t)n, " death=%s death_why=%s", pdeath_stage, pdeath_why);
    }
    if (n > 0 && (size_t)n < capacity && pres_armed) {
        n += snprintf(out + n, capacity - (size_t)n, " present=%s present_why=%s", pres_stage, pres_why);
    }
    if (n > 0 && (size_t)n < capacity && psctx_armed_any()) {
        n += snprintf(out + n, capacity - (size_t)n, " sound_context=%s",
                      psctx_check_why); /* stop 223's why */
    }
    if (n > 0 && (size_t)n < capacity && uirep_armed) {
        n += snprintf(out + n, capacity - (size_t)n, " replay=%s replay_why=%s", uirep_stage_name, uirep_why);
    }
    if (n > 0 && (size_t)n < capacity && pilot_absent) {
        int more = pilot_absent_text(out + n, capacity - (size_t)n);
        if (!more) {
            return 0;
        }
        n += more;
    }
    if (n > 0 && (size_t)n < capacity && pjoin_controls[0]) {
        n += snprintf(out + n, capacity - (size_t)n, " join_controls=%s", pjoin_controls);
    }
    if (n > 0 && (size_t)n < capacity && pjoin_in_window_diag) {
        n += snprintf(out + n, capacity - (size_t)n, " join_resume=%s", pjoin_resume_why);
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}
/* gate.pilot_why(): pilot_why_text, or nil. */
static int lua_pilot_why(lua_State *L) {
    char out[1024];
    int n = accept_ui() ? pilot_why_text(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

#endif
/* ---- The launcher's early second ---- */

/* gate.arm_early(file path, arm second): the launcher's earlier common second to load at, from a file of the
 * profile; 0 when there is none (no file, another arm second, not earlier, unreadable). Asked every frame in
 * the start menu; reads one small file and binds to no thread. */
#ifndef X4MP_RUST_PILOT_INPUTS
static int lua_arm_early(lua_State *L) {
    const char *path = p_lua_tolstring(L, 1, NULL);
    const double arm = p_lua_tonumber(L, 2);
    WCHAR wide[MAX_PATH];
    char text[64];
    DWORD got = 0;
    double early = 0, session = 0;
    memset(text, 0, sizeof(text));
    if (path && *path && isfinite(arm) &&
        MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, path, -1, wide, MAX_PATH)) {
        HANDLE file = CreateFileW(wide, GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                                  NULL, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, NULL);
        if (file != INVALID_HANDLE_VALUE) {
            if (!ReadFile(file, text, sizeof(text) - 1, &got, NULL) || !got ||
                sscanf(text, "%lf %lf", &early, &session) != 2 || session != arm || !(early > 0) ||
                !(early < arm)) {
                early = 0;
            }
            CloseHandle(file);
        }
    }
    p_lua_pushnumber(L, early);
    return 1;
}
#endif

/* ---- Another slot's container magnet ---- */

/* gate.pilot_magnet()'s reading of every player's container magnet, nothing written: 'K=F.S' for slot 1 (X4's
 * own player) and every slot 2..N with a player object, comma separated. F: X4's flag that SetLootMagnet
 * sets; S: 1 while its loop sound plays. 0, reading nothing, when SetLootMagnet's head is unknown. */
#define PMAG_SET 0x735d80u
#define PMAG_FLAG 0x8a68cu
#define PMAG_SOUND 0x8a690u
static const unsigned char pmag_set_head[18] = {0x40, 0x53, 0x48, 0x81, 0xec, 0x80, 0x00, 0x00, 0x00,
                                                0x48, 0x8b, 0xd9, 0x38, 0x91, 0x8c, 0xa6, 0x08, 0x00};
#ifndef X4MP_RUST_PILOT_INPUTS
static int pmag_text(char *out, size_t capacity) {
    unsigned char head[sizeof(pmag_set_head)];
    if (!pnat_base || !read_local(X4B(pnat_base, PMAG_SET), head, sizeof(head)) ||
        memcmp(head, pmag_set_head, sizeof(head))) {
        return 0;
    }
    int n = 0;
    for (unsigned k = 1; k <= PILOT_SLOTS && n >= 0 && (size_t)n < capacity; k++) {
        const unsigned char *player = k == 1 ? pslot_p1 : pslots[k].player;
        unsigned char flag = 0;
        uint32_t sound = 0;
        if (!player || !read_local(player + PMAG_FLAG, &flag, 1) ||
            !read_local(player + PMAG_SOUND, &sound, 4)) {
            continue;
        }
        n += snprintf(out + n, capacity - (size_t)n, "%s%u=%u.%u", n ? "," : "", k, (unsigned)flag,
                      sound ? 1u : 0u);
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}
#endif
/* The magnet key's replay for another slot (pstk_replay_walk). X4's case for the key sets the flag of the
 * scope's player and shows its feedback on this PC, so every client saw and heard the others' magnet. Another
 * slot's key now sets only the flag (no hum here) and runs X4's feedback for the key's player; this client's
 * own key runs X4's handler. Pins: the case's two instructions and two calls, SetLootMagnet's head. */
#define PMAG_HANDLER 0x71c640u
#define PMAG_STATE 0x50
#define PMAG_CASE 0x71c79eu
#define PMAG_CASE_CALL 0x71c7a4u
#define PMAG_FEEDBACK_CALL 0x71c7d1u
#define PMAG_FEEDBACK 0x1257a20u
#define PMAG_MANAGER 0x6cf1890u
typedef void (*pmag_feedback_fn)(void *manager, int id, int state, int kind, void *unused, float value);
#ifndef X4MP_RUST_PILOT_INPUTS /* Rust: state.rs */
static void (*pmag_feedback_test)(int state); /* tests: in place of X4's feedback */
#endif
static const unsigned char pmag_case_head[6] = {0x0f, 0xb6, 0xd3,
                                                0x49, 0x8b, 0xc8}; /* movzx edx,bl; mov rcx,r8 */
#ifndef X4MP_RUST_PILOT_INPUTS /* Rust: state.rs */
static volatile LONG64 pmag_own, pmag_kept, pmag_plain;
static int pmag_pins_state; /* 0 not yet checked, 1 held, -1 refused */
#endif
#ifndef X4MP_RUST_PILOT_INPUTS
static uint32_t pmag_call_target(unsigned site) {
    unsigned char b[5];
    int32_t rel;
    if (!read_local(X4B(pnat_base, site), b, 5) || b[0] != 0xe8) {
        return 0;
    }
    memcpy(&rel, b + 1, 4);
    return X4REL(site + 5u, rel);
}
static int pmag_pins(void) {
    if (pmag_pins_state) {
        return pmag_pins_state > 0;
    }
    unsigned char head[sizeof(pmag_set_head)], kase[sizeof(pmag_case_head)];
    const int ok = pnat_base && read_local(X4B(pnat_base, PMAG_SET), head, sizeof(head)) &&
                   !memcmp(head, pmag_set_head, sizeof(head)) &&
                   read_local(X4B(pnat_base, PMAG_CASE), kase, sizeof(kase)) &&
                   !memcmp(kase, pmag_case_head, sizeof(kase)) &&
                   pmag_call_target(PMAG_CASE_CALL) == PMAG_SET &&
                   pmag_call_target(PMAG_FEEDBACK_CALL) == PMAG_FEEDBACK;
    pmag_pins_state = ok ? 1 : -1;
    return ok;
}
/* 1 when the key was another slot's and its flag was set here (no hum, X4's feedback for that slot); 0: the
 * caller runs X4's handler. */
static int pmag_key_walk(void *handler, unsigned kind, int id, uint32_t value) {
    if (kind != PSTK_STATE || id != PMAG_STATE || value > 1 || !pnat_base ||
        handler != (void *)X4B(pnat_base, PMAG_HANDLER)) {
        return 0;
    }
    const unsigned slot = pstk_scope_slot ? pstk_scope_slot : 1u,
                   own = pstk_capture_slot ? pstk_capture_slot : 1u;
    if (slot == own) {
        InterlockedIncrement64(&pmag_own);
        return 0;
    }
    unsigned char *universe = NULL, *player = NULL;
    if (!pmag_pins() || !read_local(X4B(pnat_base, VPL_UNIVERSE), &universe, 8) || !universe ||
        !read_local(universe + VPS_SINGLETON, &player, 8) || !player) {
        InterlockedIncrement64(&pmag_plain);
        return 0;
    }
    uint32_t hum = 0;
    if (!value && read_local(player + PMAG_SOUND, &hum, 4) && hum) {
        ((void (*)(void *, unsigned char))(void *)X4B(pnat_base, PMAG_SET))(player, 0);
    } else {
        *(volatile unsigned char *)(player + PMAG_FLAG) = (unsigned char)value;
    }
    void *manager = NULL; /* X4's feedback call of the case (0x71c7a9..0x71c7d1), for the key's player */
    if (pmag_feedback_test) {
        pmag_feedback_test(value ? 2 : 0x14);
    } else if (read_local(X4B(pnat_base, PMAG_MANAGER), &manager, 8) && manager) {
        ((pmag_feedback_fn)(void *)X4B(pnat_base, PMAG_FEEDBACK))(manager, PMAG_STATE, value ? 2 : 0x14, 0x4d,
                                                                  NULL, 0.0f);
    }
    InterlockedIncrement64(&pmag_kept);
    return 1;
}
/* gate.pilot_magnet(): the reading above and notices=own/kept/plain, or nil. */
static int lua_pilot_magnet(lua_State *L) {
    char out[192];
    int n = accept_ui() ? pmag_text(out, sizeof(out)) : 0;
    if (n) {
        const int m = snprintf(out + n, sizeof(out) - (size_t)n, " notices=%lld/%lld/%lld",
                               (long long)pmag_own, (long long)pmag_kept, (long long)pmag_plain);
        n = m > 0 && (size_t)(n + m) < sizeof(out) ? n + m : 0;
    }
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
#endif

#include "x4/ui/person_look.h"

/* A read-only report of the talk target and the room listeners visible to this player. */
static int lua_person_look(lua_State *L) {
    double id = p_lua_tonumber(L, 1);
    char out[320];
    int n = 0;
    if (accept_ui() && pnat_base && isfinite(id) && id >= 1 && id < 9007199254740992.0 && floor(id) == id) {
        const unsigned k = pstk_capture_slot ? pstk_capture_slot : 1u;
        unsigned char *npc = uirep_component((uint64_t)id);
        unsigned char *own = k == 1 ? pslot_p1 : k <= PILOT_SLOTS ? pslots[k].player : NULL;
        if (!own && k == 1) {
            own = x4_talk_player(pnat_base);
        }
        if (npc) {
            n = pfppl_look(npc, own, x4_talk_vtable(pnat_base), x4_talk_none(pnat_base), out, sizeof(out));
        }
        /* Count the message sources that listen on this person's room. */
        if (n > 0) {
            const int more =
                    snprintf(out + n, sizeof(out) - (size_t)n, " scanned=%d", phr_room_listened(npc));
            n = more > 0 && (size_t)(n + more) < sizeof(out) ? n + more : n;
        }
    }
    if (n > 0) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
