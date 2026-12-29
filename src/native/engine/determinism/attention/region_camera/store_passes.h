/* Region camera, part: the stores' passes: generation, exclusion, returns, unloads, relisting, the stop. */
/* This part's C: Rust src/native/rust/engine (stores) when the module is Rust; check.h, install.h,
 * frame.h and status.h reach it then through the shell (region_camera/rust.h). */
#ifndef X4MP_RUST_REGION_CAMERA

static uint64_t rc_fs_generate(void *entry, void *centre, void *list, void *sector, void *regions,
                               uint32_t size, unsigned char flag) {
    InterlockedIncrement64(&rc_stub_calls[RC_FS_GENERATE_CALL]);
    rc_fs_reader_yield();
    rc_fs_generate_fn native =
            rc_fs_generate_test ? rc_fs_generate_test
                                : (rc_fs_generate_fn)(void *)(X4P(rc_calls[RC_FS_GENERATE_CALL].target));
    if (!rc_field_stores || !rc_fs_cells || !entry) {
        return native(entry, centre, list, sector, regions, size, flag);
    }
    unsigned char *const e = entry;
    const uint64_t holder = rc_fs_cluster_id;
    uint64_t r = 0;
    /* quiet_cells: an entry X4's call would leave as it is is not asked ('check': asked and compared). Its
     * answer is 0 whoever holds its cell, and it needs the entry's first line alone. */
    const int quiet = qc_mode == QC_SKIP && qc_generate(native, rc_fs_reader_held, entry, centre, list,
                                                        sector, regions, size, flag, &r);
    if (quiet && !*(uint64_t *)(e + QC_E_COUNT)) {
        return 0;
    }
    if (!*(void *volatile *)(e + 0x8e0)) {
        rc_fs_cell_t *const c = rc_fs_slot(holder, size, (const int32_t *)e, 0);
        if (c && c->owner >= 0 && c->owner != rc_fs_current) {
            InterlockedIncrement64(&rc_fs_skips);
            return 0;
        }
    }
    if (quiet) {
    } else if (qc_mode == QC_SKIP) {
        r = native(entry, centre, list, sector, regions, size, flag);
    } else if (!qc_generate(native, rc_fs_reader_held, entry, centre, list, sector, regions, size, flag,
                            &r)) {
        r = native(entry, centre, list, sector, regions, size, flag);
    }
    if (*(void *volatile *)(e + 0x8e0)) {
        rc_fs_cell_t *const c = rc_fs_slot(holder, size, (const int32_t *)e, 1);
        if (c && c->owner < 0) {
            c->owner = rc_fs_current;
        }
    }
    return r;
}
static void rc_fs_exclude(void *store, void *a, void *b, void *c, int32_t size, float *position, void *d) {
    InterlockedIncrement64(&rc_stub_calls[RC_FS_EXCLUDE_CALL]);
    rc_fs_exclude_fn native = rc_fs_exclude_test
                                      ? rc_fs_exclude_test
                                      : (rc_fs_exclude_fn)(void *)(X4P(rc_calls[RC_FS_EXCLUDE_CALL].target));
    if (!rc_field_stores || !rc_fs_cluster_id) {
        native(store, a, b, c, size, position, d);
        return;
    }
    for (unsigned s = 0; s < VIEW_MAX;
         s++) { /* every store of the generating store's holder (X4's own only when it is that holder's) */
        unsigned char *const other = rc_fs_store_of(s);
        if (other && (!s || rc_fs_owner[s]) && rc_fs_holder(other) == rc_fs_cluster_id) {
            native(other, a, b, c, size, position, d);
        }
    }
}
/* The level a field's objects are generated in: its radii row's level, as 0xeed700 looks it up. Store levels
 * and their keys are int32, not floats. */
static int32_t rc_fill_chunk(unsigned char *field) {
    const float value = ((float (*)(void *))rc_fill_slot(field, 0x20))(field);
    float *const *table = *(float *const *const *)(X4P(RC_FILL_RADII));
    const float *p = table[0];
    while (p != table[1] && !(*p <= value)) {
        p += 5;
    }
    if (p == table[1]) {
        p = table[1] - 5;
    }
    int32_t level;
    memcpy(&level, p + 4, 4);
    return level;
}
/* A store's entry of that level whose cell holds the position (its holder's axes, 0xeed700's test) has
 * content. */
