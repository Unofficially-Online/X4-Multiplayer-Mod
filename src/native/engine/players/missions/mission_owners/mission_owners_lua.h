/* Mission owners, Lua surface: arming, claims, call scopes, switches, rows, join and continue
 * (players/missions/mission_owners.h). The probe arms it before the first tick. The replay's Lua core calls
 * gate.mpp_claim at slot k's replayed accept, and gate.mpp_scope / _unscope around slot k's replayed call.
 * Turn on: native_gate_missions_per_player (on by default), with its _ai_frames, notices and shared groups.
 * History: docs/native/history/mission_owners.md */

#ifndef X4MP_RUST_MISSION_OWNERS /* the C Lua methods; Rust: rust_lua.h */
/* ---- Arming, claims and call scopes ---- */

static int lua_missions_per_player(lua_State *L) {
    p_lua_pushnumber(L, p_lua_tonumber(L, 1) == 1.0 && accept_ui() && mpp_arm());
    return 1;
}
/* gate.mpp_claim_up(slot, decimal cue ID, up): the claim of the cue `up` parents above it (0: itself). */
static int lua_mpp_claim_up(lua_State *L) {
    const double slot = p_lua_tonumber(L, 1), up = p_lua_tonumber(L, 3);
    const char *text = p_lua_tolstring(L, 2, NULL);
    char *end = NULL;
    uint64_t id = 0;
    if (text) {
        id = strtoull(text, &end, 10);
    }
    p_lua_pushnumber(L, accept_ui() && isfinite(slot) && slot >= 1 && slot <= PILOT_SLOTS &&
                                floor(slot) == slot && isfinite(up) && up >= 0 && up < MPP_DEPTH &&
                                floor(up) == up && text && end && !*end && id &&
                                mpp_claim_up((unsigned)slot, id, (unsigned)up));
    return 1;
}
/* gate.mpp_claim(slot, decimal cue ID): a replayed accept; slot + 16 = a first player's claim of a static
 * cue, until it waits again (MPP_SLOT_ONCE: the save's, given back). */
static int lua_mpp_claim(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    const unsigned once = slot > MPP_SLOT_ONCE ? MPP_SLOT_ONCE : 0;
    slot -= once;
    const char *text = p_lua_tolstring(L, 2, NULL);
    char *end = NULL;
    uint64_t id = 0;
    if (text) {
        id = strtoull(text, &end, 10);
    }
    p_lua_pushnumber(L, accept_ui() && isfinite(slot) && slot >= 1 && slot <= PILOT_SLOTS &&
                                floor(slot) == slot && text && end && !*end && id &&
                                mpp_claim((unsigned)slot | once, id));
    return 1;
}
static int lua_mpp_scope(lua_State *L) {
    const double slot = p_lua_tonumber(L, 1);
    p_lua_pushnumber(L, accept_ui() && isfinite(slot) && slot >= 2 && slot <= PILOT_SLOTS &&
                                floor(slot) == slot && mpp_call_enter((unsigned)slot));
    return 1;
}
static int lua_mpp_actor(lua_State *L) {
    const double slot = p_lua_tonumber(L, 1);
    const char *kind = p_lua_tolstring(L, 2, NULL);
    p_lua_pushnumber(L, accept_ui() && mpp_armed && isfinite(slot) && slot >= 1 && slot <= PILOT_SLOTS &&
                                floor(slot) == slot && mpp_actor_note((unsigned)slot, kind));
    return 1;
}
/* The two Lua calls carry runtime IDs as length-delimited decimal strings. */
static int mpp_decimal_id(const char *text, size_t n, uint64_t *id) {
    if (!text || !n || n > 20) {
        return 0;
    }
    uint64_t value = 0;
    for (size_t i = 0; i < n; i++) {
        if (text[i] < '0' || text[i] > '9') {
            return 0;
        }
        value = value * 10u + (uint64_t)(text[i] - '0');
    }
    *id = value;
    return 1;
}

