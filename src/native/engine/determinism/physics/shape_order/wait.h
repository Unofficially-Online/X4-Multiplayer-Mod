/* Shape order, part: the pre-pass repeated until X4's loader is through with every file a request waits for,
 * so every request made before a step is applied in that step on every client ('wait' and 'sync'). The session's first step also syncs every
 * body to its owner's pose. */

/* Requests still waiting for a file in the system's two maps (root, count). */
static int sorder_pending(const unsigned char *system, uint64_t *count) {
    void *roots[2] = {NULL, NULL};
    uint64_t counts[2] = {0, 0};
    if (!created_read(system + 0x6c8, &roots[0], 8) || !created_read(system + 0x708, &roots[1], 8) ||
        !created_read(system + 0x6e8, &counts[0], 8) || !created_read(system + 0x728, &counts[1], 8)) {
        return -1;
    }
    *count = counts[0] + counts[1];
    return roots[0] || roots[1];
}
/* The session's first admitted step: each scene's write-back syncs every body to its owner. Not a hot
 * joiner's first step: its present clients made theirs at their own first tick. 1 when set now. */
static int sorder_scene_first(unsigned char *scene) {
    if (!sorder_sync_tick_set) {
        sorder_sync_tick_set = 1;
        sorder_sync_tick = stats.issued;
    }
    if (stats.issued != sorder_sync_tick || join_tick_base()) {
        return 0;
    }
    for (unsigned i = 0; i < sorder_scenes_count; i++) {
        if (sorder_scenes_seen[i] == scene) {
            return 0;
        }
    }
    if (sorder_scenes_count >= SORDER_SCENES) {
        return 0;
    }
    sorder_scenes_seen[sorder_scenes_count++] = scene;
    *(volatile unsigned char *)(scene + SORDER_SCENE_SYNC) = 1;
    ++sorder_scene_syncs;
    return 1;
}
/* Has the loader the file of key still before it: marked queued and not there yet (the loader publishes a file
 * before it takes the mark away)? -1 when unreadable. A key the manager rejects is never loaded. */
static int sorder_queued(const sorder_loader *loader, uint64_t key) {
    unsigned char *entry = loader->manager ? sorder_entry(loader, key) : NULL;
    uint32_t flags = 0;
    void *asset = NULL;
    if (!entry) {
        return 0;
    }
    if (!created_read(entry + SORDER_ENTRY_FLAGS, &flags, 4)) {
        return -1;
    }
    if (!(flags & SORDER_ENTRY_QUEUED)) {
        return 0;
    }
    return created_read(entry, &asset, 8) ? !asset : -1;
}
/* The smallest key (type << 24 | index) above last, or of all without one, in the map whose root is at root:
 * 1 into value, 0 none, -1 unreadable. */
static int sorder_next_file(const unsigned char *root, int has_last, uint32_t last, uint32_t *value) {
    unsigned char *node = NULL;
    int found = 0;
    if (!created_read(root, &node, 8)) {
        return -1;
    }
    for (unsigned depth = 0; node && depth < 128; depth++) {
        uint32_t low = 0;
        uint8_t type = 0;
        if (!created_read(node + 0x20, &low, 4) || !created_read(node + 0x24, &type, 1)) {
            return -1;
        }
        const uint32_t at = ((uint32_t)type << 24) + (low & 0xffffffu);
        const int above = !has_last || at > last;
        if (above) {
            *value = at;
            found = 1;
        }
        if (!created_read(node + (above ? 8 : 0x10), &node, 8)) {
            return -1;
        }
    }
    return found;
}
/* The files both maps ask for, read under the maps' lock. X4 keeps the request of a file it could not read for
 * as long as the scene lives, so a request alone is no reason to wait. 0 when unreadable. */
