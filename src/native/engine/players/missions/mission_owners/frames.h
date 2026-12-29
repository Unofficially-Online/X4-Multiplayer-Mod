/* Presentation of a waiting cue signalled by another player. */
static unsigned mdp_signal_take(const unsigned char *cue);

/* Mission owners, part: the frame rule. */

/* ---- The frame rule: codes, offers of player 1, whose screen, a start's story ---- */

static int mpp_switch_on = 1; /* 0: an owned frame runs in the scope it found (the earlier rule) */
static volatile LONG64 mpp_switched, mpp_switch_refused, mpp_switch_back_fails;
static int mpp_gen1_frame(unsigned scope) {
    const script_rng_frame *const f = script_rng_current;
    return !scope && !mpp_generating && f &&
           !strncmp(f->id.name, MPP_GEN1_PREFIX, sizeof(MPP_GEN1_PREFIX) - 1);
}
static unsigned
        mpp_ai_show_depth[PILOT_SLOTS +
                          1]; /* AI frames of a player's own entities on the stack now, per slot (below) */
/* The player whose own frame runs now, 0 none: what that frame shows and says is that player's alone.
 * Slot 1's too: its frames need no scope, but its hints, music and calls are not the other players'. */
static unsigned mpp_show_slot(void) {
    const unsigned k = pstk_scope_slot;
    if (k) {
        return k >= 2 && k <= PILOT_SLOTS && (mpp_depth || mpp_ai_show_depth[k]) ? k : 0;
    }
    return mpp_depth1 || mpp_ai_show_depth[1] ? 1u : mpp_shown_depth ? mpp_shown_slot : 0u;
}
#include "players/missions/mission_owners/commands.h"
/* gate.mpp_story(k, path): the static cue with this path is slot k's from its next frame on (inside slot
 * k's call scope, one cue per ask). gate.mpp_story(0): the ask is over; 1 when its cue was claimed or
 * nothing was asked, 0 when no frame of that cue came or the cue was somebody's already. */
