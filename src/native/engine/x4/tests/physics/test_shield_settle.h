/* Shield settle (x4/physics/shield_settle.h) on X4's image: X4's own getter and AddGenerator run on
 * two copies of one shield, with a stand-in thread clock. One PC's menu looks at the shield, the other PC's
 * does not, then its last generator breaks. Without the module the two part; with it they stay alike, and
 * looking writes nothing. Called by test_shield_canonical.h while the image is loaded. */

/* rcx to, rdx from, r8 bytes, r9 the group, then the stub: called as X4's removal does, the group in rbp. */
void *test_shs_remove(void *to, const void *from, size_t bytes, void *group, const void *stub);
__asm__(".text\n.p2align 4\ntest_shs_remove:\n"
        "pushq %rbp\nmovq 0x30(%rsp),%rax\nmovq %r9,%rbp\nxorl %r9d,%r9d\nsubq $0x20,%rsp\ncallq *%rax\n"
        "addq $0x20,%rsp\npopq %rbp\nret\n");

typedef struct {
    _Alignas(16) unsigned char group[0xb0];
    uint64_t list[2];
    unsigned char generator[0x10];
    int32_t base[2]; /* the group's virtual base table: the value's part lies 0x28 on */
    void *write[4]; /* its functions: slot 3 writes value and time */
} test_shs_shield;
/* 391 of 1,000 at second 100, one generator: 10 a second from second 105 on, full at 165.9. */
static void test_shs_make(test_shs_shield *t, uint64_t id) {
    const double value = 391, changed = 100, maximum = 1000, delay = 5;
    const float rate = 10, factor = 1;
    const void *const source = X4P(X4_RVA_SHIELD_RECHARGE_SOURCE_VTABLE), *const self = t->group;
    const uintptr_t list[3] = {(uintptr_t)t->list, (uintptr_t)(t->list + 1), (uintptr_t)(t->list + 2)};
    memset(t, 0, sizeof(*t));
    t->list[0] = id;
    memcpy(t->generator + 8, &id, 8);
    t->base[1] = 0x28;
    t->write[3] = X4P(0x7c61b8);
    memcpy(t->group + 0x10, list, 24);
    memcpy(t->group + X4_OFF_SHIELD_GROUP_RATE, &rate, 4);
    memcpy(t->group + X4_OFF_SHIELD_GROUP_MAXIMUM, &maximum, 8);
    memcpy(t->group + X4_OFF_SHIELD_GROUP_DELAY, &delay, 8);
    memcpy(t->group + X4_OFF_SHIELD_GROUP_FACTOR, &factor, 4);
    *(void **)(void *)(t->group + 0x60) = t->base;
    memcpy(t->group + X4_OFF_SHIELD_GROUP_VALUE, &value, 8);
    memcpy(t->group + X4_OFF_SHIELD_GROUP_CHANGED_TIME, &changed, 8);
    *(void **)(void *)(t->group + 0x88) = t->write;
    memcpy(t->group + X4_OFF_SHIELD_GROUP_RECHARGE_SOURCE, &source, 8);
    memcpy(t->group + X4_OFF_SHIELD_GROUP_RECHARGE_SOURCE + 8u, &self, 8);
    *(void **)(void *)(t->group + X4_OFF_SHIELD_GROUP_RECHARGE_SOURCE_78) =
            t->group + X4_OFF_SHIELD_GROUP_RECHARGE_SOURCE;
}
/* A menu, the HUD: X4's own getter. */
static double test_shs_look(test_shs_shield *t, double now) {
    typedef double (*look)(void *, double);
    return ((look)(void *)X4P(0x79ddb0))(t->group + 0x88, now);
}
/* The value's part of the group alone: value, time. */
static int test_shs_holds(const test_shs_shield *t, double value, double changed) {
    return !memcmp(t->group + X4_OFF_SHIELD_GROUP_VALUE, &value, 8) &&
           !memcmp(t->group + X4_OFF_SHIELD_GROUP_CHANGED_TIME, &changed, 8);
}
/* What the call at a site calls now. */
static unsigned char *test_shs_target(unsigned rva) {
    int32_t rel;
    assert(X4P(rva)[0] == 0xe8);
    memcpy(&rel, X4P(rva) + 1, 4);
    return X4P(rva) + 5 + rel;
}
/* The last generator breaks: X4's recalculation finds it on the list and adds up anew; none works, rate 0. */
static void test_shs_break(test_shs_shield *t, unsigned site) {
    typedef char (*add)(void *, void *);
    const float none = 0;
    assert(((add)(void *)test_shs_target(site))(t->group, t->generator) == 0);
    memcpy(t->group + X4_OFF_SHIELD_GROUP_RATE, &none, 4);
}
/* The desync as X4 has it: the PC that looked has a full shield behind the change, the other one has not. */
static void test_shs_apart(void) {
    test_shs_shield seen, unseen;
    test_shs_make(&seen, 7);
    test_shs_make(&unseen, 7);
    assert(test_shs_look(&seen, 500) == 1000 && test_shs_holds(&seen, 1000, 0) &&
           test_shs_holds(&unseen, 391, 100));
    test_shs_break(&seen, X4_RVA_DEFENSIBLE_REFRESH_ADD_GENERATOR_CALL);
    test_shs_break(&unseen, X4_RVA_DEFENSIBLE_REFRESH_ADD_GENERATOR_CALL);
    assert(test_shs_look(&seen, 501) == 1000 && test_shs_look(&unseen, 501) == 391);
}
/* The same with the module, at each of the three calls of AddGenerator. */
static void test_shs_alike(void) {
    const unsigned sites[3] = {X4_RVA_DEFENSIBLE_CONNECTED_ADD_GENERATOR_CALL,
                               X4_RVA_CONTAINER_CONNECTED_ADD_GENERATOR_CALL,
                               X4_RVA_DEFENSIBLE_REFRESH_ADD_GENERATOR_CALL};
    for (unsigned i = 0; i < 3; i++) {
        test_shs_shield seen, unseen;
        test_shs_make(&seen, 7);
        test_shs_make(&unseen, 7);
        assert(test_shs_look(&seen, 500) == 1000 && test_shs_holds(&seen, 391, 100));
        const LONG64 changes = shs_self()->changes, settled = shs_self()->settled;
        test_shs_break(&seen, sites[i]);
        test_shs_break(&unseen, sites[i]);
        assert(shs_self()->changes == changes + 2 && shs_self()->settled == settled + 2);
        assert(test_shs_holds(&seen, 1000, 0) && test_shs_holds(&unseen, 1000, 0));
        assert(test_shs_look(&seen, 501) == 1000 && test_shs_look(&unseen, 501) == 1000);
        test_shs_break(&seen, sites[i]); /* full and written down: nothing more to write */
        assert(shs_self()->changes == changes + 3 && shs_self()->settled == settled + 2);
    }
}
/* A generator goes: the list moves up as X4's memmove leaves it, and the shield is written down before. */
static void test_shs_removed(void) {
    test_shs_shield t;
    test_shs_make(&t, 7);
    t.list[1] = 9;
    const uintptr_t two = (uintptr_t)(t.list + 2);
    memcpy(t.group + 0x18, &two, 8);
    const unsigned char *stub = test_shs_target(X4_RVA_DEFENSIBLE_REMOVED_GENERATOR_LIST_CALL);
    assert(test_shs_remove(t.list, t.list + 1, 8, t.group, stub) == t.list && t.list[0] == 9);
    assert(test_shs_holds(&t, 1000, 0));
}
/* Left alone: a shield that still recharges, a load, no session, a group of another kind, no group. */
static void test_shs_left(double *clock) {
    const unsigned site = X4_RVA_DEFENSIBLE_REFRESH_ADD_GENERATOR_CALL;
    const uint32_t active = stats.active;
    const LONG64 settled = shs_self()->settled;
    test_shs_shield t;
    *clock = 150; /* 841 of 1,000 */
    test_shs_make(&t, 7);
    test_shs_break(&t, site);
    assert(test_shs_holds(&t, 391, 100));
    *clock = 500;
    test_shs_make(&t, 7);
    boot_phase = 2;
    test_shs_break(&t, site);
    boot_phase = 3;
    stats.active = 0;
    test_shs_break(&t, site);
    stats.active = active;
    assert(test_shs_holds(&t, 391, 100));
    test_shs_make(&t, 7);
    memset(t.group + X4_OFF_SHIELD_GROUP_RECHARGE_SOURCE, 0, 8);
    test_shs_break(&t, site);
    assert(test_shs_holds(&t, 391, 100) && !shs_settle_at(NULL, 500) && shs_self()->settled == settled);
}
/* The boost energy's getter, X4's own, on a stand-in ship: the same answer, and written `writes` times. */
static unsigned test_shs_boost_writes;
static float test_shs_boost_most(void) {
    return 1000;
}
static double test_shs_boost_delay(void) {
    return 5;
}
static float test_shs_boost_rate(void) {
    return 10;
}
static void test_shs_boost_write(void) {
    ++test_shs_boost_writes;
}
static void test_shs_boost(unsigned writes) {
    typedef float (*look)(void *, double);
    void *source[4] = {NULL, (void *)test_shs_boost_most, (void *)test_shs_boost_delay,
                       (void *)test_shs_boost_rate};
    void *const functions = source;
    const float value = 391;
    test_shs_shield t;
    test_shs_make(&t, 7);
    memcpy(t.group + X4_OFF_SHIELD_GROUP_VALUE, &value, 4);
    t.write[3] = (void *)test_shs_boost_write;
    *(const void **)(void *)(t.group + X4_OFF_SHIELD_GROUP_RECHARGE_SOURCE_78) = &functions;
    test_shs_boost_writes = 0;
    assert(((look)(void *)X4P(0x855aa0))(t.group + 0x88, 500) == 1000 && test_shs_boost_writes == writes);
    assert(((look)(void *)X4P(0x855aa0))(t.group + 0x88, 150) == 841);
}
/* One changed byte at any of the places: refused, nothing of ours in. */
static void test_shs_tampered(void) {
    const unsigned places[SHS_SITES] = {0x79dec4, 0x855bb1, 0x4ce463, 0x3f5717, 0x4d65c0, 0x4ce58b};
    for (unsigned i = 0; i < SHS_SITES; i++) {
        X4P(places[i])[1] ^= 1;
        assert(!shs_arm() && !shs_installed() && shs_self()->why[0] != '-');
        X4P(places[i])[1] ^= 1;
    }
}
static void test_shield_settle_image(void) {
    static unsigned char block[0x400];
    static void *slots[1];
    void **teb = (void **)((unsigned char *)NtCurrentTeb() + 0x58), *const own = *teb;
    unsigned char *const base = pnat_base;
    const uint32_t active = stats.active;
    const int phase = boot_phase;
    double *const clock = (double *)(void *)(block + X4_OFF_THREAD_BLOCK_GAME_TIME);
    char row[160];
    DWORD old;
    assert(VirtualProtect(X4P(0x1000), 0x1000000, PAGE_EXECUTE_READWRITE, &old));
    slots[0] = block;
    block[0x10] = 1; /* the thread's block is made */
    *clock = 500;
    *teb = slots;
    test_shs_apart();
    test_shs_boost(1);
    pnat_base = NULL;
    assert(!shs_arm() && !strcmp(shs_self()->why, "no_image"));
    pnat_base = image;
    test_shs_tampered();
    stats.active = 1;
    boot_phase = 3;
    assert(shs_arm() && shs_arm() && shs_installed() == SHS_SITES && shs_known());
    test_shs_boost(0);
    test_shs_alike();
    test_shs_removed();
    test_shs_left(clock);
    assert(shs_status(row, sizeof(row)) &&
           !strcmp(row, "sites=6/6 changes=12 settled=7 why=-") && !shs_status(row, 8));
    assert(shs_restore() && !shs_installed() && shield_canonical_pins());
    test_shs_apart();
    test_shs_boost(1);
    *teb = own;
    stats.active = active;
    boot_phase = phase;
    pnat_base = base;
    assert(VirtualFree(shs_self()->page, 0, MEM_RELEASE));
    shs_self()->page = NULL;
    puts("shield settle on X4's image: two PCs' shields apart without it, alike with it");
}
