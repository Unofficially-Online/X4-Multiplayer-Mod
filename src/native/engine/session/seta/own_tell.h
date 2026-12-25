/* SETA, part: sector loading on (Rust: own_tell.rs). Each PC's world holds the enemies and shots of its own
 * sectors, so X4's conditions answer differently on two PCs for one player. The player's own PC judges alone,
 * once a frame, and tells the reason in its stock record (the SETA key's event with a value); every PC notes it
 * at the replay of the same step.
 * The votes too: a player has one activity, and X4's autopilot takes it from SETA for the travel drive at the step
 * this PC's world says, another one on the next PC. So only the voter's own PC reads its activity and tells its vote;
 * every PC counts the votes from the records alone (seta_book). */

static int seta_loading_test = -1; /* tests: 1 on, 0 off, -1 as the session has it */
static volatile LONG
        seta_told_ends; /* bit k-1: slot k's SETA activity ends at the next replay, on every PC */
static int seta_own_reason,
        seta_own_wanted; /* X4's answer in this PC's own player's last frame; for the record */
static uint64_t seta_own_asked; /* the tick whose record carried a reason, 0 none open */
static uint64_t seta_own_asks, seta_own_told, seta_own_stale, seta_own_kept, seta_own_ended;

static unsigned seta_book; /* bit k-1: slot k's vote is on; from the records, the same on every PC */
static unsigned
        seta_book_off; /* bit k-1: another PC's player told its vote off, an activity left here ends */
static int seta_own_held; /* this PC's own vote was ended: its activity must be off before it counts again */
static int seta_own_vote; /* what the next record says of this PC's own vote, 0 nothing */
static uint64_t seta_own_vote_asked, seta_own_votes;

static unsigned seta_own_slot(void) {
    return pstk_capturing ? pstk_capture_slot : 0u;
}
static int seta_loading(void) {
    return seta_loading_test >= 0 ? seta_loading_test : x4perf_satt_mode() == 2u;
}
/* A reason X4 reads from the world around the player. The two others are the player's own state, the same on
 * every PC, and X4 asks them first. */
static int seta_of_world(int reason) {
    return reason > 0 && reason != SETA_REASON_NONE && reason != SETA_REASON_SEAT;
}
/* A running SETA of a rule under which slot k, who has not voted, still ends it when in danger. */
static int seta_non_voter_heard(unsigned k) {
    return (seta_engaged || seta_speed != 1.0) &&
           (seta_rule == SETA_RULE_MAJORITY || seta_rule == SETA_RULE_HOST) && !(seta_skip >> (k - 1) & 1u);
}
static int seta_danger(int reason) {
    return reason == 7 || reason == 10;
}
static int seta_ends(unsigned k, int voter, int reason) {
    return voter ? reason > 0 : seta_non_voter_heard(k) && seta_danger(reason);
}
/* The frame of slot k's player: this PC judges its own player's; about any other player X4 is not asked. */
static void seta_own_judge(unsigned k, void *player, int voter) {
    if (k != seta_own_slot()) {
        return;
    }
    InterlockedIncrement64(&seta_checks);
    const int reason = seta_conditions(player);
    seta_own_reason = reason;
    if (!seta_ends(k, voter, reason)) {
        seta_own_wanted = 0;
        seta_own_asked = 0;
        return;
    }
    seta_own_wanted = !seta_own_asked || stats.issued - seta_own_asked >= SETA_ASK_AGAIN ? reason : 0;
}
/* This PC's own player's vote against the book: what differs goes into the next record, again after a while. */
static void seta_own_vote_look(void) {
    const unsigned k = seta_own_slot();
    seta_own_vote = 0;
    if (!k || k > PILOT_SLOTS) {
        return;
    }
    const int on = seta_votes(seta_player(k));
    if (!on) {
        seta_own_held = 0;
    }
    const int vote = on && !seta_own_held;
    if (vote == (int)(seta_book >> (k - 1) & 1u)) {
        seta_own_vote_asked = 0;
    } else if (!seta_own_vote_asked || stats.issued - seta_own_vote_asked >= SETA_ASK_AGAIN) {
        seta_own_vote = vote ? SETA_TELL_ON : SETA_TELL_OFF;
    }
}
/* What this PC's record of this tick carries, once: the vote, else X4's reason; 0 none. */
static unsigned seta_take(void) {
    const int vote = seta_own_vote, reason = seta_own_wanted;
    seta_own_vote = 0;
    if (seta_armed && vote) {
        seta_own_vote_asked = stats.issued;
        ++seta_own_votes;
        return (unsigned)vote;
    }
    seta_own_wanted = 0;
    if (!seta_armed || reason < 1 || reason >= SETA_TELL_ON) {
        return 0;
    }
    seta_own_asked = stats.issued;
    ++seta_own_asks;
    return (unsigned)reason;
}
/* Every PC, at the replay of slot k's record: its own PC says that its vote is on or off, or that X4 ends its SETA.
 * That is noted for the next boundary by the book; the vote ends behind the records (seta_end_votes). */
