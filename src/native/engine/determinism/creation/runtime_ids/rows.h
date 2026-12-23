/* Runtime IDs, part: rows per tick (diagnostic). */

/* ---- Rows per tick (diagnostic) ---- */

/* Shared allocations per tick (native_gate_runtime_ids_rows, diagnostic, set mode): every shared allocation
 * after the seal adds its caller key to the open row; the gate boundary closes it with the tick and next ID:
 *   RUNTIME_IDS_ROW index= tick= next= count= first= last= threads= seq= sum= keys= [keys_other= head= tail=]
 * A tick without a shared allocation has no row. Two clients' rows part at the tick and name the key;
 * RUNTIME_IDS_CALLER key= is its stack. */
static int rid_rows_on;
static rid_row_t rid_row_open, rid_row_ring[RID_ROW_RING];
static volatile LONG64 rid_rows;
/* Under rid_callers_lock: one shared allocation into the open row. */
static void rid_row_add(rid_row_t *r, uint32_t key, unsigned thread, uint32_t slot) {
    if (!r->count) {
        r->first = slot;
    }
    r->last = slot;
    ++r->count;
    ++r->threads[thread < 3u ? thread : 2u];
    if (r->count <= RID_ROW_ENDS) {
        r->head[r->count - 1u] = key;
    }
    r->tail[(r->count - 1u) % RID_ROW_ENDS] = key;
    r->seq = lockstep_mix(r->seq ^ key);
    r->sum += lockstep_mix(key);
    for (unsigned i = 0; i < r->keys; i++) {
        if (r->key[i] == key) {
            ++r->key_count[i];
            return;
        }
    }
    if (r->keys < RID_ROW_KEYS) {
        r->key[r->keys] = key;
        r->key_count[r->keys] = 1;
        ++r->keys;
    } else {
        ++r->other;
    }
}
__attribute__((unused)) static void rid_row_note(uint64_t hash, unsigned thread, unsigned route,
                                                 uint64_t id) {
    if (!rid_rows_on || !rid_sealed || route != RID_ROUTE_SHARED) {
        return;
    }
    AcquireSRWLockExclusive(&rid_callers_lock);
    rid_row_add(&rid_row_open, (uint32_t)hash, thread, (uint32_t)id & 0x1ffffffu);
    ReleaseSRWLockExclusive(&rid_callers_lock);
}
/* At the gate boundary: the open row, if any, goes to the ring with the tick and the next ID. */
static void rid_row_close(uint64_t tick, uint64_t next) {
    if (!rid_rows_on) {
        return;
    }
    AcquireSRWLockExclusive(&rid_callers_lock);
    rid_row_t r = rid_row_open;
    memset(&rid_row_open, 0, sizeof(rid_row_open));
    ReleaseSRWLockExclusive(&rid_callers_lock);
    if (!r.count) {
        return;
    }
    r.tick = tick;
    r.next = next;
    for (unsigned i = 1; i < r.keys; i++) {
        for (unsigned j = i; j > 0 && r.key[j - 1] > r.key[j]; j--) { /* by key */
            uint32_t k = r.key[j];
            r.key[j] = r.key[j - 1];
            r.key[j - 1] = k;
            k = r.key_count[j];
            r.key_count[j] = r.key_count[j - 1];
            r.key_count[j - 1] = k;
        }
    }
    const LONG64 index = InterlockedIncrement64(&rid_rows) - 1;
    rid_row_ring[(uint64_t)index % RID_ROW_RING] = r;
}
/* With set mode, before the seal. */
__attribute__((unused)) static int rid_rows_arm(void) {
    if (rid_rows_on) {
        return 1;
    }
    if (rid_mode != RID_SET || rid_sealed) {
        return 0;
    }
    memset(&rid_row_open, 0, sizeof(rid_row_open));
    rid_rows = 0;
    rid_rows_on = 1;
    return 1;
}
__attribute__((unused)) static int rid_row(uint64_t index, char *out, size_t capacity) {
    const LONG64 count = InterlockedCompareExchange64(&rid_rows, 0, 0);
    status_row row = status_begin(out, capacity);
    if ((LONG64)index >= count) {
        return 0;
    }
    if (count > (LONG64)RID_ROW_RING && index < (uint64_t)(count - (LONG64)RID_ROW_RING)) {
        status_u64(&row, "index", index);
        status_text(&row, "evicted", "1");
        return status_end(&row);
    }
    const rid_row_t *r = &rid_row_ring[index % RID_ROW_RING];
    status_u64(&row, "index", index);
    status_u64(&row, "tick", r->tick);
    status_hex64(&row, "next", r->next);
    status_uint(&row, "count", r->count);
    status_hex(&row, "first", r->first);
    status_hex(&row, "last", r->last);
    status_key(&row, "threads");
    status_append_uint(&row, r->threads[0]);
    status_append_text(&row, "/");
    status_append_uint(&row, r->threads[1]);
    status_append_text(&row, "/");
    status_append_uint(&row, r->threads[2]);
    status_hex64(&row, "seq", r->seq);
    status_hex64(&row, "sum", r->sum);
    status_key(&row, "keys");
    for (unsigned i = 0; status_fits(&row) && i < r->keys; i++) {
        status_append_text(&row, i ? "," : "");
        status_append_hex_digits(&row, r->key[i], 8);
        status_append_text(&row, ":");
        status_append_uint(&row, r->key_count[i]);
    }
    if (status_fits(&row) && r->other) {
        const unsigned ends = r->count < RID_ROW_ENDS ? r->count : RID_ROW_ENDS;
        status_uint(&row, "keys_other", r->other);
        status_key(&row, "head");
        for (unsigned i = 0; status_fits(&row) && i < ends; i++) {
            status_append_text(&row, i ? "," : "");
            status_append_hex_digits(&row, r->head[i], 8);
        }
        status_key(&row, "tail");
        for (unsigned i = 0; status_fits(&row) && i < ends; i++) {
            status_append_text(&row, i ? "," : "");
            status_append_hex_digits(&row, r->tail[(r->count - ends + i) % RID_ROW_ENDS], 8);
        }
    }
    return status_end(&row);
}
static uint64_t rid_note_caller_cue(const uint32_t *frames, unsigned count, unsigned route, unsigned thread,
                                    const char *cue) {
    uint32_t row[RID_FRAMES];
    memset(row, 0, sizeof(row));
    memcpy(row, frames, (count < RID_FRAMES ? count : RID_FRAMES) * sizeof(*row));
    return rid_caller_add_cue_hash(row, rid_sealed ? 1u : 0u, thread, route, cue);
}
__attribute__((unused)) static void rid_note_caller(const uint32_t *frames, unsigned count, unsigned route,
                                                    unsigned thread) {
    (void)rid_note_caller_cue(frames, count, route, thread, NULL);
}
#ifdef RID_SETATT_CUE
/* A diagnostic build (-DRID_SETATT_CUE): an allocation under SetAttention's handler is counted apart by the
 * class (vtable RVA) and the new level of the object whose attention changed (cue=att_<vtable>_<level>). */
static void rid_setatt_cue(const uint32_t *frames, unsigned count, char *cue) {
    unsigned i = 0;
    while (i < count && frames[i] != RID_SETATT_HANDLER_RET) {
        ++i;
    }
    if (i == count) {
        return;
    }
    unsigned char *object = (unsigned char *)rid_setatt_object();
    uintptr_t vt = 0;
    int level = -1;
    if (!object || !read_local(object, &vt, 8)) {
        return;
    }
    if (!x4_component_read_attention_at(object, &level, 4)) {
        level = -1;
    }
    snprintf(cue, RID_CUE, "att_%x_%d", (unsigned)(X4R(vt)), level);
}
#endif
/* A stack that creates an MD cue instance (the first two frames). */
static int rid_is_cue(const uint32_t *frames, unsigned count) {
    return count >= 2 && frames[0] == RID_CUE_HANDLER && frames[1] == RID_CUE_CREATE;
}
/* ...an AI script context. */
__attribute__((unused)) static int rid_is_ai(const uint32_t *frames, unsigned count) {
    return count >= 2 && frames[0] == RID_CUE_HANDLER && frames[1] == RID_AI_CREATE;
}
