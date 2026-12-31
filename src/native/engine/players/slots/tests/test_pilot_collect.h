/* players/slots/pilot_collect.h on synthetic memory (X4's handler, the scope, the occupied ship, the ship data and the sound
 * are the test's), then its pins on the image named on the command line. */
static unsigned test_pkup_calls, test_pkup_inside, test_pkup_enters, test_pkup_leaves, test_pkup_enter_ok = 1;
static uint64_t test_pkup_args[12];
static double test_pkup_time;
static void test_pkup_handler(void *self, void *other, double time, void *toucher, uint64_t a5, uint64_t a6,
                              uint64_t a7, uint64_t a8, uint64_t a9, uint64_t a10, uint64_t a11,
                              uint64_t a12) {
    const uint64_t args[12] = {(uint64_t)(uintptr_t)self,
                               (uint64_t)(uintptr_t)other,
                               0,
                               (uint64_t)(uintptr_t)toucher,
                               a5,
                               a6,
                               a7,
                               a8,
                               a9,
                               a10,
                               a11,
                               a12};
    memcpy(test_pkup_args, args, sizeof(args));
    test_pkup_time = time;
    ++test_pkup_calls;
    test_pkup_inside = pstk_scope_slot;
}
static int test_pkup_enter(unsigned k) {
    ++test_pkup_enters;
    if (test_pkup_enter_ok) {
        pstk_scope_slot = k;
    }
    return (int)test_pkup_enter_ok;
}
static void test_pkup_leave(unsigned k) {
    assert(pstk_scope_slot == k);
    ++test_pkup_leaves;
    pstk_scope_slot = 0;
}
static void *test_pkup_first;
static void **test_pkup_occupied(void *player, void **out) {
    assert(player == pslot_p1);
    *out = test_pkup_first;
    return out;
}
static unsigned char test_pkup_data[0x1420];
static const unsigned char *test_pkup_ship_data(const void *macro) {
    return macro == (const void *)test_pkup_data ? test_pkup_data : NULL;
}
static unsigned test_pkup_sounds;
static uint64_t test_pkup_sound(void *a1, void *a2, void *a3, uint64_t a4, uint64_t a5, uint64_t a6,
                                uint64_t a7, uint64_t a8, uint64_t a9, uint64_t a10, uint64_t a11,
                                uint64_t a12, uint64_t a13, uint64_t a14, uint64_t a15) {
    (void)a1;
    (void)a2;
    (void)a3;
    (void)a4;
    (void)a5;
    (void)a6;
    (void)a7;
    (void)a8;
    (void)a9;
    (void)a10;
    (void)a11;
    (void)a12;
    (void)a14;
    (void)a15;
    assert(a13 == 9);
    ++test_pkup_sounds;
    return 5;
}
static void test_pilot_collect(void) {
    const pslot_slot s3 = pslots[3], s8 = pslots[8];
    unsigned char *const p1_was = pslot_p1;
    const int on_was = pkup_on, laud_was = laud_on, active_was = stats.active;
    const unsigned slot_was = stats.slot;
    static unsigned char ship3[0x80], ship8[0x80], turret8[0x80], p1ship[0x80], other[0x80], sat[0x80],
            tower[0x80], p1[0x10], p3[0x10], p8[0x10];
    void *parent = ship8;
    memcpy(turret8 + PKUP_PARENT, &parent, 8); /* a part of slot 8's ship: its +0x70 is the ship */
    {
        void *macro = test_pkup_data;
        memcpy(tower + PKUP_MACRO, &macro, 8);
    }
    memset(&pslots[3], 0, sizeof(pslots[3]));
    memset(&pslots[8], 0, sizeof(pslots[8]));
    pslots[3].seated = 1;
    pslots[3].player = p3;
    pslots[3].ship = ship3;
    pslots[8].seated = 1;
    pslots[8].player = p8;
    pslots[8].ship = ship8;
    pslot_p1 = p1;
    test_pkup_first = p1ship;
    memset(&pkup_fn, 0, sizeof(pkup_fn));
    pkup_fn.occupied = test_pkup_occupied;
    pkup_fn.ship_data = test_pkup_ship_data;
    pkup_fn.sound = test_pkup_sound;
    pkup_on = 1;
    pstk_scope_slot = 0;
    /* who touched it: slots 3 and 8 (a part of slot 8's ship counts as the ship), never X4's own player's occupied ship */
    assert(pkup_slot_of(PKUP_SAT, sat, sat, ship3) == 3 && pkup_slot_of(PKUP_NAV, sat, sat, ship8) == 8 &&
           pkup_slot_of(PKUP_PROBE, sat, sat, turret8) == 8);
    assert(!pkup_slot_of(PKUP_SAT, sat, sat, p1ship) && !pkup_slot_of(PKUP_SAT, sat, sat, other) &&
           !pkup_slot_of(PKUP_SAT, sat, other, ship3));
    test_pkup_first = ship3;
    assert(!pkup_slot_of(PKUP_SAT, sat, sat, ship3));
    test_pkup_first = p1ship; /* slot 1 aboard: X4's own */
    pslots[3].walking = 1;
    assert(!pkup_slot_of(PKUP_SAT, sat, sat, ship3));
    pslots[3].walking = 0;
    pslots[8].seated = 0;
    assert(!pkup_slot_of(PKUP_SAT, sat, sat, ship8));
    pslots[8].seated = 1;
    pstk_scope_slot = 3;
    assert(!pkup_slot_of(PKUP_SAT, sat, sat, ship8));
    pstk_scope_slot = 0; /* a scope open: as it came */
    InterlockedExchange(&pres_open, 1);
    assert(!pkup_slot_of(PKUP_SAT, sat, sat, ship8));
    InterlockedExchange(&pres_open, 0);
    pkup_on = 0;
    assert(!pkup_slot_of(PKUP_SAT, sat, sat, ship8));
    pkup_on = 1;
    assert(!pkup_slot_of(PKUP_KINDS, sat, sat, ship8));
    /* a ship: only of the deployable kind */
    {
        int32_t kind = PKUP_SHIP_DEPLOYABLE;
        memcpy(test_pkup_data + PKUP_SHIP_KIND, &kind, 4);
    }
    assert(pkup_slot_of(PKUP_TOWER, tower, tower, ship8) == 8 &&
           pkup_slot_of(PKUP_TOWER, tower, tower, ship3) == 3 &&
           !pkup_slot_of(PKUP_TOWER, other, other, ship8));
    {
        int32_t kind = 2;
        memcpy(test_pkup_data + PKUP_SHIP_KIND, &kind, 4);
    }
    assert(!pkup_slot_of(PKUP_TOWER, tower, tower, ship8) &&
           pkup_slot_of(PKUP_SAT, tower, tower, ship8) == 8);
    /* the handler: inside slot k's scope with every argument as it came; the scope left after it */
    for (unsigned c = 0; c < PKUP_KINDS; c++) {
        pkup_scoped[c] = 0;
    }
    pkup_refused = pkup_played = pkup_dropped = 0;
    pkup_touch_test = test_pkup_handler;
    pkup_enter_test = test_pkup_enter;
    pkup_leave_test = test_pkup_leave;
    test_pkup_calls = test_pkup_enters = test_pkup_leaves = 0;
    pkup_touch_sat(sat, sat, 12.5, ship8, 5, 6, 7, 8, 9, 10, 11, 0x101);
    assert(test_pkup_calls == 1 && test_pkup_inside == 8 && test_pkup_enters == 1 && test_pkup_leaves == 1 &&
           pstk_scope_slot == 0 && test_pkup_time == 12.5);
    {
        const uint64_t want[12] = {(uint64_t)(uintptr_t)sat,
                                   (uint64_t)(uintptr_t)sat,
                                   0,
                                   (uint64_t)(uintptr_t)ship8,
                                   5,
                                   6,
                                   7,
                                   8,
                                   9,
                                   10,
                                   11,
                                   0x101};
        assert(!memcmp(test_pkup_args, want, sizeof(want)));
    }
    pkup_touch_nav(sat, sat, 1.0, ship3, 0, 0, 0, 0, 0, 0, 0, 0);
    assert(test_pkup_calls == 2 && test_pkup_inside == 3 && test_pkup_leaves == 2);
    pkup_touch_probe(sat, sat, 1.0, p1ship, 0, 0, 0, 0, 0, 0, 0, 0);
    assert(test_pkup_calls == 3 && test_pkup_inside == 0 && test_pkup_enters == 2);
    {
        int32_t kind = PKUP_SHIP_DEPLOYABLE;
        memcpy(test_pkup_data + PKUP_SHIP_KIND, &kind, 4);
    }
    pkup_touch_tower(tower, tower, 1.0, turret8, 0, 0, 0, 0, 0, 0, 0, 0);
    assert(test_pkup_calls == 4 && test_pkup_inside == 8 && test_pkup_leaves == 3);
    test_pkup_enter_ok = 0;
    pkup_touch_sat(sat, sat, 1.0, ship3, 0, 0, 0, 0, 0, 0, 0,
                   0); /* a refused scope: X4's handler as it came */
    assert(test_pkup_calls == 5 && test_pkup_inside == 0 && test_pkup_leaves == 3 && pkup_refused == 1);
    test_pkup_enter_ok = 1;
    /* a ware container (Collectable::vfunc539): slot 3's ship and a part of slot 8's in their scopes, player 1's not */
    pkup_touch_wares(other, other, 2.0, ship3, 0, 0, 0, 0, 0, 0, 0, 0);
    assert(test_pkup_calls == 6 && test_pkup_inside == 3 && test_pkup_leaves == 4);
    pkup_touch_wares(other, other, 2.0, turret8, 0, 0, 0, 0, 0, 0, 0, 0);
    assert(test_pkup_calls == 7 && test_pkup_inside == 8 && test_pkup_leaves == 5);
    pkup_touch_wares(other, other, 2.0, p1ship, 0, 0, 0, 0, 0, 0, 0, 0);
    assert(test_pkup_calls == 8 && test_pkup_inside == 0 && test_pkup_leaves == 5);
    /* blueprints and data (the same handler): slot 8's ship in its scope, player 1's as it came */
    pkup_touch_learn(other, other, 2.0, ship8, 0, 0, 0, 0, 0, 0, 0, 0);
    assert(test_pkup_calls == 9 && test_pkup_inside == 8 && test_pkup_leaves == 6);
    pkup_touch_learn(other, other, 2.0, p1ship, 0, 0, 0, 0, 0, 0, 0, 0);
    assert(test_pkup_calls == 10 && test_pkup_inside == 0 && test_pkup_leaves == 6);
    assert(pkup_scoped[PKUP_SAT] == 1 && pkup_scoped[PKUP_NAV] == 1 && pkup_scoped[PKUP_PROBE] == 0 &&
           pkup_scoped[PKUP_TOWER] == 1 && pkup_scoped[PKUP_WARES] == 2 && pkup_scoped[PKUP_LEARN] == 1);
    /* the sound: with the sound words split, on the client of the open scope's slot (slot 1 outside) only */
    laud_on = 1;
    stats.active = 1;
    test_pkup_sounds = 0;
    stats.slot = 1;
    assert(pkup_sound(NULL, NULL, NULL, 0, 0, 0, 0, 0, 0, 0, 0, 0, 9, 0, 0) == 5 && test_pkup_sounds == 1);
    pstk_scope_slot = 8;
    assert(!pkup_sound(NULL, NULL, NULL, 0, 0, 0, 0, 0, 0, 0, 0, 0, 9, 0, 0) && test_pkup_sounds == 1);
    stats.slot = 8;
    assert(pkup_sound(NULL, NULL, NULL, 0, 0, 0, 0, 0, 0, 0, 0, 0, 9, 0, 0) == 5 && test_pkup_sounds == 2);
    stats.slot = 3;
    assert(!pkup_sound(NULL, NULL, NULL, 0, 0, 0, 0, 0, 0, 0, 0, 0, 9, 0, 0));
    pstk_scope_slot = 0;
    assert(!pkup_sound(NULL, NULL, NULL, 0, 0, 0, 0, 0, 0, 0, 0, 0, 9, 0, 0) &&
           test_pkup_sounds == 2); /* player 1's: not on slot 3's client */
    laud_on = 0;
    assert(pkup_sound(NULL, NULL, NULL, 0, 0, 0, 0, 0, 0, 0, 0, 0, 9, 0, 0) == 5 &&
           test_pkup_sounds == 3); /* not split: as it came */
    assert(pkup_played == 3 && pkup_dropped == 3);
    {
        char row[256];
        assert(pkup_status(row, sizeof(row)) > 0 && strstr(row, " collect=0/6/6/1/3:3 ") &&
               strstr(row, "nav:probe:sat:tower:wares:learn=1:0:1:1:2:1"));
    }
    pkup_touch_test = NULL;
    pkup_enter_test = NULL;
    pkup_leave_test = NULL;
    memset(&pkup_fn, 0, sizeof(pkup_fn));
    pslots[3] = s3;
    pslots[8] = s8;
    pslot_p1 = p1_was;
    pkup_on = on_was;
    laud_on = laud_was;
    stats.active = active_was;
    stats.slot = slot_was;
    puts("pilot collect: slots 3 and 8 (and a part of a slot's ship) take their deployables in their own scope, never X4's own "
         "player's ship, a walking or unseated slot, inside an open scope; a ship only of the deployable kind; ware containers "
         "alike; every argument "
         "as it came; a refused scope runs X4's handler unscoped; the sound on the open scope's slot's client PASS");
}
static void test_pilot_collect_native_image(const char *path) {
    unsigned char *const prior = image, *const base_was = pnat_base;
    image = test_pmath_map(path);
    pnat_base = image;
    assert(pkup_pins() && pkup_fn.occupied == (void **(*)(void *, void **))(void *)(X4P(PKUP_OCCUPIED)) &&
           pkup_fn.sound == (pkup_sound_fn)(void *)(X4P(PRES_SOURCE)));
    for (unsigned i = 0; i < PKUP_KINDS; i++) {
        const pkup_kind *c = &pkup_kinds[i];
        if (i == PKUP_WARES) {
            /* X4's player's controlled ship (0x9f9250) against the toucher made its ship; the take is slot 1069, and
             * CollectableWares' slot 1069 (0x2a97690) is its ware take 0x3ce170 */
            int32_t d;
            memcpy(&d, X4P(0x3cbcb5u) + 1, 4);
            assert(X4P(0x3cbcb5u)[0] == 0xe8 && X4REL(0x3cbcbau, d) == 0x9f9250u);
            assert(!memcmp(X4P(0x3cbdd1u), "\xff\x90\x68\x21\x00\x00", 6));
            void *take = NULL;
            memcpy(&take, X4P(0x2a97690u), 8);
            assert(take == (void *)(X4P(0x3ce170u)));
            continue;
        }
        if (i == PKUP_LEARN) {
            /* slot 1069 of the two classes: the takes of blueprints and of data */
            void *blueprints = NULL, *data = NULL;
            memcpy(&blueprints, X4P(0x2a99a70u), 8);
            memcpy(&data, X4P(0x2a95420u), 8);
            assert(blueprints == (void *)(X4P(0x3cf6c0u)) && data == (void *)(X4P(0x3d0800u)));
            continue;
        }
        const unsigned at =
                c->ship ? 0x7ce88fu
                        : c->target +
                                  0xaau; /* the occupied ship of the universe's player, compared with the toucher */
        int32_t d;
        memcpy(&d, X4P(at) + 1, 4);
        assert(X4P(at)[0] == 0xe8 && X4REL(at + 5u, d) == PKUP_OCCUPIED);
        if (!c->ship) {
            /* mov rax,[g_Universe]; ... add rax,0x230 (the player); after the call cmp rax,rdi (rdi the toucher, from r9) */
            memcpy(&d, X4P(c->target + 0x6au) + 3, 4);
            assert(!memcmp(X4P(c->target + 0x6au), "\x48\x8b\x05", 3) &&
                   X4REL(c->target + 0x71u, d) == VPL_UNIVERSE);
            assert(!memcmp(X4P(c->target + 0x8du), "\x48\x05\x30\x02\x00\x00", 6) &&
                   !memcmp(X4P(c->target + 0xbcu), "\x48\x3b\xc7", 3) &&
                   !memcmp(X4P(c->target + 0x17u), "\x49\x8b\xf9", 3));
        }
    }
    /* the ship's kind test: mov rcx,[r14+0x60]; call 0x328f30; cmp dword [rax+0x1410],6 */
    {
        int32_t d;
        memcpy(&d, X4P(0x7ce813u) + 1, 4);
        assert(!memcmp(X4P(0x7ce80fu), "\x49\x8b\x4e\x60\xe8", 5) && X4REL(0x7ce818u, d) == PKUP_SHIP_DATA &&
               !memcmp(X4P(0x7ce818u), "\x83\xb8\x10\x14\x00\x00\x06", 7));
    }
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    pnat_base = base_was;
    memset(&pkup_fn, 0, sizeof(pkup_fn));
    puts("pilot collect native image: the ware container's handler and take, the four deployable handlers (the three deployables whole, the ship's kind test), each one's "
         "player test (the universe's player's occupied ship against the toucher) and collect sound, every vtable entry, "
         "0x55b150, 0x328f30 PASS");
}