static int rc_fs_holds(unsigned char *store, int32_t chunk, const float *pos) {
    RC_FS_LEVELS(store, level) {
        int32_t key;
        memcpy(&key, level + 0x20, 4);
        if (key != chunk) {
            continue;
        }
        const float step = (float)key * 2000.0f, half = (float)key * 1000.0f;
        unsigned char *const begin = *(unsigned char **)(level + 0x28), *const end =
                                                                                *(unsigned char **)(level +
                                                                                                    0x30);
        for (unsigned char *e = begin; e && e < end; e += RC_FS_ENTRY) {
            const int32_t *xyz = (const int32_t *)e;
            float d = fabsf(pos[0] - (float)xyz[0] * step);
            const float dy = fabsf(pos[1] - (float)xyz[1] * step), dz = fabsf(pos[2] - (float)xyz[2] * step);
            if (dy > d) {
                d = dy;
            }
            if (dz > d) {
                d = dz;
            }
            if (d < half) {
                return *(void *volatile *)(e + 0x8e0) != NULL;
            }
        }
    }
    return 0;
}
static char rc_fs_return(void *store, void *field, void *object, void *cluster) {
    InterlockedIncrement64(&rc_stub_calls[RC_FS_RETURN_CALL]);
    rc_fs_return_fn native = rc_fs_return_test
                                     ? rc_fs_return_test
                                     : (rc_fs_return_fn)(void *)(X4P(rc_calls[RC_FS_RETURN_CALL].target));
    if (!rc_field_stores || !cluster) {
        return native(store, field, object, cluster);
    }
    uint64_t id = 0;
    read_local((unsigned char *)cluster + 8, &id, 8);
    /* First the store whose cell with content holds the object (its record goes back where it came from: X4's
     * store would take it into an entry it holds without content, the record lost), then X4's order. */
    if (field && object && id) {
        __declspec(align(16)) float pos[16];
        rc_gtr(object, pos, rc_thread_time(), cluster);
        const int32_t chunk = rc_fill_chunk((unsigned char *)field);
        for (unsigned s = 0; chunk > 0 && s < VIEW_MAX; s++) {
            unsigned char *const holder = rc_fs_store_of(s);
            if (!holder || (s && !rc_fs_owner[s]) || rc_fs_holder(holder) != id ||
                !rc_fs_holds(holder, chunk, pos)) {
                continue;
            }
            const char r = native(holder, field, object, cluster);
            if (r) {
                if (s) {
                    InterlockedIncrement64(&rc_fs_returns);
                }
                return r;
            }
            break;
        }
    }
    if (!id || rc_fs_holder(store) == id) {
        const char r = native(store, field, object, cluster);
        if (r) {
            return r;
        }
    }
    for (unsigned s = 1; s < VIEW_MAX; s++) {
        unsigned char *const other = rc_fs_store[s];
        if (other && rc_fs_owner[s] && rc_fs_holder(other) == id && native(other, field, object, cluster)) {
            InterlockedIncrement64(&rc_fs_returns);
            return 1;
        }
    }
    return 0;
}
static void rc_fs_removed(void *manager) {
    InterlockedIncrement64(&rc_stub_calls[RC_FS_REMOVED_CALL]);
    rc_fs_store_fn native = rc_fs_removed_test
                                    ? rc_fs_removed_test
                                    : (rc_fs_store_fn)(void *)(X4P(rc_calls[RC_FS_REMOVED_CALL].target));
    if (rc_field_stores && manager) {
        unsigned char *const m = manager;
        rc_fs_field_out_fn out = rc_fs_field_out_test
                                         ? rc_fs_field_out_test
                                         : (rc_fs_field_out_fn)(void *)(X4P(RC_FS_ENTRY_FIELD_OUT));
        EnterCriticalSection((LPCRITICAL_SECTION)(m + 0x30));
        void **const begin = *(void ***)(m + 0x100), **const end = *(void ***)(m + 0x108);
        for (void **f = begin; f && f < end; f++) {
            for (unsigned s = 1; s < VIEW_MAX; s++) {
                unsigned char *const store = rc_fs_store[s];
                if (!store) {
                    continue;
                }
                RC_FS_LEVELS(store, level) {
                    unsigned char *const b = *(unsigned char **)(level + 0x28),
                                         *const e = *(unsigned char **)(level + 0x30);
                    for (unsigned char *x = b; x && x < e; x += RC_FS_ENTRY) {
                        out(x, *f);
                    }
                }
            }
        }
        LeaveCriticalSection((LPCRITICAL_SECTION)(m + 0x30));
    }
    native(manager);
}
static volatile LONG64
        rc_fs_abandoned; /* stops after the world went: the extra stores left to X4's teardown */
