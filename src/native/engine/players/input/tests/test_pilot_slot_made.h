/* A slot added on continue receives its ship before the pilot window, once. */
static uint64_t test_psm_find_id;
static unsigned char *test_psm_find_object;
static void *test_psm_find(void *map, uint64_t runtime, unsigned kind) {
    (void)map;
    (void)kind;
    return runtime == test_psm_find_id ? test_psm_find_object : NULL;
}
/* Slot four must be unresolved, unseen and alive, with the pilot window still closed. */
static void test_psm_window(uint64_t runtime4, uint64_t late4, LONG64 made) {
    pilot_slots[3].resolved = 1;
    assert(!pilot_slot_made(4, runtime4));
    pilot_slots[3].resolved = 0;
    pilot_slots[3].seen = 1;
    assert(!pilot_slot_made(4, runtime4));
    pilot_slots[3].seen = 0;
    pilot_slots[3].dead = 1;
    assert(!pilot_slot_made(4, runtime4));
    pilot_slots[3].dead = 0;
    stats.issued = 40;
    assert(!pilot_slot_made(4, runtime4));
    stats.issued = 39;
    assert(pilot_slot_made(4, runtime4) && pilot_slots[3].runtime == runtime4 &&
           pilot_slots_made == made + 2);
    pilot_armed = 0;
    memset(&pilot_slots[3], 0, sizeof(pilot_slots[3]));
    pilot_slots[3].saved = late4;
    assert(!pilot_slot_made(4, runtime4));
}
static void test_pilot_slot_made(void) {
    static pilot_slot kept[PILOT_SLOTS];
    memcpy(kept, pilot_slots, sizeof(kept));
    const unsigned kept_count = pilot_slot_count;
    const int kept_armed = pilot_armed;
    const uint64_t kept_start = pilot_start, kept_issued = stats.issued;
    world_identity_entry *const kept_table = world_identities;
    const LONG64 kept_identities = world_identity_count;
    const LONG kept_sealed = world_identity_sealed;
    const LONG64 made = pilot_slots_made;
    const uint64_t saved1 = 101, saved2 = 102, late3 = 103, late4 = 104;
    const uint64_t runtime1 = 1001, runtime2 = 1002, runtime3 = 1003, runtime4 = 1004;
    memset(pilot_slots, 0, sizeof(pilot_slots));
    pilot_slots[0].saved = saved1;
    pilot_slots[1].saved = saved2;
    pilot_slots[2].saved = late3;
    pilot_slots[3].saved = late4;
    pilot_slot_count = 4;
    pilot_armed = 1;
    pilot_start = 40;
    stats.issued = 12;
    world_identities = VirtualAlloc(NULL, sizeof(*world_identities) * WORLD_IDENTITY_CAPACITY,
                                    MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(world_identities);
    world_identity_count = 0;
    world_identity_sealed = 0;
    assert(world_identity_record(runtime1, saved1) && world_identity_record(runtime2, saved2));
    /* Outside the session, zero runtime, or already present in the save (slot 1 or 2). */
    assert(!pilot_slot_made(0, runtime3) && !pilot_slot_made(1, runtime3) && !pilot_slot_made(5, runtime3));
    assert(!pilot_slot_made(3, 0) && !pilot_slot_made(2, runtime3));
    assert(pilot_slots_made == made && !pilot_slots[2].renewed && !pilot_slots[1].renewed);
    /* Slot 1 with a placeholder saved ID (re-hosted continue custom start) is accepted once. */
    pilot_slots[0].saved = 0x7f4c415445000001ULL;
    assert(pilot_slot_made(1, runtime1) && pilot_slots[0].runtime == runtime1 && pilot_slots[0].renewed);
    assert(!pilot_slot_made(1, runtime1));
    memset(&pilot_slots[0], 0, sizeof(pilot_slots[0]));
    pilot_slots[0].saved = saved1;
    assert(pilot_slot_made(3, runtime3));
    assert(pilot_slots[2].runtime == runtime3 && pilot_slots[2].reversed && pilot_slots[2].renewed);
    assert(pilot_slots[2].saved == late3 && !strcmp(pilot_slots[2].why, "made"));
    assert(pilot_slots_made == made + 2);
    assert(!pilot_slot_made(3, 1013) && pilot_slots[2].runtime == runtime3);
    /* Resolution of the renewed hull must not need a saved identity. */
    static _Alignas(16) unsigned char hull[0x300];
    memcpy(hull + 8, &runtime3, sizeof(runtime3));
    test_psm_find_id = runtime3;
    test_psm_find_object = hull;
    assert(pilot_resolve(&pilot_slots[2], (pilot_find_fn)test_psm_find, (void *)1, NULL));
    assert(pilot_slots[2].object == hull && pilot_slots[2].resolved);
    test_psm_window(runtime4, late4, made + 1);
    VirtualFree(world_identities, 0, MEM_RELEASE);
    world_identities = kept_table;
    world_identity_count = kept_identities;
    world_identity_sealed = kept_sealed;
    memcpy(pilot_slots, kept, sizeof(kept));
    pilot_slot_count = kept_count;
    pilot_armed = kept_armed;
    pilot_start = kept_start;
    stats.issued = kept_issued;
    pilot_slots_made = made;
}
