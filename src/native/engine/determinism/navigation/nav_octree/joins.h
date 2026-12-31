/* Nav octrees, part: the joins. */

/* ---- The joins ---- */

/* Wait until nothing buildable is held or requested; with gate, the builds
 * are opened for the wait and closed after it ('sync'). Main thread. */
static int noct_drain(unsigned char *cache, uint64_t tick, unsigned timeout_ms, int gate, uint64_t *took) {
    LARGE_INTEGER t0, now, frequency;
    QueryPerformanceCounter(&t0);
    QueryPerformanceFrequency(&frequency);
    /* A held ID deferred in an earlier join is retried: its invalidated set may have been swapped since. */
    EnterCriticalSection(&noct_lock);
    noct_joining = 1;
    noct_deferred = 0;
    if (gate) {
        noct_closed = 0;
        SetEvent(noct_open);
    }
    LeaveCriticalSection(&noct_lock);
    uint64_t passes = 0, us = 0;
    int idle = 0;
    for (;;) {
        EnterCriticalSection(&noct_lock);
        int64_t pending = noct_pending(cache);
        if (pending < 0) {
            noct_joining = 0;
            LeaveCriticalSection(&noct_lock);
            return noct_fail("request_sets");
        }
        if (passes == 0) {
            noct_last_pending = (uint64_t)pending;
            if ((uint64_t)pending > noct_max_pending) {
                noct_max_pending = (uint64_t)pending;
            }
        }
        idle = !noct_busy && (noct_held ? noct_deferred : pending == 0);
        if (idle) {
            if (noct_held) {
                ++noct_held_deferred;
            }
            noct_joining = 0;
            if (gate) {
                noct_closed = 1;
                ResetEvent(noct_open);
            }
        }
        int need_snap = !idle && noct_snapshot && noct_snap_fresh_count > 0;
        LeaveCriticalSection(&noct_lock);
        if (need_snap) {
            noct_snap_capture(tick);
        }
        QueryPerformanceCounter(&now);
        us = noct_us(t0, now, frequency);
        if (idle) {
            break;
        }
        if (us > (uint64_t)timeout_ms * 1000) {
            EnterCriticalSection(&noct_lock);
            noct_joining = 0;
            LeaveCriticalSection(&noct_lock); /* left open */
            return noct_fail("join_timeout");
        }
        Sleep(passes++ < 64 ? 0 : 1);
    }
    noct_join_passes += passes;
    if (took) {
        *took = us;
    }
    return 1;
}
/* 'deadline' join of tick D: build the due records the thread has not built
 * (main thread, under the cache's build lock +0x30), then show every octree
 * due by D. Nothing to do (no live record due by D) costs one comparison. */
