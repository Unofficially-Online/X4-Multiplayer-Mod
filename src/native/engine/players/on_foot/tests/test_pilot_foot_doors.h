/* players/on_foot/pilot_foot_doors.h: the answer about a trigger with walking slots
 * (synthetic: X4's own test and the walking slots are stood in for; the doors themselves are
 * checked live: tools/dev/action_tests.py rooms). */
static unsigned char test_pfdoor_players[4][8];
static int test_pfdoor_calls;
static const void *test_pfdoor_at; /* the one entity that stands at the trigger */
static unsigned test_pfdoor_walking; /* bit k: slot k walks */
static uint64_t test_pfdoor_native(void *unused, void *entity, void *component, void *trigger) {
    (void)unused;
    (void)component;
    (void)trigger;
    ++test_pfdoor_calls;
    return 0x1200u | (entity == test_pfdoor_at ? 1u : 0u);
}
static unsigned char *test_pfdoor_walker(unsigned k) {
    return k < 4 && (test_pfdoor_walking >> k & 1u) ? test_pfdoor_players[k] : NULL;
}
static int test_pfdoor_slot(unsigned char *player, void *component, void *trigger) {
    return (int)(test_pfdoor_native(NULL, player, component, trigger) & 1u);
}
/* The fighter is in a carrier bay, but the player's held room is the fighter's cockpit. */
static struct {
    pfwhy_class_fn vt[X4_SLOT_COMPONENT_IS_CLASS + 1];
    unsigned char carrier[264], bay[264], fighter[264], cockpit[264], door[X4_OFF_POSITIONAL_ANIMATIONS + 8],
            room[264];
    unsigned char controller[1024], player[264];
    int own_calls;
} test_why;

static unsigned char test_pfwhy_is(unsigned char *self, int cls) {
    int mine = 0;
    memcpy(&mine, self + 256, sizeof(mine));
    return mine == cls;
}
static void test_pfwhy_make(unsigned char *c, uint64_t id, int cls, unsigned char *parent) {
    pfwhy_class_fn *vt = test_why.vt;
    memset(c, 0, 264);
    memcpy(c, &vt, 8);
    memcpy(c + X4_OFF_COMPONENT_RUNTIME_ID, &id, 8);
    memcpy(c + X4_OFF_COMPONENT_PARENT, &parent, 8);
    memcpy(c + 256, &cls, 4);
}
static void test_pfwhy_own(unsigned char *player, unsigned char *component, unsigned char *trigger,
                           int answer) {
    (void)player;
    (void)component;
    (void)trigger;
    (void)answer;
    ++test_why.own_calls;
}
static void test_pfwhy_first_player(void) {
    const int was = pfdoor_installed;
    const pfdoor_present_fn native = pfdoor_native;
    unsigned char *const p1 = pslot_p1;
    const pfwhy_own_fn own = pfwhy_own_of;
    unsigned char *(*const walker)(unsigned) = pfdoor_walker_of;
    static unsigned char box[8];
    uintptr_t parts[2] = {0x1000u, 0x1040u};
    uintptr_t *parts_p = parts;
    memcpy(test_why.door + X4_OFF_POSITIONAL_ANIMATIONS, &parts_p, sizeof(parts_p));
    pfdoor_native = test_pfdoor_native;
    pfwhy_own_of = test_pfwhy_own;
    pfdoor_walker_of = test_pfdoor_walker;
    test_pfdoor_walking = 0;
    test_pfdoor_at = NULL;
    pslot_p1 = test_why.player;
    pfdoor_installed = 1;
    test_why.own_calls = 0;
    (void)pfdoor_present(NULL, test_why.player, test_why.door, box);
    (void)pfdoor_present(NULL, test_why.controller, test_why.door, box);
    assert(test_why.own_calls == 1);
    pfdoor_installed = 0;
    (void)pfdoor_present(NULL, test_why.player, test_why.door, box);
    assert(test_why.own_calls == 1);
    pfdoor_installed = was;
    pfdoor_native = native;
    pslot_p1 = p1;
    pfwhy_own_of = own;
    pfdoor_walker_of = walker;
    pfdoor_asks = pfdoor_slot_asks = pfdoor_opened = pfdoor_other_room = pfdoor_far = 0;
    memset(&pfdoor_last, 0, sizeof(pfdoor_last));
}
static void test_pfwhy_floor(void) {
    char row[1024];
    unsigned char *const keep = pslots[2].player;
    unsigned char *floor = NULL, *held = test_why.cockpit;
    unsigned char *fpc = test_why.controller;
    memset(pfground, 0, sizeof(pfground));
    pslots[2].player = test_why.player;
    memcpy(test_why.player + X4_OFF_COMPONENT_PARENT, &held, 8);
    assert(pfground_status(row, sizeof(row)) > 0 && !strcmp(row, " ground=-"));
    memcpy(fpc + X4_OFF_FIRST_PERSON_CONTROLLER_FLOOR, &floor, 8);
    pfground_note(2, fpc);
    floor = held;
    memcpy(fpc + X4_OFF_FIRST_PERSON_CONTROLLER_FLOOR, &floor, 8);
    pfground_note(2, fpc);
    pfground_note(2, fpc);
    assert(pfground_status(row, sizeof(row)) > 0 && !strcmp(row, " ground=2:1/2/0,"));
    stats.issued = 1300;
    floor = test_why.bay;
    memcpy(fpc + X4_OFF_FIRST_PERSON_CONTROLLER_FLOOR, &floor, 8);
    pfground_note(2, fpc);
    stats.issued = 1301;
    pfground_note(2, fpc);
    assert(pfground_status(row, sizeof(row)) > 0);
    assert(!strcmp(row, " ground=2:1/2/2:1300:43114:43114:43000:7d52c,"));
    held = floor;
    memcpy(test_why.player + X4_OFF_COMPONENT_PARENT, &held, 8);
    pfground_note(2, fpc);
    assert(pfground[2].same == 3 && pfground[2].other == 2);
    pfground_note(1, fpc);
    pfground_note(2, NULL);
    assert(pfground[2].same == 3);
    pslots[2].player = keep;
    memset(pfground, 0, sizeof(pfground));
}
/* A door opens for somebody on their way to it: at 4 m/s it is asked 1.8 m sooner; not for one who stands, walks
 * away, is carried or was last asked about long ago. */
