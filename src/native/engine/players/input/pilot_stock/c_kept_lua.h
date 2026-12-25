/* Pilot stock, Lua surface (players/input/pilot_stock.h): arming and pins, each admitted row's capture and
 * apply, the frame's receipt, X4's settings held, scripted input for runs without people, and a test reading
 * of the flight input bank. pstk_unhex also reads hex for the UI replay's Lua files.
 * Turn on: native_gate_pilot_stock = true and native_gate_pilot_stock_slots = 'all' (both defaults).
 * History: docs/native/history/pilot_stock.md */

/* ---- Stock piloting ---- */

/* gate.pilot_stock(capture[, slots[, own[, closed]]]): stock piloting of the slots in the bit mask slots (default 1 = slot 1
 * only; slots 2..N fly in slot scopes, players/slots/pilot_slots.h). Call after gate.pilot_inputs
 * and before the first admitted tick. Use capture 1 for a local slot in the mask (X4's own input)
 * and 0 for other slots. An identical call after a reload returns 1. A refusal returns 0 and the
 * reason (a stage, pin tables with the RVA). own 1 (native_gate_pilot_aim_own_options, with
 * pilot_aim): the aim assist and "shoot at the cursor" options are each player's own
 * (pstk_own_option); nil reads 0. closed: the keys this session closes (pstk_keys_close); nil: none. */
static int lua_pilot_stock(lua_State *L) {
    double capture = p_lua_tonumber(L, 1), slots = p_lua_tonumber(L, 2); /* nil reads 0: slot 1 only */
    const double own = p_lua_tonumber(L, 3);
    if (slots == 0) {
        slots = 1;
    }
    pstk_arm_refuse("arguments");
    int ok = (capture == 0 || capture == 1) && (own == 0 || own == 1) && isfinite(slots) &&
             floor(slots) == slots && slots >= 1 && slots < (double)(1u << PILOT_SLOTS);
    if (ok && (ok = pnat_arm_stock((int)capture, (unsigned)slots)) != 0) {
        pstk_own_options = own == 1;
        pstk_settings_hold(pnat_base);
        if (!pstk_keys_close(p_lua_tolstring(L, 4, NULL))) {
            ok = pstk_arm_refuse("closed_keys");
        }
    }
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, pstk_arm_why, strlen(pstk_arm_why));
    return 2;
}
/* gate.pilot_stock_pins(): every pin table of stock piloting with slots 2..N, first failure named (1 or
 * 0,why). The probe calls it before other modules patch X4; gate.pilot_stock then answers from these
 * checks. */
static int lua_pilot_stock_pins(lua_State *L) {
    pstk_arm_refuse("thread");
    int ok = accept_ui() && pnat_stock_pins(3u);
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, pstk_arm_why, strlen(pstk_arm_why));
    return 2;
}
/* gate.pilot_stock_capture(): this tick's stock record of the capturing client (hex), or nil,why
 * (not_capturing, not_live before the window, local_ring_full). */
static int lua_pilot_stock_capture(lua_State *L) {
    unsigned char record[PSTK_BYTES_MAX];
    char hex[2 * PSTK_BYTES_MAX + 1];
    unsigned length = 0;
    const char *why = "ui";
    if (!accept_ui() || boot_phase != 3 || !stats.active || !pnat_armed || pnat_mode != PNAT_MODE_STOCK ||
        !pstk_capture(stats.issued, record, &length, &why)) {
        p_lua_pushnil(L);
        p_lua_pushlstring(L, why, strlen(why));
        return 2;
    }
    pilot_hex(record, length, hex);
    p_lua_pushlstring(L, hex, 2 * length);
    return 1;
}
/* Lower-case hex text to at most capacity bytes; also the UI replay's Lua calls. */
static int pstk_unhex(const char *text, size_t length, unsigned char *out, unsigned capacity, unsigned *n) {
    if (!text || !length || length % 2 || length / 2 > capacity) {
        return 0;
    }
    for (size_t i = 0; i < length; i++) {
        char c = text[i];
        unsigned d = c >= '0' && c <= '9'   ? (unsigned)(c - '0')
                     : c >= 'a' && c <= 'f' ? (unsigned)(c - 'a' + 10)
                                            : 16;
        if (d > 15) {
            return 0;
        }
        if (i & 1) {
            out[i / 2] = (unsigned char)(out[i / 2] | d);
        } else {
            out[i / 2] = (unsigned char)(d << 4);
        }
    }
    *n = (unsigned)(length / 2);
    return 1;
}
/* gate.pilot_stock_apply(slot, hex): stage an admitted stock record (every client). */
static int lua_pilot_stock_apply(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    size_t length = 0;
    const char *text = p_lua_tolstring(L, 2, &length);
    unsigned char record[PSTK_BYTES_MAX];
    unsigned n = 0;
    int ok = accept_ui() && stats.active && boot_phase == 3 && pnat_armed && pnat_mode == PNAT_MODE_STOCK &&
             isfinite(slot) && floor(slot) == slot && slot >= 1 && slot <= PILOT_SLOTS &&
             pstk_unhex(text, length, record, sizeof(record), &n) &&
             pstk_stage((unsigned)slot, record, n, stats.issued);
    if (!ok && pnat_armed && pnat_mode == PNAT_MODE_STOCK) {
        InterlockedIncrement64(&pilot_failures);
    }
    p_lua_pushnumber(L, ok);
    return 1;
}
/* gate.pilot_stock_frame(): PSTOCK_1:tick:events:record hash:flight:settings for the digest, then
 * |Sk:events:record hash:flight for every stock slot k of 2..N. */
