/* World census part: the table: saved rows, a joiner's gone rows, created rows. Included by
 * session/world_hash.h only. */

static int world_hash_compare(const void *a, const void *b) {
    uint64_t x = ((const world_hash_item *)a)->saved, y = ((const world_hash_item *)b)->saved;
    return x < y ? -1 : x > y;
}
static int created_take_rows(const uint64_t *keys, uint32_t nkeys, world_hash_item *items, unsigned *count,
                             unsigned capacity);
static uint64_t world_hash_rows_taken;
static unsigned
        world_hash_rows_left_out; /* a joiner's rows of the session's created objects that its join save did not hold */
static int world_hash_init(void) {
    if (!world_identities || world_identity_count <= 0 ||
        world_identity_count > WORLD_IDENTITY_CAPACITY / 2 ||
        !hash_ok(X4P(0xced70), 32, "de126e38d2532250fc386f851f355cdb4812bf6b4507ace0549728e27505f268") ||
        !dock_state_pins()) {
        return 0;
    }
    unsigned count = (unsigned)world_identity_count;
    /* A hot joiner's rows come from the join save, the living objects it holds only; the session also keeps
     * rows for the snapshot and created objects gone since, and for objects the save left out, which the
     * package carries (GONE, session/join/join.h join_capture_gone): runtime 0, absent. */
    const uint64_t *gone = NULL;
    const uint32_t ngone = join_gone_keys(&gone);
    unsigned gone_created = 0;
    for (uint32_t i = 0; i < ngone; i++) {
        if (gone[i] >> 63) {
            ++gone_created;
        }
    }
    world_hash_gone_added = world_hash_gone_dupes = 0;
    world_hash_items =
            VirtualAlloc(NULL, sizeof(*world_hash_items) * count, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    if (!world_hash_items) {
        return 0;
    }
    SESSION_BUFFER(world_hash_items);
    SESSION_BUFFER(world_hash_changed);
    SESSION_BUFFER(world_hash_created);
    for (unsigned i = 0; i < WORLD_IDENTITY_CAPACITY; i++) {
        if (world_identities[i].runtime) {
            if (world_hash_count == count) {
                return 0;
            }
            world_hash_items[world_hash_count].runtime = world_identities[i].runtime;
            world_hash_items[world_hash_count].saved = world_identities[i].saved;
            ++world_hash_count;
        }
    }
    if (world_hash_count != count) {
        return 0;
    }
    qsort(world_hash_items, count, sizeof(*world_hash_items), world_hash_compare);
    /* A row the joiner has itself stays its own (GONE carries every saved row of the session, most of them
     * the joiner's too); the table grows by the rows it lacks only. */
    unsigned missing = 0;
    for (uint32_t i = 0; i < ngone; i++) {
        if (!(gone[i] >> 63)) {
            const world_hash_item key = {.saved = gone[i]};
            if (bsearch(&key, world_hash_items, count, sizeof(*world_hash_items), world_hash_compare)) {
                ++world_hash_gone_dupes;
            } else {
                ++missing;
            }
        }
    }
    if (missing) {
        world_hash_item *grown = VirtualAlloc(NULL, sizeof(*grown) * (count + missing),
                                              MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        if (!grown) {
            return 0;
        }
        memcpy(grown, world_hash_items, sizeof(*grown) * count);
        VirtualFree(world_hash_items, 0, MEM_RELEASE);
        world_hash_items = grown;
        for (uint32_t i = 0; i < ngone; i++) {
            if (!(gone[i] >> 63)) {
                const world_hash_item key = {.saved = gone[i]};
                if (bsearch(&key, world_hash_items, count, sizeof(*world_hash_items), world_hash_compare)) {
                    continue;
                }
                world_hash_items[world_hash_count++] = (world_hash_item){.runtime = 0, .saved = gone[i]};
                ++world_hash_gone_added;
            }
        }
    }
    world_hash_changed =
            VirtualAlloc(NULL, sizeof(*world_hash_changed) * (world_hash_count + WORLD_HASH_CREATED_MAX),
                         MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    if (!world_hash_changed) {
        return 0;
    }
    world_hash_stage = "gone_rows";
    if (gone_created && !created_enabled()) {
        return 0;
    }
    count = world_hash_count;
    if (missing) {
        qsort(world_hash_items, count, sizeof(*world_hash_items), world_hash_compare);
    }
    for (unsigned i = 1; i < count; i++) {
        if (world_hash_items[i - 1].saved == world_hash_items[i].saved) {
            return 0;
        }
    }
    if (created_enabled()) {
        /* Created rows sort after every saved row: the high bit is theirs. */
        world_hash_stage = "created_saved_range";
        if (world_hash_items[count - 1].saved >> 63) {
            return 0;
        }
        world_hash_created = VirtualAlloc(NULL, sizeof(*world_hash_created) * WORLD_HASH_CREATED_MAX,
                                          MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        if (!world_hash_created || gone_created > WORLD_HASH_CREATED_MAX) {
            return 0;
        }
        for (uint32_t i = 0; i < ngone; i++) {
            if (gone[i] >> 63) {
                if (created_runtime_of(gone[i])) {
                    ++world_hash_gone_dupes;
                    continue;
                } /* a created object the joiner has */
                world_hash_created[world_hash_created_count++] =
                        (world_hash_item){.runtime = 0, .saved = gone[i]};
                ++world_hash_gone_added;
            }
        }
        /* A hot joiner: the rows of the created objects the session's census held at T, taken now, so that
         * one that dies before this process's first capture keeps its row as on the session (a capture adds
         * only what it finds present). j1-351: four such objects, the joiner's total four short at 900 and
         * the replay digest apart from there with the census equal. */
        const uint64_t *rows = NULL;
        const uint32_t nrows = join_row_keys(&rows);
        world_hash_stage = "joiner_rows";
        if (nrows) {
            const int taken = created_take_rows(rows, nrows, world_hash_created, &world_hash_created_count,
                                                WORLD_HASH_CREATED_MAX);
            if (taken < 0) {
                return 0;
            }
            world_hash_rows_taken = (uint64_t)taken;
        }
        /* ...and the ones the join save left out: each gets an absent row, as a gone object, so the joiner is
         * not rows short for good. The session's row reads the same once its object has left the map. */
        world_hash_rows_left_out = 0;
        for (uint32_t i = 0; i < nrows; i++) {
            if (rows[i] && !created_runtime_of(rows[i])) {
                if (world_hash_created_count >= WORLD_HASH_CREATED_MAX) {
                    return 0;
                }
                world_hash_created[world_hash_created_count++] =
                        (world_hash_item){.runtime = 0, .saved = rows[i]};
                ++world_hash_rows_left_out;
            }
        }
        if (world_hash_created_count > 1) {
            qsort(world_hash_created, world_hash_created_count, sizeof(*world_hash_created),
                  world_hash_compare);
        }
    }
    if (BCryptOpenAlgorithmProvider(&world_sha_algorithm, BCRYPT_SHA256_ALGORITHM, NULL, 0) < 0 ||
        BCryptCreateHash(world_sha_algorithm, &world_sha_row, NULL, 0, NULL, 0, BCRYPT_HASH_REUSABLE_FLAG) <
                0) {
        return 0;
    }
    for (unsigned i = 0; i < WORLD_HASH_DOMAINS; i++) {
        if (BCryptCreateHash(world_sha_algorithm, &world_sha_roots[i], NULL, 0, NULL, 0,
                             BCRYPT_HASH_REUSABLE_FLAG) < 0) {
            return 0;
        }
    }
    return 1;
}
static int created_capture_rows(world_hash_find_fn, void *, world_hash_item *, unsigned *, unsigned);
/* Saved rows first, then created rows; both runs are sorted by ID. */