static void test_pilot_foot_door_comes(void) {
    static pfdoor_track tracks[PFDOOR_TRACKS];
    const float box[14] = {0.09f, 2, 1.52f, 0, -9.41f, 0, -13.94f, 0, 0, 0, 0, 0, 2.0f, 2.0f};
    const unsigned char rooms[2] = {0};
    const double step = 0.02;
    float at[3] = {-4.0f, 0, -13.94f};
    double now = 100;
    int first = 0, reach = 0;
    memset(tracks, 0, sizeof(tracks));
    for (int i = 0; i < 100; i++, now += step, at[0] -= 0.08f) {
        const int comes = pfdoor_comes(tracks, &rooms[0], now, at, box);
        first = comes && !first ? i : first;
        reach = pfdoor_in_cylinder(at, box) && !reach ? i : reach;
    }
    assert(first > 1 && reach - first >= 21 && reach - first <= 23); /* 0.45 s of 0.02 s */
    at[0] = -6.5f;
    now += 1; /* asked about a second ago: no motion, then none */
    assert(!pfdoor_comes(tracks, &rooms[0], now, at, box));
    assert(!pfdoor_comes(tracks, &rooms[0], now += step, at, box));
    at[0] += 0.08f; /* away */
    assert(!pfdoor_comes(tracks, &rooms[0], now += step, at, box));
    at[0] -= 0.5f; /* 25 m/s: carried */
    assert(!pfdoor_comes(tracks, &rooms[0], now += step, at, box));
    at[0] -= 0.08f;
    assert(pfdoor_comes(tracks, &rooms[0], now += step, at, box));
    assert(pfdoor_comes(tracks, &rooms[0], now, at, box));  /* a second trigger in the same step */
    assert(!pfdoor_comes(tracks, &rooms[1], now, at, box)); /* another component: its own motion */
}
static void test_pilot_foot_door_why(void) {
    const uint64_t issued = stats.issued;
    char row[1024];
    test_why.vt[X4_SLOT_COMPONENT_IS_CLASS] = test_pfwhy_is;
    unsigned char *cockpit = test_why.cockpit, *door = test_why.door, *bay = test_why.bay;
    test_pfwhy_make(test_why.carrier, 0x43000, X4_CLASS_ID_SHIP, NULL);
    test_pfwhy_make(bay, 0x43114, X4_CLASS_ID_ROOM, test_why.carrier);
    test_pfwhy_make(test_why.fighter, 0x64b3c, X4_CLASS_ID_SHIP, bay);
    test_pfwhy_make(cockpit, 0x7d52c, X4_CLASS_ID_ROOM, test_why.fighter);
    test_pfwhy_make(door, 0x7d600, 16, test_why.fighter);
    test_pfwhy_make(test_why.room, 0x43200, X4_CLASS_ID_ROOM, test_why.carrier);
    pfwhy_reset();
    const float box[14] = {1, 2, 0.5f, 0, 10, 0, -3, 0, 0, 0, 0, 0, 1.5f, 0.25f};
    const float inside[3] = {10.5f, 1, -3.2f}, across[3] = {13.5f, 0, -3}, above[3] = {10, 3.25f, -3};
    assert(pfdoor_excess(inside, box) <= 0);
    assert(fabsf(pfdoor_excess(across, box) - 1.0f) < 1e-4f);
    assert(fabsf(pfdoor_excess(above, box) - 1.0f) < 1e-4f);
    assert(pfwhy_status(row, sizeof(row)) > 0 && !strcmp(row, " door_why=-"));
    stats.issued = 1210;
    pfwhy_note(2, 'r', door, cockpit, bay, 0.4f);
    pfwhy_note(2, 'f', test_why.room, cockpit, cockpit, 3.0f);
    assert(pfwhy[2].result == 'r' && pfwhy_near[2] == 1);
    assert(pfwhy_status(row, sizeof(row)) > 0);
    assert(strstr(row, " door_why=2:1:1200:r:0.40:7d600:7d52c:43114:x64b3c>r43114>x43000,"));
    stats.issued = 1260;
    pfwhy_note(2, 'f', test_why.room, cockpit, cockpit, 3.0f);
    assert(pfwhy[2].chain[0] == pfwhy_id(test_why.carrier) && !pfwhy[2].tags[1] && pfwhy_near[2] == 1);
    pfwhy_note(1, 'O', door, cockpit, cockpit, -0.5f);
    pfwhy_note(0, 'r', door, NULL, NULL, 0.0f);
    pfwhy_note(PILOT_SLOTS + 1, 'r', door, NULL, NULL, 0.0f);
    assert(pfwhy_status(row, sizeof(row)) > 0);
    assert(strstr(row, " door_why=1:0:1260:O:-0.50:7d600:7d52c:7d52c:x64b3c>"));
    assert(strstr(row, ",2:1:1260:f:3.00:43200:") && !pfwhy_status(row, 20));
    test_pfwhy_first_player();
    test_pfwhy_floor();
    pfwhy_reset();
    stats.issued = issued;
}
/* c_kept_nobody.h's stub, jumped to from a frame like the pass's: rdi the component, rbx its trigger, the
 * moved instruction's word at [rbp+0x90]. A no comes back with that word, a yes goes on at the other place. */
