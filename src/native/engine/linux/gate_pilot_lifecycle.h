/* Pilot lifecycle (pilot_death / respawn / spacesuit & pilot_join / hot-join handover) on native Linux ELF64
 * (611726 & 634655): the Linux twin of players/slots/pilot_death.h, players/slots/pilot_join.h, and
 * session/join/join.h's core handover & package surface. Included by gate_linux.c after gate_ui_replay.h.
 *
 * Verified ELF64 611726 RVAs & layouts (auto-translated to 634655 via LX() / X4P()):
 *   U::Player vtable             0x03b5f7a0 (slot 10 +0x50 = 0x0137cfc0 U::Player::OnPlayerKilled)
 *   OnPlayerKilled GameOver site 0x0137d27c (56B pinned); direct 8B-aligned call @ 0x0137d2a8 -> 0x0165f920
 *   GameOver                     0x0165f920 (tests/sets 0x03daab05 bit 2)
 *   IsGameOver                   0x00c02f10 (reads 0x03daab05 bit 2)
 *   g_GameStateFlags             0x03daab04 (bit 10 / byte 0x03daab05 bit 2 = GameOver)
 *   U::Ship KillEvent listener   0x012adf40 (gate_death_rng.h lxd_listener hooks it and notifies cause) */

#define LX_PDEATH_STOP_REASON 163u
#define LX_JOIN_STOP_REASON 200u

#define LX_PDEATH_PLAYER_KILLED_SLOT 10u /* U::Player vtable +0x50 */
#define LX_PDEATH_ON_KILLED_VA 0x0137cfc0u
#define LX_PDEATH_CALL_SITE_VA 0x0137d27cu
#define LX_PDEATH_GAME_OVER_CALL_VA 0x0137d2a8u /* 8-byte aligned: e8 73 26 2e 00 48 8b 05 */
#define LX_PDEATH_GAME_OVER_VA 0x0165f920u
#define LX_PDEATH_IS_GAME_OVER_VA 0x00c02f10u
#define LX_PDEATH_GAME_FLAGS_VA 0x03daab04u

#define LX_PDEATH_SUIT_NORMAL 1
#define LX_PDEATH_SUIT_NO_HATCH 3
#define LX_PDEATH_SUIT_STAY 4

enum {
    LX_PDEATH_ALIVE = 0,
    LX_PDEATH_DEAD = 1,
    LX_PDEATH_SUIT_WAIT = 2,
    LX_PDEATH_SUITED = 3,
    LX_PDEATH_RESPAWN_WAIT = 4
};

typedef struct {
    uint64_t tick, ship, killer;
    unsigned method, count;
} lx_pdeath_cause;

typedef struct {
    int state;
    uint64_t died_tick, respawn_tick;
    uint64_t dead_ship, home_ship, suit_ship, pending_ship;
    double home_range;
    int out_asked;
    int no_stay;
    lx_pdeath_cause cause;
} lx_pdeath_slot;

static lx_pdeath_slot lx_pdeath_slots[LX_PILOT_SLOTS];
static int lx_pdeath_armed, lx_pdeath_pins_checked, lx_pdeath_failed;
static int lx_pdeath_guard_installed, lx_pdeath_guard_restored = 1;
static unsigned lx_pdeath_delay;
static int lx_pdeath_suit_mode;
static int lx_pdeath_shared_listeners, lx_pdeath_shared_chains, lx_pdeath_shared_kinds;
static int lx_pdeath_autopilot_handover, lx_pdeath_computer_forward;
static const char *lx_pdeath_stage = "off", *lx_pdeath_why = "-";
static uint64_t lx_pdeath_guard_orig, lx_pdeath_guard_patched;
static unsigned char *lx_pdeath_page;
static char lx_pdeath_events[512];
static size_t lx_pdeath_events_len;
static volatile LONG64 lx_pdeath_game_overs, lx_pdeath_deaths, lx_pdeath_respawns, lx_pdeath_suits;
static volatile LONG lx_pdeath_player_killed_mask;
static volatile LONG64 lx_pdeath_causes_noted, lx_pdeath_causes_elsewhere;

/* Test hook: lets tests inject ship operational state without live X4 heap */
static int (*lx_pdeath_alive_override)(unsigned slot, uint64_t runtime);

/* ---- Event queue for gate.pilot_death_frame() ---- */

static void lx_pdeath_emit(const char *kind, unsigned slot) {
    if (!kind || !slot) {
        return;
    }
    int n = snprintf(lx_pdeath_events + lx_pdeath_events_len,
                     sizeof(lx_pdeath_events) - lx_pdeath_events_len, "%s%s:%u",
                     lx_pdeath_events_len ? "," : "", kind, slot);
    if (n > 0 && lx_pdeath_events_len + (size_t)n < sizeof(lx_pdeath_events)) {
        lx_pdeath_events_len += (size_t)n;
    }
}

static int lx_pdeath_is_suited(unsigned slot) {
    if (!lx_pdeath_armed || slot < 1u || slot > LX_PILOT_SLOTS) {
        return 0;
    }
    return lx_pdeath_slots[slot - 1u].state == LX_PDEATH_SUITED;
}

/* Called by gate_death_rng.h lxd_listener when X4 dispatches a ship KillEvent. */
static void lx_pdeath_cause_note(uint64_t tick, uint64_t ship, unsigned method, uint64_t killer) {
    if (!lx_pdeath_armed || !ship) {
        return;
    }
    if (GetCurrentThreadId() != ui_thread && ui_thread) {
        InterlockedIncrement64(&lx_pdeath_causes_elsewhere);
        return;
    }
    InterlockedIncrement64(&lx_pdeath_causes_noted);
    for (unsigned i = 0; i < lx_pilot_slot_count && i < LX_PILOT_SLOTS; i++) {
        if (lx_pilot_slots[i].runtime == ship || lx_pdeath_slots[i].dead_ship == ship) {
            lx_pdeath_cause *c = &lx_pdeath_slots[i].cause;
            c->tick = tick;
            c->ship = ship;
            c->method = method;
            c->killer = killer;
            ++c->count;
            break;
        }
    }
}

