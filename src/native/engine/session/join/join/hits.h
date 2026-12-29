/* Join part: the shots' names and the hits told by them, forgotten by every client at T.
 * Included by session/join/join.h only. */

/* No save holds a shot's name (determinism/physics/hit_native): a joiner named the shots in flight anew at T+1 and the
 * session did not, so a hit on a player's ship told by a name found no shot on one side and counted on the other. So
 * every playing client forgets the names after step T, before the save, and the joiner starts with none (hitn_forget
 * before its first step): at T+1 all name the shots in flight alike. The hits still waiting and the names used up go
 * too: their names mean nothing any more. The package carries both (players/slots/pilot_join_modules.h hrI and hc, made
 * in step T before this), so the joiner leaves them out (join_hits_forgotten). The price of a join: a hit told but not
 * dealt by T, by a player's shot at another player's ship, is lost on all.
 * Crash note JOIN_HITS: table entries forgotten, hits waiting, ends= the shots whose end still waits in X4's
 * own list and is in no save (hitn_settle brings ours to the shots: what is left is a hit of X4's own). */
/* The posts of KillEvents in X4's list of queued posts. */
static unsigned join_hits_ends(void) {
    unsigned char *const list = X4P(JOIN_DEFR_LIST), *head = NULL, *node = NULL;
    uint64_t count = 0;
    unsigned ends = 0;
    if (!join_read(list, &head, 8) || !head || !join_read(list + 8, &count, 8) ||
        !join_read(head, &node, 8)) {
        return 0;
    }
    for (uint64_t i = 0; i < count && i < 100000u && node && node != head; i++) {
        unsigned char *event = NULL;
        uintptr_t is = 0;
        uint32_t kind = 0;
        if (!join_read(node + 0x10, &kind, 4) || !join_read(node + 0x20, &event, 8)) {
            break;
        }
        if (kind == 3u && event && join_read(event, &is, 8) && is >= (uintptr_t)image &&
            X4R(is) < JOIN_FLIGHT_IMAGE) {
            ends += join_evqt_type((uint32_t)(X4R(is))) == 0xebu;
        }
        if (!join_read(node, &node, 8)) {
            break;
        }
    }
    return ends;
}
static int join_hits_forgotten(void) {
    return join_shape_hold_on && hitn_armed;
}
static void join_hits_forget(uint64_t tick) {
    if (!join_hits_forgotten()) {
        return;
    }
    unsigned waiting = 0;
    for (unsigned i = 0; i < HIT_RING; i++) {
        waiting += hit_stage_count[i];
        hit_stage_count[i] = 0;
    }
    hit_consumed_count = 0;
    const unsigned entries = hitn_forget();
    char row[140];
    const int n = snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE JOIN_HITS tick=%llu entries=%u waiting=%u ends=%u\r\n",
                           (unsigned long long)tick, entries, waiting, join_hits_ends());
    if (n > 0) {
        crash_note_write(row, n < (int)sizeof(row) ? n : (int)sizeof(row) - 1);
    }
}