static int test_pfnobody_yes;
static void *test_pfnobody_got[3];
static uint64_t test_pfnobody_answer(void *unused, void *nobody, void *component, void *trigger) {
    (void)unused;
    test_pfnobody_got[0] = nobody;
    test_pfnobody_got[1] = component;
    test_pfnobody_got[2] = trigger;
    return test_pfnobody_yes ? 1u : 0xab00u; /* the low byte alone is the answer */
}
static void test_pilot_foot_door_nobody(void) {
    /* push rbx, rdi, rbp; sub rsp,0x20; mov rdi,rcx; mov rbx,rdx; lea rbp,[r8-0x90]; jmp [stub]; then at +0x22
     * the way back (rax as the moved instruction left it) and at +0x2a the yes (1) */
    static const unsigned char head[0x1a] = {0x53, 0x57, 0x55, 0x48, 0x83, 0xec, 0x20, 0x48, 0x89,
                                             0xcf, 0x48, 0x89, 0xd3, 0x49, 0x8d, 0xa8, 0x70, 0xff,
                                             0xff, 0xff, 0xff, 0x25, 0,    0,    0,    0};
    static const unsigned char tail[] = {0x48, 0x83, 0xc4, 0x20, 0x5d, 0x5f, 0x5b, 0xc3, 0xb8, 1,   0,
                                         0,    0,    0x48, 0x83, 0xc4, 0x20, 0x5d, 0x5f, 0x5b, 0xc3};
    unsigned char *const page = VirtualAlloc(NULL, 4096, MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE);
    unsigned char *const stub = page + 0x100;
    const uint64_t word = 0x77;
    unsigned char component[8], trigger[8];
    assert(page);
    memcpy(page, head, sizeof(head));
    memcpy(page + 0x1a, &stub, 8);
    memcpy(page + 0x22, tail, sizeof(tail));
    pfnobody_stub(stub, (void *)test_pfnobody_answer, page + 0x22, page + 0x2a);
    FlushInstructionCache(GetCurrentProcess(), page, 4096);
    uint64_t (*const pass)(void *, void *, const uint64_t *) =
            (uint64_t (*)(void *, void *, const uint64_t *))(void *)page;
    test_pfnobody_got[0] = page;
    test_pfnobody_yes = 0;
    assert(pass(component, trigger, &word) == 0x77);
    assert(!test_pfnobody_got[0] && test_pfnobody_got[1] == component && test_pfnobody_got[2] == trigger);
    test_pfnobody_yes = 1;
    assert(pass(component, trigger, &word) == 1);
    VirtualFree(page, 0, MEM_RELEASE);
    puts("pilot foot doors: a trigger X4 found nobody at is asked once more, for the walking slots PASS");
}
/* c_kept_place.h: the stub called from a frame like X4's test (the trigger in r15, the flag 0), the
 * simulation's place handed on for X4's own player whatever the copy says, and what is counted. */