/* ---- Real ELF64 611726 pins & GameOver guard hook ---- */

static void lx_pdeath_game_over(void) {
    InterlockedIncrement64(&lx_pdeath_game_overs);
    __sync_fetch_and_or(&lx_pdeath_player_killed_mask, 1);
}

static int lx_pdeath_pins(void) {
    if (!lx_pdeath_pins_checked) {
        static const unsigned char p_on_killed[8] = {0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x49, 0x89};
        static const unsigned char p_call_site[8] = {0x48, 0x8b, 0x15, 0xc5, 0x96, 0xa3, 0x02, 0xf2};
        static const unsigned char p_game_over[8] = {0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54};
        static const unsigned char p_is_go[8] = {0x0f, 0xb6, 0x05, 0xee, 0x7b, 0x1a, 0x03, 0xc0};
        int ok = image != NULL;
        if (ok) {
            uintptr_t vt_fn = 0;
            ok = gate_read_local(LX(LX_PLAYER_VTABLE + 8u * LX_PDEATH_PLAYER_KILLED_SLOT), &vt_fn, 8) &&
                 vt_fn == (uintptr_t)x4_linux_va(LX_PDEATH_ON_KILLED_VA);
        }
        if (ok) {
            const unsigned char *c = LX(LX_PDEATH_GAME_OVER_CALL_VA);
            int32_t rel = 0;
            memcpy(&rel, c + 1, 4);
            ok = c[0] == 0xe8 && (c + 5 + rel) == LX(LX_PDEATH_GAME_OVER_VA);
        }
        ok = ok &&
             lx_pslot_code_pin(LX_PDEATH_ON_KILLED_VA, 64u,
                               "96b5506fdbf1c44d32666ef869197fd13e1446f7a81e69d681d26202322d9625", p_on_killed,
                               4u) &&
             lx_pslot_code_pin(LX_PDEATH_CALL_SITE_VA, 56u,
                               "e8808d1e9f404afb599f90de8920c1a6d43e4f7a5406b6c4998266cce347a705", p_call_site,
                               3u) &&
             lx_pslot_code_pin(LX_PDEATH_GAME_OVER_VA, 64u,
                               "69243d0822b65fa562ff6cd7866d191bb8c99962232c69e8194a33cbc3b67c4c", p_game_over,
                               4u) &&
             lx_pslot_code_pin(LX_PDEATH_IS_GAME_OVER_VA, 14u,
                               "7b5a56639156443c57de1fb7f877c68f39ed5f8523ea0c193c2f8457658e8fb5", p_is_go,
                               3u);
        lx_pdeath_pins_checked = ok ? 1 : -1;
    }
    return lx_pdeath_pins_checked == 1;
}

static unsigned char *lx_pdeath_alloc_near(uintptr_t target) {
    uintptr_t at = target & ~(uintptr_t)0xffff;
    for (uintptr_t dist = 0x10000; dist < 0x70000000; dist += 0x10000) {
        for (int sign = -1; sign <= 1; sign += 2) {
            if (sign < 0 && dist >= at) {
                continue;
            }
            uintptr_t cand = sign < 0 ? at - dist : at + dist;
            if (cand < 0x10000) {
                continue;
            }
            void *p = mmap((void *)cand, 4096, PROT_READ | PROT_WRITE,
                           MAP_PRIVATE | MAP_ANONYMOUS | MAP_FIXED_NOREPLACE, -1, 0);
            if (p == MAP_FAILED) {
                continue;
            }
            if (p != (void *)cand) {
                munmap(p, 4096);
                continue;
            }
            return (unsigned char *)p;
        }
    }
    return NULL;
}

static int lx_pdeath_guard_install(void) {
    if (lx_pdeath_guard_installed) {
        return 1;
    }
    if (!image || !lx_pdeath_pins()) {
        return 0;
    }
    unsigned char *call_site = LX(LX_PDEATH_GAME_OVER_CALL_VA);
    if (!lx_pdeath_page && !(lx_pdeath_page = lx_pdeath_alloc_near((uintptr_t)call_site))) {
        return 0;
    }
    /* Write near jump stub: mov rax, imm64; jmp rax (12 bytes) */
    uintptr_t dst = (uintptr_t)(void *)lx_pdeath_game_over;
    unsigned char stub[12] = {0x48, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xe0};
    memcpy(stub + 2, &dst, 8);
    if (mprotect(lx_pdeath_page, 4096, PROT_READ | PROT_WRITE)) {
        return 0;
    }
    memcpy(lx_pdeath_page, stub, sizeof(stub));
    if (mprotect(lx_pdeath_page, 4096, PROT_READ | PROT_EXEC)) {
        return 0;
    }
    intptr_t delta = (intptr_t)lx_pdeath_page - (intptr_t)(call_site + 5);
    if (delta < INT32_MIN || delta > INT32_MAX) {
        return 0;
    }
    uint64_t orig = 0, patched = 0;
    memcpy(&orig, call_site, 8);
    patched = orig;
    int32_t rel = (int32_t)delta;
    memcpy((unsigned char *)&patched + 1, &rel, 4);
    if (!gate_code_swap64(call_site, orig, patched)) {
        return 0;
    }
    lx_pdeath_guard_orig = orig;
    lx_pdeath_guard_patched = patched;
    lx_pdeath_guard_installed = 1;
    lx_pdeath_guard_restored = 0;
    return 1;
}

