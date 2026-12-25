/* give_back.h: what a finished copy hands back at the start menu, on a cache, scenes and a range of the test's own. */
static _Alignas(16) unsigned char test_give_cache[0x100], test_give_nodes[3][0x30], test_give_file[3][0x10],
        test_give_scene[2][0x50], test_give_system[2][0x40];
static void *test_give_ended, *test_give_freed;
static void test_give_scene_end(void *scene) {
    void *anchor = scene;
    memcpy(&anchor, (unsigned char *)scene + X4_OFF_PHYSICS_SCENE_ANCHOR, 8);
    assert(!anchor); /* the zone of the dead world is not let go from here */
    test_give_ended = scene;
}
static void test_give_scene_free(void *scene) {
    assert(test_give_ended == scene);
    test_give_freed = scene;
}
/* Node i of the shape files: key type 9, index 10 * (i + 1); node 1 is the root. */
static void test_give_back_files(void) {
    static const LONG counts[3] = {3, 1, 2};
    void *root = test_give_nodes[1], *low = test_give_nodes[0], *high = test_give_nodes[2];
    memcpy(test_give_cache + 0x38, &root, 8);
    memcpy(test_give_nodes[1] + 8, &low, 8);
    memcpy(test_give_nodes[1] + 0x10, &high, 8);
    for (unsigned i = 0; i < 3; i++) {
        const uint32_t index = 10u * (i + 1u);
        void *file = test_give_file[i];
        memcpy(test_give_nodes[i] + 0x20, &index, 4);
        test_give_nodes[i][0x24] = 9;
        memcpy(test_give_nodes[i] + 0x28, &file, 8);
        memcpy(test_give_file[i] + 8, &counts[i], 4);
        sorder_seen[7 + i] = 1ull << 40 | 9ull << 24 | index;
        sorder_seen_flags[7 + i] = i == 2 ? 1 : 3; /* the third was asked for, never held */
    }
    sorder_seen[20] = 1ull << 40 | 1ull << 32 | 9ull << 24 | 10u; /* a mesh file X4 has no more */
    sorder_seen_flags[20] = 3;
    give_back_files(test_give_cache);
    LONG now[3];
    for (unsigned i = 0; i < 3; i++) {
        memcpy(&now[i], test_give_file[i] + 8, 4);
    }
    assert(now[0] == 2 && now[1] == 1 && now[2] == 2); /* one fewer | never the cache's own | not ours */
    assert(given_back.files == 1 && given_back.files_left == 2);
    give_back_files(test_give_cache);
    memcpy(&now[0], test_give_file[0] + 8, 4);
    assert(now[0] == 2 && given_back.files == 1);
    for (unsigned i = 0; i < 3; i++) {
        sorder_seen[7 + i] = 0;
        sorder_seen_flags[7 + i] = 0;
    }
    sorder_seen[20] = 0;
    sorder_seen_flags[20] = 0;
}
static void test_give_back_scenes(void) {
    void *list[3] = {test_give_nodes, test_give_scene[0], test_give_scene[1]}, *kept[VSC_EXTRA];
    void *begin = list, *end = list + 3, *zone = test_give_file;
    memcpy(test_give_cache + X4_OFF_COLLISION_FILE_CACHE_SCENES, &begin, 8);
    memcpy(test_give_cache + X4_OFF_COLLISION_FILE_CACHE_SCENES + 8, &end, 8);
    for (unsigned i = 0; i < 2; i++) {
        void *system = test_give_system[i];
        memcpy(test_give_scene[i] + X4_OFF_PHYSICS_SCENE_SYSTEM, &system, 8);
        memcpy(test_give_scene[i] + X4_OFF_PHYSICS_SCENE_ANCHOR, &zone, 8);
    }
    const uint32_t bodies = 1;
    memcpy(test_give_system[1] + X4_OFF_PHYSICS_SYSTEM_BODY_COUNT, &bodies, 4);
    for (unsigned i = 0; i < VSC_EXTRA; i++) {
        kept[i] = vsc_extra[i];
        vsc_extra[i] = i < 2 ? test_give_scene[i] : i == 2 ? test_give_cache : NULL; /* the third: not in the list */
    }
    give_back_scene_end = test_give_scene_end;
    give_back_scene_free = test_give_scene_free;
    give_back_scenes(test_give_cache);
    assert(test_give_freed == test_give_scene[0] && given_back.scenes == 1 && given_back.scenes_left == 2);
    void *anchor = NULL;
    memcpy(&anchor, test_give_scene[1] + X4_OFF_PHYSICS_SCENE_ANCHOR, 8);
    assert(anchor == zone); /* a scene that stays is not touched */
    test_give_freed = NULL;
    give_back_scenes(test_give_cache);
    assert(!test_give_freed);
    give_back_scene_end = NULL;
    give_back_scene_free = NULL;
    for (unsigned i = 0; i < VSC_EXTRA; i++) {
        vsc_extra[i] = kept[i];
    }
}
static void test_give_back_store(void) {
    unsigned char *const was = ma_base;
    const int installed = ma_installed;
    const uint64_t live = ma_live;
    unsigned char *range = (VirtualAlloc)(NULL, 1u << 20, MEM_RESERVE, PAGE_NOACCESS);
    MEMORY_BASIC_INFORMATION info;
    assert(range);
    ma_base = range;
    ma_installed = 0;
    ma_live = 1;
    give_back_store();
    assert(ma_base == range && given_back.store == -1);
    ma_live = 0;
    give_back_store();
    assert(!ma_base && given_back.store == 1);
    assert(VirtualQuery(range, &info, sizeof(info)) && info.State == MEM_FREE);
    give_back_store();
    assert(given_back.store == 1);
    ma_base = was;
    ma_installed = installed;
    ma_live = live;
}
static void test_give_back(void) {
    char text[120];
    InitializeCriticalSection((CRITICAL_SECTION *)test_give_cache);
    InitializeCriticalSection((CRITICAL_SECTION *)(test_give_cache + X4_OFF_COLLISION_FILE_CACHE_SCENES_LOCK));
    memset(&given_back, 0, sizeof(given_back));
    test_give_back_files();
    test_give_back_scenes();
    test_give_back_store();
    give_back_text(text, sizeof(text));
    assert(!strcmp(text, "scenes:1/2,files:1/2,store:1"));
    DeleteCriticalSection((CRITICAL_SECTION *)test_give_cache);
    DeleteCriticalSection((CRITICAL_SECTION *)(test_give_cache + X4_OFF_COLLISION_FILE_CACHE_SCENES_LOCK));
    memset(&given_back, 0, sizeof(given_back));
    puts("what a finished copy hands back: scenes, collision files, the macros' range verified");
}
