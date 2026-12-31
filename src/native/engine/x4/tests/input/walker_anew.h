/* A meeting (players/on_foot/pilot_foot_body/told_place.h): one PC had a body, a floor and a posture, the other none of
 * them and other numbers; both go on alike, from the place that was told. */
static unsigned test_wanew_told;
static void test_wanew_stands_no_more(void *player) {
    test_wanew_told += player != NULL;
}
static void test_walker_anew(unsigned char *player, unsigned char *walker, size_t size) {
    static _Alignas(16) unsigned char kept[PJOIN_WALK_END + 8u], other[PJOIN_WALK_END + 8u], floor[0x80];
    static void *calls[0x1e78u / 8u];
    static const uint32_t reads[][2] = {{0x20u, 0x68u},   {0x80u, 0x83u},   {0x88u, 0xa8u},   {0xb0u, 0xe4u},   {0xf0u, 0xf1u},
                                        {0x100u, 0x221u}, {0x270u, 0x278u}, {0x280u, 0x294u}, {0x2e0u, 0x2e1u}, {0x380u, 0x3a4u}};
    const float eyes = -0.35f, told[16] = {1.5f, 0.25f, -3, 0, 0, 0, 1, 0, 0, 1, 0, 0, -1, 0, 0, 0};
    void (*const setter)(void *, void *, void *) = pjoin_walk_floor;
    void (*const release)(void *) = pjoin_walk_free;
    const unsigned char *const on = floor;
    void **const table = calls, *was = NULL;
    const uint32_t stands = 0x3e;
    uint32_t height = 0;
    assert(size == sizeof(kept));
    memcpy(kept, walker, size);
    memcpy(&was, player, 8);
    memcpy(player, &table, 8);
    calls[0x1e18u / 8u] = (void *)test_wanew_stands_no_more; /* the only one this posture may call */
    memset(walker + 0x20, 0x21, 0x360u);
    memset(walker + PJOIN_WALK_FLOOR, 0, 0x24);
    memset(other + 0x20, 0x5a, 0x360u);
    memset(other + PJOIN_WALK_BODY, 0, 8);
    memset(other + PJOIN_WALK_FLOOR, 0, 0x24);
    test_wover_body(walker);
    test_frame_object(floor, 2);
    memcpy(walker + PJOIN_WALK_FLOOR, &on, 8);
    memcpy(walker + PJOIN_WALK_POSTURE, &stands, 4);
    memcpy(walker + PJOIN_WALK_EYES, &eyes, 4);
    memcpy(&height, &eyes, 4);
    pjoin_walk_free = test_wover_free;
    pjoin_walk_floor = test_wfloor_off;
    const uint64_t stance = pjoin_walk_stance(walker); /* the body knows that it crouches, until there is none */
    assert(stance == ((uint64_t)height << 32 | 0x100u));
    pjoin_walk_anew(player, walker, told, stance, 77.5);
    pjoin_walk_anew(player, other, told, stance, 77.5);
    assert(test_wover_gone(walker) && test_wanew_told == 1 && test_frame_u32(floor, WFLOOR_COUNT) == 2);
    for (unsigned i = 0; i < sizeof(reads) / sizeof(*reads); i++) {
        assert(!memcmp(walker + reads[i][0], other + reads[i][0], reads[i][1] - reads[i][0]));
    }
    assert(!memcmp(other + 0x20, told, 64) && !other[PJOIN_WALK_MADE] && !other[PJOIN_WALK_SEATED]);
    assert(pjoin_walk_stance(walker) == stance && pjoin_walk_stance(other) == stance);
    pjoin_walk_free = release;
    pjoin_walk_floor = setter;
    memcpy(player, &was, 8);
    memcpy(walker, kept, size);
}