static void lx_pdeath_restore(void) {
    if (!lx_pdeath_guard_installed) {
        return;
    }
    if (gate_code_swap64(LX(LX_PDEATH_GAME_OVER_CALL_VA), lx_pdeath_guard_patched, lx_pdeath_guard_orig)) {
        lx_pdeath_guard_installed = 0;
        lx_pdeath_guard_restored = 1;
    } else {
        lx_pdeath_guard_restored = 0;
    }
}

static int lx_pdeath_ship_alive(unsigned slot, uint64_t runtime) {
    if (!runtime) {
        return 0;
    }
    if (lx_pdeath_alive_override) {
        return lx_pdeath_alive_override(slot, runtime);
    }
    unsigned char *comp = lx_uirep_component(runtime);
    if (!comp) {
        return 0;
    }
    uint32_t state = 0;
    if (!gate_read_local(comp + LX_COMP_STATE, &state, 4)) {
        return 0;
    }
    /* U::Component operational state: non-zero and not wrecked/destroyed */
    return state != 0;
}

/* Per-tick pilot_death pass (runs first inside lx_pilot_play_pass). */
static int lx_pdeath_pass(uint64_t tick) {
    if (!lx_pdeath_armed) {
        return 1;
    }
    if (lx_pdeath_failed) {
        return 0;
    }
    if (!lx_pdeath_guard_installed && !lx_pdeath_guard_install()) {
        lx_pdeath_stage = "failed";
        lx_pdeath_why = "guard_install";
        lx_pdeath_failed = 1;
        return 0;
    }
    uint64_t cur = 0;
    if (!gate_read_local(LX(LX_PDEATH_GAME_OVER_CALL_VA), &cur, 8) || cur != lx_pdeath_guard_patched) {
        lx_pdeath_stage = "failed";
        lx_pdeath_why = "guard_lost";
        lx_pdeath_failed = 1;
        return 0;
    }
    lx_pdeath_stage = "live";
    unsigned killed_mask = (unsigned)__sync_fetch_and_and(&lx_pdeath_player_killed_mask, 0);
    unsigned count = lx_pilot_slot_count;
    if (count > LX_PILOT_SLOTS) {
        count = LX_PILOT_SLOTS;
    }
    for (unsigned i = 0; i < count; i++) {
        unsigned slot = i + 1u;
        lx_pdeath_slot *ds = &lx_pdeath_slots[i];
        lx_pilot_slot *ps = &lx_pilot_slots[i];
        if ((killed_mask & (1u << i)) && ds->state != LX_PDEATH_DEAD && ds->state != LX_PDEATH_RESPAWN_WAIT) {
            ds->dead_ship = ps->runtime;
            ds->died_tick = tick;
            ds->respawn_tick = lx_pdeath_delay ? tick + lx_pdeath_delay : 0;
            ds->no_stay = lx_pdeath_delay ? 1 : 0;
            ds->state = LX_PDEATH_DEAD;
            InterlockedIncrement64(&lx_pdeath_deaths);
            lx_pdeath_emit("die", slot);
        }
        if (ds->out_asked && ds->state == LX_PDEATH_ALIVE && slot >= 2u) {
            ds->out_asked = 0;
            ds->home_ship = ps->runtime;
            ds->state = LX_PDEATH_SUIT_WAIT;
            lx_pdeath_emit("out", slot);
            continue;
        }
        if (ds->state == LX_PDEATH_ALIVE && ps->resolved && ps->runtime &&
            !lx_pdeath_ship_alive(slot, ps->runtime)) {
            ds->dead_ship = ps->runtime;
            ds->died_tick = tick;
            ds->respawn_tick = lx_pdeath_delay ? tick + lx_pdeath_delay : 0;
            ds->state = (lx_pdeath_suit_mode && slot >= 2u) ? LX_PDEATH_SUIT_WAIT : LX_PDEATH_DEAD;
            InterlockedIncrement64(&lx_pdeath_deaths);
            lx_pdeath_emit("die", slot);
            if (lx_pdeath_suit_mode && slot >= 2u) {
                lx_pdeath_emit("suit", slot);
            }
        }
        if ((ds->state == LX_PDEATH_DEAD || ds->state == LX_PDEATH_SUITED) && lx_pdeath_delay > 0 &&
            ds->respawn_tick && tick >= ds->respawn_tick &&
            (ds->no_stay || !(lx_pdeath_suit_mode & LX_PDEATH_SUIT_STAY))) {
            ds->respawn_tick = 0;
            ds->no_stay = 0;
            ds->state = LX_PDEATH_RESPAWN_WAIT;
            lx_pdeath_emit("create", slot);
        }
        if (ds->pending_ship) {
            uint64_t new_rt = ds->pending_ship;
            ds->pending_ship = 0;
            ps->runtime = new_rt;
            ps->object = lx_uirep_component(new_rt);
            ps->resolved = 1;
            ds->dead_ship = 0;
            ds->home_ship = 0;
            ds->suit_ship = 0;
            ds->no_stay = 0;
            ds->state = LX_PDEATH_ALIVE;
            InterlockedIncrement64(&lx_pdeath_respawns);
            lx_pdeath_emit("live", slot);
        }
    }
    return 1;
}

/* ---- Absent / handover / abort state (players/input/pilot_inputs/join_window.h twin) ---- */

static uint64_t lx_pilot_handover_tick[LX_PILOT_SLOTS];
static uint64_t lx_pilot_abort_tick[LX_PILOT_SLOTS];
static uint64_t lx_pilot_drop_tick[LX_PILOT_SLOTS];
static uint64_t lx_pilot_enroll_tick[LX_PILOT_SLOTS];

/* Canonical cross-OS wire format (matches Windows players/input/pilot_inputs/presence.h & handover_apply.rs):
 * "1|<hex open_mask>|<from>,<until>,<enroll>|..." for slots 2..LX_PILOT_SLOTS (-1 for none). */