/* At replay, the ordering slot also receives the ship's next call on a clear. */
static int lua_mpp_cmd_note(lua_State *L) {
    size_t n = 0;
    const char *text = p_lua_tolstring(L, 1, &n);
    const double slot = p_lua_tonumber(L, 2);
    uint64_t id = 0;
    if (!accept_ui() || !(slot >= 1 && slot <= PILOT_SLOTS) || !mpp_decimal_id(text, n, &id)) {
        p_lua_pushnumber(L, 0);
        return 1;
    }
    const LONG64 before = mpp_cmd_notes;
    mpp_cmd_note((unsigned)slot, id);
    p_lua_pushnumber(L, mpp_cmd_notes != before);
    return 1;
}

static int lua_mpp_unscope(lua_State *L) {
    const double slot = p_lua_tonumber(L, 1);
    p_lua_pushnumber(L, accept_ui() && isfinite(slot) && slot >= 2 && slot <= PILOT_SLOTS &&
                                floor(slot) == slot && mpp_call_leave((unsigned)slot));
    return 1;
}
/* players/missions/mission_owners.h: the scheduler's own calls, after the MD modules armed; how many are
 * in. With a step (a continued world): the hold up to it (hold.h), once all are in. */
static int lua_mpp_sched(lua_State *L) {
    const double until = p_lua_tonumber(L, 1);
    const int sites = accept_ui() ? mpp_sched_arm() : 0;
    if (sites == (int)MPP_SCHED_SITES && until >= 1 && until <= MPP_HOLD_MAX) {
        mpp_hold_set((unsigned)until);
    }
    p_lua_pushnumber(L, sites);
    return 1;
}
/* gate.mpp_ties(): every waiting step of players 2..N tied anew to what it waits for, in its player's frame
 * (ties.h). How many; -1 refused. */
static int lua_mpp_ties(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() ? mpp_ties_run() : -1);
    return 1;
}

/* ---- Status and the owner of a mission ---- */

static int lua_mpp_status(lua_State *L) {
    char out[2048];
    size_t length = 0;
    const char *what = p_lua_tolstring(L, 1, &length);
    if (what && length == 6 && !memcmp(what, "counts", 6)) { /* active_refused=, the third of coursemsg= */
        p_lua_pushnumber(L, (double)mpp_active_refused);
        p_lua_pushnumber(L, (double)mpp_course_kept);
        return 2;
    }
    int n = mpp_status(out, sizeof(out));
    p_lua_pushlstring(L, out, (size_t)(n > 0 && n < (int)sizeof(out) ? n : 0));
    return 1;
}
/* gate.mpp_owner(decimal mission or cue ID): the slot whose mission this is (the cue or its nearest claimed
 * ancestor), 0 nobody's. */
static int lua_mpp_owner(lua_State *L) {
    size_t length = 0;
    const char *text = p_lua_tolstring(L, 1, &length);
    uint64_t id = 0;
    if (!mpp_decimal_id(text, length, &id)) {
        p_lua_pushnumber(L, 0);
        return 1;
    }
    p_lua_pushnumber(L,
                     mpp_armed && (mpp_count || mpp_first_count) ? (double)mpp_slot_of(uimis_cue(id)) : 0.0);
    return 1;
}

/* ---- Offers, stories and first plots ---- */

/* gate.mpp_generate(slot): inside gate.mpp_scope(slot), slot k's generic offers are generated until
 * gate.mpp_generate(0). */
static int lua_mpp_generate(lua_State *L) {
    const double slot = p_lua_tonumber(L, 1);
    p_lua_pushnumber(L, accept_ui() && isfinite(slot) && slot >= 0 && slot <= PILOT_SLOTS &&
                                floor(slot) == slot && mpp_generate((unsigned)slot));
    return 1;
}
/* gate.mpp_story(slot, "<Script>.<Cue>"): inside gate.mpp_scope(slot), the static cue with that path is slot
 * k's from its next frame on (a start's story); gate.mpp_story(0) ends the ask: 1 when a frame answered
 * it. */
static int lua_mpp_story(lua_State *L) {
    const double slot = p_lua_tonumber(L, 1);
    const char *path = p_lua_tolstring(L, 2, NULL);
    p_lua_pushnumber(L, accept_ui() && isfinite(slot) && slot >= 0 && slot <= PILOT_SLOTS &&
                                floor(slot) == slot && mpp_story((unsigned)slot, path));
    return 1;
}
/* gate.mpp_first("<Script>"[, slot[, tree]]): a plot the other slots run as copies is player 1's own
 * (players/missions/mission_owners.h), or a continued session's plot copy is slot k's own; tree 1: each frame
 * of the script is the root of a place tree of slot k (a slot's approach relay); before the first tick, after
 * gate.missions_per_player; 1 named. gate.mpp_first(): "first=<scripts>/<events kept from them>". */
