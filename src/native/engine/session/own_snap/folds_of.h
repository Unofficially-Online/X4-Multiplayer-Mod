#ifndef OWN_SNAP_FOLDS_OF_H
#define OWN_SNAP_FOLDS_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- Whether a turret is out or folded in, for all who see it ----
 * A turret has a flag, out or folded in, and an animation that shows it. X4 changes both at once: the function that sets the
 * flag sends the turret an event, and its animation goes from state to state with that (READING, 0x80c8c0 and 0x80ca10). The
 * owner of a sector tells the flag with the gun (drives_of.h), and the other PCs only wrote it down: no event, so the
 * animation stayed as it was. And where an animation has a part of a body, there that part is: X4 asks it when it
 * works a body's shape out.
 * MEASURED (gate42-peek, kit 0542, both games' memory read while they played): the 20 turrets of player 1's battleship folded
 * in in 1,163, on the PC of its sector's owner. On the other one the flag was the same behind the opening, 1,801, and the
 * animations stood at "out" to the end, 3,406: 32 of the ship's 262 parts elsewhere. Of all turrets with an animation only
 * these 20 did not show what their flag says. gate33, 35, 37 and 40 (kits 0533 to 0540) have the same two numbers for this ship's parts.
 * What touches the ship there touches it on one PC alone, and how hard it is to turn is another number (inert.rs).
 * So where every PC lets the guns of a sector rest (perf/sector_owner/poses.rs: a hand-over, an opening, a crossing) each
 * turret's animation is put to the end of the state its flag names, on every PC. One that shows it already is let be, whatever
 * it played before that; one still on its way there is there at once, for only a PC that has the gun near knows how far it is.
 * X4 itself begins the animation of a turret it makes with the state its flag names (0x80cf40).
 * An animation that others wait for is let be and counted, for they would be told, on this PC alone.
 * A FOLDING IN THAT STILL WAITS IS CALLED OFF WHERE THE FLAG SAYS "OUT". X4 sends the event that folds a turret in for the
 * moment it will have turned home, up to 16 s later, and takes it back when the turret is to be out again (0x80c8c0, READING).
 * On the other PCs nothing took it back: they have the flag by the turn, and their own event still waited. MEASURED (the
 * saves of all PCs of join70-three, kit 0570, and s2-0552h-16-meet-resync): a station ceased fire in 1,524 while its sector
 * had an owner, and his guns were out again within 2 s. The others got the flag in 1,674 and opened behind 1,756. Nine guns
 * shot from 3,645 on at the owner alone, and just those had folded in on the other PCs in 1,791 to 1,836: X4 asks the
 * animation before a turret may aim, not the flag (0x5bf730), and begins none when the flag says "out" already (0x4ef380).
 * Of the 40 there that were out on all PCs none shot otherwise. On the owner's PC X4 has called the event off itself.
 * Not covered: the bays and doors of a ship, whose states are in no flag.
 * Included by drives_of.h. */

/* X4's names of the two states, "turret_active" and "turret_inactive". */
#define OWN_SNAP_FOLD_OUT 0xc54d24dcd2b7658cull
#define OWN_SNAP_FOLD_IN 0x7ce2e88a3457435dull
/* The states begin so many seconds ago: longer than any of them lasts. */
#define OWN_SNAP_FOLD_AGO 60.0
#define OWN_SNAP_FOLD_NEVER 1e300
/* A stage of an animation has its length here. */
#define OWN_SNAP_FOLD_STAGE_LENGTH 0xa0u
/* With the bits of own_snap_gun_settles: an animation was put to its end, or it had to be let be; a folding in was called off. */
enum { OWN_SNAP_GUN_FOLD = 8, OWN_SNAP_GUN_FOLD_LEFT = 16, OWN_SNAP_GUN_CALLED_OFF = 64 };
/* The event that folds a turret in, U::DeactivateEvent. */
#define OWN_SNAP_FOLDS_IN 0x2ac1588u
static void own_snap_due_put(unsigned char *object, uint32_t vtable, double due); /* drives_of.h */

/* This thread's game time. */
static double own_snap_fold_now_x4(void) {
    unsigned char *const tls = own_snap_tls();
    double now = 0.0;
    if (tls) {
        memcpy(&now, tls + OWN_SNAP_TLS_TIME, 8);
    }
    return now;
}
static double (*own_snap_fold_now)(void) = own_snap_fold_now_x4; /* tests replace it */

typedef struct {
    unsigned char *gun;
    uint64_t state; /* the one its flag names */
    double now;
    uint32_t did;
} own_snap_folding;

/* When the last stage of the animation `seq` ends that began at `start`; one that cannot be read ends never. */
static double own_snap_fold_ends(const unsigned char *seq, double start) {
    uint64_t words[6] = {0, 0, 0, 0, 0, 0}; /* four places for stages or where they are, how many there is room for, how many */
    const int is_read = join_read(seq + 0x10, words, sizeof(words));
    const unsigned char *const stages = words[4] == 4u ? seq + 0x10 : (const unsigned char *)(uintptr_t)words[0];
    for (uint64_t i = 0; is_read && i < words[5]; i++) {
        const unsigned char *stage = NULL;
        float length = 0.0f;
        if (!join_read(stages + i * 8u, &stage, 8) || !stage ||
            !join_read(stage + OWN_SNAP_FOLD_STAGE_LENGTH, &length, 4)) {
            return OWN_SNAP_FOLD_NEVER;
        }
        start += length;
    }
    return is_read ? start : OWN_SNAP_FOLD_NEVER;
}

/* One animation of the turret at `ctx` shows what its flag says, and nothing of it still moves. */
static void own_snap_fold_put(void *ctx, uint32_t part, unsigned char *seq) {
    own_snap_folding *const fold = (own_snap_folding *)ctx;
    unsigned char *unit = NULL, *state;
    join_anis_rec own;
    double start;
    (void)part;
    if (!join_anis_read_unit(seq, &own, &unit) || !(state = join_anis_state_of(unit, fold->state))) {
        return; /* not made, or none that knows these states */
    }
    memcpy(&start, &own.start, 8);
    if (own.state == fold->state && !own.next && own_snap_fold_ends(seq, start) <= fold->now) {
        return;
    }
    if (own.pending) {
        fold->did |= OWN_SNAP_GUN_FOLD_LEFT;
        return;
    }
    const uint64_t none = 0;
    join_anis_set(fold->gun, unit, state); /* X4's own two calls: its list of stages is that state's, from now on */
    (void)join_poke((uintptr_t)(unit + 0x30), &none, 8);
    start = fold->now - OWN_SNAP_FOLD_AGO;
    memcpy(&own.start, &start, 8);
    join_anis_write_times(seq, &own);
    fold->did |= OWN_SNAP_GUN_FOLD;
}

/* The animations of `gun`, if it is a turret, stand at the end of the state its flag names, and nothing waits that would fold
 * in one that is out. Which of the three bits. */
static uint32_t own_snap_gun_folds(unsigned char *gun) {
    own_snap_folding fold = {gun, OWN_SNAP_FOLD_IN, 0.0, 0};
    unsigned char is_out = 0;
    void *animations = NULL;
    if (!join_turt_is(gun) || !join_read(gun + OWN_SNAP_TURRET_DEPLOYED, &is_out, 1)) {
        return 0;
    }
    if (is_out && own_snap_due_of(gun, OWN_SNAP_FOLDS_IN) >= 0.0) {
        own_snap_due_put(gun, OWN_SNAP_FOLDS_IN, -1.0);
        fold.did |= OWN_SNAP_GUN_CALLED_OFF;
    }
    if (!join_read(gun + JOIN_ANIS_CONTAINER, &animations, 8) || !animations) {
        return fold.did; /* most guns are far from this PC's player and have none */
    }
    fold.state = is_out ? OWN_SNAP_FOLD_OUT : OWN_SNAP_FOLD_IN;
    fold.now = own_snap_fold_now();
    (void)join_anis_walk(gun, own_snap_fold_put, &fold);
    return fold.did;
}
/* perf/sector_owner/poses.rs: `gun` rests: its joints, if they do (aims_of.h), and its animations. What there was of all that. */
static uint32_t own_snap_gun_rests(unsigned char *gun) {
    return own_snap_gun_settles(gun) | own_snap_gun_folds(gun);
}
#endif
#endif