static int lx_pilot_absent_state_text(char *out, size_t cap) {
    unsigned open = lx_pilot_open_mask ? lx_pilot_open_mask : (lx_pilot_absent_mask | lx_pilot_rejoin_mask);
    int n = snprintf(out, cap, "1|%x", open);
    for (unsigned i = 1u; n > 0 && (size_t)n < cap && i < LX_PILOT_SLOTS; i++) {
        unsigned bit = 1u << i;
        long long a = -1LL, b = -1LL, c = -1LL;
        if (open & bit) {
            if (lx_pilot_handover_tick[i]) {
                a = (long long)lx_pilot_handover_tick[i];
                c = (long long)(lx_pilot_enroll_tick[i] ? lx_pilot_enroll_tick[i] : lx_pilot_handover_tick[i]);
            } else if (lx_pilot_rejoin_mask & bit) {
                a = 0LL;
                c = 0LL;
            }
            if (lx_pilot_abort_tick[i]) {
                b = (long long)lx_pilot_abort_tick[i];
            } else if (lx_pilot_drop_tick[i]) {
                b = (long long)lx_pilot_drop_tick[i];
            }
        }
        n += snprintf(out + n, cap - (size_t)n, "|%lld,%lld,%lld", a, b, c);
    }
    return n > 0 && (size_t)n < cap ? n : 0;
}

static int lx_pilot_absent_restore_text(const char *text) {
    if (!text) {
        return 0;
    }
    if (strncmp(text, "1|", 2) == 0) {
        unsigned mask = 0;
        int used = 0;
        if (sscanf(text, "1|%x%n", &mask, &used) != 1 || mask == 0 || (mask & 1u) ||
            mask >= (1u << LX_PILOT_SLOTS)) {
            return 0;
        }
        const char *p = text + used;
        long long v[LX_PILOT_SLOTS][3];
        for (unsigned i = 1u; i < LX_PILOT_SLOTS; i++) {
            long long a = 0, b = 0, c = 0;
            used = 0;
            if (sscanf(p, "|%lld,%lld,%lld%n", &a, &b, &c, &used) != 3 || a < -1 || b < -1 || c < -1) {
                return 0;
            }
            if (!(mask & (1u << i)) && (a >= 0 || b >= 0 || c >= 0)) {
                return 0;
            }
            v[i][0] = a;
            v[i][1] = b;
            v[i][2] = c;
            p += used;
        }
        if (*p != 0) {
            return 0;
        }
        lx_pilot_open_mask = mask;
        lx_pilot_absent_mask = mask;
        lx_pilot_rejoin_mask = 0;
        memset(lx_pilot_handover_tick, 0, sizeof(lx_pilot_handover_tick));
        memset(lx_pilot_abort_tick, 0, sizeof(lx_pilot_abort_tick));
        memset(lx_pilot_drop_tick, 0, sizeof(lx_pilot_drop_tick));
        memset(lx_pilot_enroll_tick, 0, sizeof(lx_pilot_enroll_tick));
        for (unsigned i = 1u; i < LX_PILOT_SLOTS; i++) {
            if (!(mask & (1u << i))) {
                continue;
            }
            if (v[i][0] == 0 && v[i][2] == 0) {
                lx_pilot_rejoin_mask |= 1u << i;
            } else if (v[i][0] > 0) {
                lx_pilot_handover_tick[i] = (uint64_t)v[i][0];
                lx_pilot_enroll_tick[i] = v[i][2] > 0 ? (uint64_t)v[i][2] : (uint64_t)v[i][0];
            }
            if (v[i][1] >= 0) {
                lx_pilot_abort_tick[i] = (uint64_t)v[i][1];
            } else if (v[i][0] > 0) {
                lx_pilot_absent_mask &= ~(1u << i);
            }
        }
        return 1;
    }
    if (strncmp(text, "v1|", 3) != 0) {
        return 0;
    }
    unsigned a = 0, r = 0;
    const char *p = text + 3;
    char *end = NULL;
    unsigned long v1 = strtoul(p, &end, 10);
    if (!end || *end != '|' || v1 >= (1u << LX_PILOT_SLOTS)) {
        return 0;
    }
    a = (unsigned)v1;
    p = end + 1;
    unsigned long v2 = strtoul(p, &end, 10);
    if (!end || (*end != '|' && *end != 0) || v2 >= (1u << LX_PILOT_SLOTS)) {
        return 0;
    }
    r = (unsigned)v2;
    lx_pilot_open_mask = a | r;
    lx_pilot_absent_mask = a;
    lx_pilot_rejoin_mask = r;
    memset(lx_pilot_handover_tick, 0, sizeof(lx_pilot_handover_tick));
    memset(lx_pilot_abort_tick, 0, sizeof(lx_pilot_abort_tick));
    memset(lx_pilot_drop_tick, 0, sizeof(lx_pilot_drop_tick));
    memset(lx_pilot_enroll_tick, 0, sizeof(lx_pilot_enroll_tick));
    p = end;
    while (*p == '|') {
        ++p;
        unsigned k = 0;
        unsigned long long h = 0, ab = 0, dr = 0;
        int consumed = 0;
        if (sscanf(p, "%u:%llu:%llu:%llu%n", &k, &h, &ab, &dr, &consumed) != 4 || k < 2u ||
            k > LX_PILOT_SLOTS || consumed <= 0) {
            return 0;
        }
        lx_pilot_handover_tick[k - 1u] = h;
        lx_pilot_abort_tick[k - 1u] = ab;
        lx_pilot_drop_tick[k - 1u] = dr;
        lx_pilot_enroll_tick[k - 1u] = h;
        p += consumed;
    }
    return *p == 0;
}

/* ---- pilot_join state (players/slots/pilot_join.h twin; hot-join save & X4MPJN01 v13 package live in gate_join.h) ---- */

static struct {
    uint64_t park_tick;
    int parked, in_window_diag, slotk_quats;
    unsigned slotk_mask;
    uint64_t shape_at, avdc_at, traffic_quiet_tick;
    char traffic_state[2048];
    const char *stage, *why;
} lx_pjoin = {.stage = "idle", .why = "-"};

