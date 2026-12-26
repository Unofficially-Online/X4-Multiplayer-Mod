/* Mass traffic, part: the shutdown's wait for the MoveWorker. X4's quit tears the world down, which waits
 * for every pass to park; a held pass has no park to come. So this wait gives held passes back between
 * 16 ms waits. A render-only frame's pathing kick released no pass either: once the MoveWorker's teardown
 * waits for that pass's join, an armed save is made (the world held still by that wait), then the pass's
 * done token is given (rf_quit_pay). A save that cannot be made is cancelled with a row; its jobs are waited
 * for, bounded (psave_quit). The endless wait writes a row every MT_QUIT_NOTE_MS and ends X4 itself after
 * MT_QUIT_GIVE_UP_MS. Optional: where the call is not the expected one, it stays X4's (quit_site=0). */

/* 0 the original call (the IAT entry), 1 ours (the page's slot after the shared sites'), -1 anything else. */
static int mt_quit_state(void) {
    unsigned char now[sizeof(mt_quit_shape) + 4];
    if (!read_local(X4P(MT_QUIT_SHAPE), now, sizeof(now)) ||
        memcmp(now, mt_quit_shape, sizeof(mt_quit_shape))) {
        return -1;
    }
    int32_t d;
    memcpy(&d, now + sizeof(mt_quit_shape), 4);
    if (d == mt_disp_to(MT_QUIT_SITE, X4P(MT_WAIT_IAT))) {
        return 0;
    }
    if (mt_page && d == mt_disp_to(MT_QUIT_SITE, mt_page + 8 * MT_SITES)) {
        return 1;
    }
    return -1;
}
static void leave_tell(unsigned reason);                /* session/leave.h */
static int rf_quit_owed(void);                          /* presentation/render/render_frames */
static int rf_quit_pay(void);                           /* presentation/render/render_frames */
static int psave_quit(int held, uint64_t completed);    /* session/periodic_save.h */
/* The quit wait's walk: the save looked at, the held teardown seen on one slice already, the owed pass
 * given its token (once), the last row's time. */
typedef struct {
    int saved, held_seen, paid;
    ULONGLONG noted;
} mt_quit_walk;
/* The quit wait's next act after a slice (pure; the tests drive it): `owed` a render-only kick waits for its
 * pass, `going` X4's world teardown has begun, `spent` ms since the wait began, `forever` X4 asked INFINITE.
 * The held save needs the teardown seen on two slices (the MoveWorker then sits in the pass's join). */
static int mt_quit_next(mt_quit_walk *w, int owed, int going, ULONGLONG spent, int forever) {
    if (forever && spent >= MT_QUIT_GIVE_UP_MS) {
        return MT_QUIT_GIVE_UP;
    }
    if (!w->saved && going && owed) {
        if (w->held_seen) {
            w->saved = w->paid = 1;
            return MT_QUIT_SAVE_HELD;
        }
        w->held_seen = 1;
        return MT_QUIT_WAIT;
    }
    if (!w->saved && going) {
        w->saved = 1;
        return MT_QUIT_SAVE_GOING;
    }
    if (w->saved && owed && !w->paid) {
        w->paid = 1;
        return MT_QUIT_PAY;
    }
    if (forever && spent - w->noted >= MT_QUIT_NOTE_MS) {
        w->noted = spent;
        return MT_QUIT_NOTE;
    }
    return MT_QUIT_WAIT;
}
/* One row of the quit wait into the crash note. */
static void mt_quit_note(const char *what, int value, ULONGLONG spent) {
    char line[192];
    const int n = snprintf(line, sizeof(line),
                           "[X4LAN] NATIVE_GATE EXIT_NOTE what=%s tick=%llu value=%d waited_ms=%llu\r\n",
                           what, (unsigned long long)stats.issued, value, (unsigned long long)spent);
    if (n > 0 && (size_t)n < sizeof(line)) {
        crash_note_write(line, n);
    }
}
/* The owed pass's token, with its row (rf_quit_pay: 0 none owed, 1 paid, 2 its release failed; RF_QUIT_* in
 * render_frames/types.h, included after this module). */
static void mt_quit_pay(ULONGLONG spent) {
    const int paid = rf_quit_pay();
    if (paid) {
        mt_quit_note(paid == 1 ? "pass_owed_paid" : "pass_owed_failed", paid, spent);
    }
}
/* One act of the quit wait (mt_quit_next's), `saved` the walk's own after it. */
static void mt_quit_act(int act, int saved, ULONGLONG start, ULONGLONG spent) {
    switch (act) {
    case MT_QUIT_SAVE_HELD:
        psave_quit(1, stats.completed);
        mt_quit_pay(GetTickCount64() - start);
        break;
    case MT_QUIT_SAVE_GOING:
        psave_quit(0, stats.completed);
        break;
    case MT_QUIT_PAY:
        mt_quit_pay(spent);
        break;
    case MT_QUIT_NOTE:
        mt_quit_note("quit_wait", rf_quit_owed() * 2 + mt_world_going(), spent);
        break;
    case MT_QUIT_GIVE_UP:
        if (!saved) {
            psave_quit(0, stats.completed);
        }
        mt_quit_note("quit_given_up", rf_quit_owed() * 2 + mt_world_going(), GetTickCount64() - start);
        crash_note_write_out(); /* no EXIT_NOTE of the process's end comes behind this */
        TerminateProcess(GetCurrentProcess(), 0);
        break;
    default:
        break;
    }
}
/* The shutdown's endless wait for the MoveWorker's thread. Another thread's call passes through. */
static DWORD WINAPI mt_quit_wait(HANDLE handle, DWORD milliseconds) {
    if (GetCurrentThreadId() != main_thread) {
        return WaitForSingleObject(handle, milliseconds);
    }
    /* the window went: no frame of the gate's follows, the others need not wait for this player */
    leave_tell(6u);
    ++mt_quit_waits;
    const uint64_t gave = mt_teardown_gives;
    const ULONGLONG start = GetTickCount64();
    mt_quit_walk walk = {0, 0, 0, 0};
    DWORD result;
    for (;;) {
        mt_teardown_watch();
        const ULONGLONG spent = GetTickCount64() - start;
        mt_quit_act(mt_quit_next(&walk, rf_quit_owed(), mt_world_going(), spent, milliseconds == INFINITE),
                    walk.saved, start, spent);
        const ULONGLONG now = GetTickCount64() - start;
        DWORD slice = MT_QUIT_SLICE_MS;
        if (milliseconds != INFINITE) {
            slice = now >= milliseconds          ? 0u
                    : milliseconds - now < slice ? (DWORD)(milliseconds - now)
                                                 : slice;
        }
        result = WaitForSingleObject(handle, slice);
        if (result != WAIT_TIMEOUT || !slice) {
            break;
        }
    }
    if (!walk.saved) {
        /* the MoveWorker ended first: the armed save is cancelled, its jobs waited for */
        psave_quit(0, stats.completed);
    }
    if (mt_teardown_gives != gave) {
        mt_quit_gives += mt_teardown_gives - gave;
        char line[256];
        const int n = snprintf(
                line, sizeof(line),
                "[X4LAN] NATIVE_GATE EXIT_NOTE what=pass_given tick=%llu gives=%llu waited_ms=%llu stride=%u "
                "result=%lu\r\n",
                (unsigned long long)stats.issued, (unsigned long long)(mt_teardown_gives - gave),
                (unsigned long long)(GetTickCount64() - start), mt_stride, (unsigned long)result);
        if (n > 0 && (size_t)n < sizeof(line)) {
            crash_note_write(line, n);
        }
    }
    return result;
}
