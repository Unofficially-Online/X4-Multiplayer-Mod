/* Region spawn order (x4/scripts/region_spawn.h), synthetic: one store entry with two fields of two records
 * each; a stand-in for X4's search walks the fields in one address order, then in the other, and calls the
 * hook as X4 does. Both walks make the same records in one order (by entry, then the records' bytes),
 * every made record leaves its list (count, free) and enters the result, each object's reference is given
 * back, and the entry's temp zone context is given back once. Without the hold the walk order is kept. */
static _Alignas(16) unsigned char trs_store[0x100], trs_entry[0x900 + sizeof(CRITICAL_SECTION)];
static _Alignas(16) unsigned char trs_maps[2][0x40], trs_fields[2][0x20], trs_lists[2][0x10];
static _Alignas(16) unsigned char trs_nodes[4][0xa0], trs_objects[4][0x50], trs_cell[0x10];
static unsigned char *trs_store_list[1];
static void *trs_field_vt[0x100 / 8], *trs_block_vt[1];
static float trs_made[8];
static unsigned trs_made_count, trs_pushed, trs_freed, trs_released, trs_ctx_done, trs_ctx_free;
static void *trs_make(void *field, void **out, void *record, void *cell, void *ctx) {
    (void)field;
    (void)cell;
    void **const c = ctx;
    float x;
    memcpy(&x, record, 4);
    trs_made[trs_made_count] = x;
    unsigned char *const object = trs_objects[trs_made_count++];
    *(int32_t *)(object + 0x40) = 1; /* the reference handed out */
    *(int32_t *)(object + 0x44) = 2;
    *(void ***)(object + 0x38) = trs_block_vt;
    if (!c[0]) {
        c[0] = trs_cell; /* the first make opens the entry's temp zone context */
    }
    *out = object;
    return out;
}
static void trs_release(void *block) {
    (void)block;
    ++trs_released;
}
static void trs_push(void *result, void **object) {
    (void)result;
    InterlockedIncrement((volatile LONG *)((unsigned char *)*object + 0x40));
    ++trs_pushed;
}
static void trs_free(void *node, size_t size) {
    assert(size == 0xa0);
    memset(node, 0xee, 0x10);
    ++trs_freed;
}
static void trs_ctx_done_fn(void *ctx) {
    assert(ctx == trs_cell);
    ++trs_ctx_done;
}
static void trs_ctx_free_fn(void *ctx) {
    assert(ctx == trs_cell);
    ++trs_ctx_free;
}
static void trs_heap(void) {
}
/* The entry: map nodes of fields 0 and 1; `first` walks first (the root, the other its right child). */
static void trs_build(unsigned first) {
    memset(trs_entry, 0, 0x8f0); /* the lock at +0x8f0 stays */
    unsigned char *const header = trs_entry + 0x10, *const a = trs_maps[first], *const b = trs_maps[!first];
    *(unsigned char **)(header) = a;
    *(unsigned char **)(header + 8) = a;
    *(unsigned char **)(trs_entry + 0x30) = a;
    *(unsigned char **)(trs_entry + 0x8e0) = trs_cell;
    *(unsigned char **)(a) = header, *(unsigned char **)(a + 8) = NULL, *(unsigned char **)(a + 0x10) = b;
    *(unsigned char **)(b) = a, *(unsigned char **)(b + 8) = NULL, *(unsigned char **)(b + 0x10) = NULL;
    static const float x[4] = {3.0f, 1.0f, 4.0f, 2.0f}; /* field 0: 3, 1; field 1: 4, 2 */
    for (unsigned f = 0; f < 2; f++) {
        unsigned char *const m = trs_maps[f], *const list = trs_lists[f];
        unsigned char *const n0 = trs_nodes[2 * f], *const n1 = trs_nodes[2 * f + 1];
        *(unsigned char **)(m + 0x20) = trs_fields[f];
        *(unsigned char **)(m + 0x28) = list;
        *(uint64_t *)(m + 0x30) = 2;
        *(void ***)trs_fields[f] = trs_field_vt;
        memset(n0, 0, 0xa0), memset(n1, 0, 0xa0);
        memcpy(n0 + 0x10, &x[2 * f], 4), memcpy(n1 + 0x10, &x[2 * f + 1], 4);
        *(unsigned char **)list = n0, *(unsigned char **)(list + 8) = n1;
        *(unsigned char **)n0 = n1, *(unsigned char **)(n0 + 8) = list;
        *(unsigned char **)n1 = list, *(unsigned char **)(n1 + 8) = n0;
    }
}
/* X4's search stood in: every record of every field, in the map's order, through the hook. */
static void trs_search(void *store, void *result, float *position, void *frame, float a, float b, float c,
                       char d, char e, char f, int32_t g, int64_t h, char i) {
    (void)store, (void)position, (void)frame, (void)a, (void)b, (void)c, (void)d, (void)e, (void)f, (void)g;
    (void)h, (void)i;
    void *ctx[2] = {NULL, NULL};
    for (unsigned char *m = *(unsigned char **)(trs_entry + 0x30); m != trs_entry + 0x10; m = rso_next(m)) {
        unsigned char *const list = *(unsigned char **)(m + 0x28);
        for (unsigned char *n = *(unsigned char **)list, *next; n != list; n = next) {
            next = *(unsigned char **)n;
            void *object = NULL;
            rso_hold(*(void **)(m + 0x20), &object, n + 0x10, trs_cell, ctx);
            if (object) { /* X4's own make (no hold): into the result, as X4 does */
                trs_push(result, &object);
            }
        }
    }
}
static void trs_reset(void) {
    trs_made_count = trs_pushed = trs_freed = trs_released = trs_ctx_done = trs_ctx_free = 0;
}
/* X4's bytes at the spawn order sites (the action's call to its search, the make's call); region_camera's
 * test (determinism/attention/tests/test_region_camera.h) writes them before it installs. */
