/* Runtime IDs, part: the local lists: pins and building. */

/* ---- Local lists: pins and building ---- */

#ifndef RID_OWN_PLATFORM
/* Every call to a shape checked: the table's return addresses are this build's. */
static int rid_local_pins(void) {
    for (unsigned i = 0; i < RID_SITES; i++) {
        const rid_site_t *s = &rid_sites[i];
        if (!s->target) {
            continue;
        }
        int32_t rel;
        memcpy(&rel, X4P(s->lo) - 4u, 4);
        if (X4P(s->lo - 5u)[0] != 0xe8 || X4REL(s->lo, rel) != s->target) {
            return 0;
        }
    }
    for (unsigned i = 0; i < RID_LOCAL_BODIES; i++) {
        if (!hash_ok(X4P(rid_local_bodies[i].rva), rid_local_bodies[i].size, rid_local_bodies[i].sha)) {
            return 0;
        }
    }
    return 1;
}
static void *rid_allocate(size_t size) {
    typedef void *(*allocate_fn)(size_t, uint64_t, uint64_t, uint64_t, uint32_t);
    return rid_allocate_native ? rid_allocate_native(size)
                               : ((allocate_fn)(void *)(X4P(RID_ALLOCATE)))(size, 0, 0, 0, 0x10);
}
static void rid_free(void *p) {
    (rid_free_native ? rid_free_native : (void (*)(void *))(void *)(X4P(X4_RVA_MEMORY_FREE)))(p);
}
#endif
/* The banks nobody took, back to X4's heap (rid_seal). */
static void rid_spares_free(void) {
    for (void *bank; (bank = rid_spare_take()) != NULL;) {
        rid_free(bank);
    }
}
/* Block in the map's table, every slot free, the list in slot order: what EnsureFreeSlots builds. Under the
 * critical section. */
static void rid_local_link(unsigned char *map, rid_local_t *list, unsigned block, void *base) {
    memcpy(map + RID_F_BLOCKS + block * 8u, &base, 8);
    const uint32_t first = block * 0x100000u + 1u,
                   last = block == 31u ? 0x1ffffffu : block * 0x100000u + 0x100000u;
    for (uint32_t slot = first; slot <= last; slot++) {
        *rid_slot(map, slot) = (slot == first ? 0ULL : (uint64_t)(slot - 1u)) |
                               ((uint64_t)(slot < last ? slot + 1u : 0u) << 32);
    }
    memset(list, 0, sizeof(*list));
    list->head = first;
    list->tail = last;
    list->free = last - first + 1u;
}
static int rid_local_build(unsigned char *map) {
    if (*(void *volatile *)(map + RID_F_BLOCKS + RID_LOCAL_UI_BLOCK * 8u) ||
        *(void *volatile *)(map + RID_F_BLOCKS + RID_LOCAL_VIEW_BLOCK * 8u)) {
        rid_stage = "local_blocks";
        return 0;
    }
    void *ui = rid_spare_take(), *view = rid_spare_take();
    ui = ui ? ui : rid_allocate(RID_BLOCK_BYTES);
    view = view ? view : rid_allocate(RID_BLOCK_BYTES);
    if (!ui || !view) {
        rid_stage = "local_allocate";
        return 0;
    }
    memset(ui, 0, RID_BLOCK_BYTES);
    memset(view, 0, RID_BLOCK_BYTES);
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(map + 0x10);
    EnterCriticalSection(lock);
    rid_local_link(map, &rid_local[RID_ROUTE_UI], RID_LOCAL_UI_BLOCK, ui);
    rid_local_link(map, &rid_local[RID_ROUTE_VIEW], RID_LOCAL_VIEW_BLOCK, view);
    rid_local_built = 1;
    memcpy(rid_local_now, rid_local, sizeof(rid_local_now));
    LeaveCriticalSection(lock);
    return 1;
}
/* Right after a set rid_arm, before the load. A rerun after a loading-UI reload is accepted. */
static int rid_local_arm(void) {
    if (rid_local_on) {
        return rid_mode == RID_SET;
    }
    if (rid_mode != RID_SET || !stats.active || rid_sealed || GetCurrentThreadId() != ui_thread) {
        rid_stage = "local_phase";
        return 0;
    }
    if (!created_installed) {
        rid_stage = "local_hook";
        return 0;
    }
    if (!rid_local_pins()) {
        rid_stage = "local_pins";
        return 0;
    }
    unsigned char *map = rid_map();
    if (!map) {
        rid_stage = "map";
        return 0;
    }
    if (!rid_local_build(map)) {
        return 0;
    }
    InterlockedExchange(&rid_local_on, 1);
    return 1;
}
