/* A slot's player's room at inroom (players/slots/pilot_room_attention.h): planted players of slots 2, 3 and 8, their rooms and
 * ships on the test image. The rule (a seated slot's room, a room further up, an unseated player, another room, a room
 * X4 already has at inroom), the pass (recompute below inroom only, a room X4 does not recompute, a parent that is no
 * room), the status, and the hook refused on bytes that are not X4's. */
/* Both passes use the same synthetic room callbacks. */
typedef void *test_prat_object;
static struct {
    int32_t level;
    unsigned calls;
    test_prat_object last;
} prat_test = {.level = 9};
static int32_t test_prat_compute(test_prat_object room) {
    (void)room;
    return prat_test.level;
}
static void test_prat_set(test_prat_object component, int level) {
    assert(level == 1);
    ++prat_test.calls;
    prat_test.last = component;
}
static void test_prat_pointer(unsigned char *at, const void *value) {
    memcpy(at, &value, 8);
}
static void test_pilot_room_attention(void) {
    _Alignas(16) static unsigned char players[3][0x200]; /* slots 2, 3, 8 */
    _Alignas(16) static unsigned char
            rooms[4][0x200]; /* slot 2's cockpit, slot 3's control room, slot 8's room, another */
    _Alignas(16) static unsigned char inner[0x200]; /* a room inside slot 8's room (slot 8 sits there) */
    _Alignas(16) static unsigned char ships[3][0x200];
    static const unsigned slots[3] = {2, 3, PILOT_SLOTS};
    unsigned char *const saved_base = pnat_base;
    pslot_slot saved[3];
    for (unsigned i = 0; i < 3; i++) {
        saved[i] = pslots[slots[i]];
    }
    memset(players, 0, sizeof(players));
    memset(rooms, 0, sizeof(rooms));
    memset(inner, 0, sizeof(inner));
    memset(ships, 0, sizeof(ships));
    pnat_base = image;
    /* The world: P_2 in its cockpit, P_3 in a control room, P_8 in a room inside a room; each room in its ship. */
    test_prat_pointer(rooms[0], X4P(prat_vtables[1])); /* U::Cockpit */
    test_prat_pointer(rooms[1], X4P(prat_vtables[2])); /* U::ControlRoom */
    test_prat_pointer(rooms[2], X4P(prat_vtables[0])); /* U::Room */
    test_prat_pointer(rooms[3], X4P(prat_vtables[0]));
    test_prat_pointer(inner, X4P(prat_vtables[0]));
    test_prat_pointer(rooms[0] + PRAT_PARENT, ships[0]);
    test_prat_pointer(rooms[1] + PRAT_PARENT, ships[1]);
    test_prat_pointer(rooms[2] + PRAT_PARENT, ships[2]);
    test_prat_pointer(rooms[3] + PRAT_PARENT, ships[2]);
    test_prat_pointer(inner + PRAT_PARENT, rooms[2]);
    test_prat_pointer(players[0] + PRAT_PARENT, rooms[0]);
    test_prat_pointer(players[1] + PRAT_PARENT, rooms[1]);
    test_prat_pointer(players[2] + PRAT_PARENT, inner);
    for (unsigned i = 0; i < 3; i++) {
        memset(&pslots[slots[i]], 0, sizeof(pslot_slot));
        pslots[slots[i]].player = players[i];
        pslots[slots[i]].seated = 1;
    }
    prat_compute_override = test_prat_compute;
    prat_set_override = test_prat_set;
    prat_reset();
    prat_why = "-"; /* an earlier test may have run the seat's install with the option off */
    prat_failed_rva = 0;
    /* The rule: a seated slot's own room and a room further up are inroom; another room and the ship keep X4's answer. */
    prat_test.level = 9;
    assert(prat_room_attention(rooms[0]) == PRAT_INROOM && prat_holder(rooms[0]) == 2);
    assert(prat_room_attention(rooms[1]) == PRAT_INROOM && prat_holder(rooms[1]) == 3);
    assert(prat_room_attention(inner) == PRAT_INROOM && prat_holder(inner) == PILOT_SLOTS);
    assert(prat_room_attention(rooms[2]) == PRAT_INROOM &&
           prat_holder(rooms[2]) == PILOT_SLOTS); /* an ancestor of P_8 */
    assert(prat_room_attention(rooms[3]) == 9 && !prat_holder(rooms[3])); /* the same ship, no player */
    assert(prat_raised == 4 && prat_asked == 5);
    prat_test.level = 5; /* the dip at a zone change */
    assert(prat_room_attention(rooms[0]) == PRAT_INROOM && prat_room_attention(rooms[3]) == 5);
    prat_test.level = PRAT_INROOM; /* X4 has it there already */
    assert(prat_room_attention(rooms[3]) == PRAT_INROOM && prat_raised == 5);
    prat_test.level = 9;
    pslots[3].seated = 0; /* not seated: X4's answer */
    assert(prat_room_attention(rooms[1]) == 9);
    pslots[3].seated = 1;
    /* The pass: only with the hooks in; a seated slot's room below inroom is recomputed by X4, at inroom left alone, a room
     * X4 does not recompute (+0xd1 clear) left alone, a parent that is no room (P_8's is a room) left alone. */
    {
        const int32_t low = 9, high = PRAT_INROOM;
        const unsigned char live = 1;
        memcpy(rooms[0] + PRAT_ATTENTION, &low, 4);
        memcpy(rooms[1] + PRAT_ATTENTION, &high, 4);
        memcpy(inner + PRAT_ATTENTION, &low, 4);
        memcpy(rooms[0] + PRAT_LIVE, &live, 1);
        memcpy(rooms[1] + PRAT_LIVE, &live, 1);
    }
    prat_installed = 0;
    prat_test.calls = 0;
    prat_pass();
    assert(!prat_test.calls);
    prat_installed = 1;
    prat_pass();
    assert(prat_test.calls == 1 && prat_test.last == rooms[0] &&
           prat_recomputed == 1); /* inner: +0xd1 clear */
    inner[PRAT_LIVE] = 1;
    prat_pass();
    assert(prat_test.calls == 3 && prat_test.last == inner);
    test_prat_pointer(players[2] + PRAT_PARENT, ships[2]); /* a ship, no room */
    {
        const int32_t low = 9;
        memcpy(ships[2] + PRAT_ATTENTION, &low, 4);
        ships[2][PRAT_LIVE] = 1;
    }
    prat_test.calls = 0;
    prat_pass();
    assert(prat_test.calls == 1 && prat_test.last == rooms[0]);
    /* The status, then the hook on bytes that are not X4's: refused by its pins, the entries untouched. */
    {
        char row[256];
        int n = snprintf(row, sizeof(row), "x");
        prat_on = 1;
        n = prat_status(row, sizeof(row), n);
        if (n <= 0 || !strstr(row, " rat=1:9/5/4 rat_why=-")) {
            printf("pilot slots room attention status: %s\n", row);
        }
        assert(n > 0 && strstr(row, " rat=1:9/5/4 rat_why=-") && strstr(row, " rat1=0:0"));
        assert(strstr(row, " ratbay=0"));
    }
    /* A landing pad: the booth at its edge stands on this room's level, so the pad under a player is inroom like any
     * room they are in, and an empty one keeps X4's answer. Red with three classes: the pass left it at 7. */
    {
        _Alignas(16) static unsigned char pad[512], empty[512];
        const int32_t low = 7;
        const LONG64 raised = prat_raised;
        memset(pad, 0, sizeof(pad));
        memset(empty, 0, sizeof(empty));
        test_prat_pointer(pad, X4P(0x2ad9ca0u)); /* U::DockingBay */
        test_prat_pointer(empty, X4P(0x2ad9ca0u));
        test_prat_pointer(pad + PRAT_PARENT, ships[2]);
        test_prat_pointer(empty + PRAT_PARENT, ships[2]);
        memcpy(pad + PRAT_ATTENTION, &low, 4);
        memcpy(empty + PRAT_ATTENTION, &low, 4);
        pad[PRAT_LIVE] = empty[PRAT_LIVE] = 1;
        test_prat_pointer(players[2] + PRAT_PARENT, pad);
        prat_test.level = 7;
        assert(prat_room_attention(pad) == PRAT_INROOM && prat_room_attention(empty) == 7);
        assert(prat_raised == raised + 1 && prat_raised_bays == 1);
        prat_test.calls = 0;
        prat_pass();
        assert(prat_test.calls == 2 && prat_test.last == pad); /* slot 2's cockpit, then the pad */
        prat_test.level = 9;
        test_prat_pointer(players[2] + PRAT_PARENT, ships[2]);
    }
    /* The first player's office and cockpit, including a temporary presentation parent. */
    {
        _Alignas(16) static unsigned char p1[512], office[512], wing[512], other[512], station[512],
                cockpit[512], ship1[512];
        unsigned char *const saved_p1 = pslot_p1, *const saved_parent = pres_parent_saved;
        const int saved_first = prat_first;
        const LONG saved_swapped = pres_parent_swapped;
        memset(p1, 0, sizeof(p1));
        memset(office, 0, sizeof(office));
        memset(wing, 0, sizeof(wing));
        memset(other, 0, sizeof(other));
        memset(station, 0, sizeof(station));
        memset(cockpit, 0, sizeof(cockpit));
        memset(ship1, 0, sizeof(ship1));
        test_prat_pointer(office, X4B(image, prat_vtables[0]));
        test_prat_pointer(wing, X4B(image, prat_vtables[0]));
        test_prat_pointer(other, X4B(image, prat_vtables[0]));
        test_prat_pointer(cockpit, X4B(image, prat_vtables[1]));
        test_prat_pointer(office + PRAT_PARENT, wing);
        test_prat_pointer(wing + PRAT_PARENT, station);
        test_prat_pointer(other + PRAT_PARENT, station);
        test_prat_pointer(cockpit + PRAT_PARENT, ship1);
        test_prat_pointer(ship1 + PRAT_PARENT, station);
        test_prat_pointer(p1 + PRAT_PARENT, office);
        test_prat_pointer(players[2] + PRAT_PARENT, inner);
        pslot_p1 = p1;
        pres_parent_swapped = 0;
        pres_parent_saved = NULL;
        prat_test.level = 9;
        prat_reset();
        prat_first = 0;
        assert(prat_room_attention(office) == 9 && !prat_holder(office) && prat_raised == 0);
        prat_first = 1;
        assert(prat_room_attention(office) == PRAT_INROOM && prat_holder(office) == 1);
        assert(prat_room_attention(wing) == PRAT_INROOM && prat_holder(wing) == 1);
        assert(prat_room_attention(other) == 9 && !prat_holder(other));
        assert(prat_room_attention(cockpit) == 9);
        assert(prat_raised == 2 && prat_raised_first == 2);

        assert(prat_room_attention(rooms[0]) == PRAT_INROOM && prat_holder(rooms[0]) == 2);
        assert(prat_room_attention(rooms[1]) == PRAT_INROOM && prat_holder(rooms[1]) == 3);
        assert(prat_room_attention(inner) == PRAT_INROOM && prat_holder(inner) == PILOT_SLOTS);
        assert(prat_raised == 5 && prat_raised_first == 2);

        test_prat_pointer(p1 + PRAT_PARENT, cockpit);
        assert(prat_room_attention(cockpit) == PRAT_INROOM && prat_holder(cockpit) == 1 &&
               prat_room_attention(office) == 9);

        test_prat_pointer(p1 + PRAT_PARENT, office);
        pres_parent_saved = office;
        pres_parent_swapped = 1;
        test_prat_pointer(p1 + PRAT_PARENT, rooms[1]);
        assert(prat_holder(office) == 1 && prat_room_attention(office) == PRAT_INROOM);
        assert(prat_holder(rooms[1]) == 3);
        pslots[3].seated = 0;
        assert(!prat_holder(rooms[1]) && prat_room_attention(rooms[1]) == 9);
        pslots[3].seated = 1;
        test_prat_pointer(p1 + PRAT_PARENT, office);
        pres_parent_swapped = 0;
        pres_parent_saved = NULL;

        {
            const int32_t low = 9, high = PRAT_INROOM;
            memcpy(office + PRAT_ATTENTION, &low, 4);
            office[PRAT_LIVE] = 1;
            memcpy(rooms[0] + PRAT_ATTENTION, &high, 4);
            memcpy(inner + PRAT_ATTENTION, &high, 4);
            prat_installed = 1;
            prat_test.calls = 0;
            prat_test.last = NULL;
            prat_pass();
            assert(prat_test.calls == 1 && prat_test.last == office);
            memcpy(office + PRAT_ATTENTION, &high, 4);
            prat_test.calls = 0;
            prat_pass();
            assert(!prat_test.calls);
            memcpy(office + PRAT_ATTENTION, &low, 4);
            prat_first = 0;
            prat_pass();
            assert(!prat_test.calls);
            prat_first = 1;
        }
        {
            char row[256];
            int n = snprintf(row, sizeof(row), "x");
            n = prat_status(row, sizeof(row), n);
            assert(n > 0 && strstr(row, " rat1=1:4"));
        }
        prat_first = saved_first;
        pslot_p1 = saved_p1;
        pres_parent_saved = saved_parent;
        pres_parent_swapped = saved_swapped;
    }
    prat_installed = 0;
    {
        void *entry = NULL;
        memcpy(&entry, X4P(prat_vtables[0]) + 8u * PRAT_SLOT, 8);
        prat_on = 0;
        prat_install();
        assert(!prat_installed && !strcmp(prat_why, "off"));
        prat_on = 1;
        prat_install();
        assert(!prat_installed && !strcmp(prat_why, "pins") && prat_failed_rva == PRAT_ROOM_COMPUTE &&
               prat_intact());
        void *now = NULL;
        memcpy(&now, X4P(prat_vtables[0]) + 8u * PRAT_SLOT, 8);
        assert(now == entry);
        char row[256];
        int n = snprintf(row, sizeof(row), "x");
        assert(prat_status(row, sizeof(row), n) > 0 && strstr(row, " rat_why=pins:76e520"));
        prat_on = 0;
        n = snprintf(row, sizeof(row), "x");
        assert(prat_status(row, sizeof(row), n) == n && !strcmp(row, "x"));
    }
    /* Back as the test found it. */
    prat_why = "-";
    prat_failed_rva = 0;
    prat_compute_override = NULL;
    prat_set_override = NULL;
    prat_reset();
    for (unsigned i = 0; i < 3; i++) {
        pslots[slots[i]] = saved[i];
    }
    pnat_base = saved_base;
    printf("pilot slots room attention: a seated slot's room and the rooms above it inroom for slots 2, 3 and 8, another room "
           "and an unseated player X4's answer, the pass (hooks out, below inroom, at inroom, not recomputed, no room), the "
           "status, the hook refused on bytes not X4's PASS\n");
}
/* The pinned native image: the room compute (its test of X4's player and its inroom answer), SetAttention (its recompute
 * of a component with +0xd1 through slot 703), the three entries; then the hooks in and out on a copy of those bytes. */