static int noct_deadline_join(unsigned char *cache, noct_build_fn build, uint64_t tick, unsigned timeout_ms) {
    if (!noct_drained) { /* once: everything asked for before the first admitted frame */
        uint64_t us = 0;
        if (!noct_drain(cache, tick, timeout_ms, 0, &us)) {
            return 0;
        }
        noct_drain_us = us;
        noct_drained = 1;
        noct_drain_join = 1;
    }
    EnterCriticalSection(&noct_lock);
    int idle = !noct_live || tick < noct_next_due;
    if (idle) {
        noct_visible_tick = tick;
    }
    LeaveCriticalSection(&noct_lock);
    if (idle) {
        return 1;
    }
    static uint64_t keys[NOCT_DUE_MAX], gens[NOCT_DUE_MAX];
    for (;;) {
        unsigned n = 0;
        EnterCriticalSection(&noct_lock);
        for (unsigned i = 0; i < NOCT_RECORDS && n < NOCT_DUE_MAX; i++) {
            if (noct_records[i].state == NOCT_R_REQUESTED && noct_records[i].due <= tick) {
                keys[n] = noct_records[i].key;
                gens[n] = noct_records[i].gen;
                n++;
            }
        }
        LeaveCriticalSection(&noct_lock);
        for (unsigned k = 0; k < n; k++) {
            CRITICAL_SECTION *serial = (CRITICAL_SECTION *)(cache + X4_OFF_NAV_OCTREE_CACHE_BUILD_LOCK);
            EnterCriticalSection(serial);
            EnterCriticalSection(&noct_lock);
            noct_record *r = noct_find(keys[k]);
            int due = r && r->gen == gens[k] && r->state == NOCT_R_REQUESTED;
            if (due) {
                noct_ctx = (noct_context){.key = keys[k],
                                          .gen = gens[k],
                                          .serial = noct_serial,
                                          .pop_serial = noct_serial,
                                          .has = 1,
                                          .valid = 1,
                                          .built = 0,
                                          .existing = NULL};
            }
            LeaveCriticalSection(&noct_lock);
            if (due) {
                LARGE_INTEGER t0, t1, frequency;
                QueryPerformanceCounter(&t0);
                uint8_t built = build(cache, keys[k] >> 1, (uint32_t)(keys[k] & 1));
                QueryPerformanceCounter(&t1);
                QueryPerformanceFrequency(&frequency);
                uint64_t us = noct_us(t0, t1, frequency);
                EnterCriticalSection(&noct_lock);
                r = noct_find(keys[k]);
                if (r && r->gen == gens[k]) {
                    if (!built) {
                        r->due = tick + 1;
                        ++noct_postponed;
                    } /* still in the invalidated sets: the frames decide */
                    else {
                        if (r->state == NOCT_R_REQUESTED) {
                            r->state = NOCT_R_NOOP;
                            r->octree = noct_ctx.existing;
                        }
                        r->us = us;
                        r->inlined = 1;
                    }
                }
                ++noct_inline;
                noct_inline_us += us;
                if (us > noct_max_inline_us) {
                    noct_max_inline_us = us;
                }
                noct_ctx.valid = 0;
                LeaveCriticalSection(&noct_lock);
            }
            LeaveCriticalSection(serial);
        }
        if (n < NOCT_DUE_MAX) {
            break;
        }
    }
    /* Show every octree due by D; the next due tick of what stays. */
    EnterCriticalSection(&noct_lock);
    for (unsigned i = noct_hidden_count; i-- > 0;) {
        if (noct_hidden[i].due <= tick) {
            noct_hidden_drop(i);
        }
    }
    uint64_t next = NOCT_NEVER;
    for (unsigned i = 0; i < NOCT_RECORDS; i++) {
        noct_record *r = &noct_records[i];
        if (!noct_is_live(r)) {
            continue;
        }
        if (r->state != NOCT_R_REQUESTED && r->due <= tick) {
            if (r->octree) {
                for (unsigned h = noct_hidden_count; h-- > 0;) {
                    if (noct_hidden[h].octree == r->octree) {
                        noct_hidden_drop(h);
                    }
                }
            }
            r->state = NOCT_R_VISIBLE;
            r->octree = NULL;
            noct_shape_shown(r->key, r->content);
            ++noct_published;
            --noct_live;
            LONG64 at = InterlockedIncrement64(&noct_rows) - 1;
            noct_ring[(uint64_t)at % NOCT_RING] = (noct_row){.tick = tick,
                                                             .id = r->key >> 1,
                                                             .us = r->us,
                                                             .due = r->due,
                                                             .index = 0,
                                                             .content = r->content,
                                                             .cells = r->cells,
                                                             .flag = (uint8_t)(r->key & 1),
                                                             .joined = r->inlined,
                                                             .snapshot = r->snapshot};
        } else if (r->due < next) {
            next = r->due;
        }
    }
    noct_next_due = next;
    noct_visible_tick = tick;
    LeaveCriticalSection(&noct_lock);
    return !InterlockedCompareExchange64(&noct_failures, 0, 0);
}
/* While replaying (a journal, or a hot joiner's catch-up until the handover) an index can be agreed before
 * this client built it: an agreed index whose record is still requested is built here inline first, as the
 * 'deadline' join builds a due record. Main thread. */