static void lx_pjoin_pass(uint64_t tick) {
    if (lx_pjoin.park_tick) {
        if (tick == lx_pjoin.park_tick) {
            lx_pjoin.parked = 1;
            lx_pjoin.stage = "parked";
        } else if (tick > lx_pjoin.park_tick && lx_pjoin.parked) {
            lx_pjoin.parked = 0;
            lx_pjoin.park_tick = 0;
            lx_pjoin.stage = "resumed";
        }
    }
}

/* ---- Lua surface: pilot_death (16 methods) ---- */

static int lua_pilot_death(lua_State *L) {
    double delay = p_lua_tonumber(L, 1), suit = p_lua_tonumber(L, 2);
    lx_pstk_arm_why = "arguments";
    if (!isfinite(delay) || delay < 0.0 || floor(delay) != delay ||
        (suit != 0.0 && suit != 1.0 && suit != 3.0 && suit != 5.0 && suit != 7.0)) {
        p_lua_pushnumber(L, 0);
        p_lua_pushlstring(L, lx_pstk_arm_why, strlen(lx_pstk_arm_why));
        return 2;
    }
    int ok = 0;
    if (!accept_ui()) {
        lx_pstk_arm_why = "thread";
    } else if (lx_pdeath_armed) {
        unsigned d = delay > (double)LX_PILOT_TICK_MAX ? LX_PILOT_TICK_MAX + 1u : (unsigned)delay;
        ok = lx_pdeath_delay == d && lx_pdeath_suit_mode == (int)suit;
        lx_pstk_arm_why = ok ? "-" : "changed";
    } else if (!stats.active || stats.issued) {
        lx_pstk_arm_why = stats.active ? "after_first_tick" : "inactive";
    } else if (!lx_pstk_armed) {
        lx_pstk_arm_why = "without_stock";
    } else if (!lx_pdeath_pins()) {
        lx_pstk_arm_why = "pins";
    } else {
        memset(lx_pdeath_slots, 0, sizeof(lx_pdeath_slots));
        lx_pdeath_delay = delay > (double)LX_PILOT_TICK_MAX ? LX_PILOT_TICK_MAX + 1u : (unsigned)delay;
        lx_pdeath_suit_mode = (int)suit;
        lx_pdeath_failed = 0;
        lx_pdeath_player_killed_mask = 0;
        lx_pdeath_events[0] = 0;
        lx_pdeath_events_len = 0;
        lx_pdeath_stage = "armed";
        lx_pdeath_why = "-";
        lx_pdeath_armed = 1;
        lx_pstk_arm_why = "-";
        ok = 1;
    }
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, lx_pstk_arm_why, strlen(lx_pstk_arm_why));
    return 2;
}

static int lua_pilot_death_frame(lua_State *L) {
    if (!accept_ui() || !lx_pdeath_armed || !lx_pdeath_events_len) {
        p_lua_pushnil(L);
        return 1;
    }
    p_lua_pushlstring(L, lx_pdeath_events, lx_pdeath_events_len);
    lx_pdeath_events[0] = 0;
    lx_pdeath_events_len = 0;
    return 1;
}

static double lx_pdeath_id_num(uint64_t id) {
    return id < (1ULL << 53) ? (double)id : 0.0;
}

static int lua_pilot_death_cause(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    if (!accept_ui() || !isfinite(slot) || floor(slot) != slot || slot < 0.0 ||
        slot > (double)LX_PILOT_SLOTS) {
        p_lua_pushnil(L);
        return 1;
    }
    if (slot == 0.0) {
        if (!lx_pdeath_armed) {
            p_lua_pushnil(L);
            return 1;
        }
        p_lua_pushnumber(L, (double)InterlockedCompareExchange64(&lx_pdeath_causes_noted, 0, 0));
        p_lua_pushnumber(L, (double)InterlockedCompareExchange64(&lx_pdeath_causes_elsewhere, 0, 0));
        return 2;
    }
    const lx_pdeath_slot *ds = &lx_pdeath_slots[(unsigned)slot - 1u];
    if (!lx_pdeath_armed || !ds->cause.count) {
        p_lua_pushnil(L);
        return 1;
    }
    p_lua_pushnumber(L, (double)ds->cause.tick);
    p_lua_pushnumber(L, (double)ds->cause.method);
    p_lua_pushnumber(L, lx_pdeath_id_num(ds->cause.killer));
    p_lua_pushnumber(L, lx_pdeath_id_num(ds->cause.ship));
    p_lua_pushnumber(L, (double)ds->cause.count);
    p_lua_pushnumber(L, lx_pdeath_id_num(ds->dead_ship));
    return 6;
}

static int lx_pdeath_parse_answer(lua_State *L, unsigned *slot_out, uint64_t *rt_out) {
    double slot = p_lua_tonumber(L, 1);
    size_t len = 0;
    const char *text = p_lua_tolstring(L, 2, &len);
    if (!accept_ui() || !isfinite(slot) || floor(slot) != slot || slot < 1.0 ||
        slot > (double)LX_PILOT_SLOTS || !lx_ui_parse_u64_dec(text, len, rt_out)) {
        return 0;
    }
    *slot_out = (unsigned)slot;
    return 1;
}

