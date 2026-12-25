/* What a finished copy of this library hands back at the start menu, before its own buffers go (gate_release): the
 * things X4 or Windows would otherwise keep for it until X4 ends, once more with every Resync. In both builds.
 *   scenes  our own physics scenes (view_scenes: two, more with more than four players). X4's teardown of the
 *           universe ends its own three and knows nothing of ours: each Resync left them in X4's list, empty.
 *   files   the one more reference that keep holds on each collision file (shape_order): with it X4 never drops a
 *           file, and Scene::Step walks all of them twice for every scene.
 *   store   the macros' address range (macro_arena): empty by now, but thousands of single pages lie in it, and the
 *           next copy found the fixed address taken.
 * Only what nobody uses any more is handed back; anything else stays as it did before, and the row counts it. */
typedef struct {
    unsigned scenes, scenes_left; /* ended | still with a body, or no longer in X4's list */
    unsigned files, files_left;   /* references given back | gone, unreadable, or ours is the last one */
    int store;                    /* 1 the range is free | 0 there was none | -1 a macro still lives in it */
} give_back_counts;
static give_back_counts given_back;
/* Tests put their own in place of X4's end of a scene and X4's free. */
static void (*give_back_scene_end)(void *), (*give_back_scene_free)(void *);

/* One reference fewer on the cached file of `want` (the node's key as X4 orders it); X4's own next walk drops a file
 * that nobody else names. Never the last one: the cache's own. */
static int give_back_file(unsigned char *cache, unsigned map, uint32_t want) {
    unsigned char *node = NULL;
    int given = 0;
    EnterCriticalSection((CRITICAL_SECTION *)cache);
    int ok = read_local(cache + map + 8, &node, 8);
    for (unsigned depth = 0; ok && node && depth < 128; depth++) {
        uint32_t low = 0;
        uint8_t type = 0;
        if (!read_local(node + 0x20, &low, 4) || !read_local(node + 0x24, &type, 1)) {
            break;
        }
        const uint32_t key = ((uint32_t)type << 24) + (low & 0xffffffu);
        if (key == want) {
            unsigned char *file = NULL;
            LONG count = 0;
            if (read_local(node + 0x28, &file, 8) && file && read_local(file + 8, &count, 4) && count > 1) {
                InterlockedDecrement((volatile LONG *)(file + 8));
                given = 1;
            }
            break;
        }
        ok = read_local(node + (key < want ? 0x10 : 8), &node, 8);
    }
    LeaveCriticalSection((CRITICAL_SECTION *)cache);
    return given;
}
static void give_back_files(unsigned char *cache) {
    for (unsigned i = 0; i < sizeof(sorder_seen) / sizeof(sorder_seen[0]); i++) {
        if (!sorder_seen[i] || !(sorder_seen_flags[i] & 2u)) {
            continue;
        }
        sorder_seen_flags[i] &= (uint8_t)~2u;
        if (give_back_file(cache, sorder_seen[i] >> 32 & 1u ? 0x70u : 0x30u, (uint32_t)sorder_seen[i])) {
            ++given_back.files;
        } else {
            ++given_back.files_left;
        }
    }
}

/* X4 still lists the scene, and nothing is in it. */
static int give_back_scene_empty(unsigned char *cache, unsigned char *scene) {
    unsigned char *at = NULL, *end = NULL, *system = NULL;
    uint64_t holders = 1;
    uint32_t bodies = 1;
    int listed = 0;
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(cache + X4_OFF_COLLISION_FILE_CACHE_SCENES_LOCK);
    EnterCriticalSection(lock);
    if (read_local(cache + X4_OFF_COLLISION_FILE_CACHE_SCENES, &at, 8) &&
        read_local(cache + X4_OFF_COLLISION_FILE_CACHE_SCENES + 8, &end, 8)) {
        for (unsigned i = 0; at && at < end && i < 4096 && !listed; i++, at += 8) {
            unsigned char *one = NULL;
            listed = read_local(at, &one, 8) && one == scene;
        }
    }
    LeaveCriticalSection(lock);
    return listed && read_local(scene + X4_OFF_PHYSICS_SCENE_SYSTEM, &system, 8) && system &&
           read_local(system + X4_OFF_PHYSICS_SYSTEM_BODY_COUNT, &bodies, 4) && !bodies &&
           read_local(scene + X4_OFF_PHYSICS_SCENE_HOLDER_COUNT, &holders, 8) && !holders;
}
/* As X4 ends its own (0x841b70): its end of a scene, then the scene's bytes to X4's heap. The scene still holds the last
 * reference on its anchor, a zone of the world that is gone; letting go here would run that zone's end inside the
 * start menu's world. So the anchor is taken out first: the zone's own bytes stay, as they always did. */
static void give_back_scenes(unsigned char *cache) {
    void (*const end)(void *) =
            give_back_scene_end ? give_back_scene_end : (void (*)(void *))(void *)(X4P(X4_RVA_PHYSICS_SCENE_END));
    void (*const bytes_free)(void *) =
            give_back_scene_free ? give_back_scene_free : (void (*)(void *))(void *)(X4P(X4_RVA_MEMORY_FREE));
    for (unsigned i = 0; i < VSC_EXTRA; i++) {
        unsigned char *scene = vsc_extra[i];
        if (!scene) {
            continue;
        }
        vsc_extra[i] = NULL;
        if (!give_back_scene_empty(cache, scene)) {
            ++given_back.scenes_left;
            continue;
        }
        *(void *volatile *)(scene + X4_OFF_PHYSICS_SCENE_ANCHOR) = NULL;
        end(scene);
        bytes_free(scene);
        ++given_back.scenes;
    }
}

/* VirtualFree itself: the counting wrapper would first ask Windows about every page of 2 TB. */
static void give_back_store(void) {
    if (!ma_base) {
        return;
    }
    given_back.store = -1;
    if (!ma_installed && !ma_live && (VirtualFree)(ma_base, 0, MEM_RELEASE)) {
        ma_base = NULL;
        given_back.store = 1;
    }
}

/* On the UI thread, once: the session is over, X4 has torn its world down, this copy's hooks are out and its threads
 * have ended (gate_release's own conditions). The files before the scenes: ending a scene walks them. */
static void give_back_all(void) {
    unsigned char *cache = NULL;
    if (read_local(X4P(X4_RVA_COLLISION_FILE_CACHE_INSTANCE), &cache, 8) && cache) {
        give_back_files(cache);
        give_back_scenes(cache);
    }
    give_back_store();
}
static int give_back_text(char *out, size_t capacity) {
    return snprintf(out, capacity, "scenes:%u/%u,files:%u/%u,store:%d", given_back.scenes, given_back.scenes_left,
                    given_back.files, given_back.files_left, given_back.store);
}