static int lua_mpp_first(lua_State *L) {
    const char *script = p_lua_tolstring(L, 1, NULL);
    if (!script) { /* owned=: the names of other slots */
        unsigned owned = 0;
        for (unsigned i = 0; i < mpp_first_count; i++) {
            owned += mpp_first_slot[i] != 1;
        }
        char out[64];
        status_row row = status_begin(out, sizeof(out));
        status_key(&row, "first");
        status_append_uint(&row, mpp_first_count);
        status_append_text(&row, "/");
        status_append_i64(&row, mpp_first_kept);
        status_uint(&row, "owned", owned);
        const int n = status_length(&row);
        p_lua_pushlstring(L, out, (size_t)(n > 0 ? n : 0));
        return 1;
    }
    const double slot = p_lua_tonumber(L, 2), tree = p_lua_tonumber(L, 3);
    /* no slot (NaN, or 0 as a missing number may read): slot 1, as before; tree 1: its frames open a place
     * tree of slot k */
    const unsigned k = !isfinite(slot) || slot == 0                              ? 1u
                       : floor(slot) == slot && slot >= 1 && slot <= PILOT_SLOTS ? (unsigned)slot
                                                                                 : 0u;
    p_lua_pushnumber(L, accept_ui() && mpp_armed && !stats.issued && k &&
                                mpp_first_add_slot_tree(script, k, isfinite(tree) && tree == 1.0));
    return 1;
}

/* gate.mpp_mod_script("<Script>"): a script of the session's mods (x4/mission_owners/mods.h); before the first
 * tick, after gate.missions_per_player; 1 on the list. */
static int lua_mpp_mod_script(lua_State *L) {
    const char *const script = p_lua_tolstring(L, 1, NULL);
    p_lua_pushnumber(L, accept_ui() && mpp_armed && !stats.issued && mpp_mod_add(script));
    return 1;
}
/* gate.mpp_mod_word(): 1 when the replay may mark a word as player 1's own. */
static int lua_mpp_mod_word(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() && mpp_mod_word());
    return 1;
}

/* ---- Switches ---- */

/* gate.mpp_ai_frames(1|0): AI frames of a slot's own player and its ship computer run in that slot's scope
 * (before the first tick; players/missions/mission_owners.h mpp_ai_frame_enter). 1 = set. */
