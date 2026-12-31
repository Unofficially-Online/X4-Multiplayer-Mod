/* Pilot foot body, part: a player on foot whom one PC moves for all (perf/sector_owner/afoot.rs, the rule 'near').
 * The other PCs put their copy where that PC told, and every PC does so when the sector is everybody's again.
 * The Rust half of this module, which is not built, lacks this file; that of pilot_foot_slots lacks pfslot_stays and
 * pfslot_bank_anew, that of pilot_foot pfoot_bank_moved, that of slots/pilot_teleport x4sown_player_is_sent. They need them
 * before they are chosen. */

static unsigned char *pfslot_fpc_of(unsigned char *player); /* players/on_foot/pilot_foot_slots/lookup.h */
static int pfslot_can_walk(unsigned char *fpc); /* players/on_foot/pilot_foot_slots/update.h */
static int pfslot_runs(unsigned k); /* players/on_foot/pilot_foot_slots/bank.h */
static void pfslot_bank_anew(unsigned k, int runs); /* the same */
#define PFTOLD_RUNS 0x200u /* in how a player stands: they run */
/* players/slots/pilot_join_modules/walk.h: a controller as every PC has it, and how its player stands */
static void pjoin_walk_anew(unsigned char *player, unsigned char *c, const float *pose, uint64_t stance, double now);
static uint64_t pjoin_walk_stance(const unsigned char *c);

/* Player k is on foot: the same on every PC. */
static int32_t pftold_walking(uint32_t k) {
    return k == 1 ? pfoot_armed && pfoot_state == PFOOT_WALKING : pfslot_walking_fpc(k) != NULL;
}
/* The walking controller of player k at `player`; NULL: none. */
static unsigned char *pftold_controller(uint32_t k, unsigned char *player) {
    return k == 1 ? pfslot_fpc_of(player) : pfslot_walking_fpc(k);
}
static uint64_t pftold_stance(uint32_t k, uintptr_t player) {
    const unsigned char *const c = pftold_controller(k, (unsigned char *)player);
    return c ? pjoin_walk_stance(c) | (pfslot_runs(k) ? PFTOLD_RUNS : 0u) : 0;
}
/* X4 has something to stand on for whom this controller moves (0xd828f0 reads it without asking). */
static int32_t pftold_has_ground(uintptr_t controller) {
    return pfslot_can_walk((unsigned char *)controller);
}
/* The walking player k, in their scope, into `room` by X4's own way, and there to `pose`, standing still. 0: X4 did
 * not take them into the room, or they have no walking controller; then they are where they were. */
static int32_t pftold_put(uint32_t k, uintptr_t player, uintptr_t room, const float *pose, uint64_t stance) {
    unsigned char *const p = (unsigned char *)player, *const to = (unsigned char *)room;
    unsigned char *const c = pftold_controller(k, p), *at = NULL, life = 1, in = 0;
    double now = 0;
    if (!c || !to || !pnat_fn.time || !pnat_fn.time(&now) || !x4_component_read_parent_at(p, &at, 8)) {
        return 0;
    }
    if (at != to) {
        if (k != 1) {
            pfbody_room_hushed = 1; /* that the player came into this room is told by the PC that moved them */
            (void)pfbody_walk_to(k, to);
            pfbody_room_hushed = 0;
        } else if (read_local(to + PFBODY_LIFECYCLE, &life, 1) && !life &&
                   read_local(to + PFBODY_PLACED, &in, 1) && in) {
            ((pfbody_room_fn)(X4P(PFBODY_ROOM_HANDLER)))(p, p, now, to, NULL, 0, 0);
        }
        if (!x4_component_read_parent_at(p, &at, 8) || at != to) {
            return 0;
        }
    }
    pjoin_walk_anew(p, c, pose, stance, now);
    pfslot_bank_anew(k, (stance & PFTOLD_RUNS) != 0);
    return 1;
}
/* The doors are open while the Player's room handler is wrapped. */
static void pftold_install(int on) {
#ifdef X4_RUST_BRIDGE
    static const pfbody_told_doors doors = {pftold_walking, pftold_stance, pftold_put, pftold_has_ground};
    x4sown_afoot_by(on ? &doors : NULL);
#else
    (void)on;
    (void)pftold_walking;
    (void)pftold_stance;
    (void)pftold_put;
    (void)pftold_has_ground;
#endif
}
