/* MD full screen, part: the module's state.
 * Its X4 code, offsets, stub bytes and function table are in md_fullscreen/types.h (tests set their own
 * functions). */

/* ---- State ---- */

/* X4's functions and the image: set at arming on the frame thread; tests set their own. */
static mfs_fns mfs_fn;
static unsigned char *mfs_base;
/* The scenes, one entry per full-screen cutscene with its owner: the frame thread, in MD frames and the
 * manager's update. mfs_listener reads it from any thread without a lock: read only. */
static mfs_t mfs[MFS_MAX];
/* The action's mark: the cutscenes in the list before it ran (pointer and ID), on the frame thread. */
static struct {
    unsigned char *cutscene[MFS_MAX];
    int id[MFS_MAX];
    unsigned count, depth, valid;
} mfs_mark;
/* Arming and what is installed: the frame thread, at arming, the first frame and the stop. */
static int mfs_armed, mfs_pins_checked, mfs_install_tried, mfs_enter_installed, mfs_leave_installed,
        mfs_done_installed, mfs_listener_installed, mfs_raise_installed;
static unsigned char mfs_enter_patched[5], mfs_leave_patched[5], mfs_done_patched[7], mfs_listener_patched[5],
        mfs_raise_patched[5];
static const char *mfs_why = "-";
/* The key object every hide entry names: its +8 an ID the activity tree orders by. */
static uint64_t mfs_key[2] = {0, (uint64_t)MFS_KEY_ID};
/* The RNG word held between the end's two stubs: the frame thread. */
static int mfs_end_held;
static uint64_t mfs_end_word, *mfs_end_rng;
/* Inside the apply of another slot's key: its UI event is not this client's. The frame thread. */
static int mfs_key_foreign_now;
/* Counters of the status row: interlocked. */
static volatile LONG64 mfs_seen, mfs_owned, mfs_hidden, mfs_shown, mfs_cameras, mfs_passes, mfs_skipped,
        mfs_held, mfs_listener_local, mfs_rng_moved, mfs_gone, mfs_full, mfs_camera_full,
        mfs_camera_again;
static volatile LONG64 mfs_key_recorded, mfs_key_applied, mfs_key_foreign, mfs_key_unpresented,
        mfs_key_unfocused, mfs_key_dropped, mfs_key_masked, mfs_key_raises;
