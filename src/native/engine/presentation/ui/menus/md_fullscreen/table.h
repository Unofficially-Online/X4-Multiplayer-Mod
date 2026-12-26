/* MD full screen, part: the scene table and each scene's owner.
 * md_media.h's action hook takes the list before X4's action, and every full-screen cutscene the action
 * added is the owner's. */

/* ---- The scene table ---- */

/* This module acts now: armed, a session running, on the frame thread. */
static int mfs_live(void) {
    return mfs_armed && stats.active && GetCurrentThreadId() == ui_thread;
}
/* X4's cutscene manager, or NULL. */
static unsigned char *mfs_manager(void) {
    unsigned char *m = NULL;
    return mfs_base && read_local(X4B(mfs_base, MFS_MANAGER), &m, 8) ? m : NULL;
}
/* A list of the manager, MFS_LIST or MFS_FINISHED, holds the cutscene with this ID. */
static int mfs_listed(unsigned char *manager, unsigned list, const unsigned char *cutscene, int id) {
    unsigned char *sentinel = NULL, *node = NULL;
    if (!manager || !read_local(manager + list, &sentinel, 8) || !sentinel ||
        !read_local(sentinel, &node, 8)) {
        return 0;
    }
    for (unsigned steps = 0; node && node != sentinel && steps < MFS_LIST_MAX; steps++) {
        unsigned char *at = NULL;
        int at_id = 0;
        if (!read_local(node + 0x10, &at, 8)) {
            return 0;
        }
        if (at == cutscene && read_local(at + MFS_ID, &at_id, 4) && at_id == id) {
            return 1;
        }
        if (!read_local(node, &node, 8)) {
            return 0;
        }
    }
    return 0;
}
/* The table's entry of this cutscene, or NULL. */
static mfs_t *mfs_find(const unsigned char *cutscene) {
    int id = 0;
    if (!cutscene || !read_local(cutscene + MFS_ID, &id, 4)) {
        return NULL;
    }
    for (unsigned i = 0; i < MFS_MAX; i++) {
        if (mfs[i].used && mfs[i].cutscene == cutscene && mfs[i].id == id) {
            return &mfs[i];
        }
    }
    return NULL;
}
/* Another slot's: this client presents nothing of it. */
static int mfs_other(const mfs_t *e) {
    return e && e->owner && e->owner != stats.slot;
}
/* The slot whose full-screen cutscene is live now, the table's first owned one; 0 none or everybody's. X4
 * refuses every client's save while any cutscene is listed, and the probe's waiting save names whose it
 * is. */
static unsigned mfs_live_owner(void) {
    for (unsigned i = 0; i < MFS_MAX; i++) {
        if (mfs[i].used && mfs[i].owner) {
            return mfs[i].owner;
        }
    }
    return 0;
}
/* The slot whose live stream runs now: the owner of the first listed scene in X4's cinematic mode; 0 none, or a
 * stream whose streamer this client does not know (it joined during it). A save closes it on the streamer's client. */
static unsigned mfs_stream_owner(void) {
    unsigned char *const manager = mfs_manager();
    for (unsigned i = 0; i < MFS_MAX; i++) {
        unsigned char cinematic = 0;
        if (mfs[i].used && mfs[i].owner && mfs_listed(manager, MFS_LIST, mfs[i].cutscene, mfs[i].id) &&
            read_local(mfs[i].cutscene + MFS_CINEMATIC, &cinematic, 1) && cinematic) {
            return mfs[i].owner;
        }
    }
    return 0;
}

/* ---- The owner, from the action ---- */

/* Before X4's action: the list as it is. 1 when the mark was taken: the module is live, not inside another
 * action. */
static int mfs_before(void) {
    unsigned char *manager = NULL, *sentinel = NULL, *node = NULL;
    if (!mfs_live() || mfs_mark.depth) {
        return 0;
    }
    mfs_mark.depth = 1;
    mfs_mark.count = 0;
    mfs_mark.valid = 0;
    if (!(manager = mfs_manager()) || !read_local(manager + MFS_LIST, &sentinel, 8) || !sentinel ||
        !read_local(sentinel, &node, 8)) {
        return 1;
    }
    for (unsigned steps = 0; node && node != sentinel && steps < MFS_LIST_MAX; steps++) {
        unsigned char *at = NULL;
        int id = 0;
        if (!read_local(node + 0x10, &at, 8) || !at || !read_local(at + MFS_ID, &id, 4)) {
            return 1;
        }
        if (mfs_mark.count < MFS_MAX) {
            mfs_mark.cutscene[mfs_mark.count] = at;
            mfs_mark.id[mfs_mark.count] = id;
            ++mfs_mark.count;
        } else {
            return 1; /* a list this long is no action's to tell apart: nothing noted */
        }
        if (!read_local(node, &node, 8)) {
            return 1;
        }
    }
    mfs_mark.valid = 1;
    return 1;
}
/* After it: every full-screen cutscene it put into the list is the owner's (0: everybody's). */
static void mfs_after(int marked, unsigned owner) {
    unsigned char *manager = NULL, *sentinel = NULL, *node = NULL;
    if (!marked) {
        return;
    }
    mfs_mark.depth = 0;
    if (!mfs_mark.valid || !(manager = mfs_manager()) || !read_local(manager + MFS_LIST, &sentinel, 8) ||
        !sentinel || !read_local(sentinel, &node, 8)) {
        return;
    }
    for (unsigned steps = 0; node && node != sentinel && steps < MFS_LIST_MAX; steps++) {
        unsigned char *at = NULL, full = 0;
        int id = 0, known = 0;
        if (!read_local(node + 0x10, &at, 8) || !at || !read_local(at + MFS_ID, &id, 4) ||
            !read_local(at + MFS_FULL, &full, 1)) {
            return;
        }
        for (unsigned i = 0; i < mfs_mark.count && !known; i++) {
            known = mfs_mark.cutscene[i] == at && mfs_mark.id[i] == id;
        }
        if (!known && full && !mfs_find(at)) {
            mfs_t *e = NULL;
            for (unsigned i = 0; i < MFS_MAX && !e; i++) {
                if (!mfs[i].used) {
                    e = &mfs[i];
                }
            }
            InterlockedIncrement64(&mfs_seen);
            if (!e) {
                InterlockedIncrement64(&mfs_full); /* everybody's, as before */
            } else {
                memset(e, 0, sizeof(*e));
                e->cutscene = at;
                e->id = id;
                e->owner = owner <= PILOT_SLOTS ? owner : 0;
                e->used = 1;
                if (e->owner) {
                    InterlockedIncrement64(&mfs_owned);
                }
            }
        }
        if (!read_local(node, &node, 8)) {
            return;
        }
    }
}
