#ifndef OWN_SNAP_STORES_OF_H
#define OWN_SNAP_STORES_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- What a ship of an owned sector has left for its boost and for its travel drive ----
 * Two stores of the ship itself, beside what its engines do. X4 keeps how much was left when it last changed, and when that
 * was, and works out the rest whenever it asks: the boost's (U::Booster, from 0xb08 on), and how many hits the travel drive
 * still stands before it breaks off (0x51f7f0 takes from it, and it fills up again some time after the last hit). No section
 * has them, so behind a hand-over a pilot boosted longer on one PC than on the other, and a hit ended a travel on one alone
 * (READING; MEASURED in the two saves of s69-fly: 5 ships with another boost left, 32 with another travel drive).
 * With the boost's goes when the ship last began to boost: X4 takes from that store for some time from then on, even when the
 * boost is over sooner, and nobody else hears of it where the ship is not worked out (Ship::Move, 0x7cc810; READING).
 * They go in the ship's record among those of the engines (drives_of.h), where a ship has room, and stay out of the sums of a
 * turn: X4 also writes the boost's when somebody asks for it and it is full, on one PC and not on the other. The looks have the
 * boost's as it is at that moment (sums.h, own_snap_left_of).
 * Included by drives_of.h. */
#define OWN_SNAP_STORE 0xb08u           /* the boost's, a U::Booster: */
#define OWN_SNAP_STORE_BOOST 0xb18u     /* a float, */
#define OWN_SNAP_STORE_BOOST_AT 0xb20u  /* and when, a double */
#define OWN_SNAP_STORE_BEGAN 0xb50u     /* when it began, a double; the ship's save has it */
#define OWN_SNAP_STORE_TRAVEL 0xc38u    /* a double; below 0: the ship has none */
#define OWN_SNAP_STORE_TRAVEL_AT 0xc40u /* and when it was hit last */

/* Since the start: ships that had something else left here than at their owner. */
static uint64_t own_snap_stores_taken;

/* ---- That X4 flies a ship by steering, though its autopilot has a way ----
 * A byte of the ship. An order to fly sets it or takes it back, and so does the end of a start from a dock (0x5423c0). Where X4
 * chooses a model for the ship anew it asks this byte: a spline along the way, or steering (0x7d5ba0, and 0xd8dc60 for the ship
 * a player flies). The orders and the docks of a sector with an owner are worked out there alone, and nothing told the byte.
 * MEASURED (docks19-start1 and -own1, 0519): player 1 had taken off in their own sector, and in 2,071 their autopilot was
 * switched on, on every PC in one step. Behind that their ship had the model that steers on its owner's PC and the spline on the
 * other, and 4 steps later it flew otherwise on each. That it was this byte is READING; `sown_pm_steered` shows it.
 * It goes in `on` of the ship's record, and is in the ship's sum. */
#define OWN_SNAP_SHIP_STEERED_AT 0xaf9u
#define OWN_SNAP_SHIP_STEERED 0x400u /* in `on`: no record of a ship, a wreck or a drift has that there */

/* Whether `ship` is flown by steering, as its record has it; 0, too, where it is none of X4's ships. */
static uint32_t own_snap_steered_of(unsigned char *ship) {
    join_attk_rec evades;
    unsigned char is_so = 0;
    return join_evade_read(ship, &evades) && join_read(ship + OWN_SNAP_SHIP_STEERED_AT, &is_so, 1) && is_so
                   ? OWN_SNAP_SHIP_STEERED
                   : 0u;
}
/* `ship` is flown so, or not, as `on` of its record says; 1: it was the other way round here. */
static uint32_t own_snap_steered_put(unsigned char *ship, uint32_t on) {
    const unsigned char is_so = (on & OWN_SNAP_SHIP_STEERED) != 0;
    join_attk_rec evades;
    return (on & 1u) && join_evade_read(ship, &evades) && (own_snap_steered_of(ship) != 0u) != (is_so != 0) &&
           join_poke((uintptr_t)(ship + OWN_SNAP_SHIP_STEERED_AT), &is_so, 1);
}

/* The stores of `ship` into its record; nothing where it is none of X4's ships. */
static void own_snap_stores_of(unsigned char *ship, own_snap_drive_rec *r) {
    join_attk_rec evades;
    if (!join_evade_read(ship, &evades)) {
        return;
    }
    r->on = join_read(ship + OWN_SNAP_STORE_BOOST, &r->travel, 4) &&
            join_read(ship + OWN_SNAP_STORE_BOOST_AT, &r->from, 8) &&
            join_read(ship + OWN_SNAP_STORE_BEGAN, &r->ramp, 8) &&
            join_read(ship + OWN_SNAP_STORE_TRAVEL, &r->ramp_time, 8) &&
            join_read(ship + OWN_SNAP_STORE_TRAVEL_AT, &r->travel_time, 8);
    r->on |= r->on ? own_snap_steered_of(ship) : 0u;
}

/* A ship's record `r` without them; how it is flown stays. */
static void own_snap_stores_out(own_snap_drive_rec *r) {
    r->from = r->ramp_time = r->travel_time = 0.0;
    r->ramp = 0;
    r->travel = 0;
    r->on &= OWN_SNAP_SHIP_STEERED;
}

/* `ship` has what its record `r` says; 1: it had something else. */
static int own_snap_stores_put(unsigned char *ship, const own_snap_drive_rec *r) {
    join_attk_rec evades;
    if (!(r->on & 1u) || !join_evade_read(ship, &evades)) {
        return 0;
    }
    int is_new = join_poke((uintptr_t)(ship + OWN_SNAP_STORE_BOOST), &r->travel, 4);
    is_new |= join_poke((uintptr_t)(ship + OWN_SNAP_STORE_BOOST_AT), &r->from, 8);
    is_new |= join_poke((uintptr_t)(ship + OWN_SNAP_STORE_BEGAN), &r->ramp, 8);
    is_new |= join_poke((uintptr_t)(ship + OWN_SNAP_STORE_TRAVEL), &r->ramp_time, 8);
    is_new |= join_poke((uintptr_t)(ship + OWN_SNAP_STORE_TRAVEL_AT), &r->travel_time, 8);
    return is_new;
}

/* What `ship` has left for its boost at `now`, in percent, as X4 works it out for a pilot who asks: the sixth function of the
 * store's base, which X4 finds through a table of the store, too. -1: it has no such store. X4 writes 'full' down on the way
 * when it is. */
#define OWN_SNAP_STORE_FULL 99.999f
typedef float (*own_snap_store_fn)(unsigned char *, double);
static float own_snap_left_by_x4(unsigned char *ship, double now) {
    unsigned char *const store = ship + OWN_SNAP_STORE;
    const unsigned char *bases = NULL;
    const own_snap_store_fn *vtable = NULL;
    int32_t base = 0;
    if (!join_read(store + 8, &bases, 8) || !bases || !join_read(bases + 4, &base, 4) || base <= 0 || base > 0x40 ||
        !join_read(store + 8 + base, &vtable, 8) || !vtable) {
        return -1.0f;
    }
    return vtable[5](store + 8 + base, now);
}
static float (*own_snap_store_left)(unsigned char *, double) = own_snap_left_by_x4; /* a test has its own */
#endif
#endif