static int lua_mpp_ai_frames(lua_State *L) {
    const int ok = accept_ui() && mpp_armed && !stats.issued;
    if (ok) {
        mpp_ai_on = p_lua_tonumber(L, 1) == 1.0;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}
/* gate.mpp_company_ai(1|0): own companies: AI frames of the ships and stations of a player 2+ company run in
 * that player's scope (before the first tick; players/missions/mission_owners/ai.h mpp_ai_company_of). */
static int lua_mpp_company_ai(lua_State *L) {
    const int ok = accept_ui() && mpp_armed && !stats.issued;
    if (ok) {
        mpp_ai_company_on = p_lua_tonumber(L, 1) == 1.0;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}
/* gate.mpp_notices(1|0): X4's notices about a player's ship (docking, the bridge's lines) are that player's
 * (before the first tick; players/missions/mission_owners.h mpp_notice_slot). 1 = set. */
static int lua_mpp_notices(lua_State *L) {
    const int ok = accept_ui() && mpp_armed && !stats.issued;
    if (ok) {
        mpp_notices_on = p_lua_tonumber(L, 1) == 1.0;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}
/* gate.shared_groups(1|0): an event about slot k's ship (k >= 2) reaches a script nobody owns in slot k's
 * frame (before the first tick; players/missions/mission_owners.h mpp_group_slot). 1 = set. */
static int lua_shared_groups(lua_State *L) {
    const int ok = accept_ui() && mpp_armed && !stats.issued;
    if (ok) {
        mpp_groups_on = p_lua_tonumber(L, 1) == 1.0;
        mpp_group_frames = 0;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}

/* ---- Rows ---- */

/* gate.mpp_notice_rows(): the MPP_NOTICE rows since the last call, one per line; nil when none. */
static int lua_mpp_notice_rows(lua_State *L) {
    static char out[MPP_NOTICE_ROWS * 160 + 16 + MPP_SWITCH_ROWS * 160 + 1 + VSC_ASK_ROWS * 400];
    int n = accept_ui() ? mpp_notice_rows_text(out, MPP_NOTICE_ROWS * 160 + 16) : 0;
    if (n >= 0 && accept_ui()) {
        n += mpp_switch_rows_text(
                out + n, MPP_SWITCH_ROWS * 160 + 1); /* MPP_SWITCH rows (players/missions/mission_owners.h) */
    }
    if (n >= 0 && accept_ui()) {
        n += vsc_ask_text(out + n,
                          sizeof(out) -
                                  (size_t)n); /* determinism/attention/view_scenes.h: VIEW_SCENE_ASK rows */
    }
    if (n > 0) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

/* ---- Join and continue ---- */

/* Hot join: gate.mpp_state() the table as one line (nil without room), gate.mpp_restore(text) a joiner's
 * table (1 restored). */
static int lua_mpp_state(lua_State *L) {
    static char out[MPP_OWNERS * 24 + 256];
    int n = mpp_state(out, sizeof(out));
    if (n > 0) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
static int lua_mpp_restore(lua_State *L) {
    size_t length = 0;
    const char *text = p_lua_tolstring(L, 1, &length);
    p_lua_pushnumber(L, accept_ui() && text && mpp_restore(text, length));
    return 1;
}
/* A continue: gate.mpp_active_set(slot, decimal mission ID) gives slot 1..N its saved active mission back
 * ("0": none); 1 set, 0 refused (players/missions/mission_owners.h mpp_active_set: another slot's mission is
 * refused too). */
static int lua_mpp_active_set(lua_State *L) {
    const double slot = p_lua_tonumber(L, 1);
    size_t length = 0;
    const char *text = p_lua_tolstring(L, 2, &length);
    uint64_t id = 0;
    int ok = accept_ui() && isfinite(slot) && slot >= 1 && slot <= PILOT_SLOTS && floor(slot) == slot &&
             text && length && length <= 19;
    for (size_t i = 0; ok && i < length; i++) {
        if (text[i] < '0' || text[i] > '9') {
            ok = 0;
        } else {
            id = id * 10u + (uint64_t)(text[i] - '0');
        }
    }
    p_lua_pushnumber(L, ok && mpp_active_set((unsigned)slot, id));
    return 1;
}
/* gate.mpp_active_of(slot): slot 1..N's active mission in the simulation as a decimal ID ("0" none, ""
 * unavailable); slot 1's before its first frame: X4's own value (players/missions/mission_owners.h
 * mpp_active_of). */
static int lua_mpp_active_of(lua_State *L) {
    const double slot = p_lua_tonumber(L, 1);
    char out[24];
    int n = 0;
    if (accept_ui() && isfinite(slot) && slot >= 1 && slot <= PILOT_SLOTS && floor(slot) == slot) {
        uint64_t id = 0;
        if (mpp_active_of((unsigned)slot, &id)) {
            n = snprintf(out, sizeof(out), "%llu", (unsigned long long)id);
        }
    }
    p_lua_pushlstring(L, out, (size_t)(n > 0 && n < (int)sizeof(out) ? n : 0));
    return 1;
}
/* A continue, after the saved claims: gate.mpp_active_repair() takes another slot's mission away from every
 * slot that has it as its active one: "k:hexid,..." repaired, "-" none, "" unavailable
 * (players/missions/mission_owners.h mpp_active_repair). */
static int lua_mpp_active_repair(lua_State *L) {
    char out[PILOT_SLOTS * 24 + 8];
    int n = accept_ui() ? mpp_active_repair(out, sizeof(out)) : 0;
    p_lua_pushlstring(L, out, (size_t)(n > 0 && n < (int)sizeof(out) ? n : 0));
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "players/missions/mission_owners/rust_check.h"
#endif
#else
#include "players/missions/mission_owners/rust_lua.h"
#endif
