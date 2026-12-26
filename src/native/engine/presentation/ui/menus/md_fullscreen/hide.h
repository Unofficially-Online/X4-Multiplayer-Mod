/* MD full screen, part: another slot's scene on this client.
 * Its cameras get an entry that turns them off, X4's presentation and its end do not run, and the
 * listener keeps this client's camera. The owner's presentation runs with the RNG word held. */

/* ---- Another slot's scene on this client ---- */

/* A camera at this address was hidden for this scene before. Not that it is hidden now: X4 makes a shot's
 * cameras anew and may give them the address of an earlier shot's. */
static int mfs_has_camera(const mfs_t *e, const unsigned char *camera) {
    for (unsigned i = 0; i < e->cameras; i++) {
        if (e->camera[i] == camera) {
            return 1;
        }
    }
    return 0;
}
/* One camera of the scene draws nothing here: an entry above the shot's own in its activity tree. */
static void mfs_hide_camera(mfs_t *e, unsigned char *camera, uintptr_t vtable) {
    uintptr_t at = 0;
    uint64_t word = 0;
    unsigned char active = 0;
    if (!camera || !read_local(camera, &at, 8) || at != (uintptr_t)(X4B(mfs_base, vtable)) ||
        !read_local(camera + MFS_ACTIVE, &active, 1)) {
        return;
    }
    const int known = mfs_has_camera(e, camera), full = e->cameras >= MFS_CAMERAS;
    if (!active && (known || full)) {
        return; /* off, and no picture asks it again */
    }
    uint64_t *const rng = pres_rng_hold(&word);
    void *key = (void *)mfs_key;
    unsigned char *entry = mfs_fn.insert(camera + MFS_ACTIVITY, &key);
    if (entry) {
        const uint32_t priority = MFS_HIDE_PRIORITY;
        memcpy(entry, &priority, 4);
        entry[4] = 0;
        mfs_fn.recompute(camera);
    }
    if (rng && *rng != word) {
        InterlockedIncrement64(&mfs_rng_moved);
        *rng = word;
    }
    if (!entry) {
        return;
    }
    InterlockedIncrement64(&mfs_cameras);
    if (known) {
        InterlockedIncrement64(&mfs_camera_again);
    } else if (full) {
        InterlockedIncrement64(&mfs_camera_full);
    } else {
        e->camera[e->cameras++] = camera;
    }
}
/* Every camera the scene's shots made so far: the shots' tree, in any order; a shot is the scene's own by its
 * playback. */
