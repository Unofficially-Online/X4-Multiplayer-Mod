/* Whose scan and unlock routine X4 runs now: who opened a leak (x4/mission_owners/leaks.h). */

static unsigned pvehk_scanner; /* 1: X4's own player, 2..N by the seat, 0: none, or nobody's object */
#ifndef X4MP_RUST_PILOT_DEATH /* Rust: scan_log.rs, label */
static unsigned pvehk_scan_who(const unsigned char *player) {
    if (!player) {
        return 0;
    }
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (pslots[k].seated && pslots[k].player == player) {
            return k;
        }
    }
    return player == pslot_p1;
}
#endif