static void test_pilot_room_attention_image(const char *path) {
    FILE *f = fopen(path, "rb");
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS64 nt;
    IMAGE_SECTION_HEADER sections[32];
    static unsigned char bytes[0x400];
    assert(f);
    assert(fread(&dos, 1, sizeof(dos), f) == sizeof(dos) && dos.e_magic == IMAGE_DOS_SIGNATURE &&
           !fseek(f, dos.e_lfanew, SEEK_SET));
    assert(fread(&nt, 1, sizeof(nt), f) == sizeof(nt) && x4_select_timestamp(nt.FileHeader.TimeDateStamp) &&
           nt.FileHeader.NumberOfSections <= 32);
    const unsigned count = nt.FileHeader.NumberOfSections;
    assert(fread(sections, sizeof(*sections), count, f) == count);
    assert(test_pnat_file_bytes(f, sections, count, PRAT_ROOM_COMPUTE, PRAT_ROOM_COMPUTE_SIZE, bytes) &&
           hash_ok(bytes, PRAT_ROOM_COMPUTE_SIZE, PRAT_ROOM_COMPUTE_SHA));
    {
        static const unsigned char player[7] = {
                0x48, 0x8d, 0xb0, 0x30, 0x02, 0x00, 0x00}; /* lea rsi,[rax+0x230]: the Universe's player */
        static const unsigned char inroom[5] = {0xb8, 0x0b, 0x00, 0x00, 0x00}; /* mov eax,11 */
        assert(!memcmp(bytes + (0x76e579u - PRAT_ROOM_COMPUTE), player, sizeof(player)));
        // clang-format off: tools/dev/x4_build_table.py reads the numbers near these bytes by line
        assert(!memcmp(bytes+(0x76e5efu-PRAT_ROOM_COMPUTE),inroom,sizeof(inroom)));}
    assert(test_pnat_file_bytes(f,sections,count,PRAT_SET_ATTENTION,PRAT_SET_ATTENTION_SIZE,bytes) &&
           hash_ok(bytes,PRAT_SET_ATTENTION_SIZE,PRAT_SET_ATTENTION_SHA));
    {   static const unsigned char recompute[18]={0x80,0xb9,0xd1,0x00,0x00,0x00,0x00,0x74,0x0b,0x48,0x8b,0x01,0xff,0x90,0xf8,0x15,0x00,0x00};
        assert(!memcmp(bytes+(0x3d5671u-PRAT_SET_ATTENTION),recompute,sizeof(recompute)));}   /* cmp [rcx+0xd1],0; je; call [rax+0x15f8] */
    // clang-format on
    for (unsigned i = 0; i < PRAT_VTABLES; i++) {
        uint64_t entry = 0;
        assert(test_pnat_file_bytes(f, sections, count, prat_vtables[i] + 8u * PRAT_SLOT, 8, bytes));
        memcpy(&entry, bytes, 8);
        assert(entry == 0x140000000ULL + x4_rva(PRAT_ROOM_COMPUTE));
    }
    /* The hooks on a copy of the bytes and the entries: in, intact, out; a foreign entry and another build refused. */
    {
        const size_t span = (size_t)nt.OptionalHeader.SizeOfImage;
        unsigned char *region = VirtualAlloc(NULL, span, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
        unsigned char *const saved_base = pnat_base;
        const int saved_on = prat_on;
        void *entry = NULL;
        unsigned failed = 1;
        assert(region);
        assert(test_pnat_file_bytes(f, sections, count, PRAT_ROOM_COMPUTE, PRAT_ROOM_COMPUTE_SIZE,
                                    X4B(region, PRAT_ROOM_COMPUTE)));
        assert(test_pnat_file_bytes(f, sections, count, PRAT_SET_ATTENTION, PRAT_SET_ATTENTION_SIZE,
                                    X4B(region, PRAT_SET_ATTENTION)));
        entry = X4B(region, PRAT_ROOM_COMPUTE);
        for (unsigned i = 0; i < PRAT_VTABLES; i++) {
            memcpy(X4B(region, prat_vtables[i]) + 8u * PRAT_SLOT, &entry, 8);
        }
        pnat_base = region;
        prat_on = 1;
        prat_installed = 0;
        assert(prat_arm_check(region, &failed) && !failed);
        prat_install();
        assert(prat_installed && !strcmp(prat_why, "-") && prat_intact());
        for (unsigned i = 0; i < PRAT_VTABLES; i++) {
            memcpy(&entry, X4B(region, prat_vtables[i]) + 8u * PRAT_SLOT, 8);
            assert(entry == (void *)prat_room_attention);
        }
        assert(prat_arm_check(region, &failed)); /* a reloaded UI asks again */
        assert(prat_restore() && !prat_installed);
        for (unsigned i = 0; i < PRAT_VTABLES; i++) {
            memcpy(&entry, X4B(region, prat_vtables[i]) + 8u * PRAT_SLOT, 8);
            assert(entry == X4B(region, PRAT_ROOM_COMPUTE));
        }
        /* view points' own patches in both functions (its g_Universe load, its call of slot 703) read as X4's bytes;
         * anything else there refused. */
        {
            unsigned char *const saved_page = view_page;
            unsigned char load[4], call[6], keep_load[4], keep_call[6];
            unsigned site = VIEW_SITES;
            for (unsigned i = 0; i < VIEW_SITES; i++) {
                if (x4_attention_universe_loads[i].rva == 0x76e572u) {
                    site = i;
                }
            }
            assert(site < VIEW_SITES);
            /* A page address beside the image; image may be NULL here, so no pointer arithmetic on it. */
            view_page = (unsigned char *)((uintptr_t)image + 0x10000u);
            view_sites_aim();
            memcpy(load, view_loads[site].ours + 3, 4);
            memcpy(call, view_slot_call.ours, 6);
            memcpy(keep_load, X4B(region, 0x76e572u) + 3, 4);
            memcpy(keep_call, X4B(region, X4_RVA_COMPONENT_SET_ATTENTION_SLOT_CALL), 6);
            memcpy(X4B(region, 0x76e572u) + 3, load, 4);
            memcpy(X4B(region, X4_RVA_COMPONENT_SET_ATTENTION_SLOT_CALL), call, 6);
            x4_patch_assume_installed(&view_loads[site]);
            x4_patch_assume_installed(&view_slot_call); /* as view points' arm */
            assert(prat_arm_check(region, &failed) && !failed);
            X4B(region, 0x76e572u)[3] ^= 0x40;
            assert(!prat_arm_check(region, &failed) && failed == PRAT_ROOM_COMPUTE);
            memcpy(X4B(region, 0x76e572u) + 3, keep_load, 4);
            X4B(region, X4_RVA_COMPONENT_SET_ATTENTION_SLOT_CALL)[2] ^= 0x40;
            assert(!prat_arm_check(region, &failed) && failed == PRAT_SET_ATTENTION);
            memcpy(X4B(region, X4_RVA_COMPONENT_SET_ATTENTION_SLOT_CALL), keep_call, 6);
            x4_patch_forget(&view_loads[site]);
            x4_patch_forget(&view_slot_call);
            view_page = saved_page;
            assert(prat_arm_check(region, &failed) && !failed);
        }
        entry = X4B(region, PRAT_SET_ATTENTION); /* a foreign entry */
        memcpy(X4B(region, prat_vtables[2]) + 8u * PRAT_SLOT, &entry, 8);
        assert(!prat_arm_check(region, &failed) && failed == prat_vtables[2] + 8u * PRAT_SLOT);
        entry = X4B(region, PRAT_ROOM_COMPUTE);
        memcpy(X4B(region, prat_vtables[2]) + 8u * PRAT_SLOT, &entry, 8);
        X4B(region, PRAT_SET_ATTENTION)[0x30] ^= 1; /* another build */
        assert(!prat_arm_check(region, &failed) && failed == PRAT_SET_ATTENTION);
        X4B(region, PRAT_SET_ATTENTION)[0x30] ^= 1;
        X4B(region, PRAT_ROOM_COMPUTE)[0x30] ^= 1;
        assert(!prat_arm_check(region, &failed) && failed == PRAT_ROOM_COMPUTE);
        prat_why = "-";
        prat_on = saved_on;
        pnat_base = saved_base;
        VirtualFree(region, 0, MEM_RELEASE);
    }
    fclose(f);
    printf("pinned native image pilot slots room attention verified (the room compute's test of X4's player and its inroom "
           "answer, SetAttention's recompute through slot 703, the three entries; the hooks in and out, a foreign entry and "
           "another build refused)\n");
}

static struct {
    unsigned char *players[3], *computers[4], *p1;
    unsigned sets, scope_open, enters, own;
    int32_t compute, last_level;
} ppat_test;
static void test_ppat_set(test_prat_object component, int level) {
    const int32_t v = level == 1 ? ppat_test.compute : level;
    assert(ppat_test.scope_open);
    ppat_test.last_level = level;
    unsigned char *object = component;
    memcpy(object + PRAT_ATTENTION, &v, 4);
    ++ppat_test.sets;
    for (unsigned i = 0; i < 3; i++) {
        if (component == ppat_test.players[i] && level == 1 && ppat_test.computers[i + 1][PRAT_LIVE]) {
            memcpy(ppat_test.computers[i + 1] + PRAT_ATTENTION, &v, 4);
        }
    }
}
static test_prat_object test_ppat_computer_of(test_prat_object player, test_prat_object *out) {
    *out = NULL;
    if (player == ppat_test.p1) {
        *out = ppat_test.computers[0];
    }
    for (unsigned i = 0; i < 3; i++) {
        if (player == ppat_test.players[i]) {
            *out = ppat_test.computers[i + 1];
        }
    }
    return out;
}
static int test_ppat_enter(unsigned k) {
    assert(!ppat_test.scope_open && k >= 2 && k <= PILOT_SLOTS);
    ppat_test.scope_open = k;
    ++ppat_test.enters;
    return 1;
}
static int test_ppat_leave(unsigned k) {
    assert(ppat_test.scope_open == k);
    ppat_test.scope_open = 0;
    return 1;
}
static unsigned char test_ppat_own_fn(test_prat_object component) {
    (void)component;
    return (unsigned char)ppat_test.own;
}
static void test_ppat_level(unsigned char *component, int32_t level) {
    memcpy(component + PRAT_ATTENTION, &level, 4);
}
/* Slots 2, 3 and 8 initially sit below their rooms. Only the reference has an active AI context. */
static void test_ppat_plant(const unsigned *slots) {
    _Alignas(16) static unsigned char players[3][1024], rooms[3][512], computers[4][1024], p1[1024],
            room1[512];
    _Alignas(16) static unsigned char stack[256], context[512];
    memset(players, 0, sizeof(players));
    memset(rooms, 0, sizeof(rooms));
    memset(computers, 0, sizeof(computers));
    memset(p1, 0, sizeof(p1));
    memset(room1, 0, sizeof(room1));
    memset(stack, 0, sizeof(stack));
    memset(context, 0, sizeof(context));
    ppat_test.p1 = p1;
    ppat_test.computers[0] = computers[0];
    for (unsigned i = 0; i < 3; i++) {
        ppat_test.players[i] = players[i];
        ppat_test.computers[i + 1] = computers[i + 1];
        test_prat_pointer(players[i] + PRAT_PARENT, rooms[i]);
        test_prat_pointer(computers[i + 1] + PRAT_PARENT, players[i]);
        test_ppat_level(rooms[i], PRAT_INROOM);
        test_ppat_level(players[i], 1); /* off the tree: the lowest level */
        test_ppat_level(computers[i + 1], 1);
        players[i][PRAT_LIVE] = 1;
        computers[i + 1][PRAT_LIVE] = 1;
        memset(&pslots[slots[i]], 0, sizeof(pslot_slot));
        pslots[slots[i]].player = players[i];
        pslots[slots[i]].seated = 1;
    }

    test_prat_pointer(p1 + PRAT_PARENT, room1);
    test_ppat_level(p1, PRAT_INROOM);
    test_ppat_level(room1, PRAT_INROOM);
    test_ppat_level(computers[0], PRAT_INROOM);
    test_prat_pointer(computers[0] + PPAT_STACK, stack);
    test_prat_pointer(stack + PPAT_STACK_TOP, context);
    {
        const int32_t level = PRAT_INROOM;
        const uint32_t wake = 2;
        memcpy(context + PPAT_CONTEXT_LEVEL, &level, 4);
        memcpy(context + PPAT_CONTEXT_WAKE, &wake, 4);
    }
    pslot_p1 = p1;
}

static void test_ppat_answers(const unsigned *slots) {
    unsigned char **players = ppat_test.players;
    unsigned char **computers = ppat_test.computers;
    /* The switch off: nothing read, nothing run. */
    ppat_on = 0;
    ppat_pass();
    assert(!ppat_test.enters && !ppat_checks && ppat_seen_mask == 0);

    ppat_on = 1;
    ppat_pass();
    assert(ppat_test.enters == 3 && ppat_runs == 3 && ppat_checks == 3 && !ppat_children && !ppat_still &&
           !ppat_test.scope_open);
    for (unsigned i = 0; i < 3; i++) {
        assert(ppat_level(players[i]) == PRAT_INROOM && ppat_level(computers[i + 1]) == PRAT_INROOM &&
               ppat_got[slots[i]] == PRAT_INROOM);
    }
    assert(ppat_seen[1][0] == PRAT_INROOM && ppat_seen[1][2] == PRAT_INROOM &&
           ppat_seen[1][3] == PRAT_INROOM && ppat_seen[1][4] == 2);
    /* At their level: left alone. */
    ppat_pass();
    assert(ppat_test.enters == 3 && ppat_checks == 6);

    ppat_test.compute = 10;
    test_ppat_level(players[0], 1);
    ppat_pass();
    assert(ppat_test.enters == 4 && ppat_level(players[0]) == 10 && ppat_still == 1);
    ppat_pass();
    assert(ppat_test.enters == 4);
    test_ppat_level(players[0], 5); /* and asked again once it falls below that */
    ppat_pass();
    assert(ppat_test.enters == 5 && ppat_level(players[0]) == 10);
    ppat_test.compute = PRAT_INROOM;
}

static void test_ppat_propagate(void) {
    unsigned char **players = ppat_test.players;
    unsigned char **computers = ppat_test.computers;
    test_ppat_level(computers[2], 3);
    computers[2][PRAT_LIVE] = 0; /* the test's propagation leaves it */
    ppat_test.own = 0;
    ppat_pass();
    assert(ppat_test.enters == 6 && ppat_children == 1 && ppat_level(computers[2]) == PRAT_INROOM);
    test_ppat_level(computers[2], 3);
    ppat_test.own = 1;
    ppat_pass();
    assert(ppat_test.enters == 7 && ppat_children == 2 && ppat_level(computers[2]) == PRAT_INROOM);
    /* The stub also returns in-room for a recompute. Check the actual argument for this off-tree child. */
    assert(ppat_test.last_level == PRAT_INROOM);
    computers[2][PRAT_LIVE] = 1;

    players[2][PRAT_LIVE] = 0;
    test_ppat_level(players[2], 1);
    ppat_test.last_level = 0;
    ppat_pass();
    assert(ppat_notlive == 1 && ppat_level(players[2]) == PRAT_INROOM);
    assert(ppat_test.last_level == PRAT_INROOM);
    players[2][PRAT_LIVE] = 1;
    test_ppat_level(players[2], 1);
    ppat_got[PILOT_SLOTS] = 0;
    /* Not seated: watched, untouched. */
    pslots[PILOT_SLOTS].seated = 0;
    {
        const unsigned before = ppat_test.enters;
        ppat_pass();
        assert(ppat_test.enters == before && ppat_level(players[2]) == 1 && ppat_seen[PILOT_SLOTS][0] == 1);
    }
    pslots[PILOT_SLOTS].seated = 1;
    ppat_pass();
    assert(ppat_level(players[2]) == PRAT_INROOM);
}

static void test_pilot_player_attention(void) {
    static const unsigned slots[3] = {2, 3, PILOT_SLOTS};
    pslot_slot saved[3];
    unsigned char *const saved_p1 = pslot_p1;
    const int saved_on = ppat_on, saved_computer_on = pvehk_computer_on;
    __typeof__(pvehk_computer_fn) const saved_computer_fn = pvehk_computer_fn;
    const LONG saved_swapped = pres_parent_swapped;
    for (unsigned i = 0; i < 3; i++) {
        saved[i] = pslots[slots[i]];
    }
    test_ppat_plant(slots);
    pres_parent_swapped = 0;
    pvehk_computer_fn = test_ppat_computer_of;
    pvehk_computer_on = 1;
    prat_set_override = test_ppat_set;
    ppat_enter_override = test_ppat_enter;
    ppat_leave_override = test_ppat_leave;
    ppat_own_override = test_ppat_own_fn;
    ppat_reset();
    ppat_test.sets = ppat_test.enters = 0;
    ppat_test.compute = PRAT_INROOM;
    test_ppat_answers(slots);
    test_ppat_propagate();
    /* The status. */
    {
        char row[512];
        int n = snprintf(row, sizeof(row), "x");
        n = ppat_status(row, sizeof(row), n);
        if (n <= 0 || !strstr(row, " pat=1:") || !strstr(row, " pat1=11/11/11/11/2") ||
            !strstr(row, " pat3=11/11/11/-1/ffffffff")) {
            printf("pilot slots player attention status: %s\n", row);
        }
        assert(n > 0 && strstr(row, " pat=1:") && strstr(row, " pat1=11/11/11/11/2") &&
               strstr(row, " pat3=11/11/11/-1/ffffffff"));
        ppat_on = 0;
        n = snprintf(row, sizeof(row), "x");
        assert(ppat_status(row, sizeof(row), n) == n && !strcmp(row, "x"));
    }
    ppat_reset();
    assert(!ppat_seen_mask && !ppat_checks && !ppat_runs && !ppat_children);
    assert(!ppat_got[2] && !ppat_cgot[3] && ppat_seen[1][4] == -1);
    /* Back as the test found it. */
    ppat_on = saved_on;
    prat_set_override = NULL;
    ppat_enter_override = NULL;
    ppat_leave_override = NULL;
    ppat_own_override = NULL;
    pvehk_computer_fn = saved_computer_fn;
    pvehk_computer_on = saved_computer_on;
    pres_parent_swapped = saved_swapped;
    pslot_p1 = saved_p1;
    for (unsigned i = 0; i < 3; i++) {
        pslots[slots[i]] = saved[i];
    }
    printf("pilot slots player attention: scoped propagation, retries, reference and status PASS\n");
}
