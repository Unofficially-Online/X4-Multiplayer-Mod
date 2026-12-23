/* Nav octrees, part: the input snapshot. */

/* ---- The input snapshot ---- */

static unsigned noct_snap_slot(uint64_t key) {
    uint64_t h = key * 0xc2b2ae3d27d4eb4full;
    return (unsigned)(h >> 48) & (NOCT_SNAPS - 1);
}
static noct_snap *noct_snap_find(uint64_t key) {
    for (unsigned i = noct_snap_slot(key), n = 0; n < NOCT_SNAPS; i = (i + 1) & (NOCT_SNAPS - 1), n++) {
        if (noct_snaps[i].state == NOCT_S_FREE) {
            return NULL;
        }
        if (noct_snaps[i].key == key) {
            return &noct_snaps[i];
        }
    }
    return NULL;
}
static void noct_snap_erase(noct_snap *e) {
    unsigned i = (unsigned)(e - noct_snaps), j = i;
    free(e->parts);
    memset(&noct_snaps[i], 0, sizeof(noct_snaps[i]));
    --noct_snap_count;
    for (;;) {
        j = (j + 1) & (NOCT_SNAPS - 1);
        if (noct_snaps[j].state == NOCT_S_FREE) {
            return;
        }
        unsigned home = noct_snap_slot(noct_snaps[j].key);
        if ((j > i && (home <= i || home > j)) || (j < i && home <= i && home > j)) {
            noct_snaps[i] = noct_snaps[j];
            memset(&noct_snaps[j], 0, sizeof(noct_snaps[j]));
            i = j;
        }
    }
}
/* Under the lock: a request marks (object, flag) for the next join's snapshot. */
static void noct_snap_note(uint64_t id, uint32_t flag) {
    uint64_t key = id * 2 + (flag & 1u);
    if (!noct_snapshot || !id || noct_snap_find(key)) {
        return;
    }
    if (noct_snap_count >= NOCT_SNAPS * 3 / 4 || noct_snap_fresh_count >= NOCT_FRESH) {
        noct_fail("snapshots_full");
        return;
    }
    unsigned i = noct_snap_slot(key);
    while (noct_snaps[i].state != NOCT_S_FREE) {
        i = (i + 1) & (NOCT_SNAPS - 1);
    }
    memset(&noct_snaps[i], 0, sizeof(noct_snaps[i]));
    noct_snaps[i].key = key;
    noct_snaps[i].state = NOCT_S_PENDING;
    noct_bloom_mark(id);
    ++noct_snap_count;
    noct_snap_fresh[noct_snap_fresh_count++] = key;
}
/* Under the lock: an invalidation drops the object's snapshots. */
static void noct_snap_drop(uint64_t id) {
    for (unsigned flag = 0; flag < 2; flag++) {
        noct_snap *e = noct_snap_find(id * 2 + flag);
        if (e) {
            noct_snap_erase(e);
            ++noct_snap_dropped;
        }
    }
}
/* At arm: every snapshot dropped. */
static void noct_snap_clear(void) {
    for (unsigned i = 0; i < NOCT_SNAPS; i++) {
        free(noct_snaps[i].parts);
    }
    memset(noct_snaps, 0, sizeof(noct_snaps));
    noct_snap_count = 0;
    noct_snap_fresh_count = 0;
}
/* The engine's per-thread block (TLS slot 0, as gs:[0x58] in X4); its +0x314 is the thread's bank view.
 * Unit tests point noct_view_override at a buffer of their own. */
