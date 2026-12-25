/* Join part: the shots' names and the hits told by them, forgotten by every client at T.
 * Included by session/join/join.h only. */

/* No save holds a shot's name (determinism/physics/hit_native): a joiner named the shots in flight anew at T+1 and the
 * session did not, so a hit on a player's ship told by a name found no shot on one side and counted on the other. So
 * every playing client forgets the names after step T, before the save, and the joiner starts with none (hitn_forget
 * before its first step): at T+1 all name the shots in flight alike. The hits still waiting and the names used up go
 * too: their names mean nothing any more. The package carries both (players/slots/pilot_join_modules.h hrI and hc, made
 * in step T before this), so the joiner leaves them out (join_hits_forgotten). The price of a join: a hit told but not
 * dealt by T, by a player's shot at another player's ship, is lost on all.
 * Crash note JOIN_HITS: table entries forgotten, hits waiting. */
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
    char row[120];
    const int n = snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE JOIN_HITS tick=%llu entries=%u waiting=%u\r\n",
                           (unsigned long long)tick, entries, waiting);
    if (n > 0) {
        crash_note_write(row, n < (int)sizeof(row) ? n : (int)sizeof(row) - 1);
    }
}
