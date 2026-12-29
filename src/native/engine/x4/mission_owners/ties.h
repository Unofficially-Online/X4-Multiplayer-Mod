/* Mission owners, part: a waiting step hears its own player, behind a load and a late join (the Rust twin:
 * ties_apply.rs). */

/* X4 ties a cue to the objects its event conditions name once, when it begins to wait: 'the player did it'
 * and object="player.entity" to the universe's player of that moment, object="player.ship" to that player's
 * ship. A load ties every waiting cue of the save anew (0x1120541) while player 1 is the universe's player.
 * So a step of player 2..N hung on player 1 from then on: what its player did went to nobody (an event
 * forwarded to player 1's listeners passes a cue somebody owns, pilot_death's shared listeners), and what
 * player 1 did counted for it. Behind a late join that is so on the guest's PC alone, and the PCs' scripts
 * part. So every client ties them anew at one step (gate.mpp_ties, the probe: behind a load once the
 * players sit and their names are given, and at T + 1 of a join), with X4's own function for it, each in
 * its player's frame. X4 takes the cue off everything first, so nothing is heard twice. The order is the
 * same on every PC: X4's scripts by name, their cues by name, a cue, the instances it made, the cues under
 * an instance. A cue whose player is not here stays as it is. */
/* X4's sorted maps: a node's {above, before, behind}, a map's head {last, top, -, -, first}; the scripts by
 * name hang on the MD scheduler, a script's cues by name on the script; what a node holds. */
#define MPP_MAP_BEFORE 0x8u
#define MPP_MAP_BEHIND 0x10u
#define MPP_MAP_FIRST 0x20u
#define MPP_MAP_HOLDS 0x40u
#define MPP_SCRIPT_CUES 0x60u
/* Its last byte: the cue has an event of its own (X4's tie does nothing without). */
#define MPP_CUE_HEARS 0xfcu
#define MPP_CUE_WAITS 1u /* MPP_CUE_STATE */
#define MPP_TIE_LEVELS 64u /* of a map, and of instances under instances: a bound of ours */
/* Cues of one pass: a bound of ours against a ring, far above any game (a new one has 700,000, 27 Dec). */
#define MPP_TIE_CUES 100000000u
typedef void (*mpp_tie_fn)(void *cue);
/* Cues tied anew, passes, cues whose player was not here or whose frame was refused; a bound was met (must
 * stay 0). */
static volatile LONG64 mpp_ties, mpp_tie_passes, mpp_tie_left, mpp_tie_over;

static uintptr_t mpp_tie_word(uintptr_t at) {
    uintptr_t value = 0;
    return sample_read((const void *)at, &value, 8) ? value : 0;
}
/* The node of a sorted map behind this one; the map's head behind the last; 0 unreadable. */
static uintptr_t mpp_map_next(uintptr_t node) {
    uintptr_t at = mpp_tie_word(node + MPP_MAP_BEHIND);
    for (unsigned i = 0; at && i < MPP_TIE_LEVELS; i++) {
        const uintptr_t before = mpp_tie_word(at + MPP_MAP_BEFORE);
        if (!before) {
            return at;
        }
        at = before;
    }
    if (at) {
        return 0;
    }
    for (unsigned i = 0; i < MPP_TIE_LEVELS; i++) {
        const uintptr_t above = mpp_tie_word(node);
        if (!above || mpp_tie_word(above + MPP_MAP_BEFORE) == node) {
            return above;
        }
        node = above;
    }
    return 0;
}
/* One cue: tied anew in its player's frame when it waits for an event and is player 2..N's. */
static void mpp_tie_cue(unsigned char *cue) {
    uint32_t state = 0, flags = 0;
    if (!sample_read(cue + MPP_CUE_STATE, &state, 4) || state != MPP_CUE_WAITS ||
        !sample_read(cue + MPP_CUE_HEARS, &flags, 4) || !(flags >> 24)) {
        return;
    }
    mpp_once_check(cue);
    const unsigned k = mpp_slot_of(cue);
    if (k < 2 || k > PILOT_SLOTS) {
        return;
    }
    if (!pslots[k].player || !pslots[k].length) {
        InterlockedIncrement64(&mpp_tie_left);
        return;
    }
    const unsigned code = mpp_frame_enter(cue);
    if (pstk_scope_slot == k) {
        ((mpp_tie_fn)(X4P(X4_RVA_CUE_LISTEN_ANEW)))(cue);
        InterlockedIncrement64(&mpp_ties);
    } else {
        InterlockedIncrement64(&mpp_tie_left);
    }
    mpp_frame_leave(code);
}
/* The cue, the instances it made and, for an instance (a static cue's stand in the script's map), the cues
 * under it. */
