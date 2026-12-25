/* World created, part: world capture rows. */

/* ---- World capture rows ---- */

/* Every live identity present now and never captured becomes a permanent row; rows sorted by ID. A zone X4 has
 * detached already gets none: no save holds it, so a hot joiner could not know of its row (24 Dec: seven rows on the
 * session only, the join apart at its first step). */
static int created_capture_rows(world_hash_find_fn find, void *map, world_hash_item *items, unsigned *count,
                                unsigned capacity) {
    unsigned before = *count;
    int ok = 1;
    AcquireSRWLockExclusive(&created_lock);
    for (unsigned i = 0; i < created_live_count; i++) {
        created_live_t *e = &created_live[i];
        unsigned char *object = NULL;
        if (e->captured || !created_present(find, map, e->runtime, &object) ||
            world_detached(object, e->created)) {
            continue;
        }
        if (*count >= capacity) {
            ok = 0;
            break;
        }
        memset(&items[*count], 0, sizeof(*items));
        items[*count].runtime = e->runtime;
        items[*count].saved = e->created;
        ++*count;
        e->captured = 1;
    }
    ReleaseSRWLockExclusive(&created_lock);
    if (!ok) {
        return created_fail("capture_rows_full");
    }
    if (*count > before) {
        /* A list already strictly ascending is what qsort would give, so it is kept; else it is sorted. */
        int sorted = 1;
        for (unsigned i = 1; i < *count && sorted; i++) {
            if (!(items[i - 1].saved < items[i].saved)) {
                sorted = 0;
            }
        }
        if (!sorted) {
            qsort(items, *count, sizeof(*items), world_hash_compare);
        }
    }
    return 1;
}

/* A hot joiner's rows the session's capture already held (session/world_hash.h world_hash_init): each key's
 * entry marked captured and its row appended; the count appended, -1 when the rows are full. */
#ifndef CREATED_OWN_PLATFORM
static int created_take_rows(const uint64_t *keys, uint32_t nkeys, world_hash_item *items, unsigned *count,
                             unsigned capacity) {
    int added = 0;
    AcquireSRWLockExclusive(&created_lock);
    for (uint32_t k = 0; k < nkeys && created_by_id; k++) {
        if (!keys[k]) {
            continue;
        }
        const unsigned slot = created_index_slot(created_by_id, 1, keys[k]);
        if (!created_by_id[slot]) {
            continue;
        }
        created_live_t *e = &created_live[created_by_id[slot] - 1u];
        if (e->captured) {
            continue;
        }
        if (*count >= capacity) {
            added = -1;
            break;
        }
        memset(&items[*count], 0, sizeof(*items));
        items[*count].runtime = e->runtime;
        items[*count].saved = e->created;
        ++*count;
        e->captured = 1;
        ++added;
    }
    ReleaseSRWLockExclusive(&created_lock);
    return added;
}
#endif
