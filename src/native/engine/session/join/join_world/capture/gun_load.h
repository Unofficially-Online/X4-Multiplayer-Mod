/* Status gun_load= (below); 0 while this part is Rust. */
static uint64_t join_gun_load_written, join_gun_load_equal, join_gun_load_missing;
#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: what an engaged gun's next shot waits for. Included by session/join/join_world.h only. */

/* X4's save has all of it, and a gun's load reads it. But the load tells the gun as well that its ammunition changed
 * (U::Weapon slot 490, 0x81b4f0), and where that comes after the gun was read it starts the gun over: its magazine is
 * full, the last shot is now, and its controller (slot 26, 0x7e5ed0) aims from the beginning. SHOOT puts back the last
 * shot; so the joiner's gun shot at another time than the session's. MEASURED at three joins into a battle (25 Dec): 5, 6
 * and 3 such guns, and in all three the joiner had fewer hits within the next 75 steps; none in the quiet joins.
 * One ATTK row (JOIN_ATTK_LOAD) for every gun with a shoot controller and every other that has fired from a magazine.
 * Status gun_load=: guns written, equal, without such a gun or controller here. */
#define JOIN_GUN_LEFT 0x350u        /* U::Weapon: shots left before it reloads (int), -1 without a magazine */
#define JOIN_GUN_AIMED 0x30u        /* U::BasicShootController: how far its aim is (float) */
#define JOIN_GUN_AIMED_SINCE 0x38u  /* and since when (double) */
#define JOIN_GUN_CHARGE_SINCE 0x88u /* since when it charges (double), -1.0: it does not */
#define JOIN_GUN_CHARGED 0x90u      /* a byte */
#define JOIN_GUN_NEVER 0xbff0000000000000ull /* -1.0: the last shot of a gun that never fired */
/* A gun's row, the portable ID left to the caller, and its controller (NULL: none we know); 0 when it is no gun. */
static int join_gun_load_read(unsigned char *weapon, join_attk_rec *r, unsigned char **ctlp) {
    unsigned char *ctl = NULL, charged = 0;
    uint32_t left = 0, aimed = 0;
    memset(r, 0, sizeof(*r));
    *ctlp = NULL;
    if (!join_shoot_rva(weapon, join_shoot_weapon_vt, 5u) || !join_read(weapon + JOIN_GUN_LEFT, &left, 4)) {
        return 0;
    }
    r->pad = JOIN_ATTK_LOAD;
    if (join_read(weapon + JOIN_SHOOT_CTL, &ctl, 8) && ctl && join_shoot_rva(ctl, join_shoot_ctl_vt, 5u) &&
        join_read(ctl + JOIN_GUN_AIMED, &aimed, 4) && join_read(ctl + JOIN_GUN_AIMED_SINCE, &r->times[0], 8) &&
        join_read(ctl + JOIN_GUN_CHARGE_SINCE, &r->times[1], 8) && join_read(ctl + JOIN_GUN_CHARGED, &charged, 1)) {
        r->method = JOIN_GUN_LOAD_CTL | (charged ? JOIN_GUN_LOAD_CHARGED : 0u);
        *ctlp = ctl;
    } else {
        r->times[0] = r->times[1] = aimed = 0;
    }
    r->times[2] = (uint64_t)left << 32 | aimed;
    return 1;
}
/* 1: this gun's next shot hangs on it, r is its row. */
static int join_gun_load_wanted(unsigned char *weapon, join_attk_rec *r) {
    unsigned char *ctl;
    uint64_t last = JOIN_GUN_NEVER;
    return join_gun_load_read(weapon, r, &ctl) &&
           (ctl || ((int32_t)(r->times[2] >> 32) >= 0 && join_read(weapon + JOIN_SHOOT_LASTSHOT, &last, 8) && last &&
                    last != JOIN_GUN_NEVER));
}
static void join_admit_gun_load(const join_attk_rec *r, unsigned char *weapon) {
    const uint32_t left = (uint32_t)(r->times[2] >> 32), aimed = (uint32_t)r->times[2];
    const unsigned char charged = (r->method & JOIN_GUN_LOAD_CHARGED) != 0;
    unsigned char *ctl = NULL;
    join_attk_rec own;
    if (!join_gun_load_read(weapon, &own, &ctl) || ((r->method & JOIN_GUN_LOAD_CTL) && !ctl)) {
        ++join_gun_load_missing;
        return;
    }
    int changed = join_poke((uintptr_t)(weapon + JOIN_GUN_LEFT), &left, 4); /* join_poke is 0 when equal */
    if (r->method & JOIN_GUN_LOAD_CTL) {
        changed |= join_poke((uintptr_t)(ctl + JOIN_GUN_AIMED), &aimed, 4);
        changed |= join_poke((uintptr_t)(ctl + JOIN_GUN_AIMED_SINCE), &r->times[0], 8);
        changed |= join_poke((uintptr_t)(ctl + JOIN_GUN_CHARGE_SINCE), &r->times[1], 8);
        changed |= join_poke((uintptr_t)(ctl + JOIN_GUN_CHARGED), &charged, 1);
    }
    if (changed) {
        ++join_gun_load_written;
    } else {
        ++join_gun_load_equal;
    }
}
#endif
