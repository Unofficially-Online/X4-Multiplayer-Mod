/* MD full screen, part: arming, the install in the probe's frame, the table's upkeep, the restore and
 * the MD_FULLSCREEN status row. */

/* ---- Arm, install, the frame, restore ---- */

/* 1 when every function this module patches or calls is the pinned one; checked once. */
static int mfs_pins(void) {
    if (!mfs_pins_checked) {
        int ok = hash_ok(X4P(MFS_ENTER), MFS_ENTER_SIZE, MFS_ENTER_SHA) &&
                 hash_ok(X4P(MFS_UPDATE), MFS_UPDATE_SIZE, MFS_UPDATE_SHA) &&
                 hash_ok(X4P(MFS_PASS), MFS_PASS_SIZE, MFS_PASS_SHA) &&
                 hash_ok(X4P(MFS_LISTENER), MFS_LISTENER_SIZE, MFS_LISTENER_SHA) &&
                 hash_ok(X4P(MFS_SELECT), MFS_SELECT_SIZE, MFS_SELECT_SHA) &&
                 hash_ok(X4P(MFS_INSERT), MFS_INSERT_SIZE, MFS_INSERT_SHA) &&
                 hash_ok(X4P(MFS_RECOMPUTE), MFS_RECOMPUTE_SIZE, MFS_RECOMPUTE_SHA) &&
                 hash_ok(X4P(MFS_CUTSCENE_UPDATE), MFS_CUTSCENE_UPDATE_SIZE, MFS_CUTSCENE_UPDATE_SHA) &&
                 hash_ok(X4P(MFS_SHOT_UPDATE), MFS_SHOT_UPDATE_SIZE, MFS_SHOT_UPDATE_SHA) &&
                 hash_ok(X4P(MFS_ANIMATED_UPDATE), MFS_ANIMATED_UPDATE_SIZE, MFS_ANIMATED_UPDATE_SHA) &&
                 hash_ok(X4P(MFS_KEY), MFS_KEY_SIZE, MFS_KEY_SHA) &&
                 hash_ok(X4P(MFS_STOP_FIRST), MFS_STOP_FIRST_SIZE, MFS_STOP_FIRST_SHA) &&
                 hash_ok(X4P(MFS_STOP_CINEMATIC), MFS_STOP_CINEMATIC_SIZE, MFS_STOP_CINEMATIC_SHA) &&
                 hash_ok(X4P(MFS_DEACTIVATE), MFS_DEACTIVATE_SIZE, MFS_DEACTIVATE_SHA);
        mfs_pins_checked = ok ? 1 : -1;
    }
    return mfs_pins_checked == 1;
}
static int (*mfs_pin)(void) = mfs_pins; /* tests replace it */
/* gate.md_fullscreen(1): before the first tick, after gate.md_media(1). The sites change in the probe's frame
 * once the slots' near page is there (mfs_frame); until then X4's own way. */
static int mfs_arm(void) {
    if (mfs_armed) {
        return stats.active != 0; /* an identical re-arm after a loading-UI reload */
    }
    if (!image || !stats.active) {
        mfs_why = "not_started";
        return 0;
    }
    if (stats.issued || GetCurrentThreadId() != ui_thread) {
        mfs_why = "late_or_thread";
        return 0;
    }
    if (!mdv_armed) {
        mfs_why = "md_media";
        return 0;
    }
    if (!mfs_pin()) {
        mfs_why = "pins";
        return 0;
    }
    mfs_base = image;
    mfs_fn.enter = (mfs_enter_fn)(X4P(MFS_ENTER));
    mfs_fn.insert = (mfs_insert_fn)(X4P(MFS_INSERT));
    mfs_fn.recompute = (mfs_recompute_fn)(X4P(MFS_RECOMPUTE));
    mfs_fn.select = (mfs_select_fn)(X4P(MFS_SELECT));
    mfs_fn.key = (mfs_key_fn)(X4P(MFS_KEY));
    mfs_fn.client_key = (mfs_key_fn)(X4P(MFS_CLIENT_KEY));
    mfs_fn.raise = (mfs_raise_fn)(X4P(MFS_RAISE));
    mfs_key_recorded = mfs_key_applied = mfs_key_foreign = mfs_key_unpresented = mfs_key_unfocused =
            mfs_key_dropped = mfs_key_masked = mfs_key_raises = 0;
    mfs_key_foreign_now = 0;
    memset(mfs, 0, sizeof(mfs));
    memset(&mfs_mark, 0, sizeof(mfs_mark));
    mfs_install_tried = 0;
    mfs_end_held = 0;
    mfs_end_rng = NULL;
    mfs_seen = mfs_owned = mfs_hidden = mfs_shown = mfs_cameras = mfs_passes = mfs_skipped = mfs_held =
            mfs_listener_local = mfs_rng_moved = 0;
    mfs_gone = mfs_full = mfs_camera_full = mfs_camera_again = 0;
    mfs_armed = 1;
    mfs_why = "-";
    return 1;
}
#include "presentation/ui/menus/md_fullscreen/c_kept.h" /* the stubs, the sites' install and restore */
/* Once per step in the probe's frame, on every client, from gate.md_media_frame: the install, and the entries
 * whose cutscene is in neither list leave the table (the manager dropped it without its end). Answers the
 * live count. */