static int lua_pilot_stock_frame(lua_State *L) {
    char out[PSTK_FRAME_TEXT];
    int n = accept_ui() && pnat_armed && pnat_mode == PNAT_MODE_STOCK ? pstk_frame_text(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* gate.pilot_settings_held(): how many control settings were put back to the session's value, and the last
 * one's name. */
static int lua_pilot_settings_held(lua_State *L) {
    p_lua_pushnumber(L, (double)pstk_held_back);
    p_lua_pushlstring(L, pstk_held_last, strlen(pstk_held_last));
    return 2;
}
/* gate.pilot_settings_poke(i), test only: turns held setting i (from 0) over here; its name, or nil. */
static int lua_pilot_settings_poke(lua_State *L) {
    const double i = p_lua_tonumber(L, 1);
    const char *name = NULL;
    if (isfinite(i) && floor(i) == i && i >= 0 && i < PSTK_HELD && accept_ui() && stats.active &&
        boot_phase == 3) {
        name = pstk_settings_poke((unsigned)i);
    }
    if (!name) {
        return 0;
    }
    p_lua_pushlstring(L, name, strlen(name));
    return 1;
}
/* gate.pilot_stock_cursor(yaw, pitch, roll), test only: this client's next record carries these as its mouse
 * steering (what X4's d88a10 would give), so a recorded mouse path flies without a mouse. 1 taken, 0 not. */
static int lua_pilot_stock_cursor(lua_State *L) {
    float v[3];
    int ok = accept_ui() && stats.active && boot_phase == 3 && pstk_capturing;
    for (int i = 0; i < 3; i++) {
        const double d = p_lua_tonumber(L, i + 1);
        v[i] = (float)d;
        ok = ok && isfinite(d) && fabs(d) <= 1.0;
    }
    if (ok) {
        memcpy(pstk_cursor_script, v, sizeof(v));
        pstk_cursor_scripted = 1;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}
/* gate.pilot_stock_inject(kind, id, value): scripted input of the capturing client, kind 'action' | 'state' |
 * 'range', id of the replay set, value 0|1 (state) or a range value; recorded in this tick's record as if X4
 * had dispatched it. */
static int lua_pilot_stock_inject(lua_State *L) {
    size_t length = 0;
    const char *kind = p_lua_tolstring(L, 1, &length);
    double id = p_lua_tonumber(L, 2), value = p_lua_tonumber(L, 3);
    unsigned k = kind && !strcmp(kind, "action")  ? PSTK_ACTION
                 : kind && !strcmp(kind, "state") ? PSTK_STATE
                 : kind && !strcmp(kind, "range") ? PSTK_RANGE
                                                  : PSTK_KINDS;
    uint32_t bits = 0;
    int ok = 0;
    if (k < PSTK_KINDS && isfinite(id) && floor(id) == id && id >= 0 && id < 512 && isfinite(value) &&
        accept_ui() && stats.active && boot_phase == 3) {
        if (k == PSTK_RANGE) {
            float f = (float)value;
            memcpy(&bits, &f, 4);
        } else if (value == 0 || value == 1) {
            bits = (uint32_t)value;
        } else {
            bits = 2;
        }
        /* A fire state is no replay id: it is held as this client's own trigger holds it (pnat_fire_input)
         * and goes out in the pilot record's buttons; here so that a plan can fire without a person. */
        if (k == PSTK_STATE && bits <= 1 && pstk_is_fire(k, (int)id)) {
            if (pstk_capturing && pnat_is_live() && pfire_armed) {
                pnat_fire_input(k, (int)id, (int)bits);
                ok = 1;
            }
        } else {
            ok = bits <= 1 || k == PSTK_RANGE ? pstk_inject(k, (unsigned)id, bits) : 0;
        }
    }
    p_lua_pushnumber(L, ok);
    return 1;
}
/* gate.pilot_stock_local(kind, id, value): scripted local input, a presentation id of this client, queued for
 * the next pass, which runs it as its own key would (pstk_local_press); 1 when queued. */
static int lua_pilot_stock_local(lua_State *L) {
    size_t length = 0;
    const char *kind = p_lua_tolstring(L, 1, &length);
    double id = p_lua_tonumber(L, 2), value = p_lua_tonumber(L, 3);
    unsigned k = kind && !strcmp(kind, "action")  ? PSTK_ACTION
                 : kind && !strcmp(kind, "state") ? PSTK_STATE
                 : kind && !strcmp(kind, "range") ? PSTK_RANGE
                                                  : PSTK_KINDS;
    uint32_t bits = 0;
    int ok = 0;
    if (k < PSTK_KINDS && isfinite(id) && floor(id) == id && id >= 0 && id < 512 && isfinite(value) &&
        accept_ui() && stats.active && boot_phase == 3) {
        if (k == PSTK_RANGE) {
            float f = (float)value;
            memcpy(&bits, &f, 4);
        } else if (value == 0 || value == 1) {
            bits = (uint32_t)value;
        } else {
            bits = 2;
        }
        ok = bits <= 1 || k == PSTK_RANGE ? pstk_local_press(k, (unsigned)id, bits) : 0;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}
/* gate.pilot_input_bank(): a test reading of the flight input bank as X4's flight control reads it now,
 * nothing written (a highway test's controls check: was a slot's stick applied?). In a scoped op on client k
 * the bank is slot k's, elsewhere X4's own player's. Text: flight=F ap=A keys=K ramp=Y/P/R rot=Y/P/R lock=S/T
 * scope=W, the fields in the history; nil before the image base. */
#define PIB_FLIGHT 0x2f4b828u
#define PIB_AUTOPILOT 0x2f4b7d8u
#define PIB_KEYS 0x2f4b7e8u /* states 2..5: four bytes */
#define PIB_RAMP 0x2f4b72cu /* three floats */
#define PIB_ROT 0x2f4b750u /* three floats */
#define PIB_STEER_LOCK 0x38f4dc9u
#define PIB_THROTTLE_LOCK 0x38f4c31u
static int pib_text(char *out, size_t capacity) {
    if (!pnat_base) {
        return 0;
    }
    unsigned char flight = 0, keys[4] = {0}, steer_lock = 0, throttle_lock = 0;
    uint64_t autopilot = 0;
    float ramp[3] = {0}, rot[3] = {0};
    if (!read_local(X4B(pnat_base, PIB_FLIGHT), &flight, 1) ||
        !read_local(X4B(pnat_base, PIB_AUTOPILOT), &autopilot, 8) ||
        !read_local(X4B(pnat_base, PIB_KEYS), keys, 4) || !read_local(X4B(pnat_base, PIB_RAMP), ramp, 12) ||
        !read_local(X4B(pnat_base, PIB_ROT), rot, 12) ||
        !read_local(X4B(pnat_base, PIB_STEER_LOCK), &steer_lock, 1) ||
        !read_local(X4B(pnat_base, PIB_THROTTLE_LOCK), &throttle_lock, 1)) {
        return 0;
    }
    char scope[16] = "-";
    if (pres_open) {
        snprintf(scope, sizeof(scope), "pres:%u", pres_slot);
    } else if (pstk_scope_slot) {
        snprintf(scope, sizeof(scope), "sim:%u", pstk_scope_slot);
    }
    const int n = snprintf(
            out, capacity,
            "flight=%u ap=%u keys=%02x%02x%02x%02x ramp=%.3f/%.3f/%.3f rot=%.3f/%.3f/%.3f lock=%u/%u scope=%s",
            (unsigned)flight, autopilot ? 1u : 0u, keys[0], keys[1], keys[2], keys[3], (double)ramp[0],
            (double)ramp[1], (double)ramp[2], (double)rot[0], (double)rot[1], (double)rot[2],
            (unsigned)steer_lock, (unsigned)throttle_lock, scope);
    return n > 0 && (size_t)n < capacity ? n : 0;
}
static int lua_pilot_input_bank(lua_State *L) {
    char out[224];
    int n = accept_ui() ? pib_text(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