static void trs_write_x4_sites(void) {
    X4P(RSO_ACTION_CALL)[0] = 0xe8;
    const int32_t rel = rso_rel(RSO_ACTION_CALL, X4P(RSO_SEARCH));
    memcpy(X4P(RSO_ACTION_CALL) + 1, &rel, 4);
    memcpy(X4P(RSO_MAKE_SITE), rso_make_original, 7);
}
static void test_region_spawn(void) {
    trs_field_vt[0xa8 / 8] = (void *)trs_make;
    trs_block_vt[0] = (void *)trs_release;
    trs_store_list[0] = trs_entry;
    *(unsigned char ***)(trs_store + 0x40) = trs_store_list;
    *(unsigned char ***)(trs_store + 0x48) = trs_store_list + 1;
    InitializeCriticalSection((LPCRITICAL_SECTION)(trs_store + 0x68));
    InitializeCriticalSection((LPCRITICAL_SECTION)(trs_entry + 0x8f0));
    rso_x4.search = trs_search;
    rso_x4.push = trs_push;
    rso_x4.free_node = trs_free;
    rso_x4.ctx_done = trs_ctx_done_fn;
    rso_x4.ctx_free = trs_ctx_free_fn;
    rso_x4.heap_init = trs_heap;
    float order[2][4];
    for (unsigned first = 0; first < 2; first++) {
        trs_build(first);
        trs_reset();
        rso_search(trs_store, NULL, NULL, NULL, 0, 0, 0, 0, 0, 0, 0, 0, 0);
        assert(trs_made_count == 4 && trs_pushed == 4 && trs_freed == 4 && trs_released == 0);
        assert(trs_ctx_done == 1 && trs_ctx_free == 1 && rso_thread == 0 && rso_count == 0);
        for (unsigned f = 0; f < 2; f++) { /* every made record left its list */
            assert(*(uint64_t *)(trs_maps[f] + 0x30) == 0);
            assert(*(unsigned char **)trs_lists[f] == trs_lists[f]);
        }
        for (unsigned k = 0; k < 4; k++) { /* each object: the push's reference stays, the make's went */
            assert(*(int32_t *)(trs_objects[k] + 0x40) == 1);
        }
        memcpy(order[first], trs_made, sizeof(order[first]));
    }
    assert(!memcmp(order[0], order[1], sizeof(order[0]))); /* the same order whatever the fields' addresses */
    /* by the records' bytes: 2.0f (00 00 00 40), 3.0f (00 00 40 40), 1.0f (00 00 80 3f), 4.0f (..80 40) */
    assert(order[0][0] == 2.0f && order[0][1] == 3.0f && order[0][2] == 1.0f && order[0][3] == 4.0f);
    /* not held (no search of ours around it): made at once, in the walk's order */
    trs_build(1);
    trs_reset();
    trs_search(trs_store, NULL, NULL, NULL, 0, 0, 0, 0, 0, 0, 0, 0, 0);
    assert(trs_made_count == 4 && trs_made[0] == 4.0f && trs_made[1] == 2.0f && trs_made[2] == 3.0f);
#ifndef X4_RUST_BRIDGE /* a script from outside a sector with an owner: nothing is made, nothing found */
    trs_build(1);
    trs_reset();
    assert(test_rso_asked == 2);
    test_rso_silent = 1;
    rso_search(trs_store, NULL, NULL, NULL, 0, 0, 0, 0, 0, 0, 0, 0, 0);
    assert(test_rso_asked == 3 && trs_made_count == 0 && trs_pushed == 0 && rso_thread == 0);
    test_rso_asked = test_rso_silent = 0;
#endif
    char row[200];
    assert(rso_status(row, sizeof(row)) > 0 && strstr(row, "/2/8/8/0/0/0"));
    memset(&rso_x4, 0, sizeof(rso_x4));
    rso_searches = rso_made = rso_failed = rso_unresolved = 0;
    rso_held_total = rso_overflow = 0;
    DeleteCriticalSection((LPCRITICAL_SECTION)(trs_store + 0x68));
    DeleteCriticalSection((LPCRITICAL_SECTION)(trs_entry + 0x8f0));
}
