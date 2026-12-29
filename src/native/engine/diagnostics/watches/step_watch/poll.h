/* Step watch, part: the poll and the busy notice, the watch's thread and its stop (tests), the status. */

/* One poll of the watch thread. */
static void swatch_poll(void) {
    InterlockedIncrement64(&swatch_polls);
    swatch_teardown_poll();
    const int active = InterlockedCompareExchange((volatile LONG *)&stats.active, 0, 0) && stats.issued &&
                       !(boot_mode && boot_phase < 3);
    /* a gate start: the loaded game's modules, its loaders */
    if (active && !swatch_was_active) {
        swatch_modules_take();
        swatch_loaders_find();
    }
    swatch_was_active = active;
    const int64_t since = InterlockedCompareExchange64(&swatch_since, 0, 0);
    LARGE_INTEGER now;
    QueryPerformanceCounter(&now);
    const uint64_t age = since ? swatch_ms(since, now.QuadPart) : 0;
    swatch_relay(active, since, age);
    if (swatch_open) {
        if (!active) {
            swatch_close("stopped");
        } else if (since != swatch_open_since) {
            swatch_close(since ? swatch_name(InterlockedCompareExchange(&swatch_where, 0, 0)) : "wait");
        } else {
            swatch_open_ms = age;
        }
    }
    if (!active) {
        swatch_have_base = 0;
        return;
    }
    /* alive though busy: the relay holds the slot while these come */
    if (since && age >= SWATCH_BUSY_AFTER_MS && age < SWATCH_BUSY_MAX_MS &&
        (!swatch_busy_at || swatch_ms(swatch_busy_at, now.QuadPart) >= SWATCH_BUSY_EVERY_MS)) {
        swatch_busy_at = now.QuadPart;
        if (leave_busy_tell(stats.issued, age)) {
            InterlockedIncrement64(&swatch_busy_sent);
        }
    }
    swatch_follow(&swatch_threads[0], main_thread);
    swatch_follow(&swatch_threads[1], ui_thread);
    swatch_stand(since, age);
    if (!swatch_open) {
        /* The base of the + figures: the last poll that saw the gate's own code or a young stretch. */
        if (!since || age < SWATCH_PERIOD_MS || !swatch_have_base) {
            swatch_take(&swatch_base);
            swatch_have_base = 1;
        }
        /* every thread at the stretch's first poll past the period */
        if (since && age >= SWATCH_PERIOD_MS && since != swatch_tbase_since) {
            swatch_tbase_since = since;
            swatch_tlast_set = swatch_threads_take(&swatch_tlast);
            sorder_hang_base();
        }
        if (!since || age < swatch_threshold_ms) {
            return;
        }
        swatch_open = 1;
        swatch_open_since = since;
        swatch_open_tick = stats.issued;
        swatch_open_ms = age;
        swatch_open_samples = 0;
        swatch_open_next = 1;
        InterlockedIncrement64(&swatch_hangs);
        if ((uint64_t)InterlockedCompareExchange64(&swatch_hangs, 0, 0) <= SWATCH_HANGS) {
            InterlockedIncrement64(&swatch_logged);
        } else {
            swatch_open_next = 0; /* counted only */
        }
    }
    if ((int64_t)age > InterlockedCompareExchange64(&swatch_longest_ms, 0, 0)) {
        InterlockedExchange64(&swatch_longest_ms, (LONG64)age);
    }
    if (!swatch_open_next || swatch_open_samples >= SWATCH_SAMPLES ||
        age < (uint64_t)swatch_threshold_ms * swatch_open_next) {
        return;
    }
    swatch_figures figures;
    swatch_take(&figures);
    const int n = swatch_text(swatch_open_tick, age, swatch_open_samples + 1, &figures, &swatch_base,
                              swatch_line, sizeof(swatch_line));
    swatch_write(swatch_line, n);
    if (n > 0) {
        swatch_threads_sample(swatch_open_tick, swatch_open_samples + 1);
    }
    ++swatch_open_samples;
    swatch_open_next *= 2;
}
/* The watch's thread: a poll every SWATCH_PERIOD_MS until the stop event. */
static DWORD WINAPI swatch_main(LPVOID unused) {
    (void)unused;
    swatch_modules_take();
    while (WaitForSingleObject(swatch_stop_event, SWATCH_PERIOD_MS) == WAIT_TIMEOUT) {
        swatch_poll();
    }
    return 0;
}
/* Tests only: the thread ends after its current poll. */
static __attribute__((unused)) void swatch_stop(void) {
    if (!swatch_handle) {
        return;
    }
    SetEvent(swatch_stop_event);
    if (WaitForSingleObject(swatch_handle, 5000) == WAIT_OBJECT_0) {
        CloseHandle(swatch_handle);
        CloseHandle(swatch_stop_event);
        swatch_handle = swatch_stop_event = NULL;
        swatch_armed = 0;
        swatch_stage = "stopped";
    } else {
        swatch_stage = "stop_timeout";
    }
    for (unsigned i = 0; i < 2; i++) {
        if (swatch_threads[i].handle) {
            CloseHandle(swatch_threads[i].handle);
        }
        memset(&swatch_threads[i], 0, sizeof(swatch_threads[i]));
    }
}
static int swatch_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_int(&row, "armed", swatch_armed);
    status_uint(&row, "threshold_ms", swatch_threshold_ms);
    status_i64(&row, "hangs", swatch_hangs);
    status_i64(&row, "logged", swatch_logged);
    status_i64(&row, "lines", swatch_lines);
    status_i64(&row, "longest_ms", swatch_longest_ms);
    status_int(&row, "open", swatch_open);
    status_i64(&row, "samples", swatch_samples);
    status_i64(&row, "failed", swatch_failed);
    status_i64(&row, "faults", swatch_faults);
    status_uint(&row, "modules", swatch_module_count);
    status_i64(&row, "polls", swatch_polls);
    status_text(&row, "stage", swatch_stage);
    status_i64(&row, "thread_lines", swatch_thread_lines);
    status_i64(&row, "thread_takes", swatch_thread_takes);
    status_uint(&row, "loaders", swatch_loader_count);
    status_i64(&row, "busy_sent", swatch_busy_sent);
    return status_end(&row);
}