static float test_pfplace_old[3], test_pfplace_now[3];
static int test_pfplace_timed;
static int test_pfplace_time(double *now) {
    *now = 2.5;
    return test_pfplace_timed;
}
static void *test_pfplace_copy(void *entity, float *m, void *component, unsigned char flag) {
    assert(entity && component && !flag && m[4] == 1.0f && m[0] == 0.0f);
    memcpy(m, test_pfplace_old, sizeof(test_pfplace_old));
    return m;
}
static void test_pfplace_relative(void *entity, float *m, double now, void *component, unsigned char flag) {
    assert(entity && component && !flag && now == 2.5 && m[4] == 1.0f && m[0] == 0.0f);
    memcpy(m, test_pfplace_now, sizeof(test_pfplace_now));
}
static void test_pilot_foot_door_place(void) {
    /* push r15; sub rsp,0x20; mov r15,r9; xor r9d,r9d; call [stub]; add rsp,0x20; pop r15; ret */
    static const unsigned char frame[25] = {0x41, 0x57, 0x48, 0x83, 0xec, 0x20, 0x4d, 0x8b, 0xf9,
                                            0x45, 0x33, 0xc9, 0xff, 0x15, 0x0e, 0,    0,    0,
                                            0x48, 0x83, 0xc4, 0x20, 0x41, 0x5f, 0xc3};
    unsigned char *const page = VirtualAlloc(NULL, 4096, MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE);
    unsigned char *const stub = page + 0x100;
    const pftr_relative_fn relative = pftr_relative;
    int (*const time)(double *) = pnat_fn.time;
    unsigned char *const p1 = pslot_p1;
    const uint64_t issued = stats.issued;
    unsigned char player[8], npc[8];
    unsigned char door[X4_OFF_POSITIONAL_ANIMATIONS + 8], trigger[X4_OFF_TRIGGER_BOX + 8];
    const float box[14] = {1.0f, 2.0f, 0.5f, 0, 10.0f, 0.0f, -3.0f, 0, 0, 0, 0, 0, 1.5f, 0.25f};
    const float inside[3] = {10.5f, 1.0f, -3.2f}, beyond[3] = {12.6f, 0.0f, -3.0f},
                before[3] = {3010.5f, 4001.0f, -3.2f};
    const float *box_at = box;
    uintptr_t parts[2] = {0x1000u, 0x1040u};
    uintptr_t *parts_at = parts;
    __attribute__((aligned(16))) float m[16];
    char row[256];
    assert(page);
    memset(door, 0, sizeof(door));
    memset(trigger, 0, sizeof(trigger));
    memcpy(door + X4_OFF_POSITIONAL_ANIMATIONS, &parts_at, sizeof(parts_at));
    memcpy(trigger + X4_OFF_TRIGGER_BOX, &box_at, sizeof(box_at));
    memcpy(page, frame, sizeof(frame));
    memcpy(page + 32, &stub, 8);
    pfplace_stub(stub, (void *)pfplace_ask);
    FlushInstructionCache(GetCurrentProcess(), page, 4096);
    void *(*const test)(void *, float *, void *, void *) =
            (void *(*)(void *, float *, void *, void *))(void *)page;
    memset(&pfplace, 0, sizeof(pfplace));
    assert(!pfplace_status(row, sizeof(row)));
    pfplace.installed = 1;
    pfplace.copy = test_pfplace_copy;
    pftr_relative = test_pfplace_relative;
    pnat_fn.time = test_pfplace_time;
    pslot_p1 = player;
    test_pfplace_timed = 1;
    /* An arrival: X4's copy still has the old place, 5 km away. The new one goes on; the row has the step. */
    stats.issued = 700;
    memcpy(test_pfplace_old, before, sizeof(before));
    memcpy(test_pfplace_now, inside, sizeof(inside));
    pftr_identity(m);
    assert(test(player, m, door, trigger) == m && !memcmp(m, inside, sizeof(inside)) && m[4] == 1.0f);
    const LONG64 once = pfplace.sum;
    assert(once && pfplace_status(row, sizeof(row)) > 0);
    assert(strstr(row, " door_place=1/1/1/0/") == row && strstr(row, ":1/1/0:700/5000/1:1/700/5000"));
    /* The other PC, whose copy was new already: the same place, the same sum, nothing turned. */
    memcpy(test_pfplace_old, inside, sizeof(inside));
    pftr_identity(m);
    test(player, m, door, trigger);
    assert(!memcmp(m, inside, sizeof(inside)) && pfplace.sum == 2 * once && pfplace.yes == 2);
    assert(pfplace.turned == 1 && pfplace.apart == 1);
    /* They walk out of the cylinder, the copy a step behind: turned, not far. */
    stats.issued = 701;
    const float edge[3] = {12.4f, 0.0f, -3.0f};
    memcpy(test_pfplace_old, edge, sizeof(edge));
    memcpy(test_pfplace_now, beyond, sizeof(beyond));
    pftr_identity(m);
    test(player, m, door, trigger);
    assert(!memcmp(m, beyond, sizeof(beyond)) && pfplace.yes == 2);
    assert(pfplace.turned == 2 && pfplace.apart == 1 && pfplace.last_step == 700);
    /* Somebody else keeps the copy. A far one is counted, X4's own player's first one stays in the row. */
    stats.issued = 702;
    memcpy(test_pfplace_old, before, sizeof(before));
    memcpy(test_pfplace_now, inside, sizeof(inside));
    pftr_identity(m);
    test(npc, m, door, trigger);
    assert(!memcmp(m, before, sizeof(before)) && pfplace.yes == 2 && pfplace.turned == 3);
    assert(pfplace_status(row, sizeof(row)) > 0 && strstr(row, ":3/2/0:702/5000/0:1/700/5000"));
    /* A yes for a door without its animations is counted beside it (the wrapper takes it back). */
    parts[1] = parts[0];
    memcpy(test_pfplace_old, inside, sizeof(inside));
    pftr_identity(m);
    test(npc, m, door, trigger);
    assert(pfplace.yes == 3 && pfplace.cold == 1 && pfplace.turned == 3);
    /* No time to be had: X4's copy answers as before. */
    test_pfplace_timed = 0;
    memcpy(test_pfplace_old, beyond, sizeof(beyond));
    pftr_identity(m);
    test(player, m, door, trigger);
    assert(!memcmp(m, beyond, sizeof(beyond)) && pfplace.faults == 1);
    assert(pfplace.asks == 6 && pfplace.yes == 3);
    memset(row, 'x', sizeof(row));
    assert(!pfplace_status(row, 20) && !row[0]);
    memset(&pfplace, 0, sizeof(pfplace));
    pftr_relative = relative;
    pnat_fn.time = time;
    pslot_p1 = p1;
    stats.issued = issued;
    VirtualFree(page, 0, MEM_RELEASE);
    puts("pilot foot doors: X4's test gets its own player's place from the simulation PASS");
}
static void test_pilot_foot_doors(void) {
    const int was = pfdoor_installed;
    const pfdoor_present_fn native = pfdoor_native;
    unsigned char *(*const walker)(unsigned) = pfdoor_walker_of;
    int (*const slot_at)(unsigned char *, void *, void *) = pfdoor_slot_at;
    pfdoor_slot_at = test_pfdoor_slot;
    const uint64_t issued = stats.issued;
    unsigned char npc[8], door[X4_OFF_POSITIONAL_ANIMATIONS + 8], box[8], box2[8];
    uintptr_t parts[2] = {0x1000u, 0x1040u};
    uintptr_t *parts_p = parts;
    memset(door, 0, sizeof(door));
    memcpy(door + X4_OFF_POSITIONAL_ANIMATIONS, &parts_p, sizeof(parts_p));
    pfdoor_native = test_pfdoor_native;
    pfdoor_walker_of = test_pfdoor_walker;
    pfdoor_installed = 1;
    memset(&pfdoor_last, 0, sizeof(pfdoor_last));
    /* X4's own yes stands, and nobody's slot is asked then */
    stats.issued = 500;
    test_pfdoor_walking = 1u << 2;
    test_pfdoor_at = npc;
    test_pfdoor_calls = 0;
    assert((pfdoor_present(NULL, npc, door, box) & 0xffu) == 1 && test_pfdoor_calls == 1);
    /* nobody there and nobody walks: no */
    test_pfdoor_walking = 0;
    test_pfdoor_at = NULL;
    test_pfdoor_calls = 0;
    assert((pfdoor_present(NULL, npc, door, box) & 0xffu) == 0 && test_pfdoor_calls == 1);
    /* slot 2 walks elsewhere, slot 3 stands at the trigger: yes, X4's upper bytes kept (the
     * entity, slot 2, slot 3) */
    stats.issued = 501;
    test_pfdoor_walking = (1u << 2) | (1u << 3);
    test_pfdoor_at = test_pfdoor_players[3];
    test_pfdoor_calls = 0;
    const uint64_t yes = pfdoor_present(NULL, npc, door, box);
    assert((yes & 0xffu) == 1 && (yes & ~(uint64_t)0xffu) == 0x1200u && test_pfdoor_calls == 3);
    /* the same trigger in the same tick (the next entity of X4's walk): the slots' answer is kept */
    test_pfdoor_calls = 0;
    assert((pfdoor_present(NULL, npc, door, box) & 0xffu) == 1 && test_pfdoor_calls == 1);
    /* another trigger, and the next tick: asked again */
    test_pfdoor_calls = 0;
    assert((pfdoor_present(NULL, npc, door, box2) & 0xffu) == 1 && test_pfdoor_calls == 3);
    stats.issued = 502;
    test_pfdoor_at = NULL;
    test_pfdoor_calls = 0;
    assert((pfdoor_present(NULL, npc, door, box2) & 0xffu) == 0 && test_pfdoor_calls == 3);
    /* not installed: X4's answer alone */
    pfdoor_installed = 0;
    stats.issued = 503;
    test_pfdoor_at = test_pfdoor_players[2];
    test_pfdoor_calls = 0;
    assert((pfdoor_present(NULL, npc, door, box) & 0xffu) == 0 && test_pfdoor_calls == 1);
    /* A freshly-entered ship below attention 7 (e.g. Xenon PE teleport arrival) has NULL or
     * empty animations at +0x208 until view_points promotes it at the end of the tick. Presence must be
     * held at 0 (preserving upper bytes, without incrementing pfdoor_opened or caching a stale miss) so
     * UpdateTriggers leaves trigger->state at 4 and opens the doors once parts instantiate. */
    {
        unsigned char cold[X4_OFF_POSITIONAL_ANIMATIONS + 8];
        uintptr_t empty[2] = {0x2000u, 0x2000u};
        uintptr_t *empty_p = empty;
        uintptr_t *null_p = NULL;
        memset(cold, 0, sizeof(cold));
        pfdoor_installed = 1;
        memset(&pfdoor_last, 0, sizeof(pfdoor_last));
        stats.issued = 504;
        test_pfdoor_walking = 1u << 2;
        test_pfdoor_at = npc; /* native yes (Player 1) suppressed while parts == NULL */
        const LONG64 opened_before = pfdoor_opened;
        test_pfdoor_calls = 0;
        assert(pfdoor_present(NULL, npc, cold, box) == 0x1200u && test_pfdoor_calls == 1);
        assert(pfdoor_opened == opened_before);
        /* Slot 2 walking at the booth while parts == NULL: suppressed, slots not queried or cached */
        test_pfdoor_at = test_pfdoor_players[2];
        test_pfdoor_calls = 0;
        assert(pfdoor_present(NULL, npc, cold, box) == 0x1200u && test_pfdoor_calls == 1);
        assert(pfdoor_opened == opened_before && !pfdoor_last.valid);
        /* Empty {begin == end} animations vector: still suppressed */
        memcpy(cold + X4_OFF_POSITIONAL_ANIMATIONS, &empty_p, sizeof(empty_p));
        test_pfdoor_calls = 0;
        assert(pfdoor_present(NULL, npc, cold, box) == 0x1200u && test_pfdoor_calls == 1);
        assert(pfdoor_opened == opened_before && !pfdoor_last.valid);
        /* Once InitPartAnimations populates {begin != end}, presence succeeds and opens the door */
        memcpy(cold + X4_OFF_POSITIONAL_ANIMATIONS, &parts_p, sizeof(parts_p));
        test_pfdoor_calls = 0;
        assert(pfdoor_present(NULL, npc, cold, box) == 0x1201u && test_pfdoor_calls == 2);
        assert(pfdoor_opened == opened_before + 1);
        /* Not installed: raw native answer passes through even with parts == NULL */
        memcpy(cold + X4_OFF_POSITIONAL_ANIMATIONS, &null_p, sizeof(null_p));
        pfdoor_installed = 0;
        test_pfdoor_at = npc;
        assert(pfdoor_present(NULL, npc, cold, box) == 0x1201u);
        /* NULL component fails open */
        pfdoor_installed = 1;
        assert(pfdoor_present(NULL, npc, NULL, box) == 0x1201u);
    }
    /* Nobody in X4's lists (c_kept_nobody.h): X4's test is not run, the walking slots are asked. */
    {
        const LONG64 asks = pfnobody_asks, held = pfnobody_held;
        pfdoor_installed = 1;
        stats.issued = 505;
        test_pfdoor_walking = 1u << 2;
        test_pfdoor_at = test_pfdoor_players[2];
        test_pfdoor_calls = 0;
        assert(pfnobody_ask(NULL, NULL, door, box) == 1 && test_pfdoor_calls == 1);
        stats.issued = 506;
        test_pfdoor_walking = 0;
        test_pfdoor_calls = 0;
        assert(!pfnobody_ask(NULL, NULL, door, box) && !test_pfdoor_calls);
        assert(pfnobody_asks == asks + 2 && pfnobody_held == held + 1);
        pfnobody_asks = asks;
        pfnobody_held = held;
        test_pilot_foot_door_nobody();
        test_pilot_foot_door_place();
    }
    /* X4's cylinder: inside the half sizes, within the radius across (outside the box), the height
     * up and down */
    {
        const float box[14] = {1.0f, 2.0f, 0.5f, 0, 10.0f, 0.0f, -3.0f, 0, 0, 0, 0, 0, 1.5f, 0.25f};
        const float inside[3] = {10.5f, 1.0f, -3.2f}, across[3] = {12.4f, 0.0f, -3.0f},
                    beyond[3] = {12.6f, 0.0f, -3.0f}, above[3] = {10.0f, 2.3f, -3.0f},
                    high[3] = {10.0f, 2.2f, -3.0f};
        assert(pfdoor_in_cylinder(inside, box) && pfdoor_in_cylinder(across, box) &&
               !pfdoor_in_cylinder(beyond, box));
        assert(!pfdoor_in_cylinder(above, box) && pfdoor_in_cylinder(high, box));
    }
    pfdoor_installed = was;
    pfdoor_native = native;
    pfdoor_walker_of = walker;
    pfdoor_slot_at = slot_at;
    stats.issued = issued;
    memset(&pfdoor_last, 0, sizeof(pfdoor_last));
    pfdoor_asks = pfdoor_slot_asks = pfdoor_opened = pfdoor_other_room = pfdoor_far = 0;
    test_pfdoor_walking = 0;
    test_pfdoor_at = NULL;
    puts("pilot foot doors: X4's answer, walking slots at a trigger, kept for a tick's walk PASS");
}
/* The pinned image: both functions as studied, the entry's first instruction the trampoline's,
 * the entry inside one 16-byte block (pview_cas writes the jump there), and 0x73a0f0's four
 * calls of it. */
