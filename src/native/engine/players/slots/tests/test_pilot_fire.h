/* Pilot firing on fake engine memory: weapon-group discovery (guns only, own
 * ship only), lease through fake start/stop shooting (foreign controller
 * replaced, firing gun waits), trigger from the record with the travel mask,
 * a controller the simulation replaces re-taken (also while firing, and after
 * a deletion), a trigger the simulation changes restored, a destroyed gun
 * dropped, a player controller class or a change on the local player's ship
 * failing closed, window end (a taken gun let go) and stop clearing, the
 * script schedule and the PFIRE_1 receipt. Native image: pins, Mindless and
 * player controller vtable slots. */
static unsigned char test_pfire_controllers[16][0xb0];
static unsigned test_pfire_controller_count, test_pfire_starts, test_pfire_stops;
static struct {
    uint64_t runtime;
    void *object;
} test_pfire_objects[16];
static unsigned test_pfire_object_count;
static unsigned char test_pfire_start(void *weapon) {
    unsigned char *gun = weapon, *controller = *(unsigned char **)(gun + PFIRE_CONTROLLER);
    ++test_pfire_starts;
    if (!controller) {
        controller = test_pfire_controllers[test_pfire_controller_count++];
        memset(controller, 0, 0xb0);
        uintptr_t vtable = (uintptr_t)(X4P(PFIRE_MINDLESS_VTABLE));
        memcpy(controller, &vtable, 8);
        memcpy(gun + PFIRE_CONTROLLER, &controller, 8);
    }
    controller[PFIRE_FLAG] = 1;
    return 1; /* slot 31 sets the flag */
}
static unsigned char test_pfire_stop(void *weapon) {
    unsigned char *gun = weapon, *controller = *(unsigned char **)(gun + PFIRE_CONTROLLER);
    ++test_pfire_stops;
    if (controller && *(uintptr_t *)controller == (uintptr_t)(X4P(PFIRE_MINDLESS_VTABLE))) {
        controller[PFIRE_FLAG] = 0;
        return 1;
    }
    memset(gun + PFIRE_CONTROLLER, 0, 8);
    return 0; /* any other controller is deleted */
}
static unsigned test_pfire_shots;
static void *test_pfire_shot_target;
static void test_pfire_shoot_at(void *launcher, void *target, void *list, unsigned char large, float range,
                                unsigned char flag) {
    static unsigned char controllers[8][16];
    uint64_t *l = list;
    assert(launcher && target && l && !l[0] && !l[1] && !l[2] && !large && range == 0.0f && !flag);
    unsigned char *c = controllers[test_pfire_shots % 8];
    uintptr_t vtable = (uintptr_t)(X4P(0x2b7fcc0u));
    memcpy(c, &vtable, 8);  /* basic */
    memcpy((unsigned char *)launcher + PFIRE_CONTROLLER, &c, 8);
    test_pfire_shot_target = target;
    ++test_pfire_shots;
}
static void test_pfire_missile_tick(uint64_t tick, int held) {
    stats.issued = pilot_frame_tick = tick;
    pstk_fire_tick[1] = tick;
    pstk_fire2_on[1] = (unsigned char)(held != 0);
    assert(pfire_before_release());
}
static void *test_pfire_find(void *map, uint64_t runtime, unsigned flags) {
    assert(!map && flags == 4);
    for (unsigned i = 0; i < test_pfire_object_count; i++) {
        if (test_pfire_objects[i].runtime == runtime) {
            return test_pfire_objects[i].object;
        }
    }
    return NULL;
}
static void test_pfire_object(unsigned char *object, uint64_t runtime, unsigned vtable_rva, void *parent) {
    memset(object, 0, 0x400);
    uintptr_t vtable = (uintptr_t)(X4P(vtable_rva));
    memcpy(object, &vtable, 8);
    memcpy(object + 8, &runtime, 8);
    memcpy(object + 0x70, &parent, 8);
    test_pfire_objects[test_pfire_object_count].runtime = runtime;
    test_pfire_objects[test_pfire_object_count++].object = object;
}
static void test_pfire_native_image(const char *path) {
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
    static unsigned char bytes[6000];
#define TEST_PFIRE_READ(rva, size)                                                                     \
    do {                                                                                               \
        unsigned offset_ = 0;                                                                          \
        for (unsigned j_ = 0; j_ < nt.FileHeader.NumberOfSections; j_++)                               \
            if (x4_rva((rva)) >= sections[j_].VirtualAddress &&                                        \
                x4_rva((rva)) + (size) <= sections[j_].VirtualAddress + sections[j_].SizeOfRawData)    \
                offset_ = sections[j_].PointerToRawData + x4_rva((rva)) - sections[j_].VirtualAddress; \
        assert(offset_ && !fseek(f, (long)offset_, SEEK_SET) && fread(bytes, 1, (size), f) == (size)); \
    } while (0)
    for (unsigned i = 0; i < sizeof(pfire_pins_list) / sizeof(*pfire_pins_list); i++) {
        assert(pfire_pins_list[i].size <= sizeof(bytes));
        TEST_PFIRE_READ(pfire_pins_list[i].rva, pfire_pins_list[i].size);
        assert(hash_ok(bytes, pfire_pins_list[i].size, pfire_pins_list[i].sha));
        bytes[pfire_pins_list[i].size - 1] ^= 1;
        assert(!hash_ok(bytes, pfire_pins_list[i].size, pfire_pins_list[i].sha));
    }
    for (unsigned i = 0; i < sizeof(pfire_vtable_slots) / sizeof(*pfire_vtable_slots); i++) {
        uint64_t entry;
        TEST_PFIRE_READ(PFIRE_MINDLESS_VTABLE + pfire_vtable_slots[i].slot, 8);
        memcpy(&entry, bytes, 8);
        assert(entry == nt.OptionalHeader.ImageBase + x4_rva(pfire_vtable_slots[i].target));
    }
    for (unsigned i = 0; i < sizeof(pfire_player_slots) / sizeof(*pfire_player_slots); i++) {
        uint64_t entry;
        TEST_PFIRE_READ(pfire_player_slots[i].vtable + pfire_player_slots[i].slot, 8);
        memcpy(&entry, bytes, 8);
        assert(entry == nt.OptionalHeader.ImageBase + x4_rva(pfire_player_slots[i].target));
    }
#undef TEST_PFIRE_READ
    fclose(f);
    puts("pinned native image pilot fire: Weapon::Move, shoot decision, start/stop shooting, Mindless leaves and vtable slots, player controller vtable slots verified");
}
/* X4's lazy refill: after the reload time the magazine is full and the last shot is now minus the cooldown. */
static unsigned test_pfire_reloads;
static unsigned char test_pfire_reload(void *weapon, double now) {
    unsigned char *gun = weapon;
    double last = 0;
    uint32_t magazine = 0;
    ++test_pfire_reloads;
    memcpy(&last, gun + PFIRE_LAST_SHOT, 8);
    memcpy(&magazine, gun + PFIRE_MAGAZINE, 4);
    if (magazine >= 20 || now <= last + 5.0) {
        return 0;
    }
    last = now - 0.5;
    magazine = 20;
    memcpy(gun + PFIRE_LAST_SHOT, &last, 8);
    memcpy(gun + PFIRE_MAGAZINE, &magazine, 4);
    return 1;
}
static double test_pfire_clock;
static int test_pfire_now(double *now) {
    *now = test_pfire_clock;
    return 1;
}
static unsigned char *test_pfire_dumbfire[2]; /* the launchers whose missile is not guided */
static int test_pfire_unguided(const unsigned char *launcher) {
    return launcher == test_pfire_dumbfire[0] || launcher == test_pfire_dumbfire[1];
}
/* One step of slot 2 with these triggers (PFIRE_PRIMARY, PFIRE_SECONDARY). */
static void test_pfire_both_tick(uint64_t tick, unsigned triggers) {
    stats.issued = pilot_frame_tick = tick;
    pilot_slots[1].record.buttons = 0;
    pstk_fire_tick[1] = tick;
    pstk_fire_on[1] = (unsigned char)((triggers & PFIRE_PRIMARY) != 0);
    pstk_fire2_on[1] = (unsigned char)((triggers & PFIRE_SECONDARY) != 0);
    assert(pfire_before_release());
}
static int test_pfire_flag(const unsigned char *gun) {
    const unsigned char *controller = *(unsigned char *const *)(gun + PFIRE_CONTROLLER);
    return controller ? controller[PFIRE_FLAG] : -1;
}
/* Both triggers (native_gate_pilot_fire_both). Slot 2's ship: the active primary group holds gun p, gun b and the dumbfire
 * launcher d1; the active secondary one gun b, gun s, the dumbfire launcher d2 and the guided launcher g. */