static void seta_told(unsigned k, int reason) {
    if (!seta_armed || !k || k > PILOT_SLOTS || !seta_loading()) {
        return;
    }
    const unsigned bit = 1u << (k - 1);
    if (reason == SETA_TELL_ON) {
        seta_book |= bit;
        return;
    }
    if (reason == SETA_TELL_OFF) {
        seta_book &= ~bit;
        seta_book_off |= k != seta_own_slot() ? bit : 0u;
        return;
    }
    const int voter = (seta_book & bit) != 0;
    if (!seta_ends(k, voter, reason)) {
        ++seta_own_stale; /* the vote ended while the reason was on its way */
        return;
    }
    ++seta_own_told;
    seta_note(k, reason);
    if (voter) {
        InterlockedOr(&seta_told_ends, (LONG)bit);
    }
}
/* Every PC, once a step, behind the step's records (pilot_stock's replay, no scope open): the votes that a cancel at
 * the boundary or a player's own PC ended, and MD's word that the ramp is done. X4 runs a far player's Move on that
 * player's own PC only, so nothing every PC needs may wait for it. A vote still on its way stays. */
static void seta_end_votes(void) {
    if (!seta_armed || !seta_loading()) {
        return;
    }
    const unsigned ends = (unsigned)InterlockedExchange(&seta_told_ends, 0) & seta_book, off = seta_book_off,
                   n = seta_slot_total();
    seta_book &= ~ends;
    seta_book_off = 0;
    for (unsigned k = 1; k <= n; k++) {
        unsigned char *player = (unsigned char *)seta_player(k);
        seta_own_ended += ends >> (k - 1) & 1u;
        if (!((ends | off) >> (k - 1) & 1u) || !seta_votes(player)) {
            continue;
        }
        if (k == seta_own_slot()) {
            seta_own_held = 1;
        }
        const int scoped = k > 1 && pslot_enter(k);
        seta_stop_activity(k, player);
        if (scoped && !pslot_leave(k)) {
            pslot_async("seta_leave");
        }
    }
    seta_own_vote_look();
    seta_charge();
}
/* This player's own SETA key or start while X4 refuses it for something in this PC's world: not sent. A SETA
 * that is on is turned off by the key as ever, and what every PC refuses alike goes its usual way. */
static int seta_start_kept(void) {
    if (!seta_armed || seta_rule == SETA_RULE_OFF || !seta_loading() || !seta_of_world(seta_own_reason)) {
        return 0;
    }
    const unsigned char *player = seta_player(pstk_capturing ? pstk_capture_slot : 0u);
    if (!player || seta_votes(player)) {
        return 0;
    }
    ++seta_own_kept;
    InterlockedIncrement64(&seta_refused);
    return 1;
}
