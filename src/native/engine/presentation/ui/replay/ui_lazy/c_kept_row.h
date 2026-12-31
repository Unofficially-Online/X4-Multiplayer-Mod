/* UI lazy, kept C part of status.h (the Rust build includes it too): UI_LAZY_ROW i from the ring. */
/* Row index of the ring as text, or "index= evicted=1 next=" with the oldest that is still there; 0 not yet. */
static int ul_row(uint64_t index, char *out, size_t cap) {
    LONG64 count = InterlockedCompareExchange64(&ul_rows, 0, 0);
    status_row row = status_begin(out, cap);
    if (!ul_ring || (LONG64)index >= count) {
        return 0;
    }
    if (count > (LONG64)UL_RING && index < (uint64_t)(count - (LONG64)UL_RING)) {
        status_u64(&row, "index", index);
        status_text(&row, "evicted", "1");
        status_u64(&row, "next", (uint64_t)(count - (LONG64)UL_RING));
        return status_end(&row);
    }
    const ul_row_t *r = &ul_ring[index % UL_RING];
    if (InterlockedCompareExchange64((volatile LONG64 *)&r->ready, 0, 0) != (LONG64)index) {
        return 0;
    }
    static const char *const classes[3] = {"saved", "created", "none"};
    status_u64(&row, "index", index);
    status_u64(&row, "tick", r->tick);
    status_text(&row, "target", ul_targets[r->target < UL_TARGETS ? r->target : 0].name);
    status_text(&row, "class", classes[r->klass < 3 ? r->klass : 2]);
    status_hex64(&row, "key", r->key);
    status_uint(&row, "lua", r->lua);
    status_uint(&row, "blocked", r->blocked);
    status_hex_u64(&row, "a1", r->a1);
    status_hex_u64(&row, "a2", r->a2);
    status_hex64(&row, "state", r->state);
    status_key(&row, "chain");
    status_append_hex_digits(&row, r->chain[0], 8);
    status_append_text(&row, ",");
    status_append_hex_digits(&row, r->chain[1], 8);
    status_append_text(&row, ",");
    status_append_hex_digits(&row, r->chain[2], 8);
    status_append_text(&row, ",");
    status_append_hex_digits(&row, r->chain[3], 8);
    status_append_text(&row, ",");
    status_append_hex_digits(&row, r->chain[4], 8);
    status_append_text(&row, ",");
    status_append_hex_digits(&row, r->chain[5], 8);
    status_uint(&row, "other", r->other);
    return status_end(&row);
}