static void noct_replay_build(unsigned char *cache, noct_build_fn build, uint64_t tick) {
    static uint64_t keys[NOCT_DUE_MAX], gens[NOCT_DUE_MAX];
    unsigned n = 0;
    EnterCriticalSection(&noct_lock);
    for (uint64_t i = noct_shown_index; i < noct_next_index && n < NOCT_DUE_MAX; i++) {
        const noct_order_entry *e = noct_entry(i);
        if (!e->agreed || e->shown) {
            continue;
        }
        const noct_record *r = noct_find(e->key);
        if (r && r->gen == e->gen && r->state == NOCT_R_REQUESTED) {
            keys[n] = e->key;
            gens[n] = e->gen;
            n++;
        }
    }
    LeaveCriticalSection(&noct_lock);
    for (unsigned k = 0; k < n; k++) {
        CRITICAL_SECTION *serial = (CRITICAL_SECTION *)(cache + X4_OFF_NAV_OCTREE_CACHE_BUILD_LOCK);
        EnterCriticalSection(serial);
        EnterCriticalSection(&noct_lock);
        noct_record *r = noct_find(keys[k]);
        const int due = r && r->gen == gens[k] && r->state == NOCT_R_REQUESTED;
        if (due) {
            noct_ctx = (noct_context){.key = keys[k],
                                      .gen = gens[k],
                                      .serial = noct_serial,
                                      .pop_serial = noct_serial,
                                      .has = 1,
                                      .valid = 1,
                                      .built = 0,
                                      .existing = NULL};
            noct_tls_own = 0; /* asked for by all, and the join that gave its number gave this PC's own up */
            noct_tls_given = noct_own_given;
        }
        LeaveCriticalSection(&noct_lock);
        if (due) {
            LARGE_INTEGER t0, t1, frequency;
            QueryPerformanceCounter(&t0);
            const uint8_t built = build(cache, keys[k] >> 1, (uint32_t)(keys[k] & 1));
            QueryPerformanceCounter(&t1);
            QueryPerformanceFrequency(&frequency);
            const uint64_t us = noct_us(t0, t1, frequency);
            EnterCriticalSection(&noct_lock);
            r = noct_find(keys[k]);
            if (r && r->gen == gens[k]) {
                if (r->state == NOCT_R_REQUESTED && built) {
                    r->state = NOCT_R_NOOP;
                    r->octree = noct_ctx.existing;
                }
                if (r->state == NOCT_R_REQUESTED) {
                    ++noct_replay_unbuilt;
                }
                r->us = us;
                r->inlined = 1;
            }
            ++noct_replay_inline;
            noct_replay_inline_us += us;
            noct_ctx.valid = 0;
            LeaveCriticalSection(&noct_lock);
        }
        LeaveCriticalSection(serial);
    }
    (void)tick;
}
/* One finished octree shows from tick on; asked: when it was asked for. Under the lock. */
static void noct_publish(noct_record *r, uint64_t tick, uint64_t asked, uint64_t index) {
    for (unsigned h = noct_hidden_count; h-- > 0;) {
        if (noct_hidden[h].key == r->key || (r->octree && noct_hidden[h].octree == r->octree)) {
            noct_hidden_drop(h);
        }
    }
    r->state = NOCT_R_VISIBLE;
    r->octree = NULL;
    ++noct_published;
    --noct_live;
    const uint64_t wait = tick >= asked ? tick - asked : 0;
    if (wait > noct_max_wait) {
        noct_max_wait = wait;
    }
    if (!noct_apart && index != NOCT_LATE && !noct_order_told[index & (NOCT_ORDER - 1)]) {
        noct_model_shown(r);
    }
    noct_shape_shown(r->key, r->content);
    const LONG64 at = InterlockedIncrement64(&noct_rows) - 1;
    noct_ring[(uint64_t)at % NOCT_RING] = (noct_row){.tick = tick,
                                                     .id = r->key >> 1,
                                                     .us = r->us,
                                                     .due = asked,
                                                     .index = index == NOCT_LATE ? 0 : index,
                                                     .content = r->content,
                                                     .cells = r->cells,
                                                     .flag = (uint8_t)(r->key & 1),
                                                     .joined = 0,
                                                     .snapshot = r->snapshot};
}
static int noct_finished(const noct_record *r) {
    return r->state == NOCT_R_BUILT || r->state == NOCT_R_NOOP;
}
/* The join of tick D with the players apart: what X4 finished since the last one shows. Nothing is built here,
 * nothing is waited for. */
