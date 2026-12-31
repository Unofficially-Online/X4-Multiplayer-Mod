/* Gate, part: gate.boot: the option mask, lua_boot (the options' needs and installs in a fixed order),
 * gate.load_requested. */
#ifndef X4MP_RUST_GATE /* this part's C; Rust: src/native/rust/engine (boots_install) */
/* The probe's option mask (tools/dev/native_gate_probe.lua): one bit per module, a whole number < 2^53. */
#define REGISTRY_MD_BIT (1ULL << 51) /* reserved, as are mass, damage and contact bits 27, 40 and 43 */
#define SOLVER_OPTION (1ULL << 50) /* reserved: the removed solver observer's bit, still checked as before */
static int boot_option_mask_valid(double options) {
    return isfinite(options) && options >= 0 && options <= 9007199254740991.0 && floor(options) == options &&
           !((uint64_t)options & ~(1125899906842623ULL | SOLVER_OPTION | REGISTRY_MD_BIT | REQUEST_OPTION));
}
/* gate.boot(slot, port, token, timeout, digest, options): refuses a bit without the bits it needs, starts
 * once, then installs each option's module in a fixed order. A reloaded UI repeating the arguments gets 0. */
static int lua_boot(lua_State *L) {
    unsigned slot = (unsigned)p_lua_tonumber(L, 1), port = (unsigned)p_lua_tonumber(L, 2);
    const char *token = p_lua_tolstring(L, 3, NULL), *hash = p_lua_tolstring(L, 5, NULL);
    double options = p_lua_tonumber(L, 6);
    /* UI reloads are allowed only for this same process-owned session. */
    int result = 10;
    if (!boot_option_mask_valid(options) ||
        (((uint64_t)options & REQUEST_OPTION) &&
         (!((uint64_t)options & SOLVER_OPTION) || !((uint64_t)options & 896))) ||
        (((uint64_t)options & SOLVER_OPTION) && (!((uint64_t)options & 70368744177664ULL) ||
                                                 !((uint64_t)options & 28) || !((uint64_t)options & 1))) ||
        (((uint64_t)options & 562949953421312ULL) && !((uint64_t)options & 281474976710656ULL)) ||
        (((uint64_t)options & 140737488355328ULL) && !((uint64_t)options & 281474976710656ULL)) ||
        (((uint64_t)options & 281474976710656ULL) &&
         (((uint64_t)options & 72567767433216ULL) != 72567767433216ULL)) ||
        (((uint64_t)options & REGISTRY_MD_BIT) &&
         (!((uint64_t)options & 70368744177664ULL) || !((uint64_t)options & 96) || !((uint64_t)options & 1) ||
          !((uint64_t)options & 2199023255552ULL))) ||
        (((uint64_t)options & 35184372088832ULL) && !((uint64_t)options & 17592186044416ULL)) ||
        (((uint64_t)options & 17592186044416ULL) && (((uint64_t)options & 6291456) != 6291456)) ||
        (((uint64_t)options & 4398046511104ULL) && !((uint64_t)options & 2199023255552ULL)) ||
        (((uint64_t)options & 549755813888ULL) && !((uint64_t)options & 274877906944ULL)) ||
        (((uint64_t)options & 274877906944ULL) && !((uint64_t)options & 137438953472ULL)) ||
        (((uint64_t)options & 137438953472ULL) &&
         (!((uint64_t)options & 68719476736ULL) || !((uint64_t)options & 1))) ||
        (((uint64_t)options & 68719476736ULL) && !((uint64_t)options & 96)) ||
        (((uint64_t)options & 34359738368ULL) &&
         (!((uint64_t)options & 8589934592ULL) || !((uint64_t)options & 512) || !((uint64_t)options & 1))) ||
        (((uint64_t)options & 17179869184ULL) &&
         (!((uint64_t)options & 8589934592ULL) || !((uint64_t)options & 512))) ||
        (((uint64_t)options & 0x80000000ULL) && !((uint64_t)options & 16)) ||
        (((uint64_t)options & 0x100000000ULL) && !((uint64_t)options & 8))) {
        p_lua_pushnumber(L, result);
        return 1;
    }
    if (boot_mode && used && stats.active && slot == stats.slot && port == remote_port &&
        (uint64_t)options == boot_options && valid_hex(token, 32) && !strcmp(secret, token) &&
        valid_hex(hash, 64) && !strcmp(hash, initial_state_digest)) {
        result = 0;
    } else if (!used) {
        result = start_gate(slot, port, token, (unsigned)p_lua_tonumber(L, 4), hash, 1);
        if (!result) {
            boot_options = (uint64_t)options;
            if ((boot_options & 70368744177664ULL) && !world_identity_install()) {
                finish(71);
                result = 71;
            }
            if (!result && (boot_options & 3) && !enable_path_experiment(boot_options & 3)) {
                finish(21);
                result = 21;
            }
            if (!result && (boot_options & 28) &&
                !flight_install((boot_options & 8) != 0, (boot_options & 16) != 0,
                                (boot_options & 0x80000000ULL) != 0, (boot_options & 0x100000000ULL) != 0)) {
                finish(28);
                result = 28;
            }
            if (!result && (boot_options & 96) && !ai_install((boot_options & 64) != 0)) {
                finish(29);
                result = 29;
            }
            if (!result && (boot_options & 2199023255552ULL) &&
                !interrupt_install((boot_options & 4398046511104ULL) != 0)) {
                finish(67);
                result = 67;
            }
            if (!result && (boot_options & 68719476736ULL) && !radar_install()) {
                finish(59);
                result = 59;
            }
            if (!result && (boot_options & 137438953472ULL) &&
                !gravidar_install((boot_options & 274877906944ULL) != 0,
                                  (boot_options & 549755813888ULL) != 0)) {
                finish(61);
                result = 61;
            }
            if (!result && (boot_options & 896) &&
                !agent_install((boot_options & 256) != 0, (boot_options & 512) != 0)) {
                finish(31);
                result = 31;
            }
            if (!result && (boot_options & 8589934592ULL) &&
                !spline_install((boot_options & 17179869184ULL) != 0, (boot_options & 34359738368ULL) != 0)) {
                finish(57);
                result = 57;
            }
            if (!result && (boot_options & 3072) && !ship_install((boot_options & 2048) != 0)) {
                finish(33);
                result = 33;
            }
            if (!result && (boot_options & 24576) && !weapon_install((boot_options & 16384) != 0)) {
                finish(37);
                result = 37;
            }
            if (!result && (boot_options & 4096)) {
                if (!hash_ok(X4P(0xea1e80), 0xb9f,
                             "2db0c3a56629a30189d8112ee5e9dec726ddabec4805380cdb7e8a6ec4c2deff")) {
                    finish(35);
                    result = 35;
                } else {
                    params_enabled = 1;
                }
            }
            if (!result && (boot_options & 32768) && !params_install()) {
                finish(39);
                result = 39;
            }
            if (!result && (boot_options & 458752) &&
                !nav_install((boot_options & 131072) != 0, (boot_options & 262144) != 0)) {
                finish(41);
                result = 41;
            }
            if (!result && (boot_options & 524288) && !velocity_install()) {
                finish(43);
                result = 43;
            }
            if (!result && (boot_options & 7340032) &&
                !shape_install((boot_options & 2097152) != 0, (boot_options & 4194304) != 0,
                               (boot_options & 17592186044416ULL) != 0,
                               (boot_options & 35184372088832ULL) != 0)) {
                finish(45);
                result = 45;
            }
            if (!result && (boot_options & 25165824) && !bullet_install((boot_options & 16777216) != 0)) {
                finish(47);
                result = 47;
            }
            if (!result && (boot_options & 100663296) && !death_install((boot_options & 67108864) != 0)) {
                finish(49);
                result = 49;
            }
            if (!result && (boot_options & 1879048192) &&
                !attention_install((boot_options & 536870912) != 0, (boot_options & 1073741824) != 0)) {
                finish(53);
                result = 53;
            }
        }
    }
    p_lua_pushnumber(L, result);
    return 1;
}
/* gate.load_requested: the boot's save load was asked for (phase 0 to 1), with GetUp's extensions ready. */
static int lua_load_requested(lua_State *L) {
    int ok = boot_mode && stats.active && boot_phase == 0 && GetCurrentThreadId() == ui_thread;
    if (ok) {
        ok = stats.active && boot_phase == 0;
    }
    if (ok) {
        boot_phase = 1;
        rc_lt_begin(); /* X4MP_LOAD_TRAFFIC_ONCE (determinism/attention/region_camera/site_states.h) */
        (void)mnode_load(); /* no mining nodes in the loading frames (x4/physics/mining_nodes.h) */
        uiguard_admit_wait(); /* X4's Lua runs in the loading frames, and nothing captures its calls yet */
    }
    p_lua_pushnumber(L, ok);
    return 1;
}
#endif