static void rc_fs_unload(unsigned i) {
    rc_fs_store_fn unload =
            rc_fs_unload_test ? rc_fs_unload_test : (rc_fs_store_fn)(void *)(X4P(RC_FS_STORE_UNLOAD));
    if (i && i < VIEW_MAX && rc_fs_store[i] && rc_fs_owner[i]) {
        unload(rc_fs_store[i]);
        rc_fs_owner[i] = NULL;
        InterlockedIncrement64(&rc_fs_unloads);
    }
}
static unsigned char *rc_fs_new(void) {
    unsigned char *const p = VirtualAlloc(NULL, RC_FS_STORE_BYTES, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    if (!p) {
        InterlockedIncrement64(&rc_fs_failed);
        return NULL;
    }
    (rc_fs_new_test ? rc_fs_new_test : (void *(*)(void *))(void *)(X4P(RC_FS_STORE_NEW)))(p);
    InterlockedIncrement64(&rc_fs_made);
    return p;
}
/* X4's store unload (0xeeb530) empties X4's active list, which the fill, the render pass and the AI's search
 * walk; the other stores' entries kept their zones but were never listed again. After X4's pass every extra
 * store's entry with a zone that the list does not hold goes to its end, in store, level and pool order,
 * under the list's lock, X4's vector insert where it is full (relisted=). An entry's own reset takes it out
 * of the list itself. */
#define RC_FS_LISTED 16384u /* the pointer set of one relist (twice the list's size at most) */
typedef void (*rc_fs_insert_fn)(void *, void *, void *);
static rc_fs_insert_fn rc_fs_insert_test; /* tests only: 0xb2a30 */
static volatile LONG64 rc_fs_relisted;
static int rc_fs_seen(void **set, void *p, int add) {
    for (uint64_t i = (((uint64_t)(uintptr_t)p >> 4) * 0x9e3779b97f4a7c15ULL >> 40) & (RC_FS_LISTED - 1u),
                  n = 0;
         n < RC_FS_LISTED; i = (i + 1u) & (RC_FS_LISTED - 1u), n++) {
        if (set[i] == p) {
            return 1;
        }
        if (!set[i]) {
            if (add) {
                set[i] = p;
            }
            return 0;
        }
    }
    return 0;
}
/* An entry at the end of X4's active list, whose lock is held. */
static void rc_fs_list(unsigned char *g, void *entry) {
    rc_fs_insert_fn insert =
            rc_fs_insert_test ? rc_fs_insert_test : (rc_fs_insert_fn)(void *)(X4P(RCF_VECTOR_INSERT));
    void **const at = *(void ***)(g + 0x48), **const cap = *(void ***)(g + 0x50);
    if (at && at != cap) {
        *at = entry;
        *(void ***)(g + 0x48) = at + 1;
    } else {
        insert(g + 0x40, at, &entry);
    }
}
static void rc_fs_relist(void) {
    unsigned char *const g = rc_fs_global_store();
    if (!g) {
        return;
    }
    static void *set[RC_FS_LISTED];
    EnterCriticalSection((LPCRITICAL_SECTION)(g + 0x68));
    void **const begin = *(void ***)(g + 0x40), **const end = *(void ***)(g + 0x48);
    size_t count = begin && end > begin ? (size_t)(end - begin) : 0;
    if (count * 2u > RC_FS_LISTED) {
        LeaveCriticalSection((LPCRITICAL_SECTION)(g + 0x68));
        InterlockedIncrement64(&rc_fs_failed);
        return;
    }
    memset(set, 0, sizeof(set));
    for (size_t i = 0; i < count; i++) {
        rc_fs_seen(set, begin[i], 1);
    }
    for (unsigned s = 1; s < VIEW_MAX; s++) {
        unsigned char *const store = rc_fs_store[s];
        if (!store || !rc_fs_owner[s]) {
            continue;
        }
        RC_FS_LEVELS(store, level) {
            unsigned char *const b = *(unsigned char **)(level + 0x28), *const e = *(unsigned char **)(level +
                                                                                                       0x30);
            for (unsigned char *x = b; x && x < e; x += RC_FS_ENTRY) {
                if (!*(void *volatile *)(x + 0x8e0) || rc_fs_seen(set, x, 0)) {
                    continue;
                }
                if ((count + 1u) * 2u > RC_FS_LISTED) {
                    InterlockedIncrement64(&rc_fs_failed);
                    LeaveCriticalSection((LPCRITICAL_SECTION)(g + 0x68));
                    return;
                }
                rc_fs_list(g, x);
                rc_fs_seen(set, x, 1);
                ++count;
                InterlockedIncrement64(&rc_fs_relisted);
            }
        }
    }
    LeaveCriticalSection((LPCRITICAL_SECTION)(g + 0x68));
}
/* RegionManager::Run's pass of X4's store, then one of each further latched view point's (region thread,
 * MoveWorker parked). */
static void rc_fs_pass_stores(void *store) {
    InterlockedIncrement64(&rc_stub_calls[RC_FS_RUN_CALL]);
    rc_fs_store_fn native = rc_fs_pass_test ? rc_fs_pass_test
                                            : (rc_fs_store_fn)(void *)(X4P(rc_calls[RC_FS_RUN_CALL].target));
    rc_fs_current = 0;
    rc_fs_cluster_id = 0;
    qc_new_pass();
    if (!rc_field_stores || !rc_rsim || !rc_standin(rc_manager_camera())) {
        native(store);
        return;
    }
    const int reader = rc_fs_reader;
    if (reader) {
        rc_fs_read(1);
    }
    rc_fs_table();
    native(store);
    rc_fs_relist();
    for (unsigned i = 1; i < VIEW_MAX; i++) {
        void *const p = rc_view_point(i);
        rc_fs_reader_yield();
        if (!p) {
            rc_fs_unload(i);
            continue;
        }
        if (!rc_fs_store[i] && !(rc_fs_store[i] = rc_fs_new())) {
            continue;
        }
        rc_fs_owner[i] = p;
        rc_fs_current = (int)i;
        rc_fs_cluster_id = 0;
        rc_rsim_view = p;
        qc_new_pass();
        native(rc_fs_store[i]);
        rc_rsim_view = NULL;
        rc_fs_current = 0;
        InterlockedIncrement64(&rc_fs_passes);
    }
    rc_fs_cluster_id = 0;
    if (reader) {
        rc_fs_read(0);
        InterlockedIncrement64(&rc_fs_reader_passes);
    }
}
static void rc_fs_pass(void *store) {
    rc_fs_pass_stores(store);
    void (*const ran)(void) = rc_fs_ran;
    if (ran) {
        ran(); /* a late join's: the joiner's cells are filled now */
    }
}
/* At the stop (passes idle): every extra store unloaded, its entries out of the active list. */
static void rc_fs_unload_all(void) {
    for (unsigned i = 1; i < VIEW_MAX; i++) {
        rc_fs_unload(i);
    }
}
/* The stop's end of the field stores. Once the world went, X4 frees its stores with the world, and unloading
 * an extra store would reset entries whose zones went too: X4's own fatal check would end the process. The
 * extra stores stay as they are then (status abandoned=). */
static void rc_fs_stop(void) {
    if (!rc_world_gone()) {
        rc_fs_unload_all();
    } else {
        InterlockedIncrement64(&rc_fs_abandoned);
    }
    rc_field_stores = 0;
    rc_fs_reader = 0;
}
#endif