static int noct_apart_join(uint64_t tick) {
    EnterCriticalSection(&noct_lock);
    const int all = noct_ready_count > NOCT_READY;
    const unsigned n = all ? NOCT_RECORDS : noct_ready_count;
    for (unsigned i = 0; i < n; i++) {
        noct_record *r = all ? &noct_records[i] : noct_find(noct_ready[i]);
        if (r && noct_finished(r)) {
            noct_publish(r, tick, r->opened, 0);
        }
    }
    noct_ready_count = 0;
    noct_visible_tick = tick;
    LeaveCriticalSection(&noct_lock);
    return !InterlockedCompareExchange64(&noct_failures, 0, 0);
}
/* 'agreed' join of tick D: indices for the frame's new records, then every agreed index shows. */
/* Is there in it what its owner said? Under the lock. */
static void noct_told_compare(const noct_record *r) {
    for (unsigned i = 0; noct_told_all && i < NOCT_NAMED; i++) {
        noct_told_content *own = &noct_told_was[i];
        if (own->key == r->key) {
            noct_told_unlike += own->content && r->content && own->content != r->content;
            own->key = 0;
        }
    }
}
/* It shows the octree of its model, which waits for the number of another object: it shows with that one. is_join: one that
 * has a number and is not worked out yet may turn out to be such an object. Under the lock. */
