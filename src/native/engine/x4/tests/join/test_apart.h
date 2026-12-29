/* X4's lists of pairs that do not touch (x4/join/apart.h): the same pairs give the same sum whatever numbers
 * the objects have, a pair of an object that is gone is counted apart, a body says how it stands. Included by
 * session/join/tests/test_join.h only. */
#define TAPART_NODES 3u
static unsigned char tapart_settings[2][0x100], tapart_bank[8u * 0x20u], tapart_map[RID_F_BLOCKS + 0x100u];
static join_apart_node tapart_node[2][TAPART_NODES];
static uint32_t tapart_far[4];
static const uint8_t tapart_names[2][12] = {{0, 0, 0, 0x61, 0, 0x62, 0, 0x63, 0x64}, /* number to name */
                                            {0, 0, 0, 0x64, 0, 0x61, 0, 0x62, 0x63}};
static unsigned tapart_pc;
static uint64_t tapart_key(uint64_t runtime, unsigned *klass) {
    *klass = 0;
    assert(runtime >> 25 == 7u); /* the number with its age */
    return tapart_names[tapart_pc][runtime & JOIN_APART_NUMBER];
}
/* A tree of three owners: at, below it on the left and on the right. */
static void tapart_tree(unsigned pc, const uint32_t owner[3], const uint32_t other[3]) {
    unsigned char *const head = tapart_settings[pc] + X4_OFF_IGNORE_COLLISION_MAP_PAIRS;
    join_apart_node *const n = tapart_node[pc];
    const void *const root = &n[1], *const first = &n[0];
    memset(n, 0, sizeof(tapart_node[pc]));
    for (unsigned i = 0; i < TAPART_NODES; i++) {
        n[i].number = owner[i];
        n[i].room = 2;
        n[i].count = 1;
        memcpy(&n[i].others, &other[i], 4);
        n[i].up = i == 1u ? head : (const unsigned char *)&n[1];
    }
    n[1].left = (const unsigned char *)&n[0];
    n[1].right = (const unsigned char *)&n[2];
    memcpy(head + 8, &root, 8);
    memcpy(head + X4_OFF_IGNORE_COLLISION_MAP_FIRST, &first, 8);
    unsigned char *const empty = tapart_settings[pc] + X4_OFF_IGNORE_COLLISION_MAP_PAIRS_2;
    memcpy(empty + X4_OFF_IGNORE_COLLISION_MAP_FIRST, &empty, 8);
}
static join_apart_list tapart_take(unsigned pc, unsigned list) {
    const void *const settings = tapart_settings[pc];
    tapart_pc = pc;
    memcpy(X4P(X4_RVA_IGNORE_COLLISION_MAP_INSTANCE), &settings, 8);
    return join_apart_take(list, 77);
}
static void test_apart_body(void) {
    static unsigned char body[0x80], motion[0x80], filter[0x20];
    const void *const of = filter, *const moving = motion;
    const uint32_t group[2] = {0x11u, 5u}, asleep = JOIN_APART_ASLEEP;
    const uint64_t may = 0x712345678ull;
    char text[80];
    memcpy(filter + X4_OFF_COLLISION_GROUP_FILTER_MAY_MEET, &may, 8);
    memcpy(body + X4_OFF_JOLT_BODY_COLLISION_GROUP, &of, 8);
    memcpy(body + X4_OFF_JOLT_BODY_COLLISION_GROUP + 8, group, 8);
    join_apart_state s = join_apart_body(body);
    assert(join_apart_state_text(text, sizeof(text), &s) > 0 && !strcmp(text, ":11.62.712345678:-"));
    memcpy(body + X4_OFF_JOLT_BODY_MOTION_PROPERTIES, &moving, 8);
    s = join_apart_body(body);
    assert(s.awake == 'w');
    memcpy(motion + X4_OFF_JOLT_MOTION_PROPERTIES_JOLT_MOTION_ACTIVE_INDEX, &asleep, 4);
    s = join_apart_body(body);
    assert(s.awake == 'z' && s.group == 0x11u && s.number == 5u && s.may == may);
}
static void test_join_apart(void) {
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    unsigned char *const map = rid_map(), *const bank = tapart_bank, *kept, *const mine = tapart_map;
    memcpy(&kept, X4P(X4_RVA_IGNORE_COLLISION_MAP_INSTANCE), 8);
    memcpy(tapart_map + RID_F_BLOCKS, &bank, 8);
    memcpy(X4P(RID_MAP), &mine, 8);
    join_key = tapart_key;
    for (uint32_t slot = 1; slot < 9u; slot++) { /* 3, 5, 7 and 8 are objects of age 7 */
        const unsigned at = (slot - 1u) % 3u;
        unsigned char *const b = tapart_bank + (size_t)((slot - 1u) / 3u) * 0x20u;
        const uint32_t used = slot == 3u || slot == 5u || slot == 7u || slot == 8u;
        uint32_t word;
        memcpy(&word, b + 0x18 + (at >> 1) * 4u, 4);
        word |= 7u << ((at & 1u) * 16u);
        memcpy(b + 0x18 + (at >> 1) * 4u, &word, 4);
        memcpy(&word, b + 0x1c, 4);
        word |= used << (at * 4u + 16u);
        memcpy(b + 0x1c, &word, 4);
    }
    /* 61-62, 62-63, 63-64 on both, the lower number the other one's on the second */
    tapart_tree(0, (const uint32_t[3]){3, 5, 7}, (const uint32_t[3]){5, 7, 8});
    tapart_tree(1, (const uint32_t[3]){3, 5, 7}, (const uint32_t[3]){8, 7, 8});
    const join_apart_list one = tapart_take(0, 0), two = tapart_take(1, 0);
    assert(one.whole && one.pairs == 3 && !one.gone && !one.unnamed && one.sum);
    assert(!memcmp(&one, &two, sizeof(one)));
    const join_apart_list none = tapart_take(0, 1);
    assert(none.whole && !none.pairs && !none.sum);
    /* the first owner gets two more, in a block of their own; one of them is gone: counted, not in the sum */
    tapart_far[0] = 5;
    tapart_far[1] = 6;
    tapart_node[0][0].others = tapart_far;
    tapart_node[0][0].room = 4;
    tapart_node[0][0].count = 2;
    const join_apart_list more = tapart_take(0, 0);
    assert(more.whole && more.pairs == 4 && more.gone == 1 && more.sum == one.sum);
    tapart_far[1] = 8;
    const join_apart_list other = tapart_take(0, 0);
    assert(other.pairs == 4 && !other.gone && other.sum != one.sum);
    tapart_node[0][1].right = (const unsigned char *)0x10; /* not to be read: said */
    assert(!tapart_take(0, 0).whole);
    tapart_pc = 0;
    test_apart_body();
    join_key = key;
    memcpy(X4P(RID_MAP), &map, 8);
    memcpy(X4P(X4_RVA_IGNORE_COLLISION_MAP_INSTANCE), &kept, 8);
    printf("join apart: X4's pairs that do not touch have the same sum on two PCs PASS\n");
}
