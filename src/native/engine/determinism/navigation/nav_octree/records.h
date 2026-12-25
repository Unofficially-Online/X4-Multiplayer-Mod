/* Nav octrees, part: records and hidden octrees. */

/* ---- Records and hidden octrees ---- */

/* A failure: stage= names it, and the next tick check stops with reason 137. Any thread. */
static int noct_fail(const char *why) {
    noct_stage = why;
    InterlockedIncrement64(&noct_failures);
    return 0;
}
static unsigned noct_slot(uint64_t key) {
    uint64_t h = key * 0x9e3779b97f4a7c15ull;
    return (unsigned)(h >> 48) & (NOCT_RECORDS - 1);
}
static unsigned noct_bloom_bit(uint64_t id) {
    return (unsigned)((id * 0x9e3779b97f4a7c15ull) >> 54) & 1023u;
}
static void noct_bloom_mark(uint64_t id) {
    const unsigned bit = noct_bloom_bit(id);
    noct_id_bloom[bit >> 6] |= 1ull << (bit & 63u);
}
static int noct_bloom_maybe(uint64_t id) {
    const unsigned bit = noct_bloom_bit(id);
    return (noct_id_bloom[bit >> 6] & (1ull << (bit & 63u))) != 0;
}
static noct_record *noct_find(uint64_t key) {
    for (unsigned i = noct_slot(key), n = 0; n < NOCT_RECORDS; i = (i + 1) & (NOCT_RECORDS - 1), n++) {
        if (noct_records[i].state == NOCT_R_FREE) {
            return NULL;
        }
        if (noct_records[i].key == key) {
            return &noct_records[i];
        }
    }
    return NULL;
}
static noct_record *noct_insert(uint64_t key) {
    if (noct_record_count >= NOCT_RECORDS * 3 / 4) {
        noct_fail("records_full");
        return NULL;
    }
    unsigned i = noct_slot(key);
    while (noct_records[i].state != NOCT_R_FREE) {
        i = (i + 1) & (NOCT_RECORDS - 1);
    }
    memset(&noct_records[i], 0, sizeof(noct_records[i]));
    noct_records[i].key = key;
    noct_bloom_mark(key >> 1);
    if (++noct_record_count > noct_max_records) {
        noct_max_records = noct_record_count;
    }
    return &noct_records[i];
}
static int noct_is_live(const noct_record *r) {
    return r->state == NOCT_R_REQUESTED || r->state == NOCT_R_BUILT || r->state == NOCT_R_NOOP;
}
/* Linear probing: backward shift keeps every chain whole. */
static void noct_erase(noct_record *r) {
    if (noct_is_live(r)) {
        --noct_live;
    }
    unsigned i = (unsigned)(r - noct_records), j = i;
    memset(&noct_records[i], 0, sizeof(noct_records[i]));
    --noct_record_count;
    for (;;) {
        j = (j + 1) & (NOCT_RECORDS - 1);
        if (noct_records[j].state == NOCT_R_FREE) {
            return;
        }
        unsigned home = noct_slot(noct_records[j].key);
        if ((j > i && (home <= i || home > j)) || (j < i && home <= i && home > j)) {
            noct_records[i] = noct_records[j];
            memset(&noct_records[j], 0, sizeof(noct_records[j]));
            i = j;
        }
    }
}
static int noct_hidden_find(const void *octree) {
    for (unsigned i = 0; i < noct_hidden_count; i++) {
        if (noct_hidden[i].octree == octree) {
            return (int)i;
        }
    }
    return -1;
}
static void noct_hidden_drop(unsigned i) {
    noct_hidden[i] = noct_hidden[--noct_hidden_count];
}
/* The octree shows: no entry for it or for its key (an older octree the map no longer holds). */
static void noct_show(const void *octree, uint64_t key) {
    for (unsigned i = noct_hidden_count; i-- > 0;) {
        if (noct_hidden[i].octree == octree || noct_hidden[i].key == key) {
            noct_hidden_drop(i);
        }
    }
}
static int noct_hide(void *octree, uint64_t due, uint64_t key) {
    noct_show(octree, key);
    if (noct_hidden_count >= NOCT_HIDDEN) {
        return noct_fail("hidden_full");
    }
    noct_hidden[noct_hidden_count++] = (noct_hidden_entry){octree, due, key};
    if (noct_hidden_count > noct_max_hidden) {
        noct_max_hidden = noct_hidden_count;
    }
    return 1;
}
static int noct_invalidated_since(uint64_t id, uint64_t serial) {
    uint64_t n = noct_inval_count < NOCT_INVALS ? noct_inval_count : NOCT_INVALS;
    for (uint64_t k = 0; k < n; k++) {
        const noct_inval *v = &noct_invals[(noct_inval_count - 1 - k) % NOCT_INVALS];
        if (v->serial <= serial) {
            return 0;
        }
        if (v->id == id) {
            return 1;
        }
    }
    return noct_inval_count > NOCT_INVALS; /* the ring wrapped past the build's start: assume yes */
}
static int noct_deadline(void) {
    return noct_mode >= NOCT_DEADLINE && noct_installed && noct_lock_ready;
} /* deadline or agreed: records and hiding */
/* The MoveWorker's frame: a request's due tick. */
static uint64_t noct_frame(void) {
    return *(volatile uint64_t *)&stats.issued;
}
/* A request: open a record unless the object already has one. Under the lock. */
static void noct_note_request(uint64_t id, uint32_t flag) {
    uint64_t key = id * 2 + (flag & 1);
    if (!id || noct_find(key)) {
        return;
    }
    noct_record *r = noct_insert(key);
    if (!r) {
        return;
    }
    r->state = NOCT_R_REQUESTED;
    r->gen = ++noct_gen;
    r->opened = noct_frame();
    ++noct_requested;
    ++noct_live;
    if (noct_mode == NOCT_AGREED) {
        r->due = NOCT_NEVER; /* shown when agreed, or when built (players apart) */
        if (noct_apart) {
            return;
        }
        if (noct_fresh_count >= NOCT_FRESH) {
            noct_fail("fresh_full");
            return;
        }
        noct_fresh[noct_fresh_count++] = key;
    } else {
        r->due = noct_frame() + noct_delay;
        if (r->due < noct_next_due) {
            noct_next_due = r->due;
        }
    }
}
/* X4 has put the build of key into its cache: with the players apart the next join shows it. Under the lock. */
static void noct_note_ready(uint64_t key) {
    if (!noct_apart || noct_ready_count > NOCT_READY) {
        return;
    }
    if (noct_ready_count < NOCT_READY) {
        noct_ready[noct_ready_count] = key;
    }
    ++noct_ready_count;
}
/* The players are in different sectors for the first time: nothing is agreed on from here on. Under the lock. */
static void noct_go_apart(void) {
    if (noct_apart) {
        return;
    }
    noct_apart = 1;
    noct_ready_count = NOCT_READY + 1; /* once: whatever is finished already */
    noct_fresh_count = 0;
    noct_shown_index = noct_local_w = noct_next_index;
    noct_enumerated = 1;
    noct_join_nmarked = 0;
}
/* Hot join: a key the session held hidden; noct_octree_with hides a later build of it. Under the lock. */
static void noct_join_mark(uint64_t key) {
    for (unsigned i = 0; i < noct_join_nmarked; i++) {
        if (noct_join_marks[i] == key) {
            return;
        }
    }
    if (noct_join_nmarked < NOCT_JOIN_MARKS) {
        noct_join_marks[noct_join_nmarked++] = key;
    }
}
static int noct_join_marked(uint64_t key) {
    for (unsigned i = 0; i < noct_join_nmarked; i++) {
        if (noct_join_marks[i] == key) {
            return 1;
        }
    }
    return 0;
}
static uint64_t noct_us(LARGE_INTEGER from, LARGE_INTEGER to, LARGE_INTEGER frequency) {
    return frequency.QuadPart && to.QuadPart >= from.QuadPart
                   ? (uint64_t)((to.QuadPart - from.QuadPart) * 1000000 / frequency.QuadPart)
                   : 0;
}
/* Requests waiting in the two sets (counts read as words; -1 unreadable). */
static int64_t noct_pending(const unsigned char *cache) {
    uint64_t a = 0, b = 0;
    if (!cache || !created_read(cache + 0x338, &a, 8) || !created_read(cache + 0x378, &b, 8)) {
        return -1;
    }
    return (int64_t)(a + b);
}