static int mpp_story(unsigned k, const char *path) {
    if (!k) {
        const int claimed = !mpp_story_missed;
        mpp_story_slot = 0;
        mpp_story_key = 0;
        mpp_story_missed = 0;
        return claimed;
    }
    const size_t n = path ? strlen(path) : 0;
    if (!mpp_armed || k < 2 || k > PILOT_SLOTS || pstk_scope_slot != k || !n || n >= CUE_PATH_TEXT) {
        return 0;
    }
    for (size_t i = 0; i < n; i++) {
        const char c = path[i];
        if (!((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || c == '_' ||
              c == '.')) {
            return 0; /* as cue_encode leaves it */
        }
    }
    mpp_story_key = cue_fnv(CUE_FNV_BASIS, path, n);
    mpp_story_slot = k;
    mpp_story_missed = 1;
    InterlockedIncrement64(&mpp_story_asked);
    return 1;
}
/* The frame that answers an ask: this frame's cue has the asked path and is nobody's yet. */
static void mpp_story_frame(void *cue, unsigned scope) {
    uint64_t id = 0;
    uintptr_t vt = 0;
    if (scope != mpp_story_slot || !script_rng_current || script_rng_current->id.owner != mpp_story_key) {
        return;
    }
    if (!cue || !sample_read(cue, &vt, 8) || vt != (uintptr_t)(X4P(SCRIPT_RNG_CUE_VT)) ||
        !sample_read((unsigned char *)cue + MPP_CUE_ID, &id, 8) || !id) {
        return;
    }
    if (!mpp_owner_of(id) && mpp_claim_id(mpp_story_slot, id)) {
        mpp_story_missed = 0;
        InterlockedIncrement64(&mpp_story_claimed);
    }
    mpp_story_slot = 0;
    mpp_story_key = 0;
}
static unsigned mpp_a1_enter_cue(int md, const unsigned char *cue);
static unsigned mpp_a1_enter(int md);
static void mpp_a1_leave(void);
static unsigned mpp_order_enter(const unsigned char *cue);
static void mpp_order_leave(void);
/* A UI click can synchronously start a simulation frame. Temporarily close the presentation so the
 * stock scope sees the canonical player, restoring it on either a rejected entry or a completed call. */
static int mpp_pres_lend(void) {
    if (!pres_open || pstk_scope_slot || !pslot_frame_thread() || !pres_pause()) {
        return 0;
    }
    InterlockedIncrement64(&mpp_pres_paused);
    return 1;
}

static void mpp_pres_back(void) {
    InterlockedIncrement64(pres_resume() ? &mpp_pres_resumed : &mpp_pres_resume_failed);
}

static unsigned mpp_frame_enter_owner(void *cue);
static void mpp_frame_leave_owner(unsigned code);
/* An MD frame begins (script_rng_enter or mpp_sched_run): its code for mpp_frame_leave. */
static unsigned mpp_frame_enter(void *cue) {
    const unsigned order = mpp_order_enter((const unsigned char *)cue);
    const unsigned a1 = mpp_a1_enter_cue(1, (const unsigned char *)cue);
    return mpp_frame_enter_owner(cue) | a1 | order;
}
static void mpp_ai_show_leave(unsigned code);
/* An MD or AI frame ends: what its code says it opened is closed, innermost first. */
static void mpp_frame_leave(unsigned code) {
    if (code & MPP_FRAME_AI_SHOW) {
        mpp_ai_show_leave(code);
    }
    if (code & MPP_FRAME_CMD_SHOW) {
        mpp_cmd_show_leave(code);
    }
    const unsigned shown = MPP_FRAME_AI_SHOW | MPP_FRAME_CMD_SHOW | (0xfu << MPP_FRAME_AI_SHOW_SHIFT);
    mpp_frame_leave_owner(code & ~(MPP_FRAME_A1 | MPP_FRAME_ORDER | shown));
    if (code & MPP_FRAME_A1) {
        mpp_a1_leave();
    }
    if (code & MPP_FRAME_ORDER) {
        mpp_order_leave();
    }
}

/* ---- Switching to an owner's scope ---- */

/* MPP_SWITCH rows for gate.mpp_notice_rows, after the notices: each switch and each refusal with its reason.
 * A ring of the frame thread; the oldest are lost past MPP_SWITCH_ROWS between reads. */
static struct {
    uint64_t tick;
    unsigned slot, scope;
    const char *why;
    char cue[56];
} mpp_switch_rows[MPP_SWITCH_ROWS];
static unsigned mpp_switch_rows_written, mpp_switch_rows_read;
static void mpp_switch_row(unsigned k, unsigned j, const char *why) {
    const unsigned at = mpp_switch_rows_written++ % MPP_SWITCH_ROWS;
    mpp_switch_rows[at].tick = stats.issued;
    mpp_switch_rows[at].slot = k;
    mpp_switch_rows[at].scope = j;
    mpp_switch_rows[at].why = why;
    snprintf(mpp_switch_rows[at].cue, sizeof(mpp_switch_rows[at].cue), "%s",
             script_rng_current ? script_rng_current->id.name : "-");
}
static int mpp_switch_rows_text(char *out, size_t capacity) {
    size_t n = 0;
    if (capacity) {
        out[0] = 0;
    }
    if (mpp_switch_rows_written - mpp_switch_rows_read > MPP_SWITCH_ROWS) {
        mpp_switch_rows_read = mpp_switch_rows_written - MPP_SWITCH_ROWS;
    }
    while (mpp_switch_rows_read != mpp_switch_rows_written && n + 160 < capacity) {
        const unsigned at = mpp_switch_rows_read++ % MPP_SWITCH_ROWS;
        status_row row = status_begin(out + n, capacity - n);
        status_word(&row, "MPP_SWITCH");
        status_u64(&row, "tick", mpp_switch_rows[at].tick);
        status_uint(&row, "slot", mpp_switch_rows[at].slot);
        status_uint(&row, "scope", mpp_switch_rows[at].scope);
        status_text(&row, "result", mpp_switch_rows[at].why);
        status_key(&row, "cue");
        status_append_text(&row, mpp_switch_rows[at].cue[0] ? mpp_switch_rows[at].cue : "-");
        status_append_text(&row, "\n");
        if (!status_fits(&row)) {
            break;
        }
        n += (size_t)status_length(&row);
    }
    return (int)n;
}
/* Leave slot j's scope (and its open faction, if any) for a frame of slot k's (k 1: no scope after it);
 * 1 when left, setting *sw_faction to MPP_FRAME_SWITCH_FACTION if slot j's faction was left. */
static int mpp_switch_out(unsigned j, unsigned k, unsigned *sw_faction) {
    *sw_faction = 0;
    const char *why = !mpp_switch_on                                                          ? "off"
                      : j < 2 || j > PILOT_SLOTS || j == k                                    ? "scope"
                      : !pslots[j].player                                                     ? "scope_player"
                      : pres_open                                                             ? "presentation"
                      : !pslot_frame_thread()                                                 ? "thread"
                      : k >= 2 && (k > PILOT_SLOTS || !pslots[k].player || !pslots[k].length) ? "owner_player"
                                                                                              : NULL;
    if (why) {
        InterlockedIncrement64(&mpp_switch_refused);
        mpp_switch_row(k, j, why);
        return 0;
    }
    /* Refused, or left with a mismatch (counted there): back in j as it was. */
    if (!pslot_switch_leave(j)) {
        if (!pstk_scope_slot && !pslot_switch_enter(j)) {
            InterlockedIncrement64(&mpp_switch_back_fails);
        }
        InterlockedIncrement64(&mpp_switch_refused);
        mpp_switch_row(k, j, "leave");
        return 0;
    }
    if (mpp_faction_open == j) {
        mpp_faction_leave(j);
        *sw_faction = MPP_FRAME_SWITCH_FACTION;
    }
    InterlockedIncrement64(&mpp_switched);
    mpp_switch_row(k, j, "switched");
    return 1;
}
/* The frame ends: the scope (and outer faction, if any) it left is entered again. */
static void mpp_switch_back(unsigned code) {
    const unsigned j = (code >> MPP_FRAME_OUTER_SHIFT) & 0xfu;
    if (j && !pstk_scope_slot && pslot_switch_enter(j)) {
        if (code & MPP_FRAME_SWITCH_FACTION) {
            mpp_faction_enter(j);
        }
        return;
    }
    InterlockedIncrement64(&mpp_switch_back_fails);
}

/* ---- The frame rule ---- */

/* Whose frame this is, by the rules in turn: claimed, a notice, a place event, player 1's place event, a
 * tree script, player 1's offers, a shown script. Enters the owner's scope as needed; the code says what. */
static unsigned mpp_frame_enter_owner(void *cue) {
    if (!mpp_armed) {
        return 0;
    }
    const unsigned scope = pstk_scope_slot;
    if (mpp_once_count) {
        mpp_once_check(cue); /* a first player's static cue that waits again is nobody's again */
    }
    if (mpp_story_slot) {
        mpp_story_frame(cue, scope);
    }
    unsigned k = mpp_count || mpp_first_count ? mpp_slot_of(cue) : 0u, notice = 0, tree = 0;
    /* Claimed, or a named script: it runs in its owner's scope wherever it is heard. */
    const int owned = k != 0;
    /* A notice about a player's ship. */
    if (!k && (mpp_notices_on || mpp_groups_on) && (k = mpp_notice_slot(cue)) != 0) {
        notice = MPP_FRAME_NOTICE;
        mpp_notice_row(cue, k);
    }
    /* Slot k's forwarded place event. */
    if (!k && mpp_place_slot && cue == mpp_place_cue && scope == mpp_place_slot) {
        k = scope;
        tree = MPP_FRAME_TREE;
        InterlockedIncrement64(&mpp_place_frames);
    }
    /* Player 1's own place event. */
    if (!k && pvehk_place1_open && !scope && !mpp_tree_slot && mpp_is_cue(cue) && !mpp_place_denied(cue)) {
        k = 1;
        tree = MPP_FRAME_TREE;
        InterlockedIncrement64(&mpp_place1_frames);
    }
    /* An event about a player's own company, in a player's scope or behind player 1's own word, in a mod's
     * script. Inside a place tree the tree's own rule stands: what it makes fire is watched and claimed for
     * its slot. */
    if (!k && !tree && !mpp_tree_slot && mpp_mod_count && (k = mpp_mod_slot(cue)) != 0) {
        notice = MPP_FRAME_NOTICE;
        if (mpp_mod_rows < MPP_MOD_ROWS) {
            mpp_mod_rows++;
            mpp_notice_row(cue, k);
        }
    }
    /* A slot's own tree script (slot 1's too): what it makes fire is that player's, as with a place event. */
    unsigned first_tree = 0;
    if (k >= 1 && !tree && !scope && !mpp_tree_slot && mpp_first_trees) {
        int is_tree = 0;
        if (mpp_script_first(cue, &is_tree) == (int)k && is_tree) {
            tree = MPP_FRAME_TREE;
            first_tree = 1;
            InterlockedIncrement64(&mpp_first_tree_frames);
        }
    }
    if (tree && !mpp_tree_roots++) {
        mpp_tree_slot = k;
        mpp_tree_first = first_tree;
    }
    /* The place tree's bits ride every answer: the leave closes what the enter opened. */
    unsigned extra = tree;
    /* Watched: a nobody's frame inside the tree, player 1's root (a forwarded root: mpp_place_fired), and
     * in a slot's approach tree the step that passes a held story on; without a tree a story's step inside
     * a slot's own scope. */
    if ((!k || (tree && !mpp_place_slot) || (mpp_tree_slot && mpp_tree_first && mpp_story_pass(cue))) &&
        mpp_tree_enter_watch(cue, scope)) {
        extra |= MPP_FRAME_WATCH;
    }
    /* Player 1's offers. */
    unsigned gen1 = 0;
    if (!k && mpp_gen1_frame(scope)) {
        k = 1;
        gen1 = MPP_FRAME_GEN1;
        ++mpp_gen1_depth;
        InterlockedIncrement64(&mpp_gen1_frames);
    }
    /* Nobody's: a frame of a script shown to a slot presents for it. */
    if (!k) {
        unsigned shown = scope ? 0 : mdp_signal_take(cue);
        if (!shown && !scope && mpp_shown_count) {
            shown = mpp_shown_of(cue);
        }
        if (!shown && !scope) {
            shown = mpp_camera_shown(cue);
        }
        if (shown && (!mpp_shown_depth || mpp_shown_slot == shown)) {
            if (!mpp_shown_depth++) {
                mpp_shown_slot = shown;
            }
            spl_owner_enter(shown);
            InterlockedIncrement64(&mpp_shown_frames);
            return extra | MPP_FRAME_SHOWN;
        }
        return extra;
    }
    /* Slot 1's: the canonical player as it is; what the frame shows and says is slot 1's. */
    if (k == 1) {
        unsigned sw = 0;
        if (scope) {
            unsigned sw_faction = 0;
            if (!owned || tree || !mpp_switch_out(scope, 1, &sw_faction)) {
                return extra;
            }
            sw = MPP_FRAME_SWITCH | (scope << MPP_FRAME_OUTER_SHIFT) |
                 (mpp_a1_enter(1) ? MPP_FRAME_SWITCH_A1 : 0u) | sw_faction;
        }
        ++mpp_depth1;
        spl_owner_enter(1);
        if (notice) {
            mpp_notice_enter(1);
        }
        return MPP_FRAME_OWNED1 | notice | gen1 | extra | sw;
    }
    InterlockedIncrement64(&mpp_frames);
    /* The lines an owned frame starts are its owner's: client k hears them, the others do not. */
    if (scope == k) {
        InterlockedIncrement64(&mpp_inside);
        ++mpp_depth;
        spl_owner_enter(k);
        if (notice) {
            mpp_notice_enter(k);
        }
        return MPP_FRAME_OWNED | notice | extra | (mpp_faction_enter(k) ? MPP_FRAME_FACTION : 0u);
    }
    if (scope) {
        unsigned sw_faction = 0;
        if (!owned || notice || tree || !mpp_switch_out(scope, k, &sw_faction)) {
            InterlockedIncrement64(&mpp_conflicts);
            return extra;
        }
        /* Slot k's refused (counted): back in the scope it was heard in. */
        if (!pslot_switch_enter(k)) {
            InterlockedIncrement64(&mpp_refused);
            mpp_switch_row(k, scope, "owner_enter");
            mpp_switch_back((scope << MPP_FRAME_OUTER_SHIFT) | sw_faction);
            return extra;
        }
        InterlockedIncrement64(&mpp_entered);
        ++mpp_depth;
        spl_owner_enter(k);
        return k | MPP_FRAME_OWNED | MPP_FRAME_SWITCH | (scope << MPP_FRAME_OUTER_SHIFT) | extra |
               (mpp_faction_enter(k) ? MPP_FRAME_FACTION : 0u) | sw_faction;
    }
    /* No player of slot k yet, not seated (no store to enter), or inside X4's PlayerController update
     * reentry guard (synchronous ObjectSignalledEvent from player_controller.environment). */
    if (!pslots[k].player || !pslots[k].length || !vpl_reentry_clear(pnat_base)) {
        InterlockedIncrement64(&mpp_refused);
        return extra;
    }
    const unsigned lent = mpp_pres_lend() ? MPP_FRAME_PRES : 0u;
    if (!pslot_scope_begin(k, &pslots[k], "mission")) {
        if (lent) {
            mpp_pres_back();
        }
        InterlockedIncrement64(&mpp_refused);
        return extra;
    }
    InterlockedIncrement64(&mpp_entered);
    ++mpp_depth;
    spl_owner_enter(k);
    if (notice) {
        mpp_notice_enter(k);
    }
    return k | MPP_FRAME_OWNED | notice | extra | lent | (mpp_faction_enter(k) ? MPP_FRAME_FACTION : 0u);
}
/* The frame ends: closes what mpp_frame_enter_owner opened, by its code. */
static void mpp_frame_leave_owner(unsigned code) {
    if (code & MPP_FRAME_WATCH) {
        mpp_tree_leave_watch(); /* a watched static cue that fired: the tree's slot's */
    }
    if ((code & MPP_FRAME_TREE) && mpp_tree_roots && !--mpp_tree_roots) {
        mpp_tree_slot = 0;
        mpp_tree_first = 0;
    }
    if (code & MPP_FRAME_SHOWN) {
        spl_owner_leave();
        if (mpp_shown_depth && !--mpp_shown_depth) {
            mpp_shown_slot = 0;
        }
    }
    if (code & MPP_FRAME_NOTICE) {
        mpp_notice_leave();
    }
    if (code & MPP_FRAME_GEN1) {
        if (mpp_gen1_depth) {
            --mpp_gen1_depth;
        }
    }
    if (code & MPP_FRAME_OWNED1) {
        spl_owner_leave();
        if (mpp_depth1) {
            --mpp_depth1;
        }
        if (code & MPP_FRAME_SWITCH) {
            if (code & MPP_FRAME_SWITCH_A1) {
                mpp_a1_leave();
            }
            mpp_switch_back(code);
        }
        return;
    }
    if (code & MPP_FRAME_OWNED) {
        spl_owner_leave();
    }
    if ((code & MPP_FRAME_OWNED) && mpp_depth) {
        --mpp_depth;
    }
    if (code & MPP_FRAME_FACTION) {
        mpp_faction_leave(mpp_faction_open);
    }
    if ((code & 0xffu) &&
        !((code & MPP_FRAME_SWITCH) ? pslot_switch_leave(code & 0xffu) : pslot_leave(code & 0xffu))) {
        InterlockedIncrement64(&mpp_leave_failed);
    }
    if (code & MPP_FRAME_SWITCH) {
        mpp_switch_back(code);
    }
    if (code & MPP_FRAME_PRES) {
        mpp_pres_back();
    }
}