/* The canonical player has an open connection and the guest has an obsolete lock on it. */
static int test_pflock_native_calls;
static unsigned char *test_pflock_p1;
static void test_pflock_native(void *player) {
    (void)player;
    ++test_pflock_native_calls;
}
static unsigned char *test_pflock_truth(void) {
    return test_pflock_p1;
}
typedef struct {
    unsigned char *player, *head, *node, *vector, *entries, *records;
} test_pflock_memory;
static unsigned char **test_pflock_pointer(unsigned char *p) {
    return (unsigned char **)p;
}
/* A player whose memory holds `rooms` entries of `per` records each: component rooms[i],
 * connection conns[i*per+j], 'locked' locks[i*per+j]. */
static test_pflock_memory test_pflock_make(unsigned rooms, unsigned per, unsigned char *const *components,
                                           unsigned char *const *conns, const unsigned char *locks) {
    test_pflock_memory m;
    m.player = calloc(1, PFLOCK_MEMORY + 16);
    m.head = calloc(1, 64);
    m.node = calloc(1, 64);
    m.vector = calloc(1, 24);
    m.entries = calloc(rooms, PFLOCK_ENTRY_BYTES);
    m.records = calloc((size_t)rooms * per, PFLOCK_RECORD_BYTES);
    assert(m.player && m.head && m.node && m.vector && m.entries && m.records);
    *test_pflock_pointer(m.player + PFLOCK_MEMORY) = m.head;
    *test_pflock_pointer(m.head) = m.node;
    *test_pflock_pointer(m.node) = m.head; /* one node in the ring */
    *test_pflock_pointer(m.node + 16) = components[0];
    *test_pflock_pointer(m.node + 32) = m.vector;
    test_pflock_pointer(m.vector)[0] = m.entries;
    test_pflock_pointer(m.vector)[1] = m.entries + PFLOCK_ENTRY_BYTES * rooms;
    for (unsigned i = 0; i < rooms; i++) {
        unsigned char **e = test_pflock_pointer(m.entries + PFLOCK_ENTRY_BYTES * i);
        e[0] = components[i];
        e[1] = m.records + PFLOCK_RECORD_BYTES * per * i;
        e[2] = m.records + PFLOCK_RECORD_BYTES * per * (i + 1);
        for (unsigned j = 0; j < per; j++) {
            unsigned char *r = m.records + PFLOCK_RECORD_BYTES * (per * i + j);
            *test_pflock_pointer(r) = conns[i * per + j];
            r[PFLOCK_LOCKED] = locks[i * per + j];
            r[PFLOCK_STATE] = 4; /* at rest */
        }
    }
    return m;
}
static void test_pflock_free(test_pflock_memory *m) {
    free(m->player);
    free(m->head);
    free(m->node);
    free(m->vector);
    free(m->entries);
    free(m->records);
}
static unsigned char test_pflock_locked(const test_pflock_memory *m, unsigned record) {
    return m->records[PFLOCK_RECORD_BYTES * record + PFLOCK_LOCKED];
}
static void test_pflock_refreshes(test_pflock_memory p1, test_pflock_memory p2, test_pflock_memory other) {
    pflock_native = test_pflock_native;
    pflock_truth_of = test_pflock_truth;
    test_pflock_p1 = p1.player;
    pslots[2].player = p2.player;
    pslots[3].player = NULL;
    /* not installed: X4's refresh alone */
    pflock_installed = 0;
    test_pflock_native_calls = 0;
    pflock_updates = pflock_changed = pflock_faults = 0;
    pflock_refresh(p2.player);
    assert(test_pflock_native_calls == 1 && test_pflock_locked(&p2, 0) == 1 && pflock_updates == 0);
    /* installed: player 2's corner door opens to the lock (as player 1's), the booth locks, the
     * dock bay stays */
    pflock_installed = 1;
    test_pflock_native_calls = 0;
    pflock_refresh(p2.player);
    assert(test_pflock_native_calls == 1 && pflock_updates == 1 && pflock_changed == 2 && pflock_faults == 0);
    assert(test_pflock_locked(&p2, 0) == 0 && test_pflock_locked(&p2, 1) == 0 &&
           test_pflock_locked(&p2, 2) == 1 && test_pflock_locked(&p2, 3) == 0);
    assert(test_pflock_locked(&p2, 4) == 1 && test_pflock_locked(&p2, 5) == 0 &&
           p2.records[PFLOCK_STATE] == 4);
    /* again: nothing more to change */
    pflock_refresh(p2.player);
    assert(pflock_updates == 2 && pflock_changed == 2);
    /* player 1's lock goes (the unlock reached X4's player): player 2's follows at its next update */
    p1.records[PFLOCK_RECORD_BYTES * 2 + PFLOCK_LOCKED] = 0;
    pflock_refresh(p2.player);
    assert(test_pflock_locked(&p2, 2) == 0 && pflock_changed == 3);
    /* X4's own player and a player of no slot: X4's refresh only, nothing taken */
    test_pflock_native_calls = 0;
    p1.records[PFLOCK_LOCKED] = 1;
    pflock_refresh(p1.player);
    pflock_refresh(other.player);
    assert(test_pflock_native_calls == 2 && pflock_updates == 3 && test_pflock_locked(&p1, 0) == 1 &&
           test_pflock_locked(&other, 0) == 1 && test_pflock_locked(&other, 2) == 0);
    /* slot 3's player takes the lock too */
    pslots[3].player = other.player;
    pflock_refresh(other.player);
    assert(test_pflock_locked(&other, 0) == 1 && test_pflock_locked(&other, 2) == 0 &&
           test_pflock_locked(&other, 4) == 1 && pflock_updates == 4);
    /* an empty memory of X4's player: nothing taken */
    {
        unsigned char *const keep = *test_pflock_pointer(p1.player + PFLOCK_MEMORY);
        *test_pflock_pointer(p1.player + PFLOCK_MEMORY) = NULL;
        p2.records[PFLOCK_LOCKED] = 1;
        pflock_refresh(p2.player);
        assert(test_pflock_locked(&p2, 0) == 1);
        *test_pflock_pointer(p1.player + PFLOCK_MEMORY) = keep;
    }
}