static void test_pfire_both_triggers(void *zone) {
    static unsigned char ship[0x800], p[0x400], b[0x400], s[0x400], d1[0x400], d2[0x400], g[0x400],
            target[0x400], player2[0x7000], first[0x18], second[2][0x18];
    static uint64_t ids1[3] = {0x71, 0x72, 0x74}, ids2[4] = {0x72, 0x73, 0x75, 0x76};
    test_pfire_object_count = 0;
    memset(test_pfire_controllers, 0, sizeof(test_pfire_controllers));
    test_pfire_controller_count = 0;
    test_pfire_object(ship, 0x70, 0x7777, zone);
    test_pfire_object(p, 0x71, PFIRE_WEAPON_VTABLE, ship);
    test_pfire_object(b, 0x72, PFIRE_WEAPON_VTABLE, ship);
    test_pfire_object(s, 0x73, PFIRE_WEAPON_VTABLE, ship);
    test_pfire_object(d1, 0x74, PFIRE_LAUNCHER_VTABLE, ship);
    test_pfire_object(d2, 0x75, PFIRE_LAUNCHER_VTABLE, ship);
    test_pfire_object(g, 0x76, PFIRE_LAUNCHER_VTABLE, ship);
    test_pfire_object(target, 0x79, 0x7777, zone);
    uint64_t *a = ids1, *e = ids1 + 3;
    memcpy(first, &a, 8);
    memcpy(first + 8, &e, 8);
    a = ids2;
    e = ids2 + 4;
    memset(second, 0, sizeof(second));
    memcpy(second[0], &a, 8);
    memcpy(second[0] + 8, &e, 8);
    unsigned char *at = first, *end = first + 0x18;
    memcpy(ship + PFIRE_GROUPS, &at, 8);
    memcpy(ship + PFIRE_GROUPS + 8, &end, 8);
    at = second[0];
    end = second[0] + 2 * 0x18;
    memcpy(ship + PFIRE_GROUPS2, &at, 8);
    memcpy(ship + PFIRE_GROUPS2 + 8, &end, 8);
    const unsigned families_was = uirep_families, mask_was = pstk_slot_mask;
    const int mode_was = pnat_mode;
    unsigned char *const player_was = pslots[2].player;
    pslots[2].player = player2;
    memset(player2 + PFIRE_SOFT_TARGET, 0, 8);
    memset(pfire_slots, 0, sizeof(pfire_slots));
    memset(pfire_missiles, 0, sizeof(pfire_missiles));
    memset(pfire_second, 0, sizeof(pfire_second));
    pfire_missile_starts = pfire_missile_stops = pfire_missile_empty = pfire_missile_no_target = 0;
    memset(pilot_slots, 0, sizeof(pilot_slots));
    pilot_slot_count = 2;
    pilot_start = 100;
    pilot_stop = 200;
    pilot_slots[1] = (pilot_slot){.saved = 0x57, .object = ship, .resolved = 1, .driving = 1};
    pfire_mode = PFIRE_RECORD;
    pnat_mode = PNAT_MODE_STOCK;
    pstk_slot_mask = 2;
    uirep_families = UIREP_FAMILY_WEAPONS | UIREP_FAMILY_MISSILES | UIREP_FAMILY_TARGET;
    pfire_shoot_at_override = test_pfire_shoot_at;
    pfire_unguided_override = test_pfire_unguided;
    test_pfire_dumbfire[0] = d1;
    test_pfire_dumbfire[1] = d2;
    test_pfire_shots = 0;
    /* Off (every release up to 0.27.2): the players' report. The secondary trigger is held and nothing leaves. */
    pfire_both_on = 0;
    test_pfire_both_tick(100, PFIRE_SECONDARY);
    assert(pfire_slots[1].count == 2 && !test_pfire_flag(p) && !test_pfire_flag(b) &&
           test_pfire_flag(s) == -1 && test_pfire_flag(d1) == -1 && test_pfire_flag(d2) == -1 &&
           !test_pfire_shots && pfire_missile_no_target == 1 && !pfire_missiles[1].count);
    test_pfire_both_tick(101, PFIRE_PRIMARY);
    assert(test_pfire_flag(p) == 1 && test_pfire_flag(b) == 1 && test_pfire_flag(s) == -1 &&
           test_pfire_flag(d1) == -1);
    /* On. The secondary trigger: the guns of its group and the launcher that needs no target; the guided one waits. */
    pfire_both_on = 1;
    s[PFIRE_FIRING] = 1;
    test_pfire_both_tick(102, PFIRE_SECONDARY);
    assert(pfire_slots[1].count == 2 && !test_pfire_flag(p) &&
           test_pfire_flag(b) == 1); /* s is in a shot: taken later */
    s[PFIRE_FIRING] = 0;
    test_pfire_both_tick(103, PFIRE_SECONDARY);
    assert(pfire_slots[1].count == 3 && pfire_slots[1].guns[0].groups == PFIRE_PRIMARY &&
           pfire_slots[1].guns[1].groups == (PFIRE_PRIMARY | PFIRE_SECONDARY) &&
           pfire_slots[1].guns[2].groups == PFIRE_SECONDARY);
    assert(!test_pfire_flag(p) && test_pfire_flag(b) == 1 && test_pfire_flag(s) == 1);
    assert(test_pfire_flag(d1) == -1 && test_pfire_flag(d2) == 1 && test_pfire_flag(g) == -1 &&
           !test_pfire_shots && pfire_missiles[1].count == 1 && pfire_missiles[1].shooting &&
           pfire_missiles[1].target == 0);
    s[PFIRE_FIRING] = d2[PFIRE_FIRING] = 1;
    test_pfire_both_tick(104, PFIRE_SECONDARY);
    assert(pfire_second[1].held == 3 && !pfire_second[1].none && pfire_second[1].guns == 5 &&
           pfire_second[1].fired == 1 && pfire_second[1].started == 1 && pfire_second[1].launching == 1 &&
           pfire_second[1].no_target == 3 && !pfire_second[0].held);
    s[PFIRE_FIRING] = d2[PFIRE_FIRING] = 0;
    char status[2048];
    assert(pfire_status(status, sizeof(status)) && strstr(status, " both=1 ") &&
           strstr(status, " 2nd2=3/0/5/1/1/1/3 ") && !strstr(status, "2nd1="));
    /* A target: the guided one goes for it, the other one flies on. */
    uint64_t id = 0x79;
    memcpy(player2 + PFIRE_SOFT_TARGET, &id, 8);
    unsigned stops = test_pfire_stops;
    test_pfire_both_tick(105, PFIRE_SECONDARY);
    assert(test_pfire_shots == 1 && test_pfire_shot_target == target && test_pfire_stops == stops &&
           pfire_missiles[1].count == 2 && pfire_missiles[1].target == 0x79 && test_pfire_flag(d2) == 1);
    /* No target again: only the guided one stops. */
    memset(player2 + PFIRE_SOFT_TARGET, 0, 8);
    test_pfire_both_tick(106, PFIRE_SECONDARY);
    assert(test_pfire_stops == stops + 1 && test_pfire_flag(g) == -1 && test_pfire_flag(d2) == 1 &&
           pfire_missiles[1].count == 1);
    /* The primary trigger: its guns, the gun of both groups and the launcher in its group; the other launcher stops. */
    test_pfire_both_tick(107, PFIRE_PRIMARY);
    assert(test_pfire_flag(p) == 1 && test_pfire_flag(b) == 1 && !test_pfire_flag(s) &&
           test_pfire_flag(d1) == 1 && !test_pfire_flag(d2) && pfire_missiles[1].count == 1 &&
           pfire_second[1].held == 5);
    test_pfire_both_tick(108, PFIRE_PRIMARY | PFIRE_SECONDARY);
    assert(test_pfire_flag(p) == 1 && test_pfire_flag(b) == 1 && test_pfire_flag(s) == 1 &&
           test_pfire_flag(d1) == 1 && test_pfire_flag(d2) == 1 && pfire_missiles[1].count == 2);
    test_pfire_both_tick(109, 0);
    assert(!test_pfire_flag(p) && !test_pfire_flag(b) && !test_pfire_flag(s) && !test_pfire_flag(d1) &&
           !test_pfire_flag(d2) && !pfire_missiles[1].count && !pfire_missiles[1].shooting);
    /* The long-range scan mode: a weapon of the secondary group is silent, the others keep the primary trigger. */
    const int scan_was = scl_armed;
    int activity = SCL_SCAN;
    scl_armed = 1;
    memcpy(player2 + SCL_ACTIVITY, &activity, 4);
    test_pfire_both_tick(110, PFIRE_PRIMARY | PFIRE_SECONDARY);
    assert(test_pfire_flag(p) == 1 && !test_pfire_flag(b) && !test_pfire_flag(s) &&
           test_pfire_flag(d1) == 1 && !test_pfire_flag(d2) && pfire_missiles[1].count == 1);
    activity = 0;
    memcpy(player2 + SCL_ACTIVITY, &activity, 4);
    scl_armed = scan_was;
    /* The empty secondary group: said, and the gun that was only in it is let go. */
    uint32_t active = 1;
    memcpy(ship + PFIRE_ACTIVE2, &active, 4);
    const uint64_t none = pfire_second[1].none;
    test_pfire_both_tick(111, PFIRE_SECONDARY);
    assert(pfire_slots[1].count == 2 && pfire_second[1].none == none + 1 && !test_pfire_flag(b) &&
           pfire_slots[1].guns[1].groups == PFIRE_PRIMARY);
    active = 0;
    memcpy(ship + PFIRE_ACTIVE2, &active, 4);
    /* A script's controller on the launcher goes first. */
    static unsigned char script[0xb0];
    unsigned char *script_ = script;
    const uintptr_t basic_vtable = (uintptr_t)(X4P(0x2b7fcc0u));
    memcpy(script, &basic_vtable, 8);
    memcpy(d2 + PFIRE_CONTROLLER, &script_, 8);
    test_pfire_both_tick(112, PFIRE_SECONDARY);
    assert(*(unsigned char **)(d2 + PFIRE_CONTROLLER) != script && test_pfire_flag(d2) == 1);
    /* A guided missile is loaded while the trigger is held: it must not leave straight ahead. */
    const uint64_t starts = pfire_second[1].started, waits = pfire_second[1].no_target;
    test_pfire_dumbfire[1] = NULL;
    test_pfire_both_tick(113, PFIRE_SECONDARY);
    assert(!test_pfire_flag(d2) && !pfire_missiles[1].count && pfire_second[1].started == starts &&
           pfire_second[1].no_target == waits + 1);
    test_pfire_dumbfire[1] = d2;
    test_pfire_both_tick(114, PFIRE_SECONDARY);
    assert(test_pfire_flag(d2) == 1 && pfire_second[1].started == starts + 1);
    /* A player who left the ship: its launchers stop, once; its guns stay as they are. */
    pilot_slots[1].resolved = 0;
    stops = test_pfire_stops;
    test_pfire_both_tick(115, PFIRE_SECONDARY);
    test_pfire_both_tick(116, PFIRE_SECONDARY);
    assert(test_pfire_stops == stops + 1 && !pfire_missiles[1].count && !test_pfire_flag(d2));
    pilot_slots[1].resolved = 1;
    /* The session's stop clears the trigger of a launcher that flies straight. */
    test_pfire_both_tick(117, PFIRE_SECONDARY);
    assert(test_pfire_flag(d2) == 1);
    const int armed_was = pfire_armed, released_was = pfire_released;
    pfire_armed = 1;
    pfire_released = 0;
    pfire_restore();
    assert(!test_pfire_flag(d2) && !test_pfire_flag(s) && pfire_released);
    pfire_armed = armed_was;
    pfire_released = released_was;
    /* The window's end. */
    test_pfire_both_tick(201, PFIRE_SECONDARY);
    assert(!pfire_missiles[1].count && !test_pfire_flag(b));
    pfire_both_on = 0;
    pfire_unguided_override = NULL;
    pfire_shoot_at_override = NULL;
    uirep_families = families_was;
    pstk_slot_mask = mask_was;
    pnat_mode = mode_was;
    pslots[2].player = player_was;
    memset(pfire_slots, 0, sizeof(pfire_slots));
    memset(pfire_missiles, 0, sizeof(pfire_missiles));
    memset(pfire_second, 0, sizeof(pfire_second));
    pfire_missile_starts = pfire_missile_stops = pfire_missile_empty = pfire_missile_no_target = 0;
    pstk_fire_tick[1] = 0;
    pstk_fire_on[1] = pstk_fire2_on[1] = 0;
}
/* The owner of every ship in the test of a given one: player 1's company. */
static unsigned char test_pfire_company[0x30];
static void *test_pfire_owner(void *object) {
    return object ? test_pfire_company : NULL;
}
static unsigned char *test_pfire_given_anchor; /* a tree of one faction, player 2's company */
static unsigned char *test_pfire_anchor(void) {
    return test_pfire_given_anchor;
}
static void test_pfire_faction(unsigned char *faction, const char *id) {
    const uint64_t hash = fpres_hash(id), size = strlen(id), capacity = 15;
    memcpy(faction + FPRES_F_HASH, &hash, 8);
    memcpy(faction + FPRES_F_ID, id, size);
    memcpy(faction + FPRES_F_ID + 0x10, &size, 8);
    memcpy(faction + FPRES_F_ID + 0x18, &capacity, 8);
}
static void test_pilot_fire(void) {
    DWORD protection;
    assert(VirtualProtect(X4P(PFIRE_START), 16, PAGE_EXECUTE_READWRITE, &protection) &&
           VirtualProtect(X4P(PFIRE_STOP), 16, PAGE_EXECUTE_READWRITE, &protection));
    thunk_absolute_jump(X4P(PFIRE_START), (void *)test_pfire_start);
    thunk_absolute_jump(X4P(PFIRE_STOP), (void *)test_pfire_stop);
    assert(VirtualProtect(X4P(PFIRE_RELOAD), 16, PAGE_EXECUTE_READWRITE, &protection));
    thunk_absolute_jump(X4P(PFIRE_RELOAD), (void *)test_pfire_reload);
    int (*saved_now)(double *) = pfire_now;
    pfire_now = test_pfire_now;
    test_pfire_clock = 0;
    test_pfire_reloads = 0;
    pfire_find_override = test_pfire_find;
    test_pfire_object_count = test_pfire_controller_count = test_pfire_starts = test_pfire_stops = 0;
    uint64_t saved_issued = stats.issued;
    int saved_active = stats.active, saved_identity = world_identity_installed;
    DWORD saved_ui = ui_thread;
    stats.active = 1;
    stats.issued = 0;
    ui_thread = GetCurrentThreadId();
    world_identity_installed = 1;
    /* Two ships; ship 1's active primary group: two guns, a missile launcher, a gun of ship 2. */
    static unsigned char ship1[0x800], ship2[0x800], gun1[0x400], gun2[0x400], launcher[0x400], gun3[0x400],
            basic[0xb0], zone[0x100];
    test_pfire_object(ship1, 0xa1, 0x7777, zone);
    test_pfire_object(ship2, 0xa2, 0x7777, zone);
    test_pfire_object(gun1, 0xb1, PFIRE_WEAPON_VTABLE, ship1);
    test_pfire_object(gun2, 0xb2, PFIRE_WEAPON_VTABLE, ship1);
    test_pfire_object(launcher, 0xb3, 0x2b02988u, ship1);
    test_pfire_object(gun3, 0xb4, PFIRE_WEAPON_VTABLE, ship2);
    unsigned char *basic_ = basic;
    uintptr_t other_vtable = (uintptr_t)(X4P(0x2bcd000));
    memcpy(basic, &other_vtable, 8);
    memcpy(gun2 + PFIRE_CONTROLLER, &basic_, 8); /* an AI controller on gun 2 */
    static uint64_t ids1[4] = {0xb1, 0xb2, 0xb3, 0xb4}, ids2[1] = {0xb4};
    static unsigned char group1[2][0x18], group2[0x18];
    uint64_t *at = ids1, *end = ids1 + 4;
    memcpy(group1[1], &at, 8);
    memcpy(group1[1] + 8, &end, 8); /* active group 1 */
    unsigned char *g = group1[0], *ge = group1[0] + 2 * 0x18;
    memcpy(ship1 + PFIRE_GROUPS, &g, 8);
    memcpy(ship1 + PFIRE_GROUPS + 8, &ge, 8);
    uint32_t active = 1;
    memcpy(ship1 + PFIRE_ACTIVE, &active, 4);
    at = ids2;
    end = ids2 + 1;
    memcpy(group2, &at, 8);
    memcpy(group2 + 8, &end, 8);
    g = group2;
    ge = group2 + 0x18;
    memcpy(ship2 + PFIRE_GROUPS, &g, 8);
    memcpy(ship2 + PFIRE_GROUPS + 8, &ge, 8);
    gun3[PFIRE_FIRING] = 1; /* ship 2's gun is firing: its lease waits */
    memset(pilot_slots, 0, sizeof(pilot_slots));
    pilot_slot_count = 2;
    pilot_start = 10;
    pilot_stop = 20;
    pilot_armed = 1;
    pilot_slots[0] = (pilot_slot){.saved = 0x51, .object = ship1, .resolved = 1, .driving = 1};
    pilot_slots[1] = (pilot_slot){.saved = 0x52, .object = ship2, .resolved = 1, .driving = 1};
    /* Arming. */
    pfire_pins_checked = 0;
    assert(!pfire_arm(PFIRE_RECORD) && pfire_pins_checked == -1);
    /* The arm installs the player-attack decision too (players/slots/pilot_attack.h): refused with it (fail closed). */
    DWORD site_protection;
    assert(VirtualProtect(X4P(PATK_SITE), 16, PAGE_EXECUTE_READWRITE, &site_protection));
    memcpy(X4P(PATK_SITE), patk_site_original, 10);
    {
        int32_t rel = X4D(PATK_POST, PATK_POST_SITE + 5);
        X4P(PATK_POST_SITE)[0] = 0xe8;
        memcpy(X4P(PATK_POST_SITE) + 1, &rel, 4);
    }
    {
        int32_t rel = X4D(PATK_POST, PATK_OWNER_SITE + 5);
        X4P(PATK_OWNER_SITE)[0] = 0xe8;
        memcpy(X4P(PATK_OWNER_SITE) + 1, &rel, 4);
    }
    memcpy(X4P(PATK_BOOST_SITE), patk_boost_original,
           7);   /* the relation boost's question (same page as the site: writable above) */
    memcpy(X4P(PATK_OWNER_CALL), patk_owner_call_original, 6);   /* vfunc126's owner call */
    memcpy(X4P(PATK_REL_ADD_SITE), patk_rel_add_original, 5);
    memcpy(X4P(PATK_REL_SET_SITE), patk_rel_set_original, 5);   /* the relation calls */
    memcpy(X4P(PATK_CLAIM_SITE), patk_claim_original, 6);
    memcpy(X4P(PATK_CLAIM_PILOT_SITE), patk_claim_pilot_original, 10);   /* the claim's calls */
    pfire_pins_checked = 1;
    patk_pins_checked = -1;
    assert(!pfire_arm(PFIRE_RECORD) && !strcmp(pfire_stage, "attacks") && !pfire_armed);
    patk_pins_checked = 1;
    assert(!pfire_arm(PFIRE_OFF) && pfire_arm(PFIRE_RECORD) && pfire_arm(PFIRE_RECORD) &&
           !pfire_arm(PFIRE_SCRIPT));
    assert(patk_installed && X4P(PATK_SITE)[0] == 0xe9);
    /* Before the window nothing happens. */
    stats.issued = pilot_frame_tick = 9;
    assert(pfire_before_release() && !test_pfire_starts && !pfire_slots[0].leased);
    stats.issued = 8;
    assert(!pfire_before_release() && !strcmp(pfire_stage, "frame"));
    /* Tick 10: ship 1 leased (gun 2's AI controller replaced), ship 2 waits; trigger set. */
    pilot_slots[0].record.buttons = 1;
    pilot_slots[1].record.buttons = 1;
    stats.issued = pilot_frame_tick = 10;
    assert(pfire_before_release() && pfire_slots[0].leased && pfire_slots[0].count == 2 &&
           !pfire_slots[1].leased && pfire_lease_waits == 1);
    unsigned char *c1 = *(unsigned char **)(gun1 + PFIRE_CONTROLLER),
                  *c2 = *(unsigned char **)(gun2 + PFIRE_CONTROLLER);
    assert(c1 && c2 && c2 != basic && test_pfire_starts == 2 && test_pfire_stops == 1 &&
           pfire_installs == 2 && pfire_replaced_at_lease == 1);
    assert(c1[PFIRE_FLAG] == 1 && c2[PFIRE_FLAG] == 1 && pfire_triggered == 1);
    /* Tick 11: released trigger; ship 2's gun stopped firing and is leased. */
    pilot_slots[0].record.buttons = 0;
    gun3[PFIRE_FIRING] = 0;
    stats.issued = pilot_frame_tick = 11;
    assert(pfire_before_release() && !c1[PFIRE_FLAG] && !c2[PFIRE_FLAG] && pfire_slots[1].leased &&
           pfire_slots[1].count == 1);
    unsigned char *c3 = *(unsigned char **)(gun3 + PFIRE_CONTROLLER);
    assert(c3 && c3[PFIRE_FLAG] == 1);
    /* Travel masks the trigger; an undriven slot does not fire. */
    pilot_slots[0].record.buttons = 1;
    pilot_slots[0].record.mode = PILOT_MODE_TRAVEL;
    pilot_slots[1].driving = 0;
    stats.issued = pilot_frame_tick = 12;
    assert(pfire_before_release() && !c1[PFIRE_FLAG] && !c3[PFIRE_FLAG]);
    pilot_slots[0].record.mode = PILOT_MODE_ASSIST;
    pilot_slots[1].driving = 1;
    /* The receipt reads the guns' native firing state. */
    gun1[PFIRE_FIRING] = 1;
    double last = 99.5;
    memcpy(gun1 + PFIRE_LAST_SHOT, &last, 8);
    uint32_t magazine = 7;
    memcpy(gun1 + PFIRE_MAGAZINE, &magazine, 4);
    (void)paim_receipt_take();
    char text[1024];
    assert(pfire_frame_text(text, sizeof(text)) && !strncmp(text, "PFIRE_1:12:1:", 13));
    uint64_t fold = pfire_receipt;
    assert(pfire_frame_text(text, sizeof(text)) && pfire_receipt == fold);
    /* the aims since the last receipt join it once (players/input/pilot_aim.h, the aim receipt) */
    paim_fold = 0x1234;
    assert(pfire_frame_text(text, sizeof(text)) && pfire_receipt == fold + 0x1234 && !paim_fold);
    assert(pfire_frame_text(text, sizeof(text)) && pfire_receipt == fold);
    magazine = 6;
    memcpy(gun1 + PFIRE_MAGAZINE, &magazine, 4);
    assert(pfire_frame_text(text, sizeof(text)) && pfire_receipt != fold);
    /* A HUD that already asked for this gun changes nothing: the receipt asks at the same game time on every client (live fire-S). */
    {
        unsigned reloads = test_pfire_reloads;
        double now = 200.0, polled_last = 0;
        uint32_t polled_magazine = 0;
        test_pfire_clock = now;
        uint64_t filled = pfire_filled;
        assert(pfire_frame_text(text, sizeof(text)) && test_pfire_reloads > reloads);
        assert(pfire_filled > filled && pfire_filled_tick == stats.issued); /* the receipt's fills are counted, */
        filled = pfire_filled;
        uint64_t unpolled = pfire_receipt;
        memcpy(&polled_last, gun1 + PFIRE_LAST_SHOT, 8);
        memcpy(&polled_magazine, gun1 + PFIRE_MAGAZINE, 4);
        assert(polled_last == 199.5 && polled_magazine == 20);
        last = 99.5;
        memcpy(gun1 + PFIRE_LAST_SHOT, &last, 8);
        magazine = 6;
        memcpy(gun1 + PFIRE_MAGAZINE, &magazine, 4);
        test_pfire_reload(gun1, now);
        assert(pfire_frame_text(text, sizeof(text)) && pfire_receipt == unpolled);
        assert(pfire_filled == filled); /* somebody else's not */
        char guns[256];
        assert(pfire_guns_text(guns, sizeof(guns)) && strstr(guns, ":20:") && strstr(guns, "mindless"));
        /* Inactive-group gun, unchecked gun in Component::children,
         * and previously-seen gun after switching to an empty group / leaving the ship must all refill
         * at the same game time on every client so the local HUD cannot advance them early. */
        static unsigned char gun_inactive[0x400], gun_unchecked[0x400];
        test_pfire_object(gun_inactive, 0xb5, PFIRE_WEAPON_VTABLE, ship1);
        test_pfire_object(gun_unchecked, 0xb6, PFIRE_WEAPON_VTABLE, ship1);
        double stale_last = 99.5, got_last = 0;
        uint32_t stale_mag = 6, got_mag = 0;
        memcpy(gun_inactive + PFIRE_LAST_SHOT, &stale_last, 8);
        memcpy(gun_inactive + PFIRE_MAGAZINE, &stale_mag, 4);
        memcpy(gun_unchecked + PFIRE_LAST_SHOT, &stale_last, 8);
        memcpy(gun_unchecked + PFIRE_MAGAZINE, &stale_mag, 4);
        /* Put gun_inactive in inactive primary group 0 (active is 1). */
        static uint64_t ids_inactive[1] = {0xb5};
        uint64_t *ia = ids_inactive, *ie = ids_inactive + 1;
        memcpy(group1[0], &ia, 8);
        memcpy(group1[0] + 8, &ie, 8);
        /* Put gun_unchecked ONLY in ship1's Component::children (not in any weapon group). */
        static unsigned char ctable[0x20], cblock[X4_COMPONENT_CHILDREN_BLOCK_SIZE];
        static unsigned char *ckids[1];
        ckids[0] = gun_unchecked;
        unsigned char *kb = (unsigned char *)ckids, *ke = (unsigned char *)(ckids + 1);
        memcpy(cblock + X4_OFF_COMPONENT_CHILDREN_BLOCK_BEGIN, &kb, 8);
        memcpy(cblock + X4_OFF_COMPONENT_CHILDREN_BLOCK_END, &ke, 8);
        unsigned char *bb = cblock, *be = cblock + sizeof(cblock);
        memcpy(ctable + X4_OFF_COMPONENT_CHILDREN_BLOCKS_BEGIN, &bb, 8);
        memcpy(ctable + X4_OFF_COMPONENT_CHILDREN_BLOCKS_END, &be, 8);
        unsigned char *tp = ctable;
        memcpy(ship1 + X4_OFF_COMPONENT_CHILDREN, &tp, 8);
        assert(pfire_frame_text(text, sizeof(text)));
        memcpy(&got_last, gun_inactive + PFIRE_LAST_SHOT, 8);
        memcpy(&got_mag, gun_inactive + PFIRE_MAGAZINE, 4);
        assert(got_last == 199.5 && got_mag == 20);
        memcpy(&got_last, gun_unchecked + PFIRE_LAST_SHOT, 8);
        memcpy(&got_mag, gun_unchecked + PFIRE_MAGAZINE, 4);
        assert(got_last == 199.5 && got_mag == 20);
        /* Even when slot 1 is unleased and its object changed (standing up / empty group),
         * previously-seen gun1 still refills via the slot's remembered set. */
        unsigned saved_leased = pfire_slots[0].leased;
        unsigned char *saved_obj = pilot_slots[0].object;
        pfire_slots[0].leased = 0;
        pilot_slots[0].object = NULL;
        memcpy(gun1 + PFIRE_LAST_SHOT, &stale_last, 8);
        memcpy(gun1 + PFIRE_MAGAZINE, &stale_mag, 4);
        assert(pfire_frame_text(text, sizeof(text)));
        memcpy(&got_last, gun1 + PFIRE_LAST_SHOT, 8);
        memcpy(&got_mag, gun1 + PFIRE_MAGAZINE, 4);
        assert(got_last == 199.5 && got_mag == 20);
        pfire_slots[0].leased = saved_leased;
        pilot_slots[0].object = saved_obj;
        memset(group1[0], 0, 16);
        memset(ship1 + X4_OFF_COMPONENT_CHILDREN, 0, 8);
        test_pfire_clock = 0;
        last = 99.5;
        memcpy(gun1 + PFIRE_LAST_SHOT, &last, 8);
        magazine = 6;
        memcpy(gun1 + PFIRE_MAGAZINE, &magazine, 4);
    }
    gun1[PFIRE_FIRING] = 0;
    /* The simulation takes a leased gun (vps-H3k2, tick ~466: the AI-flown slot ship's fight script
     * <shoot_at> installs a LargeTarget controller): identical on every client, so the gun is
     * re-taken at the next path_release - the AI controller deleted, a Mindless installed, the
     * trigger rewritten - counted, not a stop. */
    static unsigned char large[0xb0], multiple[0xb0], player_ctl[0xb0];
    uintptr_t vt = (uintptr_t)(X4P(0x2b7d088u));
    memcpy(large, &vt, 8);
    vt = (uintptr_t)(X4P(0x2b7cdf8u));
    memcpy(multiple, &vt, 8);
    vt = (uintptr_t)(X4P(PFIRE_PLAYER_VTABLE));
    memcpy(player_ctl, &vt, 8);
    unsigned char *large_ = large, *multiple_ = multiple, *player_ = player_ctl, *none = NULL;
    unsigned starts = test_pfire_starts, stops = test_pfire_stops;
    memcpy(gun2 + PFIRE_CONTROLLER, &large_, 8);
    stats.issued = pilot_frame_tick = 13;
    assert(pfire_before_release() && !strcmp(pfire_stage, "live") && pfire_replaced_by_sim == 1 &&
           pfire_retaken == 1);
    assert(test_pfire_stops == stops + 1 && test_pfire_starts == starts + 1);
    unsigned char *c2b = *(unsigned char **)(gun2 + PFIRE_CONTROLLER);
    assert(c2b && c2b != large && c2b[PFIRE_FLAG] == 1 && c1[PFIRE_FLAG] == 1 &&
           pfire_slots[0].guns[1].controller == c2b);
    assert(pfire_last_tick == 13 && pfire_last_slot == 1 && pfire_last_gun == 1 &&
           !strcmp(pfire_last_class, "large_target") && !pfire_last_local);
    /* The fight script's <stop_shooting> clears our trigger: rewritten from the record, counted. */
    c1[PFIRE_FLAG] = 0;
    stats.issued = pilot_frame_tick = 14;
    assert(pfire_before_release() && c1[PFIRE_FLAG] == 1 && pfire_trigger_restored == 1 &&
           pfire_retaken == 1);
    /* Taken while firing: the gun waits, its trigger untouched; once it stops firing it is re-taken. */
    memcpy(gun1 + PFIRE_CONTROLLER, &multiple_, 8);
    gun1[PFIRE_FIRING] = 1;
    stops = test_pfire_stops;
    stats.issued = pilot_frame_tick = 15;
    assert(pfire_before_release() && pfire_retake_waits == 1 && pfire_slots[0].guns[0].foreign &&
           pfire_replaced_by_sim == 2);
    assert(*(unsigned char **)(gun1 + PFIRE_CONTROLLER) == multiple && test_pfire_stops == stops &&
           c2b[PFIRE_FLAG] == 1);
    gun1[PFIRE_FIRING] = 0;
    stats.issued = pilot_frame_tick = 16;
    assert(pfire_before_release() && pfire_retaken == 2 && pfire_replaced_by_sim == 2 &&
           !pfire_slots[0].guns[0].foreign);
    c1 = *(unsigned char **)(gun1 + PFIRE_CONTROLLER);
    assert(c1 && c1 != multiple && c1[PFIRE_FLAG] == 1 && test_pfire_stops == stops + 1);
    /* Deleted without a successor: start shooting alone. */
    memcpy(gun2 + PFIRE_CONTROLLER, &none, 8);
    starts = test_pfire_starts;
    stops = test_pfire_stops;
    stats.issued = pilot_frame_tick = 17;
    assert(pfire_before_release() && pfire_retaken == 3 && test_pfire_starts == starts + 1 &&
           test_pfire_stops == stops);
    c2 = *(unsigned char **)(gun2 + PFIRE_CONTROLLER);
    assert(c2 && c2[PFIRE_FLAG] == 1 && !strcmp(pfire_last_class, "none"));
    /* Possibly this client alone: a player controller class on any ship, or any change on the local
     * player's ship - fail closed (112), and the gun is not touched. */
    memcpy(gun1 + PFIRE_CONTROLLER, &player_, 8);
    stops = test_pfire_stops;
    stats.issued = pilot_frame_tick = 18;
    assert(!pfire_before_release() && !strcmp(pfire_stage, "controller_replaced") && pfire_last_local &&
           !strcmp(pfire_last_class, "player"));
    assert(test_pfire_stops == stops && *(unsigned char **)(gun1 + PFIRE_CONTROLLER) == player_ctl);
    memcpy(gun1 + PFIRE_CONTROLLER, &c1, 8);
    pilot_slots[0].player = 1;
    memcpy(gun2 + PFIRE_CONTROLLER, &large_, 8);
    assert(!pfire_before_release() && !strcmp(pfire_stage, "controller_replaced") && pfire_last_local &&
           !strcmp(pfire_last_class, "large_target") && pfire_last_gun == 1);
    memcpy(gun2 + PFIRE_CONTROLLER, &c2, 8);
    c1[PFIRE_FLAG] = 1;
    assert(pfire_before_release() && pfire_trigger_restored == 1); /* ours again */
    pilot_slots[0].player = 0;
    /* A gun destroyed (no longer found by its id) is dropped. */
    test_pfire_objects[3].runtime = 0xdead;
    stats.issued = pilot_frame_tick = 19;
    assert(pfire_before_release() && pfire_slots[0].count == 1 && pfire_slots[0].guns[0].object == gun1 &&
           pfire_guns_lost == 1);
    char text2[1024];
    assert(pfire_frame_text(text2, sizeof(text2)));
    test_pfire_objects[3].runtime = 0xb2;
    /* After the window the triggers are cleared once; a gun the simulation took meanwhile is let go. */
    memcpy(gun1 + PFIRE_CONTROLLER, &large_, 8);
    assert(c1[PFIRE_FLAG] && c3[PFIRE_FLAG]);
    stats.issued = pilot_frame_tick = 21;
    assert(pfire_before_release() && c3[PFIRE_FLAG] == 0 && pfire_let_go == 1 &&
           pfire_slots[0].guns[0].foreign && !pfire_slots[0].guns[0].flag);
    assert(*(unsigned char **)(gun1 + PFIRE_CONTROLLER) == large);
    stats.issued = pilot_frame_tick = 22;
    assert(pfire_before_release() && pfire_let_go == 1); /* once */
    /* A stop clears what is still ours, and nothing that is not. */
    c3[PFIRE_FLAG] = 1;
    pfire_slots[1].guns[0].flag = 1;
    pfire_slots[0].guns[0].flag = 1;
    large[PFIRE_FLAG] = 1;
    pfire_restore();
    assert(!c3[PFIRE_FLAG] && large[PFIRE_FLAG] == 1 && pfire_cleared >= 1 && pfire_released);
    assert(pfire_status(text, sizeof(text)) && strstr(text, "mode=record armed=1") &&
           strstr(text, " s1=1/1/0 s2=1/1/0"));
    assert(strstr(text,
                  "replaced_by_sim=4 retaken=3 retake_waits=1 trigger_restored=1 guns_lost=1 let_go=1") &&
           strstr(text, "last_replaced=t21/s1/g0/large_target/sim"));
    /* An empty lease's look (status e<k>=): the ship's groups, the active index, the active group's IDs; a ship without
     * groups: zeros. Slot 3 and slot 8 are looked at alike. */
    {
        static _Alignas(16) unsigned char ship[PFIRE_ACTIVE + 8], group[0x18];
        unsigned char *g[2] = {group, group + 0x18};
        const uint32_t active = 0;
        memset(ship, 0, sizeof(ship));
        memset(group, 0, sizeof(group));
        pfire_look(3, ship);
        assert(!pfire_why[2].groups && !pfire_why[2].ids && !pfire_why[2].found);
        memcpy(ship + PFIRE_GROUPS, g, 16);
        memcpy(ship + PFIRE_ACTIVE, &active, 4);
        pfire_look(8, ship);
        assert(pfire_why[7].groups == 1 && !pfire_why[7].active && !pfire_why[7].ids && !pfire_why[7].found);
        {
            const uint32_t two = 2;
            memcpy(ship + PFIRE_ACTIVE, &two, 4);
            pfire_look(3, ship);
            assert(pfire_why[2].groups == 1 && pfire_why[2].active == 2 && !pfire_why[2].ids);
        }
        pfire_look(0, ship);
        pfire_look(PILOT_SLOTS + 1, ship);
        memset(pfire_why, 0, sizeof(pfire_why));
    }
    /* Script schedule: 30 of every 120 ticks per slot, offset by slot. */
    pfire_mode = PFIRE_SCRIPT;
    assert(pfire_wanted(&pilot_slots[0], 1, 10 + 113) && !pfire_wanted(&pilot_slots[0], 1, 10 + 30) &&
           pfire_wanted(&pilot_slots[1], 2, 10 + 106) && !pfire_wanted(&pilot_slots[0], 1, 9));
    /* Script fire of one slot: a shooter and a target. */
    pfire_script_mask = 2;
    assert(!pfire_wanted(&pilot_slots[0], 1, 10 + 113) && pfire_wanted(&pilot_slots[1], 2, 10 + 106));
    pfire_script_mask = 0;
    /* The UI replay's weapon family: a group change re-leases the slot's guns, old triggers cleared; without it nothing changes. */
    {
        static unsigned char ship3[0x800], gun4[0x400], gun5[0x400];
        static uint64_t only4[1] = {0xc2}, only5[1] = {0xc3};
        static unsigned char groups3[2][0x18];
        test_pfire_object(ship3, 0xc1, 0x7777, zone);
        test_pfire_object(gun4, 0xc2, PFIRE_WEAPON_VTABLE, ship3);
        test_pfire_object(gun5, 0xc3, PFIRE_WEAPON_VTABLE, ship3);
        uint64_t *a = only4, *e = only4 + 1;
        memcpy(groups3[0], &a, 8);
        memcpy(groups3[0] + 8, &e, 8);
        a = only5;
        e = only5 + 1;
        memcpy(groups3[1], &a, 8);
        memcpy(groups3[1] + 8, &e, 8);
        unsigned char *g3 = groups3[0], *g3e = groups3[0] + 2 * 0x18;
        memcpy(ship3 + PFIRE_GROUPS, &g3, 8);
        memcpy(ship3 + PFIRE_GROUPS + 8, &g3e, 8);
        uint32_t act = 0;
        memcpy(ship3 + PFIRE_ACTIVE, &act, 4);
        pfire_mode = PFIRE_RECORD;
        memset(pfire_slots, 0, sizeof(pfire_slots));
        pilot_slot_count = 1;
        pilot_start = 50;
        pilot_stop = 60;
        pilot_slots[0] = (pilot_slot){.saved = 0x53, .object = ship3, .resolved = 1, .driving = 1};
        pilot_slots[0].record.buttons = 1;
        unsigned saved_families = uirep_families;
        uirep_families = UIREP_FAMILY_WEAPONS;
        stats.issued = pilot_frame_tick = 50;
        assert(pfire_before_release() && pfire_slots[0].count == 1 && pfire_slots[0].guns[0].runtime == 0xc2);
        unsigned char *c4 = *(unsigned char **)(gun4 + PFIRE_CONTROLLER);
        assert(c4 && c4[PFIRE_FLAG] == 1);
        act = 1;
        memcpy(ship3 + PFIRE_ACTIVE, &act, 4);
        stats.issued = pilot_frame_tick = 51;
        assert(pfire_before_release() && pfire_relets == 1 && pfire_slots[0].count == 1 &&
               pfire_slots[0].guns[0].runtime == 0xc3 && !c4[PFIRE_FLAG]);
        unsigned char *c5 = *(unsigned char **)(gun5 + PFIRE_CONTROLLER);
        assert(c5 && c5[PFIRE_FLAG] == 1);
        uirep_families = 0;
        act = 0;
        memcpy(ship3 + PFIRE_ACTIVE, &act, 4);
        stats.issued = pilot_frame_tick = 52;
        assert(pfire_before_release() && pfire_relets == 1 && pfire_slots[0].guns[0].runtime == 0xc3);
        uirep_families = saved_families;
        pfire_relets = 0;
    }
    /* The active group's contents change under the same number (a refit, the ship menu's boxes), slots 2, 3 and 8: a new gun
     * is taken while the others shoot on (firing: a later tick), one listed twice is one gun, one that leaves is let go
     * with its trigger cleared, all of them replaced at once shoot the same tick, an emptied group takes guns again. */
    {
        static const unsigned test_slots[3] = {2, 3, 8};
        static unsigned char ships[3][0x800], guns[3][4][0x400], groups[3][0x18];
        static uint64_t ids[3][4];
        const unsigned saved_families = uirep_families;
        test_pfire_object_count = 0;
        test_pfire_controller_count = 0;
        pfire_follow_taken = pfire_follow_left = pfire_guns_lost = pfire_lease_waits = 0;
        for (unsigned t = 0; t < 3; t++) {
            const unsigned k = test_slots[t] - 1, base = 0x1000u * (t + 1);
            unsigned char *const ship = ships[t];
            test_pfire_object_count = 0;
            test_pfire_controller_count = 0;
            memset(test_pfire_controllers, 0, sizeof(test_pfire_controllers));
            test_pfire_object(ship, base, 0x7777, zone);
            for (unsigned g = 0; g < 4; g++) {
                test_pfire_object(guns[t][g], base + 1 + g, PFIRE_WEAPON_VTABLE, ship);
            }
            unsigned char *gb = groups[t], *ge = groups[t] + 0x18;
            memcpy(ship + PFIRE_GROUPS, &gb, 8);
            memcpy(ship + PFIRE_GROUPS + 8, &ge, 8);
            uint64_t *a = ids[t], *e = ids[t] + 1;
            memcpy(groups[t], &a, 8);
            memcpy(groups[t] + 8, &e, 8);
            ids[t][0] = base + 1;
            pfire_mode = PFIRE_RECORD;
            memset(pfire_slots, 0, sizeof(pfire_slots));
            memset(pilot_slots, 0, sizeof(pilot_slots));
            pilot_slot_count = 8;
            pilot_start = 100;
            pilot_stop = 200;
            pilot_slots[k] = (pilot_slot){.saved = 0x60 + k, .object = ship, .resolved = 1, .driving = 1};
            pilot_slots[k].record.buttons = 1;
            uirep_families = UIREP_FAMILY_WEAPONS;
            pfire_slot *const f = &pfire_slots[k];
            stats.issued = pilot_frame_tick = 100;
            assert(pfire_before_release() && f->count == 1 && pfire_follow_taken == 5 * t);
            unsigned char *const c1 = *(unsigned char **)(guns[t][0] + PFIRE_CONTROLLER);
            assert(c1[PFIRE_FLAG] == 1);
            /* two more, one of them listed twice, one firing */
            ids[t][1] = base + 2;
            ids[t][2] = base + 3;
            ids[t][3] = base + 2;
            e = ids[t] + 4;
            memcpy(groups[t] + 8, &e, 8);
            guns[t][2][PFIRE_FIRING] = 1;
            stats.issued = pilot_frame_tick = 101;
            assert(pfire_before_release() && f->count == 2 && f->guns[1].runtime == base + 2 &&
                   pfire_lease_waits == t + 1);
            unsigned char *const c2 = *(unsigned char **)(guns[t][1] + PFIRE_CONTROLLER);
            assert(c2 && c2[PFIRE_FLAG] == 1 && c1[PFIRE_FLAG] == 1 &&
                   *(unsigned char **)(guns[t][0] + PFIRE_CONTROLLER) == c1 &&
                   !*(void **)(guns[t][2] + PFIRE_CONTROLLER));
            guns[t][2][PFIRE_FIRING] = 0;
            stats.issued = pilot_frame_tick = 102;
            assert(pfire_before_release() && f->count == 3 && pfire_follow_taken == 5 * t + 2);
            /* the first leaves (it still exists): its trigger clear, the others shoot on */
            ids[t][0] = base + 3;
            e = ids[t] + 2;
            memcpy(groups[t] + 8, &e, 8);
            stats.issued = pilot_frame_tick = 103;
            assert(pfire_before_release() && f->count == 2 && !c1[PFIRE_FLAG] && c2[PFIRE_FLAG] == 1 &&
                   pfire_follow_left == 3 * t + 1);
            /* without the weapon family nothing follows */
            uirep_families = 0;
            ids[t][1] = base + 1;
            stats.issued = pilot_frame_tick = 104;
            assert(pfire_before_release() && f->count == 2 && f->guns[0].runtime == base + 2);
            uirep_families = UIREP_FAMILY_WEAPONS;
            /* a refit: both guns gone, two others in their place */
            for (unsigned o = 0; o < test_pfire_object_count; o++) {
                if (test_pfire_objects[o].runtime == base + 2 || test_pfire_objects[o].runtime == base + 3) {
                    test_pfire_objects[o].runtime = 0;
                }
            }
            ids[t][0] = base + 1;
            ids[t][1] = base + 4;
            stats.issued = pilot_frame_tick = 105;
            assert(pfire_before_release() && f->leased && f->count == 2 && f->guns[0].runtime == base + 1 &&
                   f->guns[1].runtime == base + 4);
            unsigned char *const c4 = *(unsigned char **)(guns[t][3] + PFIRE_CONTROLLER);
            assert(c1[PFIRE_FLAG] == 1 && c4 && c4[PFIRE_FLAG] == 1 && pfire_guns_lost == 2 * t + 2 &&
                   pfire_follow_taken == 5 * t + 4);
            /* an emptied group, then a gun again; another slot's lease is untouched */
            e = ids[t];
            memcpy(groups[t] + 8, &e, 8);
            stats.issued = pilot_frame_tick = 106;
            assert(pfire_before_release() && f->leased && !f->count && !c1[PFIRE_FLAG] && !c4[PFIRE_FLAG]);
            e = ids[t] + 1;
            memcpy(groups[t] + 8, &e, 8);
            stats.issued = pilot_frame_tick = 107;
            assert(pfire_before_release() && f->count == 1 && c1[PFIRE_FLAG] == 1 &&
                   pfire_follow_left == 3 * t + 3 && pfire_follow_taken == 5 * t + 5);
            for (unsigned o = 0; o < 8; o++) {
                assert(o == k || (!pfire_slots[o].leased && !pfire_slots[o].count));
            }
        }
        static char status[4096];
        assert(pfire_status(status, sizeof(status)) && strstr(status, " follow=15/9 "));
        uirep_families = saved_families;
        pfire_follow_taken = pfire_follow_left = pfire_guns_lost = pfire_lease_waits = 0;
        test_pfire_object_count = 0;
        memset(test_pfire_controllers, 0, sizeof(test_pfire_controllers));
        test_pfire_controller_count = 0;
    }
    /* A player who left the controls, for their feet or for another post, leaves the guns to the ship's captain, and has
     * them back on sitting down there again. When another player sits down at the controls the guns are that player's
     * alone, whichever of the two numbers is higher; the launchers too. */
    {
        static const unsigned pairs[4][2] = {{3, 2}, {2, 3}, {1, 2}, {2, 8}}; /* on foot, at the controls */
        const unsigned saved_families = uirep_families;
        const int saved_both = pfire_both_on, saved_foot = pfoot_armed;
        const unsigned saved_state = pfoot_state;
        unsigned char *const saved_controller = pnat_controller;
        static pslot_slot saved_seats[PILOT_SLOTS + 1];
        memcpy(saved_seats, pslots, sizeof(pslots));
        memset(&pfire_yielded, 0, sizeof(pfire_yielded));
        for (unsigned t = 0; t < 4; t++) {
            static unsigned char ship[0x800], other[0x800], gun[0x400], launcher[0x400], group[0x18];
            static uint64_t id[1] = {0x5002};
            const unsigned walker = pairs[t][0], pilot = pairs[t][1];
            pfire_slot *const left = &pfire_slots[walker - 1], *const flies = &pfire_slots[pilot - 1];
            unsigned char *a = (unsigned char *)id, *e = (unsigned char *)(id + 1), *g = group,
                          *ge = group + 0x18, *c = NULL;
            test_pfire_object_count = 0;
            test_pfire_controller_count = 0;
            memset(test_pfire_controllers, 0, sizeof(test_pfire_controllers));
            test_pfire_object(ship, 0x5001, 0x7777, zone);
            test_pfire_object(gun, 0x5002, PFIRE_WEAPON_VTABLE, ship);
            test_pfire_object(launcher, 0x5003, PFIRE_LAUNCHER_VTABLE, ship);
            test_pfire_object(other, 0x5004, 0x7777, zone);
            memcpy(group, &a, 8);
            memcpy(group + 8, &e, 8);
            memcpy(ship + PFIRE_GROUPS, &g, 8);
            memcpy(ship + PFIRE_GROUPS + 8, &ge, 8);
            pfire_mode = PFIRE_RECORD;
            pfire_both_on = 0;
            uirep_families = UIREP_FAMILY_WEAPONS;
            memset(pfire_slots, 0, sizeof(pfire_slots));
            memset(pfire_missiles, 0, sizeof(pfire_missiles));
            memset(pilot_slots, 0, sizeof(pilot_slots));
            memset(pslots, 0, sizeof(pslots));
            pilot_slot_count = 8;
            pilot_start = 90;
            pilot_stop = 200;
            /* the walker flies the ship, the pilot another one: the guns are the walker's */
            pilot_slots[walker - 1] =
                    (pilot_slot){.saved = 0x71, .object = ship, .resolved = 1, .driving = 1};
            pilot_slots[walker - 1].record.buttons = 1;
            pilot_slots[pilot - 1] =
                    (pilot_slot){.saved = 0x72, .object = other, .resolved = 1, .driving = 1};
            pilot_slots[pilot - 1].record.buttons = 1;
            pslots[walker].seated = 1;
            pslots[walker].ship = ship;
            pslots[pilot].seated = 1;
            pslots[pilot].ship = other;
            pfoot_armed = 1;
            pfoot_state = PFOOT_SEATED;
            stats.issued = pilot_frame_tick = 95;
            assert(pfire_before_release() && left->leased && left->count == 1 && !flies->leased &&
                   !pfire_yielded.captain);
            memcpy(&c, gun + PFIRE_CONTROLLER, 8);
            assert(c && c[PFIRE_FLAG] == 1);
            /* up on their feet, the trigger still held: let go in the same step; the captain's controller stays */
            unsigned char *captain = NULL, *now = NULL;
            uint64_t list[3] = {0};
            const unsigned fired = test_pfire_stops;
            const uint64_t retaken = pfire_retaken;
            pslots[walker].walking = walker != 1;
            pfoot_state = walker == 1 ? PFOOT_WALKING : PFOOT_SEATED;
            stats.issued = pilot_frame_tick = 96;
            assert(pfire_before_release() && !left->leased && !left->count && !c[PFIRE_FLAG] &&
                   pfire_yielded.captain == 1);
            test_pfire_shoot_at(gun, other, list, 0, 0.0f, 0);
            memcpy(&captain, gun + PFIRE_CONTROLLER, 8);
            assert(captain && captain != c);
            stats.issued = pilot_frame_tick = 97;
            assert(pfire_before_release() && !left->leased && !flies->leased);
            /* at another post: still the captain's */
            pslots[walker].walking = 0;
            pslots[walker].at_post = walker == 1 ? 0 : 5;
            pfoot_state = walker == 1 ? PFOOT_POST : PFOOT_SEATED;
            stats.issued = pilot_frame_tick = 98;
            assert(pfire_before_release() && !left->leased && !flies->leased);
            /* player 1 getting up from there, a step without a PlayerController: still the captain's */
            pnat_controller = NULL;
            pfoot_state = walker == 1 ? PFOOT_LEAVING : PFOOT_SEATED;
            stats.issued = pilot_frame_tick = 98;
            assert(pfire_before_release() && !left->leased && !flies->leased);
            memcpy(&now, gun + PFIRE_CONTROLLER, 8);
            assert(now == captain && test_pfire_stops == fired && pfire_retaken == retaken &&
                   pfire_yielded.captain == 1);
            /* back at the controls: the guns are the player's again, and stay so while X4 still has to take the
             * PlayerController of one who gets up */
            pslots[walker].at_post = 0;
            pfoot_state = PFOOT_SEATED;
            stats.issued = pilot_frame_tick = 99;
            assert(pfire_before_release() && left->leased && left->count == 1 &&
                   test_pfire_stops == fired + 1);
            memcpy(&c, gun + PFIRE_CONTROLLER, 8);
            assert(c && c != captain && c[PFIRE_FLAG] == 1);
            pnat_controller = c;
            pfoot_state = walker == 1 ? PFOOT_LEAVING : PFOOT_SEATED;
            assert(pfire_before_release() && left->leased && c[PFIRE_FLAG] == 1);
            pslots[walker].walking = walker != 1;
            pfoot_state = walker == 1 ? PFOOT_WALKING : PFOOT_SEATED;
            pilot_slots[walker - 1].driving = 0;
            stats.issued = pilot_frame_tick = 100;
            assert(pfire_before_release() && !left->leased && !flies->leased && !c[PFIRE_FLAG] &&
                   pfire_yielded.captain == 2);
            /* the pilot in the ship, but at another post: nobody's */
            pilot_slots[pilot - 1].object = ship;
            pslots[pilot].ship = ship;
            pslots[pilot].at_post = 5;
            stats.issued = pilot_frame_tick = 101;
            assert(pfire_before_release() && !left->leased && !flies->leased && !c[PFIRE_FLAG] &&
                   pfire_yielded.other == 2 * t);
            /* at the controls: the guns are theirs in the same step, and shoot in every step from there on */
            pslots[pilot].at_post = 0;
            for (uint64_t step = 102; step < 106; step++) {
                stats.issued = pilot_frame_tick = step;
                assert(pfire_before_release() && !left->leased && !left->count && flies->leased &&
                       flies->count == 1 && c[PFIRE_FLAG] == 1 && flies->guns[0].flag == 1 &&
                       pfire_yielded.other == 2 * t);
            }
            /* a trigger the walker still had set, and a launcher it still had at work, go with the lease */
            *left = *flies;
            pfire_missiles[walker - 1].count = 1;
            pfire_missiles[walker - 1].shooting = 1;
            pfire_missiles[walker - 1].launchers[0] = (pfire_gun){.object = launcher, .runtime = 0x5003};
            const unsigned stops = test_pfire_stops;
            stats.issued = pilot_frame_tick = 106;
            assert(pfire_before_release() && !left->leased && !pfire_missiles[walker - 1].count &&
                   test_pfire_stops == stops + 1 && c[PFIRE_FLAG] == 1 && pfire_yielded.other == 2 * t + 1);
            pfire_both_on = 1;
            uirep_families = UIREP_FAMILY_WEAPONS | UIREP_FAMILY_MISSILES;
            pfire_missiles[walker - 1].count = 1;
            pfire_missiles[walker - 1].launchers[0] = (pfire_gun){.object = launcher, .runtime = 0x5003};
            stats.issued = pilot_frame_tick = 107;
            assert(pfire_before_release() && !pfire_missiles[walker - 1].count &&
                   test_pfire_stops == stops + 2 && c[PFIRE_FLAG] == 1 && pfire_yielded.other == 2 * t + 2);
            pfire_both_on = 0;
            uirep_families = UIREP_FAMILY_WEAPONS;
            /* the pilot gets up as well: nobody flies it, its guns are its captain's */
            pslots[pilot].walking = 1;
            pilot_slots[pilot - 1].driving = 0;
            stats.issued = pilot_frame_tick = 108;
            assert(pfire_before_release() && !left->leased && !flies->leased && !c[PFIRE_FLAG] &&
                   pfire_yielded.other == 2 * t + 2 && pfire_yielded.captain == 3);
            pfire_yielded.captain = 0;
        }
        pfire_yielded.captain = 12;
        static char status[4096];
        assert(pfire_status(status, sizeof(status)) &&
               strstr(status, " yielded=8 captains=12 last_replaced="));
        /* A ship player 2 gave to player 1, who flies it: a lease player 2 still has ends with the gift, the guns are
         * player 1's alone, and they stay so when nobody flies it. */
        {
            static unsigned char ship[0x800], gun[0x400], group[0x18], anchor[0x30], node[0x60];
            static uint64_t id[1] = {0x5012};
            pfire_slot *const left = &pfire_slots[1], *const flies = &pfire_slots[0];
            unsigned char *a = (unsigned char *)id, *e = (unsigned char *)(id + 1), *g = group,
                          *ge = group + 0x18, *c = NULL, *n = node;
            void *(*const owner_was)(void *) = uitrade_owner_fn;
            unsigned char *(*const anchor_was)(void) = fpres_anchor_test;
            test_pfire_object_count = 0;
            test_pfire_controller_count = 0;
            memset(test_pfire_controllers, 0, sizeof(test_pfire_controllers));
            test_pfire_object(ship, 0x5011, 0x7777, zone);
            test_pfire_object(gun, 0x5012, PFIRE_WEAPON_VTABLE, ship);
            memcpy(group, &a, 8);
            memcpy(group + 8, &e, 8);
            memcpy(ship + PFIRE_GROUPS, &g, 8);
            memcpy(ship + PFIRE_GROUPS + 8, &ge, 8);
            test_pfire_faction(test_pfire_company, "player");
            test_pfire_faction(node + FPRES_N_FACTION, "x4lan_player2");
            memcpy(node + FPRES_N_KEY, node + FPRES_N_FACTION + FPRES_F_HASH, 8);
            memcpy(anchor + FPRES_N_LEFT, &n, 8);
            test_pfire_given_anchor = anchor;
            memset(pfire_slots, 0, sizeof(pfire_slots));
            memset(pfire_missiles, 0, sizeof(pfire_missiles));
            memset(pilot_slots, 0, sizeof(pilot_slots));
            memset(pslots, 0, sizeof(pslots));
            pilot_slots[0] = (pilot_slot){.saved = 0x71, .object = ship, .resolved = 1, .driving = 1};
            pilot_slots[0].record.buttons = 1;
            pilot_slots[1] = (pilot_slot){.saved = 0x72, .object = ship, .resolved = 1};
            pslots[2].seated = pslots[2].walking = 1;
            pslots[2].ship = ship;
            pfoot_armed = 1;
            pfoot_state = PFOOT_SEATED;
            pfire_yielded.other = 0;
            stats.issued = pilot_frame_tick = 110;
            assert(pfire_before_release() && !left->leased && flies->leased && !pfire_yielded.other);
            memcpy(&c, gun + PFIRE_CONTROLLER, 8);
            assert(c && c[PFIRE_FLAG] == 1);
            *left = *flies;
            uitrade_owner_fn = test_pfire_owner;
            fpres_anchor_test = test_pfire_anchor;
            assert(uitrade_company_keep(2, "x4lan_player2") == 1 && uitrade_ship_given(2, ship) == 1);
            for (uint64_t step = 111; step < 114; step++) {
                stats.issued = pilot_frame_tick = step;
                assert(pfire_before_release() && !left->leased && !left->count && flies->leased &&
                       flies->count == 1 && c[PFIRE_FLAG] == 1 && pfire_yielded.other == 1);
            }
            pilot_slots[0].driving = 0;
            pilot_slots[0].record.buttons = 0;
            stats.issued = pilot_frame_tick = 114;
            assert(pfire_before_release() && !left->leased && !c[PFIRE_FLAG] && pfire_yielded.other == 1);
            assert(uitrade_company_keep(2, "") == 1 && !uitrade_ship_given(2, ship));
            uitrade_owner_fn = owner_was;
            fpres_anchor_test = anchor_was;
        }
        memcpy(pslots, saved_seats, sizeof(pslots));
        memset(pfire_slots, 0, sizeof(pfire_slots));
        memset(pfire_missiles, 0, sizeof(pfire_missiles));
        memset(pilot_slots, 0, sizeof(pilot_slots));
        uirep_families = saved_families;
        pfire_both_on = saved_both;
        pfoot_armed = saved_foot;
        pnat_controller = saved_controller;
        pfoot_state = saved_state;
        memset(&pfire_yielded, 0, sizeof(pfire_yielded));
        pfire_missile_stops = pfire_follow_taken = pfire_follow_left = pfire_guns_lost = pfire_lease_waits = 0;
        test_pfire_object_count = 0;
        memset(test_pfire_controllers, 0, sizeof(test_pfire_controllers));
        test_pfire_controller_count = 0;
    }
    /* The missile family: slot 2's active secondary group, its launchers only, shoots at slot 2's soft target while the
     * record holds the secondary trigger; a new target re-aims, a release, a group without launchers, the window end. */
    {
        static unsigned char ship5[0x800], ml1[0x400], ml2[0x400], gun6[0x400], target1[0x400],
                target2[0x400], player2[0x7000], groups5[2][0x18];
        static uint64_t sec[3] = {0xd2, 0xd3, 0xd4};
        test_pfire_object(ship5, 0xd1, 0x7777, zone);
        test_pfire_object(ml1, 0xd2, PFIRE_LAUNCHER_VTABLE, ship5);
        test_pfire_object(ml2, 0xd3, PFIRE_LAUNCHER_VTABLE, ship5);
        test_pfire_object(gun6, 0xd4, PFIRE_WEAPON_VTABLE, ship5);
        test_pfire_object(target1, 0xe1, 0x7777, zone);
        test_pfire_object(target2, 0xe2, 0x7777, zone);
        uint64_t *a = sec, *e = sec + 3;
        memcpy(groups5[0], &a, 8);
        memcpy(groups5[0] + 8, &e, 8);
        unsigned char *g5 = groups5[0], *g5e = groups5[0] + 2 * 0x18;
        memcpy(ship5 + PFIRE_GROUPS2, &g5, 8);
        memcpy(ship5 + PFIRE_GROUPS2 + 8, &g5e, 8);
        uint32_t act = 0;
        memcpy(ship5 + PFIRE_ACTIVE2, &act, 4);
        unsigned char *saved_player = pslots[2].player;
        pslots[2].player = player2;
        memset(player2 + PFIRE_SOFT_TARGET, 0, 8);
        pfire_mode = PFIRE_RECORD;
        memset(pfire_slots, 0, sizeof(pfire_slots));
        memset(pfire_missiles, 0, sizeof(pfire_missiles));
        memset(pilot_slots, 0, sizeof(pilot_slots));
        pilot_slot_count = 2;
        pilot_start = 70;
        pilot_stop = 80;
        pilot_slots[1] = (pilot_slot){.saved = 0x54, .object = ship5, .resolved = 1, .driving = 1};
        unsigned saved_families = uirep_families;
        uirep_families = UIREP_FAMILY_MISSILES | UIREP_FAMILY_TARGET;
        pfire_shoot_at_override = test_pfire_shoot_at;
        test_pfire_shots = 0;
        unsigned stops = test_pfire_stops;
        test_pfire_missile_tick(70, 1);
        assert(pfire_missile_no_target == 1 && !test_pfire_shots && !pfire_missiles[1].shooting);
        uint64_t id = 0xe1;
        memcpy(player2 + PFIRE_SOFT_TARGET, &id, 8);
        test_pfire_missile_tick(71, 1);
        assert(test_pfire_shots == 2 && pfire_missile_starts == 1 && pfire_missiles[1].shooting &&
               pfire_missiles[1].count == 2 && pfire_missiles[1].target == 0xe1 &&
               test_pfire_shot_target == target1 && *(void **)(ml1 + PFIRE_CONTROLLER) &&
               *(void **)(ml2 + PFIRE_CONTROLLER) && !*(void **)(gun6 + PFIRE_CONTROLLER));
        char text[96];
        assert(pfire_frame_text(text, sizeof(text)) && strstr(text, ":M0.0/1.2"));
        test_pfire_missile_tick(72, 1);
        assert(test_pfire_shots == 2 && pfire_missile_starts == 1);   /* held: nothing new */
        id = 0xe2;
        memcpy(player2 + PFIRE_SOFT_TARGET, &id, 8);
        test_pfire_missile_tick(73, 1);
        assert(test_pfire_stops == stops + 2 && pfire_missile_stops == 1 && test_pfire_shots == 4 &&
               pfire_missile_starts == 2 && test_pfire_shot_target == target2 &&
               pfire_missiles[1].target == 0xe2);
        test_pfire_missile_tick(74, 0);
        assert(pfire_missile_stops == 2 && !pfire_missiles[1].shooting &&
               !*(void **)(ml1 + PFIRE_CONTROLLER));
        act = 1;
        memcpy(ship5 + PFIRE_ACTIVE2, &act, 4);
        test_pfire_missile_tick(75, 1);
        assert(pfire_missile_empty == 1 && !pfire_missiles[1].shooting &&
               test_pfire_shots == 4);  /* group 1: none */
        act = 0;
        memcpy(ship5 + PFIRE_ACTIVE2, &act, 4);
        test_pfire_missile_tick(76, 1);
        assert(pfire_missile_starts == 3 && test_pfire_shots == 6);
        test_pfire_missile_tick(81, 1);
        assert(pfire_missile_stops == 3 && !pfire_missiles[1].shooting);   /* the window end stops */
        char status[1024];
        assert(pfire_status(status, sizeof(status)) && strstr(status, "missiles=3/3/1/1"));
        /* Without the family nothing of this runs. */
        uirep_families = UIREP_FAMILY_TARGET;
        test_pfire_missile_tick(77, 1);
        assert(test_pfire_shots == 6 && !pfire_missiles[1].shooting);
        uirep_families = saved_families;
        pfire_shoot_at_override = NULL;
        pslots[2].player = saved_player;
        memset(pfire_missiles, 0, sizeof(pfire_missiles));
        pfire_missile_starts = pfire_missile_stops = pfire_missile_empty = pfire_missile_no_target = 0;
        pstk_fire_tick[1] = 0;
        pstk_fire2_on[1] = 0;
    }
    test_pfire_both_triggers(zone);
    /* Reset to default off. */
    patk_restore();
    assert(!patk_installed && !memcmp(X4P(PATK_SITE), patk_site_original, 10));
    memset(X4P(PATK_SITE), 0, 10);
    memset(X4P(PATK_POST_SITE), 0, 5);
    memset(X4P(PATK_OWNER_SITE), 0, 5);
    memset(X4P(PATK_BOOST_SITE), 0, 7);
    memset(X4P(PATK_OWNER_CALL), 0, 6);
    memset(X4P(PATK_REL_ADD_SITE), 0, 5);
    memset(X4P(PATK_REL_SET_SITE), 0, 5);
    memset(X4P(PATK_CLAIM_SITE), 0, 6);
    memset(X4P(PATK_CLAIM_PILOT_SITE), 0, 10);
    patk_pins_checked = 0;
    patk_restored = 0;
    patk_stage = "off";
    pfire_armed = 0;
    pfire_mode = PFIRE_OFF;
    pfire_pins_checked = 0;
    pfire_released = 0;
    pfire_stage = "off";
    memset(pfire_slots, 0, sizeof(pfire_slots));
    pfire_frames = pfire_tick = pfire_triggered = pfire_lease_waits = pfire_installs =
            pfire_replaced_at_lease = pfire_cleared = pfire_receipt_tick = pfire_receipt = 0;
    pfire_replaced_by_sim = pfire_retaken = pfire_retake_waits = pfire_trigger_restored = pfire_guns_lost =
            pfire_let_go = pfire_last_tick = 0;
    pfire_last_slot = pfire_last_gun = 0;
    pfire_last_local = 0;
    pfire_last_class = "none";
    pfire_failures = 0;
    pfire_find_override = NULL;
    memset(pilot_slots, 0, sizeof(pilot_slots));
    pilot_slot_count = 0;
    pilot_start = pilot_stop = pilot_frame_tick = 0;
    pilot_armed = 0;
    memset(X4P(PFIRE_START), 0, 16);
    memset(X4P(PFIRE_STOP), 0, 16);
    memset(X4P(PFIRE_RELOAD), 0, 16);
    pfire_now = saved_now;
    stats.issued = saved_issued;
    stats.active = saved_active;
    world_identity_installed = saved_identity;
    ui_thread = saved_ui;
    printf("pilot fire group discovery/lease/replace/wait/trigger/travel mask/simulation re-take (H3k2)/trigger restore/lost gun/"
           "local fail-closed/window end let-go/stop/script/receipt/group re-lease/missiles at the soft target/both triggers tests PASS\n");
}
