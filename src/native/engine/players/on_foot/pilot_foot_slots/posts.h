/* Pilot foot slots, part: secondary posts. */

/* ---- Secondary posts ---- */

/* Slot k's click on a secondary post of its own ship (gunner, engineering, navigation, comms, defence) sits
 * it there as X4 does for its own player: the ship stays its pilot's, so no take and no controller, as at a
 * docked seat. Get Up leaves it as from a docked seat. No helm signal and no chair animation. */
static volatile LONG64 pfslot_post_sits, pfslot_post_getups;
static int pfslot_sit_post(unsigned k, int position) {
    pslot_slot *s = &pslots[k];
    pfslot_slot *f = &pfslots[k];
    pfbody_walk_home(k, 1); /* from another room: P_k under its seat's room again (no walk back) */
    memcpy(s->player + PFSLOT_POSITION, &position, 4);
    f->fpc[PFSLOT_FPC_SEAT] = 1;
    X4B(pnat_base, PFOOT_ACTIVE)[0] = 0;
    s->player[PFOOT_PLAYER_FLAG] = 0;
    f->walking = 0;
    s->walking = 0;
    s->docked = 1;
    s->dock_checked = 1;
    s->at_post = position;
    InterlockedIncrement64(&f->sat);
    InterlockedIncrement64(&pfslot_post_sits);
    return 1;
}
/* Several players on one ship: a secondary post of another ship of the slot's own faction (in coop, another
 * player's ship). As at its own ship's post, but P_k stays in the room it walked to and the seat records the
 * ship (aboard). Its own ship stays its ship. The pilot's seat of another player's ship stays refused. */
static volatile LONG64 pfslot_aboard_sits;
static int pfslot_may_post(unsigned k, unsigned char *ship) {
    pslot_slot *s = &pslots[k];
    uint64_t id = 0;
    unsigned char life = 1;
    if (!ship || !s->ship || ship == s->ship || !read_local(ship + 8, &id, 8) || !id ||
        !read_local(ship + PFBODY_LIFECYCLE, &life, 1) || life) {
        return 0;
    }
    return pfslot_same_company(k, ship);
}
static int pfslot_sit_post_aboard(unsigned k, int position, unsigned char *ship) {
    pslot_slot *s = &pslots[k];
    pfslot_slot *f = &pfslots[k];
    memcpy(s->player + PFSLOT_POSITION, &position, 4);
    f->fpc[PFSLOT_FPC_SEAT] = 1;
    X4B(pnat_base, PFOOT_ACTIVE)[0] = 0;
    s->player[PFOOT_PLAYER_FLAG] = 0;
    f->walking = 0;
    s->walking = 0;
    s->docked = 1;
    s->dock_checked = 1;
    s->at_post = position;
    s->aboard = ship;
    InterlockedIncrement64(&f->sat);
    InterlockedIncrement64(&pfslot_post_sits);
    InterlockedIncrement64(&pfslot_aboard_sits);
    return 1;
}