static int noct_waits_for_other(const noct_record *r, int is_join) {
    if (!r->octree || !noct_finished(r) || noct_hidden_find(r->octree) < 0) {
        return 0;
    }
    int is_models = 0; /* a station's is its own */
    for (unsigned i = 0; is_join && r->content && i < noct_model_count; i++) {
        is_models |= noct_origins[i].content == r->content;
    }
    for (uint64_t i = noct_shown_index; i < noct_next_index; i++) {
        const noct_order_entry *e = noct_entry(i);
        const noct_record *own = e->shown ? NULL : noct_find(e->key);
        if (own && own != r && own->gen == e->gen &&
            (own->octree == r->octree || (is_models && own->state == NOCT_R_REQUESTED))) {
            return 1;
        }
    }
    return 0;
}
/* What this PC lacked before a sector was everybody's shows as soon as it is there: the others have theirs. Under the lock. */
static void noct_late_join(uint64_t tick) {
    unsigned left = 0;
    for (unsigned i = 0; i < noct_late_count; i++) {
        noct_record *r = noct_find(noct_lates[i]);
        if (!r || r->index != NOCT_LATE || !noct_is_live(r)) {
            continue; /* its object has changed since, or is gone */
        }
        if (noct_finished(r) && !noct_waits_for_other(r, 1)) {
            ++noct_told_after;
            noct_publish(r, tick, r->opened, NOCT_LATE);
        } else {
            noct_lates[left++] = r->key;
        }
    }
    noct_late_count = left;
}
static int noct_agreed_join(unsigned char *cache, uint64_t tick) {
    EnterCriticalSection(&noct_lock);
    int ok = 1;
    if (!noct_enumerated) {
        ok = noct_enumerate(cache);
        noct_enumerated = 1;
    }
    if (ok) {
        ok = noct_assign(tick);
    }
    for (uint64_t i = noct_shown_index; ok && i < noct_next_index; i++) {
        noct_order_entry *e = noct_entry(i);
        if (!e->agreed || e->shown) {
            continue;
        }
        e->shown = 1;
        noct_record *r = noct_find(e->key);
        if (r && r->gen == e->gen && noct_finished(r)) {
            noct_told_compare(r);
            noct_publish(r, tick, e->assigned, i);
        }
    }
    while (noct_shown_index < noct_next_index && noct_entry(noct_shown_index)->shown) {
        ++noct_shown_index;
    }
    noct_late_join(tick);
    noct_visible_tick = tick;
    LeaveCriticalSection(&noct_lock);
    return ok && !InterlockedCompareExchange64(&noct_failures, 0, 0);
}
/* Gate tick, main thread (MoveWorker joined, before FrameTick). 0 fails closed. */
static int noct_join_with(unsigned char *cache, noct_build_fn build, uint64_t tick, unsigned timeout_ms) {
    if (!noct_installed || !noct_lock_ready || (noct_mode < NOCT_SYNC && !noct_snapshot)) {
        return 1;
    }
    if (InterlockedCompareExchange64(&noct_failures, 0, 0)) {
        return 0;
    }
    LARGE_INTEGER t0, t1, frequency;
    QueryPerformanceCounter(&t0);
    if (noct_mode == NOCT_AGREED) {
        noct_own_join(cache);
    }
    noct_snap_capture(tick); /* first: this frame's requests are collected before any build of them */
    noct_shapes_look(cache, tick); /* before the numbers are given: a station asked for anew gets one now */
    if (noct_join_hold) {
        noct_join_hold = 0;
        noct_join_wait(cache, tick);
    }
    if (noct_join_sweep) {
        noct_join_sweep = 0;
        noct_join_extras_out((noct_take_fn)(void *)(X4P(NOCT_TAKE_OUT)), cache, noct_join_swept);
    }
    if (noct_mode < NOCT_SYNC) {
        if (InterlockedCompareExchange64(&noct_failures, 0, 0)) {
            return 0;
        }
        QueryPerformanceCounter(&t1);
        QueryPerformanceFrequency(&frequency);
        uint64_t us = noct_us(t0, t1, frequency);
        ++noct_joins;
        noct_join_us += us;
        if (us > noct_max_join_us) {
            noct_max_join_us = us;
        }
        return 1;
    }
    if (noct_mode >= NOCT_DEADLINE) {
        EnterCriticalSection(&noct_lock);
        noct_look_flush(tick);
        LeaveCriticalSection(&noct_lock);
    }
    int ok = noct_mode == NOCT_SYNC ? noct_drain(cache, tick, timeout_ms, 1, NULL)
             : noct_mode == NOCT_DEADLINE
                     ? noct_deadline_join(cache, build, tick, timeout_ms)
             : noct_apart
                     ? noct_apart_join(tick)
                     : (adapt_replay || tick < noct_join_replay_until
                                ? (noct_replay_build(cache, build, tick), noct_agreed_join(cache, tick))
                                : noct_agreed_join(cache, tick));
    QueryPerformanceCounter(&t1);
    QueryPerformanceFrequency(&frequency);
    uint64_t us = noct_us(t0, t1, frequency);
    if (!ok) {
        return 0;
    }
    /* max_join_us is the hitch of the frames: the one-time first drain is drain_us. */
    ++noct_joins;
    noct_join_us += us;
    if (!noct_drain_join && us > noct_max_join_us) {
        noct_max_join_us = us;
    }
    noct_drain_join = 0;
    return 1;
}
static int noct_join(uint64_t tick, unsigned timeout_ms) {
    unsigned char *cache = NULL;
    if (!noct_installed || (noct_mode < NOCT_SYNC && !noct_snapshot)) {
        return 1;
    }
    if (!read_local(X4P(NOCT_CACHE), &cache, 8) || !cache) {
        return noct_fail("cache");
    }
    return noct_join_with(cache, (noct_build_fn)(void *)(X4P(NOCT_BUILD)), tick, timeout_ms);
}
/* Builds run freely and nothing stays hidden (stop, failure, restore). */
static void noct_open_builds(void) {
    if (!noct_lock_ready) {
        return;
    }
    EnterCriticalSection(&noct_lock);
    noct_closed = 0;
    noct_joining = 0;
    if (noct_open) {
        SetEvent(noct_open);
    }
    noct_hidden_count = 0;
    if (noct_snap_event) {
        SetEvent(noct_snap_event);
    }
    LeaveCriticalSection(&noct_lock);
}