static int mfs_frame(void) {
    unsigned live = 0;
    if (!mfs_live()) {
        return 0;
    }
    mfs_install();
    unsigned char *const manager = mfs_manager();
    for (unsigned i = 0; i < MFS_MAX; i++) {
        if (!mfs[i].used) {
            continue;
        }
        if (!mfs_listed(manager, MFS_LIST, mfs[i].cutscene, mfs[i].id) &&
            !mfs_listed(manager, MFS_FINISHED, mfs[i].cutscene, mfs[i].id)) {
            memset(&mfs[i], 0, sizeof(mfs[i]));
            InterlockedIncrement64(&mfs_gone);
            continue;
        }
        ++live;
    }
    return (int)live;
}
/* The session's end: X4's own way again. */
static void mfs_restore(void) {
    if (!mfs_armed) {
        return;
    }
    if (!mfs_uninstall()) {
        mfs_why = "restore";
    }
    mfs_leave_done();
    memset(mfs, 0, sizeof(mfs));
    memset(&mfs_mark, 0, sizeof(mfs_mark));
    mfs_armed = 0;
}

/* ---- Status ---- */

/* mfs_status's fields hidden= to why= */
static void mfs_status_hidden(status_row *row) {
    status_i64(row, "hidden", mfs_hidden);
    status_i64(row, "shown", mfs_shown);
    status_i64(row, "cameras", mfs_cameras);
    status_i64(row, "again", mfs_camera_again);
    status_i64(row, "passes", mfs_passes);
    status_key(row, "ends");
    status_append_i64(row, mfs_skipped);
    status_append_text(row, "/");
    status_append_i64(row, mfs_held);
    status_i64(row, "listener", mfs_listener_local);
    status_i64(row, "rng_moved", mfs_rng_moved);
    status_i64(row, "gone", mfs_gone);
    status_key(row, "full");
    status_append_i64(row, mfs_full);
    status_append_text(row, "/");
    status_append_i64(row, mfs_camera_full);
    status_key(row, "keys");
    status_append_i64(row, mfs_key_recorded);
    status_append_text(row, "/");
    status_append_i64(row, mfs_key_applied);
    status_append_text(row, "/");
    status_append_i64(row, mfs_key_foreign);
    status_append_text(row, "/");
    status_append_i64(row, mfs_key_unpresented);
    status_append_text(row, "/");
    status_append_i64(row, mfs_key_unfocused);
    status_append_text(row, "/");
    status_append_i64(row, mfs_key_dropped);
    status_append_text(row, "/");
    status_append_i64(row, mfs_key_masked);
    status_append_text(row, "/");
    status_append_i64(row, mfs_key_raises);
    status_text(row, "why", mfs_why);
}
/* The MD_FULLSCREEN row. */
static int mfs_status(char *out, size_t capacity) {
    unsigned live = 0, owned = 0, other = 0;
    for (unsigned i = 0; i < MFS_MAX; i++) {
        if (mfs[i].used) {
            ++live;
            owned += mfs[i].owner != 0;
            other += mfs_other(&mfs[i]);
        }
    }
    status_row row = status_begin(out, capacity);
    status_int(&row, "armed", mfs_armed);
    status_key(&row, "installed");
    status_append_int(&row, mfs_enter_installed);
    status_append_text(&row, "/");
    status_append_int(&row, mfs_leave_installed);
    status_append_text(&row, "/");
    status_append_int(&row, mfs_done_installed);
    status_append_text(&row, "/");
    status_append_int(&row, mfs_listener_installed);
    status_append_text(&row, "/");
    status_append_int(&row, mfs_raise_installed);
    status_key(&row, "live");
    status_append_uint(&row, live);
    status_append_text(&row, "/");
    status_append_uint(&row, owned);
    status_append_text(&row, "/");
    status_append_uint(&row, other);
    status_i64(&row, "seen", mfs_seen);
    status_i64(&row, "owned", mfs_owned);
    mfs_status_hidden(&row);
    return status_end(&row);
}
