#ifndef OWN_SNAP_SPEED_OF_H
#define OWN_SNAP_SPEED_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- How fast a ship is when it changes its space ----
 * When a ship changes its space, X4 takes its place, rotation and speed from the agent's read bank only if that bank stands
 * in the space the ship hangs in; if not, from the controller, which keeps those of the ship's last change. Which zone a
 * ship hangs in is each PC's own between two turns, and at its owner it may be another one than when the ship was told: so
 * one PC took the told speed and another an old one of its own, and the ship came out of the gate with another speed on each
 * (MEASURED: a quarter of the crossings of a game had other flight values at once, all of them such that hang on the speed).
 * The read bank is told and the same everywhere, so every PC puts it where the controller keeps them, before the ship
 * crosses: then both ways give the same bits. The rotation goes with the speed, for X4 turns the speed by it and back. The
 * place kept is of the zone that was told. Where a crossing does not say where the ship comes out, X4 turns that place from
 * the zone the ship hangs in, so it is hung into the told one before (aboard_of.h).
 * Two more things of the old sector were one PC's alone. X4's orders to the agents wait in one queue for the next step, and
 * the owner's own for this ship were among them: they ran after the crossing, over what was told. They are carried out
 * before the state goes in, on every PC (join_pord_drain: X4's own call, in X4's order). And the spaces an agent has still
 * to go to: that list is emptied, or the ship would ask for a way back.
 * And whether the ship flies round others is what its way says, in both banks (perf/sector_owner/kept.rs has the reason).
 * Not covered: a bank that stands on another thing (own_snap_speeds_were says 4), for X4 adds that thing's own to it.
 * Included by drives_of.h. */
/* Place, three rows of the rotation, speed, turning: 16 bytes each, of which 12 are used; at the start of a bank, and where
 * the controller keeps them. */
#define OWN_SNAP_SPEED_ROWS 6u
#define OWN_SNAP_SPEED_ROW 4u /* the speed's */
#define OWN_SNAP_SPEED_KEPT 0x60u
/* The agent's banks, and in one the IDs of the space and of the thing it stands on; the spaces the agent has still to go to:
 * where the first one is, and how many. */
#define OWN_SNAP_SPEED_BANKS 0xad0u
#define OWN_SNAP_SPEED_STANDS 0xb0u
#define OWN_SNAP_SPEED_ON 0xb8u
#define OWN_SNAP_SPEED_FIRST 0x698u
#define OWN_SNAP_SPEED_SPACES 0x6a0u
#define OWN_SNAP_SPEED_SHIPS 64u /* in one crossing */
/* The ships of the crossing that is taken in. */
static unsigned char *own_snap_speeds[OWN_SNAP_SPEED_SHIPS];
static uint32_t own_snap_speeds_n;
/* Of the last crossing, for the log: 1 X4 would have taken an old speed on this PC, 2 it had spaces to go to here, 4 a bank
 * stands on another thing, and which one it is, by its runtime ID here. */
static unsigned own_snap_speeds_were;
static uint64_t own_snap_speeds_on;

/* X4 would take what the controller keeps if `ship` changed its space now: `bank` stands in another one than the ship. */
static int own_snap_speed_is_kept(const unsigned char *ship, const unsigned char *bank) {
    unsigned char *up = NULL;
    uint64_t space = 0, stands = 0;
    const int is_in = join_read(ship + OWN_SNAP_PARENT_OFFSET, &up, 8) && up;
    (void)own_snap_scene_out_of(&up); /* X4 asks a highway's scene for the highway, too */
    return is_in && join_read(up + OWN_SNAP_RUNTIME_OFFSET, &space, 8) &&
           join_read(bank + OWN_SNAP_SPEED_STANDS, &stands, 8) && space != stands;
}
/* `ship` crosses; its state is still to come. 0: no room for it. */
static int own_snap_speed_note(unsigned char *ship) {
    if (own_snap_speeds_n >= OWN_SNAP_SPEED_SHIPS) {
        return 0;
    }
    own_snap_speeds[own_snap_speeds_n++] = ship;
    return 1;
}
/* The state of the ships that cross is in: each keeps what its read bank says, and has no other space to go to. */
static void own_snap_speeds_put(void) {
    own_snap_speeds_were = 0;
    own_snap_speeds_on = 0;
    (void)own_snap_behind_begin();
    for (uint32_t i = 0; i < own_snap_speeds_n; i++) {
        own_snap_behind_add(own_snap_speeds[i], OWN_SNAP_SCENE_TAKEN);
        unsigned char *const ship = own_snap_speeds[i], *const agent = join_nav_agent(ship), *controller = NULL;
        unsigned char told[OWN_SNAP_SPEED_ROWS * 16u];
        unsigned read = 0, write = 0;
        uint64_t on = 0;
        const uint64_t none = 0;
        if (!agent || !join_param_selectors(&read, &write) || !join_read(ship + JOIN_CONTROLLER, &controller, 8)) {
            continue; /* it does not fly */
        }
        x4sown_ways_again((uintptr_t)agent);
        const unsigned char *const bank = agent + OWN_SNAP_SPEED_BANKS + (size_t)read * WORLD_NAV_BANK_BYTES;
        if (!join_read(bank, told, sizeof(told)) || !join_read(bank + OWN_SNAP_SPEED_ON, &on, 8)) {
            continue;
        }
        const int is_kept = own_snap_speed_is_kept(ship, bank);
        for (unsigned row = 0; row < OWN_SNAP_SPEED_ROWS; row++) {
            const int other = join_poke((uintptr_t)controller + OWN_SNAP_SPEED_KEPT + 16u * row, told + 16u * row, 12);
            own_snap_speeds_were |= other && is_kept && row == OWN_SNAP_SPEED_ROW;
        }
        own_snap_speeds_were |= on ? 4u : 0u;
        own_snap_speeds_on = on ? on : own_snap_speeds_on;
        if (join_poke((uintptr_t)agent + OWN_SNAP_SPEED_SPACES, &none, 8)) {
            (void)join_poke((uintptr_t)agent + OWN_SNAP_SPEED_FIRST, &none, 8);
            own_snap_speeds_were |= 2u;
        }
    }
    own_snap_behind_end();
    own_snap_speeds_n = 0;
}
#endif
#endif