static void mfs_hide_cameras(mfs_t *e) {
    unsigned char *stack[64], *node = NULL;
    unsigned depth = 0, visited = 0;
    if (!read_local(e->cutscene + MFS_SHOTS + 8, &node, 8) || !node) {
        return;
    }
    stack[depth++] = node;
    while (depth && visited < MFS_TREE_MAX) {
        unsigned char *n = stack[--depth], *left = NULL, *right = NULL, *shot = NULL, *playback = NULL,
                      *owner = NULL, *camera = NULL, *environment = NULL;
        ++visited;
        if (!read_local(n + MFS_NODE_LEFT, &left, 8) || !read_local(n + MFS_NODE_RIGHT, &right, 8) ||
            !read_local(n + MFS_NODE_SHOT, &shot, 8)) {
            continue;
        }
        if (shot && read_local(shot + MFS_SHOT_PLAYBACK, &playback, 8) && playback &&
            read_local(playback + MFS_PLAYBACK_CUTSCENE, &owner, 8) && owner == e->cutscene) {
            if (read_local(shot + MFS_SHOT_CAMERA, &camera, 8)) {
                mfs_hide_camera(e, camera, MFS_OVERLAY_VTABLE);
            }
            if (read_local(shot + MFS_SHOT_ENVIRONMENT, &environment, 8)) {
                mfs_hide_camera(e, environment, MFS_ENVIRONMENT_VTABLE);
            }
        }
        if (left && depth < 64) {
            stack[depth++] = left;
        }
        if (right && depth < 64) {
            stack[depth++] = right;
        }
    }
}
/* The manager's call of the presentation, for every cutscene of the list in every frame. */
__attribute__((noinline)) static void mfs_enter(void *cutscene) {
    unsigned char *const c = cutscene;
    mfs_t *const e = mfs_live() ? mfs_find(c) : NULL;
    if (e && mfs_other(e)) {
        unsigned char full = 0, entered = 0;
        InterlockedIncrement64(&mfs_passes);
        mfs_hide_cameras(e);
        if (read_local(c + MFS_FULL, &full, 1) && full && read_local(c + MFS_ENTERED, &entered, 1) &&
            !entered) {
            c[MFS_ENTERED] = 1; /* as X4's presentation leaves it */
            if (!e->counted) {
                e->counted = 1;
                InterlockedIncrement64(&mfs_hidden);
            }
        }
        return;
    }
    if (e && e->owner) { /* the owner's: X4's presentation, which runs on this client alone */
        uint64_t word = 0;
        unsigned char entered = 1;
        if (!e->counted && read_local(c + MFS_ENTERED, &entered, 1) && !entered) {
            e->counted = 1;
            InterlockedIncrement64(&mfs_shown);
        }
        uint64_t *const rng = pres_rng_hold(&word);
        mfs_fn.enter(cutscene);
        if (rng && *rng != word) {
            InterlockedIncrement64(&mfs_rng_moved);
            *rng = word;
        }
        return;
    }
    mfs_fn.enter(cutscene);
}
/* The end's first instruction, through its stub; rcx is the cutscene. 1 jumps over X4's end of a presentation
 * this client never made; 0 runs it, the owner's with the RNG word held until the end's last instruction. The
 * entry goes: the cutscene's destructor follows. */
__attribute__((noinline)) static uintptr_t mfs_leave(void *cutscene) {
    mfs_t *const e = mfs_live() ? mfs_find(cutscene) : NULL;
    if (!e) {
        return 0;
    }
    const int other = mfs_other(e), owned = e->owner != 0;
    memset(e, 0, sizeof(*e));
    if (other) {
        InterlockedIncrement64(&mfs_skipped);
        return 1;
    }
    if (owned && !mfs_end_held) {
        mfs_end_rng = pres_rng_hold(&mfs_end_word);
        mfs_end_held = 1;
        InterlockedIncrement64(&mfs_held);
    }
    return 0;
}
/* The end's last instruction, through its stub: the RNG word back. */
__attribute__((noinline)) static void mfs_leave_done(void) {
    if (!mfs_end_held) {
        return;
    }
    mfs_end_held = 0;
    if (mfs_end_rng && *mfs_end_rng != mfs_end_word) {
        InterlockedIncrement64(&mfs_rng_moved);
        *mfs_end_rng = mfs_end_word;
    }
    mfs_end_rng = NULL;
}
/* The listener's camera, through its stub: none for another slot's scene, so the listener stays on this
 * client's own camera. Read only: any thread. */
__attribute__((noinline)) static void *mfs_listener(void *manager) {
    void *const camera = mfs_fn.select(manager);
    unsigned char *sentinel = NULL, *node = NULL;
    if (!camera || !mfs_armed || !stats.active ||
        !read_local((unsigned char *)manager + MFS_LIST, &sentinel, 8) || !sentinel ||
        !read_local(sentinel, &node, 8)) {
        return camera;
    }
    /* The cutscene X4's camera choice took. */
    for (unsigned steps = 0; node && node != sentinel && steps < MFS_LIST_MAX; steps++) {
        unsigned char *at = NULL, letterbox = 0, cinematic = 0;
        if (!read_local(node + 0x10, &at, 8)) {
            return camera;
        }
        if (at && read_local(at + MFS_LETTERBOX, &letterbox, 1) &&
            read_local(at + MFS_CINEMATIC, &cinematic, 1) && (letterbox || cinematic)) {
            if (!mfs_other(mfs_find(at))) {
                return camera;
            }
            InterlockedIncrement64(&mfs_listener_local);
            return NULL;
        }
        if (!read_local(node, &node, 8)) {
            return camera;
        }
    }
    return camera;
}
