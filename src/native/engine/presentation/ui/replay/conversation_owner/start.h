/* A request that a script made has gone into the queue: it is the player's in slot k. */
static void cvo_start_mark(unsigned k) {
    cvo_md_pending = k >= 2 && k <= PILOT_SLOTS ? k : 0;
    cvo_md_pending_tick = stats.issued;
    if (cvo_md_pending) {
        InterlockedIncrement64(&cvo_md_queued);
    }
}

/* Shared sectors put a talk that was told to every PC into X4's line by themselves (perf/sector_owner/talks.rs): they
 * have the line noted before it (cvo_start_told) and say behind it whose the talk is, that of slot k. */
static cvo_line cvo_told_line;
static int cvo_told_read;
static __attribute__((unused)) void cvo_start_told(void) {
    const unsigned char *manager = cvo_armed && cvo_manager ? cvo_manager() : NULL;
    cvo_told_read = manager && cvo_waits.on && cvo_line_read(manager, &cvo_told_line);
}
static __attribute__((unused)) void cvo_start_queued(unsigned k) {
    if (!cvo_armed) {
        return;
    }
    if (cvo_told_read) {
        cvo_waits_queue(&cvo_told_line, cvo_manager(), k);
        cvo_told_read = 0;
    }
    cvo_start_mark(k);
}

/* MD's action only queues a request. Observe the change and remember the frame that made it. */
static uint64_t cvo_start_execute(void *action, void *state, void *frame) {
    unsigned char *manager = cvo_manager ? cvo_manager() : NULL;
    const uintptr_t end = cvo_queue_end(manager);
    cvo_line line;
    const int read = cvo_waits.on && cvo_line_read(manager, &line);
    const uint64_t result = cvo_start_original(action, state, frame);
    if (!cvo_armed || !manager || GetCurrentThreadId() != ui_thread) {
        return result;
    }
    const unsigned k = mpp_show_slot();
    if (read) {
        cvo_waits_queue(&line, manager, k);
    }
    if (cvo_queue_end(manager) != end) {
        cvo_start_mark(k);
    }
    return result;
}

static int cvo_start_install_at(unsigned char *at) {
    void **slot = cvo_start_slot(at);
    cvo_start_original = (cvo_execute_fn)*slot;
    if (!cvo_slot_swap(slot, (void *)cvo_start_original, (void *)cvo_start_execute)) {
        return 0;
    }
    cvo_start_installed = 1;
    return 1;
}

static void cvo_start_restore_at(unsigned char *at) {
    if (cvo_start_installed &&
        cvo_slot_swap(cvo_start_slot(at), (void *)cvo_start_execute, (void *)cvo_start_original)) {
        cvo_start_installed = 0;
    }
    cvo_md_pending = 0;
    cvo_waits_reset(0);
}

static int cvo_start_intact_at(const unsigned char *at) {
    return !cvo_start_installed || *cvo_start_slot(at) == (void *)cvo_start_execute;
}

static void cvo_md_status(status_row *row) {
    status_i64(row, "md", cvo_md_taken);
    status_append_text(row, "/");
    if (cvo_start_installed) {
        status_append_i64(row, cvo_md_queued);
    } else {
        status_append_text(row, "-");
    }
    cvo_waits_status(row);
}