static int sorder_read_asked(unsigned char *system, const sorder_loader *loader, sorder_asked *asked) {
    static const unsigned roots[2] = {0x6c8, 0x708};
    int state = 0;
    memset(asked, 0, sizeof(*asked));
    EnterCriticalSection((CRITICAL_SECTION *)(system + SORDER_REQUESTS_LOCK));
    for (unsigned map = 0; map < 2 && state >= 0; map++) {
        uint32_t value = 0;
        int has_last = 0;
        while ((state = sorder_next_file(system + roots[map], has_last, value, &value)) > 0) {
            const uint64_t key = ((uint64_t)(value >> 24) << 32) | (value & 0xffffffu);
            const int queued = sorder_queued(loader, key);
            has_last = 1;
            if (queued < 0) {
                state = -1;
                break;
            }
            if (queued) {
                asked->under_way = key;
            } else {
                ++asked->done;
                asked->done_file = key;
            }
        }
    }
    LeaveCriticalSection((CRITICAL_SECTION *)(system + SORDER_REQUESTS_LOCK));
    return state >= 0;
}
/* The pre-pass of a step, repeated while X4's loader has a file that a request waits for (wait mode). The
 * loader's marks are read before a pass, so that pass applies every file finished by then; what is still asked
 * for after it X4 could not read, on every client alike, and the parts stay without it as X4 leaves them. A
 * file that takes longer than timeout_ms is counted and named, and the step goes on without it. */
static void sorder_prepass_with(sorder_pass_fn original, const sorder_loader *loader, unsigned char *scene,
                                unsigned timeout_ms) {
    original(scene);
    if (sorder_mode < SORDER_WAIT || !sorder_live()) {
        return;
    }
    if (scene) {
        sorder_scene_first(scene);
    }
    unsigned char *system = NULL;
    uint64_t count = 0;
    if (!created_read(scene + 0x20, &system, 8) || !system) {
        sorder_fail("scene");
        return;
    }
    if (sorder_behind_file && sorder_queued(loader, sorder_behind_file) <= 0) {
        sorder_behind_file = 0; /* the loader is through with the late file: waits again from here */
    }
    const int behind = sorder_behind_file != 0;
    int pending = sorder_pending(system, &count);
    LARGE_INTEGER start = {0}, now, frequency;
    uint64_t passes = 0, us = 0;
    int waited = 0, settled = 0; /* settled: the loader had nothing before it, and a pass has run since */
    QueryPerformanceFrequency(&frequency);
    while (pending > 0) {
        sorder_asked asked;
        if (!sorder_read_asked(system, loader, &asked)) {
            pending = -1;
            break;
        }
        if (!asked.under_way) {
            if (settled) {
                if (asked.done > sorder_given_up) { /* the row keeps the most */
                    sorder_given_up = asked.done;
                    sorder_given_up_file = asked.done_file;
                }
                break;
            }
        } else {
            if (behind) {
                break; /* no step waits before the late file is through */
            }
            QueryPerformanceCounter(&now);
            if (!waited) {
                waited = 1;
                start = now;
                sorder_last_pending = count;
            }
            us = frequency.QuadPart
                         ? (uint64_t)((now.QuadPart - start.QuadPart) * 1000000 / frequency.QuadPart)
                         : 0;
            if (us > (uint64_t)timeout_ms * 1000) {
                ++sorder_late;
                sorder_late_file = sorder_behind_file = asked.under_way;
                break;
            }
            InterlockedExchange64(&sorder_waiting, (LONG64)asked.under_way); /* the step watch names it */
            Sleep(passes < 64 ? 0 : 1);
        }
        settled = !asked.under_way;
        original(scene);
        ++passes;
        pending = sorder_pending(system, &count);
    }
    if (pending < 0) {
        sorder_fail("request_maps");
    }
    if (!waited) {
        return;
    }
    InterlockedExchange64(&sorder_waiting, 0);
    ++sorder_waits;
    sorder_wait_passes += passes;
    sorder_wait_us += us;
    if (us > sorder_wait_max_us) {
        sorder_wait_max_us = us;
    }
}
