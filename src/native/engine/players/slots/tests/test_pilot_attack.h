/* The player's attacks for every slot (players/slots/pilot_attack.h) on fake engine memory: X4's controlled-ship rule for
 * slot 1 and slots 2, 3 and 8, whose shot it is, the decision of the attacked-event poster (X4's own answer, a slot's player,
 * inside a slot's scope, nobody), the real stub executed from a hand-made caller with X4's registers and stack, the arm by
 * CAS, the tick check and the restore; the relation boost's "manual shot" question for slots 1, 2, 3 and 8 (X4's player
 * controller, a gun the fire lease holds for the attacker's slot, everything else stray) through the real stub. Native
 * image: the pins, the site's bytes and both of its jumps, the player's "controls something" vfunc, the boost question's
 * bytes, its two continuations and the controller classes' answers. */
static void *test_patk_ship_vt[0x1200 / 8 + 1], *test_patk_room_vt[0x1200 / 8 + 1],
        *test_patk_player_vt[0x1c50 / 8 + 1];
static unsigned char test_patk_ship_is(void *component, int cls) {
    (void)component;
    return cls == PATK_CLASS_CONTROLLED;
}
static unsigned char test_patk_room_is(void *component, int cls) {
    (void)component;
    (void)cls;
    return 0;
}
static unsigned char test_patk_controls(void *player, unsigned char any) {
    (void)player;
    return any == 0;
}
static unsigned char test_patk_controls_yes(void *controller) {
    (void)controller;
    return 1;
}
static struct {
    void *object, *owner;
} test_patk_owner_of[8];
static unsigned test_patk_owner_count;
static void *volatile test_patk_cell_value;
static void *volatile *test_patk_cell(void) {
    return &test_patk_cell_value;
}
static void *test_patk_owner(void *object) {
    for (unsigned i = 0; i < test_patk_owner_count; i++) {
        if (test_patk_owner_of[i].object == object) {
            return test_patk_owner_of[i].owner;
        }
    }
    return NULL;
}
static unsigned char test_patk_controls_no(void *controller) {
    (void)controller;
    return 0;
}
static unsigned char *test_patk_universe_player;
static unsigned char *test_patk_singleton(void) {
    return test_patk_universe_player;
}
/* X4's post and the scope-and-forward step, recorded in order (1 forward, 2 post). */
typedef struct {
    unsigned what, slot;
    void *source, *event;
} test_patk_call;
static test_patk_call test_patk_calls[16];
static unsigned test_patk_call_count;
static void *test_patk_told_faction; /* X4's player faction while the shared scripts hear slot k's attack */
static void test_patk_told(unsigned k, unsigned char *event, double time) {
    (void)time;
    assert(test_patk_call_count < 16);
    test_patk_calls[test_patk_call_count++] = (test_patk_call){1, k, NULL, event};
    void *volatile *cell = mpp_faction_cell ? mpp_faction_cell() : NULL;
    test_patk_told_faction = cell ? *cell : NULL;
}
static unsigned char test_patk_pool[PILOT_SLOTS + 1][0x40], test_patk_player_faction[0x40];
static void *volatile test_patk_mpp_cell;
static int test_patk_claim_coop; /* every slot's faction is the player faction */
static void *test_patk_faction_of(unsigned k) {
    return k >= 2 && k <= PILOT_SLOTS && !test_patk_claim_coop ? test_patk_pool[k] : test_patk_player_faction;
}
static void *volatile *test_patk_faction_cell(void) {
    return &test_patk_mpp_cell;
}
static struct {
    void *faction, *other;
    float value;
    int reason;
    unsigned char flag, kind;
} test_patk_rel;
static struct {
    void *ship, *pilot, *faction, *cell;
} test_patk_claim;
static uint64_t test_patk_claimed(void *ship, void *pilot, void *faction) {
    test_patk_claim.ship = ship;
    test_patk_claim.pilot = pilot;
    test_patk_claim.faction = faction;
    test_patk_claim.cell = test_patk_mpp_cell;
    return 1;
}
static uint64_t test_patk_rel_add(void *faction, void *other, float value, int reason) {
    test_patk_rel.faction = faction;
    test_patk_rel.other = other;
    test_patk_rel.value = value;
    test_patk_rel.reason = reason;
    test_patk_rel.flag = 0;
    test_patk_rel.kind = 1;
    return 0;
}
static uint64_t test_patk_rel_set(void *faction, void *other, float value, int reason, unsigned char flag) {
    test_patk_rel.faction = faction;
    test_patk_rel.other = other;
    test_patk_rel.value = value;
    test_patk_rel.reason = reason;
    test_patk_rel.flag = flag;
    test_patk_rel.kind = 2;
    return 0;
}
static uintptr_t test_patk_native_post(void *source, void *event, double time, unsigned char immediate) {
    (void)time;
    assert(immediate == 1 && test_patk_call_count < 16);
    test_patk_calls[test_patk_call_count++] = (test_patk_call){2, 0, source, event};
    return 0;
}
typedef struct {
    unsigned char ship[0x100], room[0x100], player[0x400];
    unsigned char *vector[3];
} test_patk_seat;
/* A ship with its cockpit room and a player seated there: +0x70 the room, the vector {NULL, ship} as the slot module
 * seats P_k (the pilot post's index after an empty one). */