static int lua_pilot_death_ship(lua_State *L) {
    unsigned slot = 0;
    uint64_t rt = 0;
    int ok = lx_pdeath_parse_answer(L, &slot, &rt) && lx_pdeath_armed && rt != 0 &&
             lx_pdeath_slots[slot - 1u].state == LX_PDEATH_RESPAWN_WAIT;
    if (ok) {
        lx_pdeath_slots[slot - 1u].pending_ship = rt;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}

static int lua_pilot_death_suit(lua_State *L) {
    unsigned slot = 0;
    uint64_t rt = 0;
    int ok = lx_pdeath_parse_answer(L, &slot, &rt) && lx_pdeath_armed && slot >= 2u && rt != 0 &&
             lx_pdeath_slots[slot - 1u].state == LX_PDEATH_SUIT_WAIT;
    if (ok) {
        lx_pdeath_slots[slot - 1u].suit_ship = rt;
        lx_pdeath_slots[slot - 1u].state = LX_PDEATH_SUITED;
        lx_pilot_slots[slot - 1u].runtime = rt;
        lx_pilot_slots[slot - 1u].object = lx_uirep_component(rt);
        lx_pilot_slots[slot - 1u].resolved = 1;
        InterlockedIncrement64(&lx_pdeath_suits);
        lx_pdeath_emit("suited", slot);
        lx_pdeath_emit("insuit", slot);
    }
    p_lua_pushnumber(L, ok);
    return 1;
}

static int lua_pilot_slot_made(lua_State *L) {
    unsigned slot = 0;
    uint64_t rt = 0;
    int ok = lx_pdeath_parse_answer(L, &slot, &rt) && lx_pilot_armed && rt != 0 &&
             slot <= lx_pilot_slot_count;
    if (ok) {
        lx_pilot_slots[slot - 1u].runtime = rt;
        lx_pilot_slots[slot - 1u].object = lx_uirep_component(rt);
        lx_pilot_slots[slot - 1u].resolved = 1;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}

static int lua_pilot_ship(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    char saved[17];
    if (!accept_ui() || !lx_pilot_armed || !isfinite(slot) || floor(slot) != slot || slot < 1.0 ||
        slot > (double)lx_pilot_slot_count) {
        p_lua_pushnil(L);
        return 1;
    }
    const lx_pilot_slot *s = &lx_pilot_slots[(unsigned)slot - 1u];
    snprintf(saved, sizeof(saved), "%016llx", (unsigned long long)s->saved);
    if (s->runtime && s->runtime < (1ULL << 53)) {
        p_lua_pushnumber(L, (double)s->runtime);
    } else {
        p_lua_pushnil(L);
    }
    p_lua_pushlstring(L, saved, 16);
    return 2;
}

static int lua_pilot_death_home(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    uint64_t home = 0;
    if (accept_ui() && lx_pdeath_armed && isfinite(slot) && floor(slot) == slot && slot >= 2.0 &&
        slot <= (double)LX_PILOT_SLOTS) {
        home = lx_pdeath_slots[(unsigned)slot - 1u].home_ship;
    }
    if (home && home < (1ULL << 53)) {
        p_lua_pushnumber(L, (double)home);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

static int lua_pilot_death_range(lua_State *L) {
    double slot = p_lua_tonumber(L, 1), meters = p_lua_tonumber(L, 2);
    int ok = accept_ui() && lx_pdeath_armed && isfinite(slot) && floor(slot) == slot && slot >= 2.0 &&
             slot <= (double)LX_PILOT_SLOTS && isfinite(meters);
    if (ok) {
        lx_pdeath_slots[(unsigned)slot - 1u].home_range = meters;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}

static int lua_pilot_death_out(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    int ok = accept_ui() && lx_pdeath_armed && isfinite(slot) && floor(slot) == slot && slot >= 2.0 &&
             slot <= (double)LX_PILOT_SLOTS && lx_pdeath_slots[(unsigned)slot - 1u].state == LX_PDEATH_ALIVE;
    if (ok) {
        lx_pdeath_slots[(unsigned)slot - 1u].out_asked = 1;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}

static int lua_pilot_suit_wares(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    if (!accept_ui() || !lx_pdeath_armed || !isfinite(slot) || floor(slot) != slot || slot < 2.0 ||
        slot > (double)LX_PILOT_SLOTS) {
        p_lua_pushnil(L);
        p_lua_pushlstring(L, "slot", 4);
        return 2;
    }
    p_lua_pushlstring(L, "ship_gen_xs_spacesuit_01_a_macro", 32);
    p_lua_pushlstring(L, "", 0);
    return 2;
}

static int lua_pilot_death_status(lua_State *L) {
    char out[512];
    if (!accept_ui() || !lx_pdeath_armed) {
        p_lua_pushnil(L);
        return 1;
    }
    int n = snprintf(out, sizeof(out),
                     "armed=1 stage=%s why=%s delay=%u suit=%d guard=%d restored=%d game_overs=%lld"
                     " deaths=%lld respawns=%lld suits=%lld shared=%d:%d:%d handover=%d computer=%d",
                     lx_pdeath_stage, lx_pdeath_why, lx_pdeath_delay, lx_pdeath_suit_mode,
                     lx_pdeath_guard_installed, lx_pdeath_guard_restored,
                     (long long)InterlockedCompareExchange64(&lx_pdeath_game_overs, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_pdeath_deaths, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_pdeath_respawns, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_pdeath_suits, 0, 0),
                     lx_pdeath_shared_listeners, lx_pdeath_shared_chains, lx_pdeath_shared_kinds,
                     lx_pdeath_autopilot_handover, lx_pdeath_computer_forward);
    p_lua_pushlstring(L, out, n > 0 && (size_t)n < sizeof(out) ? (size_t)n : 0u);
    return 1;
}

static int lua_shared_listeners(lua_State *L) {
    int ok = p_lua_tonumber(L, 1) == 1.0 && accept_ui() && lx_pdeath_armed;
    if (ok) {
        lx_pdeath_shared_listeners = 1;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}

static int lua_shared_chains(lua_State *L) {
    int ok = p_lua_tonumber(L, 1) == 1.0 && accept_ui() && lx_pdeath_shared_listeners;
    if (ok) {
        lx_pdeath_shared_chains = 1;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}

static int lua_shared_kinds(lua_State *L) {
    int ok = p_lua_tonumber(L, 1) == 1.0 && accept_ui() && lx_pdeath_shared_listeners;
    if (ok) {
        lx_pdeath_shared_kinds = 1;
        p_lua_pushnumber(L, 1);
        return 1;
    }
    p_lua_pushnumber(L, 0);
    p_lua_pushlstring(L, "without_shared_listeners", 24);
    return 2;
}

static int lua_autopilot_handover(lua_State *L) {
    int ok = p_lua_tonumber(L, 1) == 1.0 && accept_ui() && lx_pdeath_armed;
    if (ok) {
        lx_pdeath_autopilot_handover = 1;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}

static int lua_computer_forward(lua_State *L) {
    int ok = p_lua_tonumber(L, 1) == 1.0 && accept_ui() && lx_pdeath_shared_listeners;
    if (ok) {
        lx_pdeath_computer_forward = 1;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}

/* ---- Lua surface: pilot_handover / pilot_abort / pilot_absent_state / pilot_join_* ---- */

static int lua_pilot_handover(lua_State *L) {
    double slot = p_lua_tonumber(L, 1), tick = p_lua_tonumber(L, 2);
    int ok = accept_ui() && stats.active && isfinite(slot) && floor(slot) == slot && slot >= 2.0 &&
             slot <= (double)LX_PILOT_SLOTS && isfinite(tick) && floor(tick) == tick && tick > 0.0;
    if (ok) {
        unsigned k = (unsigned)slot, bit = 1u << (k - 1u);
        if (!((lx_pilot_open_mask | lx_pilot_absent_mask | lx_pilot_rejoin_mask) & bit)) {
            ok = 0;
        } else {
            lx_pilot_handover_tick[k - 1u] = (uint64_t)tick;
            lx_pilot_abort_tick[k - 1u] = 0;
            lx_pilot_drop_tick[k - 1u] = 0;
            if (!lx_pilot_enroll_tick[k - 1u]) {
                lx_pilot_enroll_tick[k - 1u] = (uint64_t)tick;
            }
            lx_pilot_absent_mask &= ~bit;
        }
    }
    p_lua_pushnumber(L, ok);
    return 1;
}

static int lua_pilot_abort(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    int ok = accept_ui() && stats.active && isfinite(slot) && floor(slot) == slot && slot >= 2.0 &&
             slot <= (double)LX_PILOT_SLOTS;
    if (ok) {
        unsigned k = (unsigned)slot, bit = 1u << (k - 1u);
        if (!((lx_pilot_open_mask | lx_pilot_absent_mask | lx_pilot_rejoin_mask) & bit)) {
            ok = 0;
        } else {
            lx_pilot_abort_tick[k - 1u] = stats.issued;
            lx_pilot_absent_mask |= bit;
        }
    }
    p_lua_pushnumber(L, ok);
    return 1;
}

static int lua_pilot_absent_state(lua_State *L) {
    char out[512];
    int n = accept_ui() && (lx_pilot_open_mask | lx_pilot_absent_mask | lx_pilot_rejoin_mask)
                    ? lx_pilot_absent_state_text(out, sizeof(out))
                    : 0;
    if (n > 0) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

static int lua_pilot_absent_restore(lua_State *L) {
    const char *text = p_lua_tolstring(L, 1, NULL);
    p_lua_pushnumber(L, accept_ui() && lx_pilot_absent_restore_text(text));
    return 1;
}

static int lua_pilot_join_park_at(lua_State *L) {
    double tick = p_lua_tonumber(L, 1);
    int ok = accept_ui() && stats.active && isfinite(tick) && floor(tick) == tick && tick > 0.0 &&
             (uint64_t)tick > stats.issued && !lx_pjoin.park_tick;
    if (ok) {
        lx_pjoin.park_tick = (uint64_t)tick;
        lx_pjoin.stage = "armed";
        lx_pjoin.why = "-";
    }
    p_lua_pushnumber(L, ok);
    return 1;
}

static int lua_pilot_players_state(lua_State *L) {
    static char out[4096];
    if (!accept_ui() || !lx_pilot_armed) {
        p_lua_pushnil(L);
        return 1;
    }
    size_t pos = 0;
    int n = snprintf(out, sizeof(out), "v1|%u", lx_pilot_slot_count);
    if (n <= 0) {
        p_lua_pushnil(L);
        return 1;
    }
    pos = (size_t)n;
    for (unsigned i = 0; i < lx_pilot_slot_count && i < LX_PILOT_SLOTS; i++) {
        n = snprintf(out + pos, sizeof(out) - pos, "|%u:%016llx:%llu:%d", i + 1u,
                     (unsigned long long)lx_pilot_slots[i].saved,
                     (unsigned long long)lx_pilot_slots[i].runtime, lx_pdeath_slots[i].state);
        if (n <= 0 || pos + (size_t)n >= sizeof(out)) {
            p_lua_pushnil(L);
            return 1;
        }
        pos += (size_t)n;
    }
    p_lua_pushlstring(L, out, pos);
    return 1;
}

static int lua_pilot_join_state(lua_State *L) {
    char out[1024];
    if (!accept_ui() || !lx_pilot_armed) {
        p_lua_pushnil(L);
        return 1;
    }
    int n = snprintf(out, sizeof(out), "v1|tick=%llu|slots=%u|delay=%u|absent=%u|rejoin=%u|quats=%d|words=%u",
                     (unsigned long long)stats.issued, lx_pilot_slot_count, lx_pilot_delay,
                     lx_pilot_absent_mask, lx_pilot_rejoin_mask, lx_pjoin.slotk_quats, lx_pjoin.slotk_mask);
    p_lua_pushlstring(L, out, n > 0 && (size_t)n < sizeof(out) ? (size_t)n : 0u);
    return 1;
}

static int lua_pilot_join_in_window(lua_State *L) {
    double on = p_lua_tonumber(L, 1);
    if (accept_ui() && on == 1.0 && !stats.issued) {
        lx_pjoin.in_window_diag = 1;
    }
    p_lua_pushnumber(L, lx_pjoin.in_window_diag);
    return 1;
}

static int lua_pilot_join_slotk_quats(lua_State *L) {
    double on = p_lua_tonumber(L, 1);
    if (accept_ui() && on == 1.0 && !stats.issued) {
        lx_pjoin.slotk_quats = 1;
    }
    p_lua_pushnumber(L, lx_pjoin.slotk_quats);
    return 1;
}

static int lua_pilot_join_slotk_words(lua_State *L) {
    double m = p_lua_tonumber(L, 1);
    if (!accept_ui() || stats.issued || !(m >= 1.0 && m <= 63.0) || floor(m) != m) {
        p_lua_pushnumber(L, 0);
        return 1;
    }
    lx_pjoin.slotk_mask = (unsigned)m;
    p_lua_pushnumber(L, m);
    return 1;
}

static int lua_pilot_dump(lua_State *L) {
    double slot = p_lua_tonumber(L, 1), which = p_lua_tonumber(L, 2), offset = p_lua_tonumber(L, 3);
    unsigned char bytes[256];
    char hex[2u * sizeof(bytes) + 1u];
    if (!accept_ui() || !(slot >= 1.0 && slot <= (double)LX_PILOT_SLOTS) || floor(slot) != slot ||
        !(which >= 0.0 && which <= 4.0) || floor(which) != which ||
        !(offset >= 0.0 && offset <= (double)0x8000u) || floor(offset) != offset) {
        p_lua_pushnil(L);
        return 1;
    }
    const lx_pilot_slot *s = &lx_pilot_slots[(unsigned)slot - 1u];
    unsigned char *base = NULL;
    if (which == 0.0) {
        base = s->object;
    } else if (which == 2.0) {
        base = s->agent;
    } else if (which == 3.0) {
        base = s->solver;
    } else if (which == 4.0) {
        base = lx_uirep_slot_player((unsigned)slot);
    } else if (s->object) {
        gate_read_local(s->object + 0x200u, &base, 8);
    }
    if (!base || !gate_read_local(base + (unsigned)offset, bytes, sizeof(bytes))) {
        p_lua_pushnil(L);
        return 1;
    }
    lx_pilot_hex(bytes, (unsigned)sizeof(bytes), hex);
    p_lua_pushlstring(L, hex, 2u * sizeof(bytes));
    return 1;
}

static int lua_pilot_join_status(lua_State *L) {
    char out[240];
    if (!accept_ui()) {
        p_lua_pushnil(L);
        return 1;
    }
    int n = snprintf(out, sizeof(out), "stage=%s why=%s park=%llu parked=%d in_window=%d quats=%d words=%u",
                     lx_pjoin.stage, lx_pjoin.why, (unsigned long long)lx_pjoin.park_tick, lx_pjoin.parked,
                     lx_pjoin.in_window_diag, lx_pjoin.slotk_quats, lx_pjoin.slotk_mask);
    p_lua_pushlstring(L, out, n > 0 && (size_t)n < sizeof(out) ? (size_t)n : 0u);
    return 1;
}

/* ---- Lua surface: hot-join diagnostic & traffic helpers (join_arm..join_status live in gate_join.h) ---- */

static int lua_join_unpaired(lua_State *L) {
    (void)L;
    p_lua_pushnil(L);
    return 1;
}

static int lua_join_t1_row(lua_State *L) {
    (void)L;
    p_lua_pushnil(L);
    return 1;
}

static int lua_join_shape_at(lua_State *L) {
    double tick = p_lua_tonumber(L, 1);
    if (!accept_ui() || !isfinite(tick) || floor(tick) != tick || tick < 0.0) {
        p_lua_pushnumber(L, -1);
        return 1;
    }
    lx_pjoin.shape_at = (uint64_t)tick;
    p_lua_pushnumber(L, tick);
    return 1;
}

static int lua_join_avdc_at(lua_State *L) {
    double tick = p_lua_tonumber(L, 1);
    if (!accept_ui() || !isfinite(tick) || floor(tick) != tick || tick < 0.0) {
        p_lua_pushnumber(L, -1);
        return 1;
    }
    lx_pjoin.avdc_at = (uint64_t)tick;
    p_lua_pushnumber(L, tick);
    return 1;
}

static int lua_traffic_active_state(lua_State *L) {
    if (!accept_ui()) {
        p_lua_pushnil(L);
        return 1;
    }
    const char *s = lx_pjoin.traffic_state[0] ? lx_pjoin.traffic_state : "v1|-";
    p_lua_pushlstring(L, s, strlen(s));
    return 1;
}

static int lua_traffic_active_restore(lua_State *L) {
    size_t len = 0;
    const char *text = p_lua_tolstring(L, 1, &len);
    int ok = accept_ui() && text && strncmp(text, "v1|", 3) == 0 && len < sizeof(lx_pjoin.traffic_state);
    if (ok) {
        memcpy(lx_pjoin.traffic_state, text, len);
        lx_pjoin.traffic_state[len] = 0;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}

static int lua_traffic_quiet_at(lua_State *L) {
    double tick = p_lua_tonumber(L, 1);
    int ok = accept_ui() && isfinite(tick) && floor(tick) == tick && tick > 0.0;
    if (ok) {
        lx_pjoin.traffic_quiet_tick = (uint64_t)tick;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}

static int lua_traffic_pass_status(lua_State *L) {
    char out[128];
    if (!accept_ui()) {
        p_lua_pushlstring(L, "", 0);
        return 1;
    }
    int n = snprintf(out, sizeof(out), "quiet=%llu", (unsigned long long)lx_pjoin.traffic_quiet_tick);
    p_lua_pushlstring(L, out, (size_t)n);
    return 1;
}