/* X4LS_DOOR_TRACE: a walking player's own records in its room, the first yes by the entry itself, a visit
 * that starts again after a gap. */
static void **test_pfentry_room(void *component, void **out, unsigned char include) {
    assert(include);
    *out = component;
    return out;
}
static void test_pfentry_relative(void *player, float *m, double now, void *component, unsigned char flag) {
    assert(player && now == 1.0 && component && !flag);
    m[0] = m[1] = m[2] = 0.0f;
}
static void test_pfentry_visits(void) {
    unsigned char room[16] = {0}, left[16] = {0}, right[16] = {0}, distant[16] = {0};
    unsigned char *rooms[] = {room}, *connections[] = {left, right, distant};
    const unsigned char locks[] = {0, 1, 0};
    float inside[14] = {0}, outside[14] = {0};
    outside[4] = 5.0f;
    inside[4] = 0.25f;
    inside[6] = -0.5f;
    inside[0] = 1.0f;
    inside[2] = 0.75f;
    inside[12] = 0.25f;
    room[8] = 1;
    left[8] = 2;
    right[8] = 3;
    distant[8] = 4;
    test_pflock_memory m = test_pflock_make(1, 3, rooms, connections, locks);
    for (unsigned i = 0; i < 3; i++) {
        float *box = i == 2 ? outside : inside;
        memcpy(m.records + PFLOCK_RECORD_BYTES * i + 8, &box, 8);
    }
    const uint64_t issued = stats.issued;
    const int saved = pfentry_on;
    const pfdoor_room_fn previous_room = pfdoor_room;
    const pftr_relative_fn previous_relative = pftr_relative;
    pfdoor_room = test_pfentry_room;
    pftr_relative = test_pfentry_relative;
    pfentry_on = 1;
    memset(pfentry_visits, 0, sizeof(pfentry_visits));
    pfentry_cuts = 0;
    char row[2048];
    m.records[PFLOCK_QUEUED] = 3;
    m.records[PFLOCK_COUNT] = 2;
    stats.issued = 100;
    assert(pfentry_walk(2, m.player, room, 1.0) == 3);
    pfentry_yes(m.records);
    m.records[PFLOCK_QUEUED] = 0;
    m.records[PFLOCK_COUNT] = 1;
    stats.issued = 101;
    m.records[PFLOCK_STATE] = 2;
    assert(pfentry_walk(2, m.player, room, 1.0) == 3);
    assert(pfwhy_status(row, sizeof(row)) > 0 && strstr(row, " door_in=0;"));
    assert(strstr(row, "2:1/2:100-101:4/2/0:4/14,") && strstr(row, "2:1/3:100-101:4/4/1:0/10,"));
    /* door_box: centre, half sizes and radius from the first sample, the queue and count first and last */
    /* Overlapping visits occupy free cells in reverse order. Match each connection by key. */
    assert(strstr(row, " door_box=") && strstr(row, "2:1/2:100:0.25/-0.50:1.00/0.75/0.25:3/2:0/1,"));
    assert(strstr(row, "2:1/3:100:0.25/-0.50:1.00/0.75/0.25:0/0:0/0,"));
    assert(pfentry_status(row, 128) > 0 && strstr(row, " door_in=0;") && !strstr(row, "door_box="));
    assert(!strstr(row, "2:1/4:") && !pfentry_status(row, 5));
    /* Another player's copy of the same connection cannot supply the first answer on re-entry. */
    m.records[PFLOCK_COUNT] = 0;
    stats.issued = 150;
    assert(pfentry_walk(2, m.player, room, 1.0) == 3);
    pfentry_yes(left);
    assert(pfentry_status(row, sizeof(row)) > 0 && strstr(row, "2:1/2:150-150:2/2/0:0/4,"));
    assert(strstr(row, "2:1/2:150:0.25/-0.50:1.00/0.75/0.25:0/0:0/0,"));
    pfentry_yes(m.records);
    assert(pfentry_status(row, sizeof(row)) > 0 && strstr(row, "2:1/2:150-150:2/2/0:2/4,"));
    stats.issued = 220;
    assert(pfentry_status(row, sizeof(row)) > 0 && !strstr(row, "2:1/"));
    pfentry_on = 0;
    assert(pfwhy_status(row, sizeof(row)) > 0 && !strstr(row, "door_in=") && !strstr(row, "door_box="));
    memset(pfentry_visits, 0, sizeof(pfentry_visits));
    pfentry_on = saved;
    stats.issued = issued;
    pfdoor_room = previous_room;
    pftr_relative = previous_relative;
    test_pflock_free(&m);
}
static void test_pilot_foot_door_locks(void) {
    test_pfentry_visits();
    const int was = pflock_installed;
    const pflock_refresh_fn native = pflock_native;
    unsigned char *(*const truth)(void) = pflock_truth_of;
    unsigned char *const slot2 = pslots[2].player, *const slot3 = pslots[3].player;
    static unsigned char corner[8], booth[8], dockbay[8], c12[8], c21[8], c06[8], c32[8];
    /* player 1: the corner's door (connection12) and connection06 open, the booth's connection21
     * locked (an NPC rides it) */
    unsigned char *const p1_rooms[2] = {corner, booth}, *const p1_conns[4] = {c12, c06, c21, c32};
    const unsigned char p1_locks[4] = {0, 0, 1, 0};
    test_pflock_memory p1 = test_pflock_make(2, 2, p1_rooms, p1_conns, p1_locks);
    /* player 2: the corner's door locked (stale), the booth open, and a dock bay player 1 has no
     * copy of, locked */
    unsigned char *const p2_rooms[3] = {corner, booth, dockbay}, *const p2_conns[6] = {c12, c06, c21,
                                                                                       c32, c21, c32};
    const unsigned char p2_locks[6] = {1, 0, 0, 0, 1, 0};
    test_pflock_memory p2 = test_pflock_make(3, 2, p2_rooms, p2_conns, p2_locks);
    test_pflock_memory other = test_pflock_make(3, 2, p2_rooms, p2_conns, p2_locks);
    test_pflock_refreshes(p1, p2, other);
    /* pflock_refresh invokes uics_memory_rest(player) after mirroring locks and before the doors
     * pass, settling leaked count > 0 and stale post-undock state=2 entries to P1's resting state=4. */
    {
        const int saved_parts = uics_parts_on, saved_upd = uics_group_update_on;
        unsigned char *const saved_p1 = pslot_p1;
        unsigned char *(*const saved_player_test)(unsigned) = uics_slot_player_test;
        const LONG64 rested_before = uics_update_rested;
        uics_parts_on = 1;
        uics_group_update_on = 1;
        uics_slot_player_test = NULL;
        pslot_p1 = p1.player;
        pslots[2].player = p2.player;
        pflock_installed = 1;
        /* Both corner records are unboxed (box pointer at +8 is NULL) and unlocked on P1 at state=4. */
        p1.records[PFLOCK_LOCKED] = 0;
        p2.records[PFLOCK_LOCKED] = 0;
        p1.records[PFLOCK_STATE] = 4;
        p1.records[PFLOCK_RECORD_BYTES + PFLOCK_STATE] = 4;
        /* Guest record 0 stuck closing (state=3) with leaked count=2; record 1 stale open (state=2). */
        int s3 = 3, c2 = 2, s2 = 2, zero = 0;
        memcpy(p2.records + PFLOCK_STATE, &s3, 4);
        memcpy(p2.records + PFLOCK_COUNT, &c2, 4);
        memcpy(p2.records + PFLOCK_RECORD_BYTES + PFLOCK_STATE, &s2, 4);
        memcpy(p2.records + PFLOCK_RECORD_BYTES + PFLOCK_COUNT, &zero, 4);
        pflock_refresh(p2.player);
        int got_s0 = 0, got_c0 = -1, got_s1 = 0;
        memcpy(&got_s0, p2.records + PFLOCK_STATE, 4);
        memcpy(&got_c0, p2.records + PFLOCK_COUNT, 4);
        memcpy(&got_s1, p2.records + PFLOCK_RECORD_BYTES + PFLOCK_STATE, 4);
        assert(got_s0 == 4 && got_c0 == 0 && got_s1 == 4);
        assert(uics_update_rested >= rested_before + 2);
        uics_parts_on = saved_parts;
        uics_group_update_on = saved_upd;
        uics_slot_player_test = saved_player_test;
        pslot_p1 = saved_p1;
    }
    pslots[2].player = slot2;
    pslots[3].player = slot3;
    pflock_installed = was;
    pflock_native = native;
    pflock_truth_of = truth;
    pflock_updates = pflock_changed = pflock_faults = 0;
    test_pflock_free(&p1);
    test_pflock_free(&p2);
    test_pflock_free(&other);
    puts("pilot foot door locks: a slot's records locked as X4's own player's (stale lock of a "
         "save mended) PASS");
}
static void test_pflock_call(unsigned char *mapped, unsigned call, unsigned target) {
    int32_t rel = 0;
    memcpy(&rel, X4B(mapped, call) + 1, 4);
    assert(X4B(mapped, call)[0] == 0xe8 && X4REL(call + 5u, rel) == target);
}
static void test_pilot_foot_doors_native_image(const char *path) {
    unsigned char *mapped = test_pmath_map(path);
    test_pftr_end_image(mapped);
    assert(hash_ok(X4B(mapped, PFDOOR_PRESENT), PFDOOR_PRESENT_SIZE, PFDOOR_PRESENT_SHA));
    assert(hash_ok(X4B(mapped, PFDOOR_PASS), PFDOOR_PASS_SIZE, PFDOOR_PASS_SHA));
    assert(!memcmp(X4B(mapped, PFDOOR_PRESENT), pfdoor_head, sizeof(pfdoor_head)) &&
           ((PFDOOR_PRESENT + 4u) & ~15u) == (PFDOOR_PRESENT & ~15u));
    assert(hash_ok(X4B(mapped, PFDOOR_ROOM), PFDOOR_ROOM_SIZE, PFDOOR_ROOM_SHA) &&
           hash_ok(X4B(mapped, PFDOOR_FILTER), PFDOOR_FILTER_SIZE, PFDOOR_FILTER_SHA));
    static const unsigned calls[4] = {0x73a4feu, 0x73a5e0u, 0x73a7f3u, 0x73a89cu};
    for (unsigned i = 0; i < 4; i++) {
        test_pflock_call(mapped, calls[i], PFDOOR_PRESENT);
    }
    /* Where the pass comes when its lists held nobody, the instruction behind it (an open door closes) and
     * X4's own yes (c_kept_nobody.h). */
    {
        static const unsigned char back[5] = {0x83, 0x7b, 0x10, 2, 0x75}, yes[4] = {0x41, 0xb5, 1, 0xe9};
        assert(!memcmp(X4B(mapped, PFNOBODY_SITE), pfnobody_head, sizeof(pfnobody_head)));
        assert(((PFNOBODY_SITE + 4u) & ~15u) == (PFNOBODY_SITE & ~15u));
        assert(PFNOBODY_SITE + sizeof(pfnobody_head) == PFNOBODY_BACK);
        assert(!memcmp(X4B(mapped, PFNOBODY_BACK), back, sizeof(back)));
        assert(!memcmp(X4B(mapped, PFNOBODY_YES), yes, sizeof(yes)));
    }
    /* The test's one question for a place (c_kept_place.h): the call, the trigger in r15, the flag 0. */
    {
        static const unsigned char held[3] = {0x4d, 0x8b, 0xf9}, flag[3] = {0x45, 0x33, 0xc9};
        test_pflock_call(mapped, PFPLACE_SITE, PFPLACE_COPY);
        assert(!memcmp(X4B(mapped, PFPLACE_SITE), pfplace_head, 5));
        assert(((PFPLACE_SITE + 4u) & ~15u) == (PFPLACE_SITE & ~15u));
        assert(!memcmp(X4B(mapped, 0x739e47u), held, sizeof(held)));
        assert(!memcmp(X4B(mapped, 0x739f95u), flag, sizeof(flag)));
    }
    /* The update refreshes the memory before invoking the door pass. */
    {
        test_pflock_call(mapped, PFLOCK_SITE, PFLOCK_REFRESH);
        assert(((PFLOCK_SITE + 4u) & ~15u) == (PFLOCK_SITE & ~15u));
        assert((((uintptr_t)X4B(mapped, PFLOCK_SITE) + 4u) & ~(uintptr_t)15u) ==
               ((uintptr_t)X4B(mapped, PFLOCK_SITE) & ~(uintptr_t)15u));
        test_pflock_call(mapped, PFLOCK_SITE + 8u, PFDOOR_PASS);
    }
    {
        unsigned char keep = X4B(mapped, PFDOOR_PRESENT)[0x20];
        X4B(mapped, PFDOOR_PRESENT)[0x20] ^= 1;
        assert(!hash_ok(X4B(mapped, PFDOOR_PRESENT), PFDOOR_PRESENT_SIZE, PFDOOR_PRESENT_SHA));
        X4B(mapped, PFDOOR_PRESENT)[0x20] = keep;
    }
    VirtualFree(mapped, 0, MEM_RELEASE);
    printf("pinned native image pilot foot doors verified (the presence test 0x739e30 and its "
           "entry, the trigger pass 0x73a0f0 and its four calls)\n");
}