static void test_patk_seat_make(test_patk_seat *s, void *zone) {
    memset(s, 0, sizeof(*s));
    void *svt = test_patk_ship_vt, *rvt = test_patk_room_vt, *pvt = test_patk_player_vt, *ship = s->ship,
         *room = s->room;
    memcpy(s->ship, &svt, 8);
    memcpy(s->ship + 0x70, &zone, 8);
    memcpy(s->room, &rvt, 8);
    memcpy(s->room + 0x70, &ship, 8);
    memcpy(s->player, &pvt, 8);
    memcpy(s->player + 0x70, &room, 8);
    s->vector[0] = NULL;
    s->vector[1] = s->ship;
    {
        static uint64_t next = 0x9001;
        uint64_t id = next++;
        memcpy(s->ship + 8, &id, 8);
    }
    unsigned char **begin = &s->vector[0], **end = &s->vector[2];
    memcpy(s->player + 0x308, &begin, 8);
    memcpy(s->player + 0x310, &end, 8);
}
static void test_patk_native_image(const char *path) {
    FILE *f = fopen(path, "rb");
    assert(f);
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS64 nt;
    IMAGE_SECTION_HEADER sections[32];
    assert(fread(&dos, 1, sizeof(dos), f) == sizeof(dos) && dos.e_magic == IMAGE_DOS_SIGNATURE &&
           !fseek(f, dos.e_lfanew, SEEK_SET));
    assert(fread(&nt, 1, sizeof(nt), f) == sizeof(nt) && x4_select_timestamp(nt.FileHeader.TimeDateStamp) &&
           nt.FileHeader.NumberOfSections <= 32);
    assert(fread(sections, sizeof(*sections), nt.FileHeader.NumberOfSections, f) ==
           nt.FileHeader.NumberOfSections);
    static unsigned char bytes[0x800];
#define TEST_PATK_READ_RAW(at, size)                                                                   \
    do {                                                                                               \
        unsigned offset_ = 0;                                                                          \
        const unsigned at_ = (unsigned)(at);                                                           \
        for (unsigned j_ = 0; j_ < nt.FileHeader.NumberOfSections; j_++)                               \
            if (at_ >= sections[j_].VirtualAddress &&                                                  \
                at_ + (size) <= sections[j_].VirtualAddress + sections[j_].SizeOfRawData)              \
                offset_ = sections[j_].PointerToRawData + at_ - sections[j_].VirtualAddress;           \
        assert(offset_ && !fseek(f, (long)offset_, SEEK_SET) && fread(bytes, 1, (size), f) == (size)); \
    } while (0)
#define TEST_PATK_READ(rva, size)                                                                      \
    do {                                                                                               \
        unsigned offset_ = 0;                                                                          \
        for (unsigned j_ = 0; j_ < nt.FileHeader.NumberOfSections; j_++)                               \
            if (x4_rva((rva)) >= sections[j_].VirtualAddress &&                                        \
                x4_rva((rva)) + (size) <= sections[j_].VirtualAddress + sections[j_].SizeOfRawData)    \
                offset_ = sections[j_].PointerToRawData + x4_rva((rva)) - sections[j_].VirtualAddress; \
        assert(offset_ && !fseek(f, (long)offset_, SEEK_SET) && fread(bytes, 1, (size), f) == (size)); \
    } while (0)
    for (unsigned i = 0; i < sizeof(patk_pins_list) / sizeof(*patk_pins_list); i++) {
        assert(patk_pins_list[i].size <= sizeof(bytes));
        TEST_PATK_READ(patk_pins_list[i].rva, patk_pins_list[i].size);
        assert(hash_ok(bytes, patk_pins_list[i].size, patk_pins_list[i].sha));
        bytes[patk_pins_list[i].size - 1] ^= 1;
        assert(!hash_ok(bytes, patk_pins_list[i].size, patk_pins_list[i].sha));
    }
    /* The pinned blocks meet the site: the function's head ends where it starts, the player path starts after it. */
    assert(patk_pins_list[0].rva + patk_pins_list[0].size == PATK_SITE && PATK_SITE + 10 == PATK_PLAYER_PATH);
    TEST_PATK_READ(PATK_SITE, 10);
    assert(!memcmp(bytes, patk_site_original, 10));
    assert(PATK_SITE + 5 + bytes[4] == PATK_GROUP_PATH &&
           PATK_SITE + 10 + bytes[9] == PATK_GROUP_PATH); /* je and jne: the attacked-by path */
    TEST_PATK_READ(0x5201b7, 3);
    assert(bytes[0] == 0x48 && bytes[1] == 0x8b && bytes[2] == 0xcd); /* the player path posts on rbp */
    TEST_PATK_READ(PATK_POST_SITE, 5);
    {
        int32_t rel;
        memcpy(&rel, bytes + 1, 4);
        assert(bytes[0] == 0xe8 && X4REL(PATK_POST_SITE + 5, rel) == PATK_POST);
    }
    assert(PATK_POST_SITE > PATK_PLAYER_PATH && PATK_POST_SITE + 5 <= PATK_GROUP_PATH &&
           (PATK_POST_SITE & ~15u) == ((PATK_POST_SITE + 4) & ~15u));
    /* Object::vfunc126's post: inside the pinned body, one 16-byte block, the call of PostEvent with rcx the universe player
     * (mov rcx,rdi) and the event's attacker ID at +0x28 (mov rax,[rsi+8]; mov [rdx+0x28],rax). */
    TEST_PATK_READ(PATK_OWNER_SITE, 5);
    {
        int32_t rel;
        memcpy(&rel, bytes + 1, 4);
        assert(bytes[0] == 0xe8 && X4REL(PATK_OWNER_SITE + 5, rel) == PATK_POST);
    }
    assert(PATK_OWNER_SITE > PATK_OWNER_FN && PATK_OWNER_SITE + 5 <= PATK_OWNER_FN + 0x170u &&
           (PATK_OWNER_SITE & ~15u) == ((PATK_OWNER_SITE + 4) & ~15u));
    TEST_PATK_READ(PATK_OWNER_SITE - 3, 3);
    assert(bytes[0] == 0x48 && bytes[1] == 0x8b && bytes[2] == 0xcf);
    TEST_PATK_READ(0x6d0cbeu, 8);
    assert(!memcmp(bytes, (const unsigned char[8]){0x48, 0x8b, 0x46, 0x08, 0x48, 0x89, 0x42, 0x28}, 8));
    /* vfunc126's owner call: mov rsi,rcx (the attacker); call [rax+0x1620] (its true owner, one 16-byte block); mov rdx,
     * g_PlayerFaction; cmp rax,rdx (the player-owned attacker's test; the post follows on equal). */
    TEST_PATK_READ(PATK_OWNER_CALL - 3, 0x13);
    assert(!memcmp(bytes, (const unsigned char[3]){0x48, 0x8b, 0xf1}, 3) &&
           !memcmp(bytes + 3, patk_owner_call_original, 6) &&
           !memcmp(bytes + 9, (const unsigned char[3]){0x48, 0x8b, 0x15}, 3) &&
           !memcmp(bytes + 16, (const unsigned char[3]){0x48, 0x3b, 0xc2}, 3) &&
           (PATK_OWNER_CALL & ~15u) == ((PATK_OWNER_CALL + 5) & ~15u) && PATK_OWNER_CALL > PATK_OWNER_FN &&
           PATK_OWNER_CALL < PATK_OWNER_SITE);
    {
        int32_t rel;
        memcpy(&rel, bytes + 12, 4);
        assert(X4REL(PATK_OWNER_CALL + 13u, rel) == 0x38f4bd0u);
    } /* g_PlayerFaction */
    /* FactionRelationAction::Execute: the keyword (add_faction_relation 0x67e, set_faction_relation 0x89d), then rcx the
     * faction, rdx the other, xmm2 the value, r9d the reason; the two calls (each crosses a 16-byte block). */
    TEST_PATK_READ(0xbdad86u, 0x3cu);
    assert(!memcmp(bytes + 3, (const unsigned char[6]){0x81, 0xf9, 0x7e, 0x06, 0, 0}, 6) &&
           !memcmp(bytes + 0x11, (const unsigned char[6]){0x48, 0x8b, 0xd3, 0x48, 0x8b, 0xcf}, 6));
    const unsigned char *const add = X4EXPECT(PATK_REL_ADD_SITE, patk_rel_add_original, 5);
    const unsigned char *const set = X4EXPECT(PATK_REL_SET_SITE, patk_rel_set_original, 5);
    assert(!memcmp(bytes + (PATK_REL_ADD_SITE - 0xbdad86u), add, 5) &&
           !memcmp(bytes + (PATK_REL_SET_SITE - 0xbdad86u), set, 5));
    assert(!memcmp(bytes + 0x1e, (const unsigned char[6]){0x81, 0xf9, 0x9d, 0x08, 0, 0}, 6) &&
           !memcmp(bytes + 0x31, (const unsigned char[6]){0x48, 0x8b, 0xd3, 0x48, 0x8b, 0xcf}, 6));
    {
        int32_t rel;
        memcpy(&rel, add + 1, 4);
        assert(X4REL(PATK_REL_ADD_SITE + 5u, rel) == PATK_REL_ADD);
        memcpy(&rel, set + 1, 4);
        assert(X4REL(PATK_REL_SET_SITE + 5u, rel) == PATK_REL_SET);
    }
    assert((PATK_REL_ADD_SITE & ~15u) != ((PATK_REL_ADD_SITE + 4) & ~15u) &&
           (PATK_REL_SET_SITE & ~15u) != ((PATK_REL_SET_SITE + 4) & ~15u)); /* both cross: written whole */
    /* ClaimShipAction::Execute: the faction attribute read as a faction (r9d 0x49), then mov rax,[rdi] (the target);
     * mov r8,rbx (the faction); mov rdx,r14 (the pilot); mov rcx,rdi; call [rax+0x1f40] (crosses a 16-byte block). */
    TEST_PATK_READ(0xbbe349u, 4);
    assert(!memcmp(bytes, (const unsigned char[4]){0x44, 0x8d, 0x48, 0x49}, 4));
    TEST_PATK_READ(0xbbe381u, 0x12u);
    assert(!memcmp(bytes,
                   (const unsigned char[12]){0x48, 0x8b, 0x07, 0x4c, 0x8b, 0xc3, 0x49, 0x8b, 0xd6, 0x48, 0x8b,
                                             0xcf},
                   12) &&
           !memcmp(bytes + 12, patk_claim_original, 6) && PATK_CLAIM_SITE == 0xbbe381u + 12 &&
           (PATK_CLAIM_SITE & ~15u) != ((PATK_CLAIM_SITE + 5) & ~15u));
    /* ...and its pilot= path: mov rcx,[rdi]; mov r9,[rcx+0x1f40] (one 16-byte block), then mov r8,rax (the faction);
     * mov rdx,rsi (the pilot); mov rcx,rdi; call r9. */
    TEST_PATK_READ(PATK_CLAIM_PILOT_SITE, 0x16u);
    assert(!memcmp(bytes, patk_claim_pilot_original, 10) &&
           (PATK_CLAIM_PILOT_SITE & ~15u) == ((PATK_CLAIM_PILOT_SITE + 9) & ~15u) &&
           !memcmp(bytes + 10,
                   (const unsigned char[12]){0x4c, 0x8b, 0xc0, 0x48, 0x8b, 0xd6, 0x48, 0x8b, 0xcf, 0x41, 0xff,
                                             0xd1},
                   12));
    /* The player's "controls something": with 0 it answers yes (U::Player's vtable entry 70e580). */
    uint64_t entry;
    TEST_PATK_READ(0x2b329a8u + PATK_CONTROLLING, 8);
    memcpy(&entry, bytes, 8);
    assert(entry == nt.OptionalHeader.ImageBase + x4_rva(0x70e580u));
    TEST_PATK_READ(0x70e580u, 0x15);
    assert(bytes[9] == 0x84 && bytes[10] == 0xd2 && bytes[11] == 0x75 && bytes[13] == 0xb0 &&
           bytes[14] == 0x01); /* test dl,dl; jne; mov al,1 */
    /* The attacked-by handler's boost question (0x5203f0): the player-faction branch's test of X4's player controlling the
     * attacker (cmp r14,rbx; jne stray; test rsi,rsi; je stray; class 0x6b of the weapon rsi; je stray), then the 7 bytes
     * mov rcx,[rsi+0x318], test rcx,rcx; je stray; mov rax,[rcx]; call [rax+0x80]; test al,al; jne full. The full path
     * scales the boost by xmm8 = 1.0 (set at 0x5204f9), the stray path sets 0.01 unless 0x4f1a10 says the attacker fights. */
    TEST_PATK_READ(0x520609u, 0x38u);
    assert(!memcmp(bytes, (const unsigned char[5]){0x4c, 0x3b, 0xf3, 0x75, 0x33}, 5) &&
           0x52060eu + 0x33u == PATK_BOOST_STRAY);
    assert(!memcmp(bytes + 5, (const unsigned char[5]){0x48, 0x85, 0xf6, 0x74, 0x2e}, 5) &&
           0x520613u + 0x2eu == PATK_BOOST_STRAY);
    assert(bytes[0x0d] == 0xba && bytes[0x0e] == 0x6b && bytes[0x1d] == 0x74 &&
           0x520628u + bytes[0x1e] == PATK_BOOST_STRAY);
    assert(!memcmp(bytes + (PATK_BOOST_SITE - 0x520609u), patk_boost_original, 7) &&
           (PATK_BOOST_SITE & ~15u) == ((PATK_BOOST_SITE + 6) & ~15u));
    {
        const unsigned char *q = bytes + (PATK_BOOST_SITE - 0x520609u) + 7;
        assert(!memcmp(q, (const unsigned char[3]){0x48, 0x85, 0xc9}, 3) && q[3] == 0x74 &&
               0x520634u + q[4] == PATK_BOOST_STRAY);
        assert(!memcmp(q + 5, (const unsigned char[9]){0x48, 0x8b, 0x01, 0xff, 0x90, 0x80, 0, 0, 0}, 9) &&
               q[14] == 0x84 && q[15] == 0xc0 && q[16] == 0x75 && 0x520641u + q[17] == PATK_BOOST_FULL);
    }
    TEST_PATK_READ(0x520665u, 9);
    assert(bytes[0] == 0xf3 && bytes[1] == 0x44 && bytes[2] == 0x0f && bytes[3] == 0x10 && bytes[4] == 0x05);
    {
        int32_t rel;
        memcpy(&rel, bytes + 5, 4);
        float w;
        TEST_PATK_READ_RAW(x4_rva(0x52066eu) + rel, 4);
        memcpy(&w, bytes, 4);
        assert(w > 0.0099f && w < 0.0101f);
    }
    TEST_PATK_READ(0x5204f9u, 9);
    assert(bytes[0] == 0xf3 && bytes[1] == 0x44 && bytes[2] == 0x0f && bytes[3] == 0x10 && bytes[4] == 0x05);
    {
        int32_t rel;
        memcpy(&rel, bytes + 5, 4);
        float w;
        TEST_PATK_READ_RAW(x4_rva(0x520502u) + rel, 4);
        memcpy(&w, bytes, 4);
        assert(w == 1.0f);
    }
    /* The controller classes' "the player's": PlayerShootController yes (0x9c980: mov al,1), Mindless (the lease's) and the
     * bomb launcher's no (0xb38c0: xor al,al). */
    {
        static const struct {
            unsigned vtable, target;
            unsigned char first;
        } answers[] = {{PFIRE_PLAYER_VTABLE, 0x9c980u, 0xb0},
                       {PFIRE_MINDLESS_VTABLE, 0xb38c0u, 0x32},
                       {PFIRE_PLAYER_BOMB_VTABLE, 0xb38c0u, 0x32}};
        for (unsigned i = 0; i < 3; i++) {
            TEST_PATK_READ(answers[i].vtable + PATK_CONTROLLER_PLAYERS, 8);
            memcpy(&entry, bytes, 8);
            assert(entry == nt.OptionalHeader.ImageBase + x4_rva(answers[i].target));
            TEST_PATK_READ(answers[i].target, 3);
            assert(bytes[0] == answers[i].first);
        }
    }
#undef TEST_PATK_READ
    fclose(f);
    puts("pinned native image player attacks: attacked-event poster pins, the decision's bytes and jumps, the player path's post, the player's control predicate, "
         "the relation boost's manual-shot question (bytes, full and stray continuations, weights 1.0 and 0.01, the controller classes' answers) verified");
}
typedef unsigned char *(*test_patk_caller_fn)(void *shooter, void *controlled, void *player);
static void test_pilot_attack(void) {
    test_patk_ship_vt[PATK_IS_CLASS / 8] = (void *)test_patk_ship_is;
    test_patk_room_vt[PATK_IS_CLASS / 8] = (void *)test_patk_room_is;
    test_patk_player_vt[PATK_CONTROLLING / 8] = (void *)test_patk_controls;
    static unsigned char zone[0x100], npc[0x100];
    static test_patk_seat seat[PILOT_SLOTS + 1];
    void *svt = test_patk_ship_vt;
    memcpy(npc, &svt, 8);
    {
        void *z = zone;
        memcpy(npc + 0x70, &z, 8);
    }
    unsigned char *saved_p1 = pslot_p1, *saved_players[PILOT_SLOTS + 1];
    unsigned saved_scope = pstk_scope_slot;
    for (unsigned k = 0; k <= PILOT_SLOTS; k++) {
        saved_players[k] = pslots[k].player;
    }
    /* Slot 1 (the canonical player) and slots 2, 3 and 8 (the user's rule: never only player 2). */
    const unsigned slots[] = {2, 3, PILOT_SLOTS};
    test_patk_seat_make(&seat[1], zone);
    pslot_p1 = seat[1].player;
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        pslots[k].player = NULL;
    }
    for (unsigned i = 0; i < 3; i++) {
        test_patk_seat_make(&seat[slots[i]], zone);
        pslots[slots[i]].player = seat[slots[i]].player;
    }
    test_patk_universe_player = seat[1].player;
    patk_singleton_test = test_patk_singleton;
    pstk_scope_slot = 0;
    /* X4's rule. */
    assert(patk_controlled(seat[1].player) == seat[1].ship && patk_controlled(NULL) == NULL);
    for (unsigned i = 0; i < 3; i++) {
        assert(patk_controlled(seat[slots[i]].player) == seat[slots[i]].ship);
    }
    { /* not seated (the vector empty), seated in another ship's room, and the vector's first entry another ship: none */
        static test_patk_seat odd;
        test_patk_seat_make(&odd, zone);
        odd.vector[1] = NULL;
        assert(!patk_controlled(odd.player));
        odd.vector[1] = odd.ship;
        {
            void *room = seat[2].room;
            memcpy(odd.player + 0x70, &room, 8);
        }
        assert(!patk_controlled(odd.player));
        {
            void *room = odd.room;
            memcpy(odd.player + 0x70, &room, 8);
        }
        odd.vector[0] = seat[3].ship;
        assert(!patk_controlled(odd.player));
        odd.vector[0] = NULL;
        assert(patk_controlled(odd.player) == odd.ship);
        /* a roomless seat: the player's parent is the ship */
        {
            void *ship = odd.ship;
            memcpy(odd.player + 0x70, &ship, 8);
        }
        assert(patk_controlled(odd.player) == odd.ship);
    }
    /* Whose shot. */
    assert(patk_slot_of_ship(seat[1].ship) == 1 && !patk_slot_of_ship(npc) && !patk_slot_of_ship(NULL));
    for (unsigned i = 0; i < 3; i++) {
        assert(patk_slot_of_ship(seat[slots[i]].ship) == slots[i]);
    }
    /* The decision: X4's own answer, a slot's player, nobody. */
    patk_own = patk_group = 0;
    memset((void *)patk_slot, 0, sizeof(patk_slot));
    assert(patk_attacker(seat[1].ship, seat[1].ship, seat[1].player) == seat[1].player && patk_own == 1);
    for (unsigned i = 0; i < 3; i++) {
        const unsigned k = slots[i];
        assert(patk_attacker(seat[k].ship, seat[1].ship, seat[1].player) == seat[k].player &&
               patk_slot[k] == 1);
    }
    assert(!patk_attacker(npc, seat[1].ship, seat[1].player) &&
           patk_group == 1); /* an NPC: the attacked-by path */
    assert(!patk_attacker(seat[2].ship, NULL, NULL) &&
           patk_group == 2); /* no player (loading): X4's answer */
    /* Inside slot 3's scope the singleton is P_3: X4 answers slot 3 itself, slot 1's shot goes to P_1, slot 8's to P_8. */
    pstk_scope_slot = 3;
    test_patk_universe_player = seat[3].player;
    assert(patk_attacker(seat[3].ship, seat[3].ship, seat[3].player) == seat[3].player && patk_own == 2);
    assert(patk_attacker(seat[1].ship, seat[3].ship, seat[3].player) == seat[1].player && patk_slot[1] == 1);
    assert(patk_attacker(seat[PILOT_SLOTS].ship, seat[3].ship, seat[3].player) == seat[PILOT_SLOTS].player &&
           patk_slot[PILOT_SLOTS] == 2);
    assert(patk_slot_of_ship(seat[1].ship) == 1); /* slot 1's player is the latched one, not the singleton */
    pstk_scope_slot = 0;
    test_patk_universe_player = seat[1].player;
    /* Without the slot module (no P_k, nothing latched) slot 1 is the singleton and nobody else shoots as a player. */
    {
        unsigned char *p1 = pslot_p1;
        pslot_p1 = NULL;
        unsigned char *p2 = pslots[2].player;
        pslots[2].player = NULL;
        assert(patk_slot_of_ship(seat[1].ship) == 1 && !patk_slot_of_ship(seat[2].ship));
        assert(!patk_attacker(seat[2].ship, seat[1].ship, seat[1].player));
        pslot_p1 = p1;
        pslots[2].player = p2;
    }
    /* Arming on the fake image: refused without the pins and with foreign site bytes; then the CAS. */
    DWORD protection;
    assert(VirtualProtect(X4P(0x520000u), 0x1000, PAGE_EXECUTE_READWRITE, &protection));
    assert(VirtualProtect(X4P(PATK_POST), 16, PAGE_EXECUTE_READWRITE, &protection));
    thunk_absolute_jump(X4P(PATK_POST), (void *)test_patk_native_post);
    assert(VirtualProtect(X4P(0x6d0000u), 0x1000, PAGE_EXECUTE_READWRITE, &protection));
    {
        int32_t rel = X4D(PATK_POST, PATK_OWNER_SITE + 5);
        X4P(PATK_OWNER_SITE)[0] = 0xe8;
        memcpy(X4P(PATK_OWNER_SITE) + 1, &rel, 4);
    }
    memcpy(X4P(PATK_SITE), patk_site_original, 10);
    memcpy(X4P(PATK_BOOST_SITE), patk_boost_original, 7);
    memcpy(X4P(PATK_OWNER_CALL), patk_owner_call_original, 6);
    memcpy(X4P(PATK_REL_ADD_SITE), patk_rel_add_original, 5);
    memcpy(X4P(PATK_REL_SET_SITE), patk_rel_set_original, 5);
    memcpy(X4P(PATK_CLAIM_SITE), patk_claim_original, 6);
    memcpy(X4P(PATK_CLAIM_PILOT_SITE), patk_claim_pilot_original, 10);
    {
        int32_t rel = X4D(PATK_POST, PATK_POST_SITE + 5);
        X4P(PATK_POST_SITE)[0] = 0xe8;
        memcpy(X4P(PATK_POST_SITE) + 1, &rel, 4);
    }
    patk_installed = patk_done = patk_restored = 0;
    patk_stage = "off";
    patk_pins_checked = 0;
    assert(!patk_arm() && patk_pins_checked == -1 && !strcmp(patk_stage, "pins") && !patk_installed);
    patk_pins_checked = 1;
    X4P(PATK_SITE + 3)[0] ^= 1;
    assert(!patk_arm() && !strcmp(patk_stage, "pins"));
    X4P(PATK_SITE + 3)[0] ^= 1;
    /* X4's two continuations as stand-ins. The player path posts as X4's does (rcx the player rbp, rdx an event - here rdi,
     * the time in xmm2, r9b 1) through the post call kept at its own address, then returns rbp; the attacked-by path
     * returns 0; both put back what the caller pushed. */
    static const unsigned char player_path[] = {0x48, 0x83, 0xec, 0x20, 0x48, 0x89, 0xe9, 0x48,
                                                0x89, 0xfa, 0x0f, 0x57, 0xd2, 0x41, 0xb1, 0x01,
                                                0xe9, 0x29, 0,    0,    0}; /* ...; jmp the post call */
    static const unsigned char after_post[] = {0xeb, 0x3f}; /* jmp 0x520200 */
    static const unsigned char tail[] = {
            0x48, 0x83, 0xc4, 0x20, 0x48, 0x89,
            0xe8, 0x5f, 0x5e, 0x5d, 0xc3}; /* add rsp,0x20; mov rax,rbp; pop..; ret */
    static const unsigned char group_path[] = {0x31, 0xc0, 0x5f, 0x5e,
                                               0x5d, 0xc3}; /* xor eax,eax; pop rdi; pop rsi; pop rbp; ret */
    assert(PATK_PLAYER_PATH + sizeof(player_path) == 0x520191u && 0x520191u + 0x29u == PATK_POST_SITE);
    memcpy(X4P(PATK_PLAYER_PATH), player_path, sizeof(player_path));
    memcpy(X4P(PATK_POST_SITE) + 5, after_post, sizeof(after_post));
    memcpy(X4P(0x520200u), tail, sizeof(tail));
    memcpy(X4P(PATK_GROUP_PATH), group_path, sizeof(group_path));
    {
        unsigned char other[5] = {0xe8, 1, 2, 3, 4}, keep[5];
        memcpy(keep, X4P(PATK_POST_SITE), 5);
        memcpy(X4P(PATK_POST_SITE), other, 5);
        assert(!patk_arm() && !strcmp(patk_stage, "pins"));
        memcpy(X4P(PATK_POST_SITE), keep, 5);
    } /* a foreign post call: refused */
    assert(patk_arm() && patk_installed && patk_done && patk_owned() && patk_check() && patk_state() == 1 &&
           patk_stub_intact());
    assert(patk_arm()); /* again: already ours */
    {
        int32_t rel;
        memcpy(&rel, X4P(PATK_SITE) + 1, 4);
        assert(X4P(PATK_SITE)[0] == 0xe9 && X4P(PATK_SITE) + 5 + rel == patk_page);
    }
    assert(!memcmp(X4P(PATK_SITE) + 5, patk_site_original + 5, 5));
    {
        int32_t rel;
        memcpy(&rel, X4P(PATK_POST_SITE) + 1, 4);
        assert(X4P(PATK_POST_SITE)[0] == 0xe8 && X4P(PATK_POST_SITE) + 5 + rel == patk_page + PATK_POST_STUB);
    }
    {
        int32_t rel;
        memcpy(&rel, X4P(PATK_OWNER_SITE) + 1, 4);
        assert(X4P(PATK_OWNER_SITE)[0] == 0xe8 &&
               X4P(PATK_OWNER_SITE) + 5 + rel == patk_page + PATK_OWNER_STUB);
    }
    /* A caller with X4's registers at the site: push rbp, rsi, rdi (the stack as in 51ff10's body, 16-aligned); rsi the
     * shooter, rdi the singleton's controlled ship, rbp the singleton; jump to the site. */
    unsigned char *code = VirtualAlloc(NULL, 0x1000, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
    assert(code);
    {
        unsigned n = 0;
        const unsigned char head[] = {0x55, 0x56, 0x57, 0x48, 0x89, 0xce, 0x48,
                                      0x89, 0xd7, 0x4c, 0x89, 0xc5, 0x48, 0xb8};
        memcpy(code, head, sizeof(head));
        n = sizeof(head);
        unsigned char *site = X4P(PATK_SITE);
        memcpy(code + n, &site, 8);
        n += 8;
        code[n++] = 0xff;
        code[n++] = 0xe0; /* jmp rax */
        FlushInstructionCache(GetCurrentProcess(), code, n);
    }
    test_patk_caller_fn call = (test_patk_caller_fn)(void *)code;
    const LONG64 own = patk_own, group = patk_group;
    patk_told_test = test_patk_told;
    /* slot 1's shot: X4's post on P_1 alone */
    test_patk_call_count = 0;
    assert(call(seat[1].ship, seat[1].ship, seat[1].player) == seat[1].player && patk_own == own + 1);
    assert(test_patk_call_count == 1 && test_patk_calls[0].what == 2 &&
           test_patk_calls[0].source == seat[1].player && test_patk_calls[0].event == seat[1].ship &&
           !patk_told);
    /* slot k's shot: the scripts nobody owns in slot k's scope first, then X4's post on P_k */
    for (unsigned i = 0; i < 3; i++) {
        const unsigned k = slots[i];
        const LONG64 before = patk_slot[k];
        test_patk_call_count = 0;
        assert(call(seat[k].ship, seat[1].ship, seat[1].player) == seat[k].player &&
               patk_slot[k] == before + 1);
        assert(test_patk_call_count == 2 && test_patk_calls[0].what == 1 && test_patk_calls[0].slot == k &&
               test_patk_calls[0].event == seat[1].ship && test_patk_calls[1].what == 2 &&
               test_patk_calls[1].source == seat[k].player && patk_told == (LONG64)i + 1);
    }
    test_patk_call_count = 0;
    assert(!call(npc, seat[1].ship, seat[1].player) && patk_group == group + 1 &&
           !test_patk_call_count); /* no post at all */
    assert(!call(seat[2].ship, NULL, NULL) && patk_group == group + 2 && !test_patk_call_count);
    /* The player-owned attacker's post (Object::vfunc126): the attacker's ID at +0x28. Slots 2, 3 and 8: to P_k through its
     * scope first; slot 1 or an NPC fleet ship: X4's post on the universe player as it was. */
    {
        unsigned char event[0x30];
        for (unsigned i = 0; i < 3; i++) {
            const unsigned k = slots[i];
            memset(event, 0, sizeof(event));
            memcpy(event + 0x28, seat[k].ship + 8, 8);
            test_patk_call_count = 0;
            patk_owner_post(seat[1].player, event, 1.0, 1);
            assert(test_patk_call_count == 2 && test_patk_calls[0].what == 1 &&
                   test_patk_calls[0].slot == k && test_patk_calls[0].event == event &&
                   test_patk_calls[1].what == 2 && test_patk_calls[1].source == seat[k].player &&
                   patk_owner_posts == (LONG64)i + 1);
        }
        memset(event, 0, sizeof(event));
        memcpy(event + 0x28, seat[1].ship + 8, 8);
        test_patk_call_count = 0;
        patk_owner_post(seat[1].player, event, 1.0, 1);
        assert(test_patk_call_count == 1 && test_patk_calls[0].what == 2 &&
               test_patk_calls[0].source == seat[1].player && patk_owner_posts == 3);
        memcpy(event + 0x28, npc + 8, 8);
        test_patk_call_count = 0;
        patk_owner_post(seat[1].player, event, 1.0, 1);
        assert(test_patk_call_count == 1 && test_patk_calls[0].source == seat[1].player &&
               patk_owner_posts == 3);
        /* slot 2 off its seat (the vector empty): the universe player's post */
        seat[2].vector[1] = NULL;
        memcpy(event + 0x28, seat[2].ship + 8, 8);
        test_patk_call_count = 0;
        patk_owner_post(seat[1].player, event, 1.0, 1);
        assert(test_patk_call_count == 1 && test_patk_calls[0].source == seat[1].player);
        seat[2].vector[1] = seat[2].ship;
    }
    /* Own companies: vfunc126's owner call answers X4's player faction for an attacker of a slot's own company and the
     * post then goes to that slot's player (another ship of the company: P_k too); coop and NPC owners stay X4's. */
    {
        int32_t rel;
        memcpy(&rel, X4P(PATK_OWNER_CALL) + 1, 4);
        assert(X4P(PATK_OWNER_CALL)[0] == 0xe8 &&
               X4P(PATK_OWNER_CALL) + 5 + rel == patk_page + PATK_OWNER_ANSWER_STUB &&
               X4P(PATK_OWNER_CALL + 5)[0] == 0x90);
        static unsigned char player_faction[0x40], pool2[0x40], pool3[0x40], pool8[0x40], terran[0x40],
                fleet3[0x100], event[0x30];
        test_patk_cell_value = player_faction;
        patk_cell_test = test_patk_cell;
        test_patk_owner_of[0].object = seat[1].ship;
        test_patk_owner_of[0].owner = player_faction;
        test_patk_owner_of[1].object = seat[2].ship;
        test_patk_owner_of[1].owner = pool2;
        test_patk_owner_of[2].object = seat[3].ship;
        test_patk_owner_of[2].owner = pool3;
        test_patk_owner_of[3].object = seat[PILOT_SLOTS].ship;
        test_patk_owner_of[3].owner = pool8;
        test_patk_owner_of[4].object = npc;
        test_patk_owner_of[4].owner = terran;
        test_patk_owner_of[5].object = fleet3;
        test_patk_owner_of[5].owner = pool3;
        test_patk_owner_count = 6;
        pilot_slot saved_pilot[PILOT_SLOTS];
        const unsigned saved_count = pilot_slot_count;
        memcpy(saved_pilot, pilot_slots, sizeof(saved_pilot));
        memset(pilot_slots, 0, sizeof(pilot_slots));
        pilot_slot_count = PILOT_SLOTS;
        for (unsigned k = 1; k <= PILOT_SLOTS; k++) {
            pilot_slots[k - 1].object = seat[k].ship;
        }
        patk_owner_test = test_patk_owner;
        assert(patk_owner_answer(seat[1].ship) == player_faction &&
               !patk_owner_slot); /* slot 1 / coop: X4's own */
        assert(patk_owner_answer(npc) == terran && !patk_owner_slot); /* an NPC: X4's own */
        assert(patk_owner_answer(seat[2].ship) == player_faction && patk_owner_slot == 2 &&
               patk_company[2] == 1);
        assert(patk_owner_answer(seat[PILOT_SLOTS].ship) == player_faction && patk_owner_slot == PILOT_SLOTS);
        assert(patk_owner_answer(fleet3) == player_faction && patk_owner_slot == 3 &&
               patk_company[3] == 1); /* slot 3's fleet ship */
        /* the post that follows: slot 3's fleet ship's attack goes to P_3 through its scope; the slot is used once */
        patk_told_test = test_patk_told;
        memset(event, 0, sizeof(event));
        {
            uint64_t id = 0x7777;
            memcpy(event + 0x28, &id, 8);
        }
        test_patk_call_count = 0;
        patk_owner_post(seat[1].player, event, 1.0, 1);
        assert(test_patk_call_count == 2 && test_patk_calls[0].what == 1 && test_patk_calls[0].slot == 3 &&
               test_patk_calls[1].source == seat[3].player && patk_fleet_posts == 1 && !patk_owner_slot);
        test_patk_call_count = 0;
        patk_owner_post(seat[1].player, event, 1.0, 1);
        assert(test_patk_call_count == 1 && test_patk_calls[0].source == seat[1].player &&
               patk_fleet_posts == 1);
        /* the shared scripts hear slot k's attack with slot k's own faction as the player faction (factions mode), and
         * X4's own afterwards; coop (slot k's faction the player faction): nothing changes */
        {
            void *(*of)(unsigned) = mpp_faction_of;
            void *volatile *(*cellf)(void) = mpp_faction_cell;
            mpp_faction_of = test_patk_faction_of;
            mpp_faction_cell = test_patk_faction_cell;
            test_patk_mpp_cell = test_patk_player_faction;
            const unsigned ks[] = {2, 3, PILOT_SLOTS};
            for (unsigned i = 0; i < 3; i++) {
                test_patk_call_count = 0;
                test_patk_told_faction = NULL;
                patk_post(seat[ks[i]].player, event, 1.0, 1);
                assert(test_patk_told_faction == test_patk_pool[ks[i]] &&
                       test_patk_mpp_cell == test_patk_player_faction && patk_faction == (LONG64)i + 1);
            }
            mpp_faction_of = test_patk_faction_of;
            test_patk_call_count = 0;
            test_patk_told_faction = NULL;
            {
                void *saved = test_patk_mpp_cell;
                test_patk_mpp_cell = test_patk_pool[2];
                patk_post(seat[2].player, event, 1.0, 1); /* coop: already its faction */
                assert(test_patk_told_faction == test_patk_pool[2] && patk_faction == 3);
                test_patk_mpp_cell = saved;
            }
            mpp_faction_of = of;
            mpp_faction_cell = cellf;
            patk_told -= 4;
            patk_faction = 0;
            mpp_faction_swaps = mpp_faction_same = mpp_faction_changed = 0;
        }
        /* The reputation an attack costs: add_/set_faction_relation through the page, inside slot k's faction scope player 1's
         * faction is slot k's (either side), outside and for other factions X4's own arguments. */
        {
            int32_t rel;
            memcpy(&rel, X4P(PATK_REL_ADD_SITE) + 1, 4);
            assert(X4P(PATK_REL_ADD_SITE)[0] == 0xe8 &&
                   X4P(PATK_REL_ADD_SITE) + 5 + rel == patk_page + PATK_REL_ADD_STUB);
            memcpy(&rel, X4P(PATK_REL_SET_SITE) + 1, 4);
            assert(X4P(PATK_REL_SET_SITE)[0] == 0xe8 &&
                   X4P(PATK_REL_SET_SITE) + 5 + rel == patk_page + PATK_REL_SET_STUB);
            patk_rel_add_test = test_patk_rel_add;
            patk_rel_set_test = test_patk_rel_set;
            static unsigned char lawfaction[0x40];
            const unsigned ks[] = {2, 3, PILOT_SLOTS};
            for (unsigned i = 0; i < 3; i++) {
                const unsigned k = ks[i];
                mpp_faction_open = k;
                mpp_faction_saved = test_patk_player_faction;
                mpp_faction_put = test_patk_pool[k];
                /* called as X4 calls it: through the page's stub */
                ((patk_rel_add_fn)(void *)(patk_page + PATK_REL_ADD_STUB))(test_patk_player_faction,
                                                                           lawfaction, -0.01f, 7);
                assert(test_patk_rel.faction == test_patk_pool[k] && test_patk_rel.other == lawfaction &&
                       test_patk_rel.value == -0.01f && test_patk_rel.reason == 7 &&
                       test_patk_rel.kind == 1 && patk_relations[k] == 1);
                ((patk_rel_set_fn)(void *)(patk_page + PATK_REL_SET_STUB))(
                        lawfaction, test_patk_player_faction, 0.5f, 3, 1);
                assert(test_patk_rel.faction == lawfaction && test_patk_rel.other == test_patk_pool[k] &&
                       test_patk_rel.flag == 1 && test_patk_rel.kind == 2 && patk_relations[k] == 2);
                patk_rel_add(lawfaction, test_patk_pool[2], 0.1f, 1);
                assert(test_patk_rel.faction == lawfaction && test_patk_rel.other == test_patk_pool[2] &&
                       patk_relations[k] == 2);
            }
            mpp_faction_open = 0;
            test_patk_mpp_cell = test_patk_player_faction;
            patk_true_cell_test = test_patk_faction_cell;
            patk_rel_add(test_patk_player_faction, lawfaction, 0.1f,
                         1); /* no scope: player 1's own, counted as such */
            assert(test_patk_rel.faction == test_patk_player_faction && patk_relations[2] == 1 + 1 &&
                   patk_relations[1] == 1);
            patk_rel_add(lawfaction, test_patk_pool[3], 0.1f, 1);
            assert(patk_relations[1] == 1);
            patk_true_cell_test = NULL;
            mpp_faction_saved = mpp_faction_put = NULL;
            patk_rel_add_test = NULL;
            patk_rel_set_test = NULL;
            memset((void *)patk_relations, 0, sizeof(patk_relations));
        }
        /* A ship claimed for X4's player faction by slot k's player entity is slot k's company's, claimed inside slot k's
         * faction scope (the cell holds slot k's faction during the call); player 1's, an NPC pilot's or another
         * faction's claim stays X4's; coop (slot k's company the player faction) too. */
        {
            int32_t rel;
            memcpy(&rel, X4P(PATK_CLAIM_SITE) + 1, 4);
            assert(X4P(PATK_CLAIM_SITE)[0] == 0xe8 &&
                   X4P(PATK_CLAIM_SITE) + 5 + rel == patk_page + PATK_CLAIM_STUB &&
                   X4P(PATK_CLAIM_SITE + 5)[0] == 0x90);
            {
                unsigned char *at = NULL;
                memcpy(&at, X4P(PATK_CLAIM_PILOT_SITE) + 2, 8);
                assert(X4P(PATK_CLAIM_PILOT_SITE)[0] == 0x49 && X4P(PATK_CLAIM_PILOT_SITE + 1)[0] == 0xb9 &&
                       at == patk_page + PATK_CLAIM_STUB);
            }
            static void *ship_vt[PATK_CLAIM_SLOT / 8 + 1];
            static unsigned char target[0x40], npc_pilot[0x40], other[0x40];
            ship_vt[PATK_CLAIM_SLOT / 8] = (void *)test_patk_claimed;
            {
                void *vt = ship_vt;
                memcpy(target, &vt, 8);
            }
            void *(*of)(unsigned) = mpp_faction_of;
            void *volatile *(*cellf)(void) = mpp_faction_cell;
            mpp_faction_of = test_patk_faction_of;
            mpp_faction_cell = test_patk_faction_cell;
            test_patk_mpp_cell = test_patk_player_faction;
            patk_slot_faction_test = test_patk_faction_of;
            patk_true_cell_test = test_patk_faction_cell;
            const unsigned ks[] = {2, 3, PILOT_SLOTS};
            for (unsigned i = 0; i < 3; i++) {
                const unsigned k = ks[i];
                ((patk_claim_fn)(void *)(patk_page + PATK_CLAIM_STUB))(target, seat[k].player,
                                                                       test_patk_player_faction);
                assert(test_patk_claim.ship == target && test_patk_claim.pilot == seat[k].player &&
                       test_patk_claim.faction == test_patk_pool[k] &&
                       test_patk_claim.cell == test_patk_pool[k] &&
                       test_patk_mpp_cell == test_patk_player_faction && patk_claims[k] == 1);
            }
            patk_claim(target, seat[1].player, test_patk_player_faction); /* player 1 */
            assert(test_patk_claim.faction == test_patk_player_faction &&
                   test_patk_claim.cell == test_patk_player_faction);
            patk_claim(target, npc_pilot, test_patk_player_faction); /* an NPC pilot */
            assert(test_patk_claim.faction == test_patk_player_faction);
            patk_claim(target, seat[2].player, other); /* for another faction */
            assert(test_patk_claim.faction == other && patk_claims[2] == 1);
            test_patk_claim_coop = 1;
            patk_claim(target, seat[2].player, test_patk_player_faction); /* coop */
            assert(test_patk_claim.faction == test_patk_player_faction && patk_claims[2] == 1);
            test_patk_claim_coop = 0;
            mpp_faction_of = of;
            mpp_faction_cell = cellf;
            patk_slot_faction_test = NULL;
            patk_true_cell_test = NULL;
            memset((void *)patk_claims, 0, sizeof(patk_claims));
            mpp_faction_swaps = mpp_faction_same = mpp_faction_changed = 0;
        }
        /* coop: the slots' ships are the player faction's: nothing remembered */
        test_patk_owner_of[1].owner = player_faction;
        assert(patk_owner_answer(seat[2].ship) == player_faction && !patk_owner_slot && patk_company[2] == 1);
        patk_owner_test = NULL;
        test_patk_owner_count = 0;
        patk_cell_test = NULL;
        memcpy(pilot_slots, saved_pilot, sizeof(saved_pilot));
        pilot_slot_count = saved_count;
        patk_owner_calls -= 2;
        patk_told -= 1;
        patk_fleet_posts = 0;
        memset((void *)patk_company, 0, sizeof(patk_company));
    }
    patk_told_test = NULL;
    /* The relation boost's question (0x520628) through the real stub: a caller with X4's registers there (rsi the weapon, rbx
     * the attacker, rsp 16-aligned) jumps to the site; stand-ins for the full path (1) and the stray path (0). */
    {
        static const unsigned char full[] = {
                0xb8, 1,    0,    0,    0,    0x48,
                0x83, 0xc4, 0x08, 0x5e, 0x5b, 0xc3}; /* mov eax,1; add rsp,8; pop rsi; pop rbx; ret */
        static const unsigned char stray[] = {0x31, 0xc0, 0x48, 0x83, 0xc4, 0x08, 0x5e, 0x5b, 0xc3};
        memcpy(X4P(PATK_BOOST_FULL), full, sizeof(full));
        memcpy(X4P(PATK_BOOST_STRAY), stray, sizeof(stray));
        {
            int32_t rel;
            memcpy(&rel, X4P(PATK_BOOST_SITE) + 1, 4);
            assert(X4P(PATK_BOOST_SITE)[0] == 0xe9 &&
                   X4P(PATK_BOOST_SITE) + 5 + rel == patk_page + PATK_BOOST_STUB &&
                   X4P(PATK_BOOST_SITE + 5)[0] == 0x90 && X4P(PATK_BOOST_SITE + 6)[0] == 0x90);
        }
        unsigned char *boost_code = code + 0x100;
        unsigned n = 0;
        const unsigned char head[] = {
                0x53, 0x56, 0x48, 0x83, 0xec, 0x08, 0x48,
                0x89, 0xce, 0x48, 0x89, 0xd3, 0x48, 0xb8}; /* push rbx,rsi; sub rsp,8; rsi=rcx; rbx=rdx */
        memcpy(boost_code, head, sizeof(head));
        n = sizeof(head);
        unsigned char *site = X4P(PATK_BOOST_SITE);
        memcpy(boost_code + n, &site, 8);
        n += 8;
        boost_code[n++] = 0xff;
        boost_code[n++] = 0xe0;
        FlushInstructionCache(GetCurrentProcess(), boost_code, n);
        typedef int (*boost_fn)(void *weapon, void *attacker);
        boost_fn ask = (boost_fn)(void *)boost_code;
        static void *player_vt[0x90 / 8], *other_vt[0x90 / 8];
        player_vt[PATK_CONTROLLER_PLAYERS / 8] = (void *)test_patk_controls_yes;
        other_vt[PATK_CONTROLLER_PLAYERS / 8] = (void *)test_patk_controls_no;
        static unsigned char weapon[PILOT_SLOTS + 2][0x400], controller[PILOT_SLOTS + 2][0x100];
        pilot_slot saved_pilot[PILOT_SLOTS];
        pfire_slot saved_fire[PILOT_SLOTS];
        const unsigned saved_count = pilot_slot_count;
        memcpy(saved_pilot, pilot_slots, sizeof(saved_pilot));
        memcpy(saved_fire, pfire_slots, sizeof(saved_fire));
        memset(pilot_slots, 0, sizeof(pilot_slots));
        memset(pfire_slots, 0, sizeof(pfire_slots));
        pilot_slot_count = PILOT_SLOTS;
        const uintptr_t mindless = (uintptr_t)(X4P(PFIRE_MINDLESS_VTABLE));
        for (unsigned k = 1; k <= PILOT_SLOTS;
             k++) { /* each slot's ship with one leased gun, the lease's Mindless controller on it */
            unsigned char *w = weapon[k], *c = controller[k];
            memset(w, 0, 0x400);
            memset(c, 0, 0x100);
            memcpy(c, &mindless, 8);
            memcpy(w + PATK_WEAPON_CONTROLLER, &c, 8);
            pilot_slots[k - 1].object = seat[k].ship;
            pfire_slots[k - 1].leased = 1;
            pfire_slots[k - 1].count = 1;
            pfire_slots[k - 1].guns[0].object = w;
            pfire_slots[k - 1].guns[0].controller = c;
        }
        patk_stray = 0;
        memset((void *)patk_boost, 0, sizeof(patk_boost));
        const unsigned tested[] = {1, 2, 3, PILOT_SLOTS};
        for (unsigned i = 0; i < 4; i++) {
            const unsigned k = tested[i];
            assert(ask(weapon[k], seat[k].ship) == 1 && patk_boost[k] == 1);
        }
        assert(ask(weapon[2], seat[3].ship) == 0 &&
               patk_stray == 1); /* slot 2's gun, slot 3's ship: not that slot's lease */
        {
            unsigned char *w = weapon[PILOT_SLOTS + 1], *c = controller[PILOT_SLOTS + 1];
            memset(w, 0, 0x400);
            memset(c, 0, 0x100);
            memcpy(c, &mindless, 8);
            memcpy(w + PATK_WEAPON_CONTROLLER, &c, 8);
            assert(ask(w, seat[2].ship) == 0 && patk_stray == 2); /* an AI <shoot>'s Mindless, not leased */
            void *ovt = other_vt;
            memcpy(c, &ovt, 8);
            assert(ask(w, seat[2].ship) == 0 && patk_stray == 3); /* another class answers no */
            void *pvt = player_vt;
            memcpy(c, &pvt, 8);
            assert(ask(w, seat[2].ship) == 1 && patk_boost[0] == 1); /* X4's player controller: X4's yes */
            memset(w + PATK_WEAPON_CONTROLLER, 0, 8);
            assert(ask(w, seat[2].ship) == 0 && patk_stray == 4);
        } /* no controller */
        pfire_slots[1].leased = 0;
        assert(ask(weapon[2], seat[2].ship) == 0 && patk_stray == 5);
        pfire_slots[1].leased = 1; /* lease ended */
        {
            unsigned char *c = controller[3];
            pfire_slots[2].guns[0].controller = controller[4];
            assert(ask(weapon[3], seat[3].ship) == 0 && patk_stray == 6);
            pfire_slots[2].guns[0].controller = c;
        } /* the gun's controller is no longer the lease's */
        assert(patk_boost[1] == 1 && patk_boost[2] == 1 && patk_boost[3] == 1 && patk_boost[4] == 0 &&
               patk_boost[PILOT_SLOTS] == 1);
        memcpy(pilot_slots, saved_pilot, sizeof(saved_pilot));
        memcpy(pfire_slots, saved_fire, sizeof(saved_fire));
        pilot_slot_count = saved_count;
        patk_stray = 0;
        memset((void *)patk_boost, 0, sizeof(patk_boost));
    }
    char status[512];
    assert(patk_status(status, sizeof(status)) &&
           strstr(status, "attacks=armed own=1 group=2 told=6 unscoped=0 owner=3 slots=0/1/1/0/0/0/0/1"));
    assert(strstr(status, " boosts=0/0/0/0/0/0/0/0/0 stray=0 owner_calls=6 owner_last=") &&
           patk_owner_calls == 6);
    /* A changed site or stub stops the gate (240); restore puts the bytes back. */
    X4P(PATK_SITE + 2)[0] ^= 1;
    assert(!patk_check() && !strcmp(patk_stage, "site_changed"));
    X4P(PATK_SITE + 2)[0] ^= 1;
    patk_failures = 0;
    assert(patk_check());
    {
        int32_t rel;
        memcpy(&rel, X4P(PATK_POST_SITE) + 1, 4);
        rel ^= 1;
        memcpy(X4P(PATK_POST_SITE) + 1, &rel, 4);
        assert(!patk_check() && !strcmp(patk_stage, "site_changed"));
        rel ^= 1;
        memcpy(X4P(PATK_POST_SITE) + 1, &rel, 4);
        patk_failures = 0;
    }
    {
        int32_t rel;
        memcpy(&rel, X4P(PATK_OWNER_SITE) + 1, 4);
        rel ^= 1;
        memcpy(X4P(PATK_OWNER_SITE) + 1, &rel, 4);
        assert(!patk_check() && !strcmp(patk_stage, "site_changed"));
        rel ^= 1;
        memcpy(X4P(PATK_OWNER_SITE) + 1, &rel, 4);
        patk_failures = 0;
    }
    assert(patk_check());
    X4P(PATK_BOOST_SITE + 5)[0] ^= 1;
    assert(!patk_check() && !strcmp(patk_stage, "site_changed"));
    X4P(PATK_BOOST_SITE + 5)[0] ^= 1;
    patk_failures = 0;
    assert(patk_check());
    patk_restore();
    assert(!patk_installed && patk_restored && !memcmp(X4P(PATK_SITE), patk_site_original, 10) &&
           patk_check() && patk_state() == 0);
    assert(!memcmp(X4P(PATK_BOOST_SITE), patk_boost_original, 7) &&
           !memcmp(X4P(PATK_OWNER_CALL), patk_owner_call_original, 6));
    assert(!memcmp(X4P(PATK_REL_ADD_SITE), patk_rel_add_original, 5) &&
           !memcmp(X4P(PATK_REL_SET_SITE), patk_rel_set_original, 5) &&
           !memcmp(X4P(PATK_CLAIM_SITE), patk_claim_original, 6) &&
           !memcmp(X4P(PATK_CLAIM_PILOT_SITE), patk_claim_pilot_original, 10));
    /* Reset to default off. */
    VirtualFree(code, 0, MEM_RELEASE);
    memset(X4P(0x520000u), 0, 0x1000);
    memset(X4P(0x6d0000u), 0, 0x1000);
    memset(X4P(PATK_POST), 0, 16);
    patk_pins_checked = 0;
    patk_stage = "off";
    patk_restored = 0;
    patk_singleton_test = NULL;
    patk_own = patk_group = patk_told = patk_unscoped = patk_owner_posts = patk_failures = 0;
    memset((void *)patk_slot, 0, sizeof(patk_slot));
    patk_owner_calls = patk_owner_last = 0;
    memset(X4P(PATK_OWNER_CALL), 0, 6);
    memset(X4P(0xbda000u), 0, 0x1000);
    memset(X4P(0xbbe000u), 0, 0x1000);
    pslot_p1 = saved_p1;
    pstk_scope_slot = saved_scope;
    for (unsigned k = 0; k <= PILOT_SLOTS; k++) {
        pslots[k].player = saved_players[k];
    }
    printf("player attacks: X4's controlled-ship rule for slots 1, 2, 3 and %u, whose shot, the poster's decision (own, slot, "
           "inside a scope, nobody), the stub from X4's registers, slot k's post through its scope first, the player-owned attacker's post to its player, "
           "the relation boost's manual shot for every slot's leased gun (stray otherwise), arm, tick check and restore tests PASS\n",
           PILOT_SLOTS);
}
