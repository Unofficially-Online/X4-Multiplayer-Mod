/* Nav octrees, part: a line for each octree X4 works out from the living object, because no copy of its
 * parts was there. Such an octree is what the object was at that moment on this PC; a ship's counts for every
 * ship of its model. When two PCs differ in snap_live, these lines say which object and which model one of
 * them has alone. They go to the crash note and X4's log, the first NOCT_LIVE_ROWS of a session. On X4's
 * builder thread: reads only. Not a part of nav_octree.h: the Rust module calls it, too. */
#ifndef LOCKSTEP_NAV_OCTREE_LIVE_NOTE_H
#define LOCKSTEP_NAV_OCTREE_LIVE_NOTE_H

enum {
    NOCT_LIVE_ROWS = 16
};
/* The line; its length, 0: no room. */
static int noct_live_text(const unsigned char *builder, char *out, size_t cap) {
    const unsigned char *object = NULL;
    uint64_t id = 0, macro = 0;
    char name[96] = "";
    if (created_read(builder + X4_OFF_OBJECT_NAV_OCTREE_BUILDER_OBJECT, &object, 8) && object) {
        (void)created_read(object + 8, &id, 8);
        if (x4_component_read_macro_at(object, &macro, 8) && macro) {
            ll_macro_name((const void *)(uintptr_t)macro, name, sizeof(name));
        }
    }
    const int n = snprintf(out, cap,
                           "[X4LAN] NATIVE_GATE NAV_OCTREE_LIVE tick=%llu n=%llu id=%llx flag=%u main=%u "
                           "macro=%s\r\n",
                           (unsigned long long)stats.issued, (unsigned long long)noct_snap_live,
                           (unsigned long long)id, (unsigned)(builder[0x180] & 1u),
                           (unsigned)(GetCurrentThreadId() == main_thread), name[0] ? name : "-");
    return n > 0 && (size_t)n < cap ? n : 0;
}
/* noct_snap_live has just counted the octree this builder is about to work out. */
static void noct_live_note(const unsigned char *builder) {
    char row[320];
    const int n = noct_snap_live <= NOCT_LIVE_ROWS ? noct_live_text(builder, row, sizeof(row)) : 0;
    if (n) {
        crash_note_write(row, n);
    }
}

#endif