static void mpp_tie_tree(uintptr_t cue, int instance, unsigned level, unsigned *cues) {
    static const unsigned lists[2] = {X4_OFF_CUE_CREATED_INSTANCES, X4_OFF_CUE_SUB_CUES};
    if (level > MPP_TIE_LEVELS || *cues >= MPP_TIE_CUES) {
        InterlockedIncrement64(&mpp_tie_over);
        return;
    }
    ++*cues;
    mpp_tie_cue((unsigned char *)cue);
    for (unsigned i = 0; i < (instance ? 2u : 1u); i++) {
        const uintptr_t end = mpp_tie_word(cue + lists[i] + 8u);
        for (uintptr_t at = mpp_tie_word(cue + lists[i]); at && at < end; at += 8u) {
            const uintptr_t next = mpp_tie_word(at);
            if (next) {
                mpp_tie_tree(next, 1, level + 1, cues);
            }
        }
    }
}
/* Every waiting step of players 2..N, tied anew. The number of cues tied; -1: not armed or inside a scope
 * (nothing is touched); -2: a bound was met, steps were left out. */
static int mpp_ties_walk(void) {
    if (!mpp_armed || pstk_scope_slot || !pslot_frame_thread()) {
        return -1;
    }
    const uintptr_t scripts = mpp_tie_word((uintptr_t)(X4P(X4_RVA_MD_SCHEDULER_INSTANCE)));
    const LONG64 before = mpp_ties, over = mpp_tie_over;
    unsigned cues = 0;
    if (!scripts) {
        return -1;
    }
    for (uintptr_t at = mpp_tie_word(scripts + MPP_MAP_FIRST); at && at != scripts && cues < MPP_TIE_CUES;
         at = mpp_map_next(at)) {
        const uintptr_t script = mpp_tie_word(at + MPP_MAP_HOLDS);
        const uintptr_t head = script + MPP_SCRIPT_CUES;
        for (uintptr_t cue = script ? mpp_tie_word(head + MPP_MAP_FIRST) : 0;
             cue && cue != head && cues < MPP_TIE_CUES; cue = mpp_map_next(cue)) {
            const uintptr_t made = mpp_tie_word(cue + MPP_MAP_HOLDS);
            if (made) {
                mpp_tie_tree(made, 0, 0, &cues);
            }
        }
    }
    if (cues >= MPP_TIE_CUES) {
        InterlockedIncrement64(&mpp_tie_over);
    }
    InterlockedIncrement64(&mpp_tie_passes);
    return mpp_tie_over != over ? -2 : (int)(mpp_ties - before);
}
/* The same, on a build whose tie is X4's own as we know it; -1 else. */
static int mpp_ties_run(void) {
    return hash_ok(X4P(X4_RVA_CUE_LISTEN_ANEW), 196,
                   "f3537956f31adad7c2fec5e922aa83bc50bd38136d901d8b3f03d6c27fed0a0f")
                   ? mpp_ties_walk()
                   : -1;
}
/* ` ties=<passes>/<cues tied anew>/<their player not here>/<a bound met>`: the same on every PC but the
 * passes of joins a client was not there for. */
static void mpp_status_ties(status_row *row) {
    status_key(row, "ties");
    status_append_i64(row, mpp_tie_passes);
    status_append_text(row, "/");
    status_append_i64(row, mpp_ties);
    status_append_text(row, "/");
    status_append_i64(row, mpp_tie_left);
    status_append_text(row, "/");
    status_append_i64(row, mpp_tie_over);
}