#include "determinism/navigation/nav_octree/c_shared.h"
static unsigned char *noct_tls_block(void) {
    if (noct_view_override) {
        return noct_view_override;
    }
    void **slots = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    return slots ? (unsigned char *)slots[0] : NULL;
}
/* The engine's release of a reference taken by 0x86fc70 (count +0x40, state +0x44, holder +0x38). */
static void noct_object_release(unsigned char *object) {
    if (InterlockedDecrement((volatile LONG *)(object + X4_OFF_COMPONENT_REFERENCE_COUNT))) {
        return;
    }
    if (InterlockedCompareExchange((volatile LONG *)(object + X4_OFF_COMPONENT_REFERENCE_STATE), 3, 2) == 2) {
        void **holder = (void **)(object + 0x38);
        ((void (*)(void *))(*(void ***)holder)[0])(holder);
    }
}
/* Join, main thread (MoveWorker parked): slot 1 on a scratch builder for every pending (object, flag). */
static void noct_snap_capture(uint64_t tick) {
    if (!noct_snapshot || !noct_lock_ready) {
        return;
    }
    static uint64_t keys[NOCT_FRESH];
    unsigned n;
    EnterCriticalSection(&noct_lock);
    n = noct_snap_fresh_count;
    memcpy(keys, noct_snap_fresh, n * sizeof(*keys));
    noct_snap_fresh_count = 0;
    LeaveCriticalSection(&noct_lock);
    if (!n) {
        return;
    }
    if (noct_snap_event) {
        ResetEvent(noct_snap_event);
    }
    unsigned char *tls = noct_tls_block();
    for (unsigned k = 0; k < n; k++) {
        EnterCriticalSection(&noct_lock);
        noct_snap *e = noct_snap_find(keys[k]);
        int pending = e && e->state == NOCT_S_PENDING;
        LeaveCriticalSection(&noct_lock);
        if (!pending) {
            continue;
        }
        void *object = NULL;
        noct_lookup_original(&object, keys[k] >> 1);
        if (!object) {
            EnterCriticalSection(&noct_lock);
            if ((e = noct_snap_find(keys[k]))) {
                e->state = NOCT_S_GONE;
            }
            LeaveCriticalSection(&noct_lock);
            ++noct_snap_gone;
            continue;
        }
        unsigned char *b = noct_scratch_builder, *begin = noct_snap_scratch,
                      *cap = noct_snap_scratch + (size_t)NOCT_SNAP_PARTS * NOCT_SNAP_ENTRY;
        memset(b, 0, NOCT_BUILDER_SIZE);
        memcpy(b + 0x10, &object, 8);
        b[0x180] = (unsigned char)(keys[k] & 1u);
        memcpy(b + 0x188, &begin, 8);
        memcpy(b + 0x190, &begin, 8);
        memcpy(b + 0x198, &cap, 8);
        LONG view = InterlockedCompareExchange(&noct_builder_view, 0, 0), saved = 0;
        if (tls) {
            memcpy(&saved, tls + X4_OFF_THREAD_STATE_VIEW_SELECTOR, 4);
            noct_main_view = saved;
            LONG want = view >= 0 ? view : 0;
            memcpy(tls + X4_OFF_THREAD_STATE_VIEW_SELECTOR, &want, 4);
        }
        LARGE_INTEGER t0, t1, frequency;
        QueryPerformanceCounter(&t0);
        noct_slot1_original(b);
        QueryPerformanceCounter(&t1);
        QueryPerformanceFrequency(&frequency);
        uint64_t us = noct_us(t0, t1, frequency);
        if (tls) {
            memcpy(tls + X4_OFF_THREAD_STATE_VIEW_SELECTOR, &saved, 4);
        }
        unsigned char *got = NULL, *end = NULL;
        memcpy(&got, b + 0x188, 8);
        memcpy(&end, b + 0x190, 8);
        noct_object_release(object);
        if (got != begin || end < begin || (size_t)(end - begin) % NOCT_SNAP_ENTRY) {
            noct_fail("snapshot_parts");
            return;
        } /* never reached: the scratch never fills */
        uint32_t count = (uint32_t)((size_t)(end - begin) / NOCT_SNAP_ENTRY);
        unsigned char *parts = count ? malloc((size_t)count * NOCT_SNAP_ENTRY) : NULL;
        if (count && !parts) {
            noct_fail("snapshot_memory");
            return;
        }
        if (count) {
            memcpy(parts, begin, (size_t)count * NOCT_SNAP_ENTRY);
        }
        EnterCriticalSection(&noct_lock);
        if ((e = noct_snap_find(keys[k])) && e->state == NOCT_S_PENDING) {
            e->parts = parts;
            e->count = count;
            memcpy(e->box, b + 0x20, sizeof(e->box));
            e->tick = tick;
            e->state = NOCT_S_CAPTURED;
            parts = NULL;
            ++noct_snap_captured;
            noct_snap_us += us;
            if (us > noct_snap_max_us) {
                noct_snap_max_us = us;
            }
            if (count > noct_snap_max_parts) {
                noct_snap_max_parts = count;
            }
        }
        LeaveCriticalSection(&noct_lock);
        free(parts);
    }
    if (noct_snap_event) {
        SetEvent(noct_snap_event);
    }
}
/* Builder slot 1 (vtable entry): from the snapshot when the object has one. */
static void noct_slot1_with(noct_slot1_fn original, noct_append_fn append, unsigned char *builder) {
    noct_tls_snapshot = 0;
    if (!noct_snapshot || !noct_lock_ready || !noct_installed) {
        original(builder);
        return;
    }
    int main = GetCurrentThreadId() == main_thread;
    unsigned char *tls = noct_tls_block();
    if (!main && tls) {
        LONG view;
        memcpy(&view, tls + X4_OFF_THREAD_STATE_VIEW_SELECTOR, 4);
        InterlockedExchange(&noct_builder_view, view);
    }
    unsigned char *object = NULL;
    uint64_t id = 0;
    if (!created_read(builder + X4_OFF_OBJECT_NAV_OCTREE_BUILDER_OBJECT, &object, 8) || !object ||
        !created_read(object + 8, &id, 8) || !id) {
        ++noct_snap_live;
        original(builder);
        return;
    }
    uint64_t key = id * 2 + (builder[0x180] & 1u);
    for (;;) {
        EnterCriticalSection(&noct_lock);
        noct_snap *e = noct_snap_find(key);
        int state = e ? e->state : NOCT_S_FREE;
        if (state == NOCT_S_CAPTURED) {
            memcpy(builder + X4_OFF_OBJECT_NAV_OCTREE_BUILDER_BOUNDS, e->box, sizeof(e->box));
            for (uint32_t i = 0; i < e->count; i++) {
                unsigned char *entry = e->parts + (size_t)i * NOCT_SNAP_ENTRY, *end = NULL, *cap = NULL;
                memcpy(&end, builder + X4_OFF_OBJECT_NAV_OCTREE_BUILDER_PARTS_END, 8);
                memcpy(&cap, builder + X4_OFF_OBJECT_NAV_OCTREE_BUILDER_PARTS_CAPACITY, 8);
                if (end != cap) {
                    memcpy(end, entry, NOCT_SNAP_ENTRY);
                    end += NOCT_SNAP_ENTRY;
                    memcpy(builder + X4_OFF_OBJECT_NAV_OCTREE_BUILDER_PARTS_END, &end, 8);
                } else {
                    append(builder + X4_OFF_OBJECT_NAV_OCTREE_BUILDER_PARTS, end, entry, entry + 0x10);
                }
            }
            ++noct_snap_used;
            noct_tls_snapshot = 1;
            LeaveCriticalSection(&noct_lock);
            return;
        }
        int wait = state == NOCT_S_PENDING && !main && noct_installed &&
                   !InterlockedCompareExchange64(&noct_failures, 0, 0);
        if (wait) {
            ++noct_snap_waits;
        }
        LeaveCriticalSection(&noct_lock);
        if (!wait) {
            break;
        }
        WaitForSingleObject(noct_snap_event, 50);
    }
    ++noct_snap_live;
    original(builder);
}
static void noct_slot1(void *builder) {
    noct_slot1_with(noct_slot1_original, noct_append_original, builder);
}
