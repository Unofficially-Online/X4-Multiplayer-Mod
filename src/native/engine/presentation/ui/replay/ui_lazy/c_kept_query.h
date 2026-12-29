/* UI lazy, kept C part of query.h (the Rust build includes it too): who asks (the stack walk), the rows'
 * ring writes and the container state they record. Needs: x4/unwind.h, the ring (c_shared_ring.h). */

/* An address's RVA in the image, ffffffff outside it. */
static uint32_t ul_rva(const void *p) {
    const unsigned char *q = p;
    return q >= image && q < X4P(0x6fa9000) ? (uint32_t)(X4R(q)) : 0xffffffffu;
}
/* The Lua runtime somewhere above us; the image frames go to chain. */
static int ul_lua_in(void *const *frames, USHORT n) {
    for (USHORT j = 0; j < n; j++) {
        if ((uintptr_t)frames[j] >= ul_lua_base && (uintptr_t)frames[j] < ul_lua_end) {
            return 1;
        }
    }
    return 0;
}
/* Keep six frames for the row but inspect every image frame below the first Lua frame. */
static int ul_stack_from_lua(uint32_t *chain, int *display) {
    *display = 0;
    void *frames[48];
    USHORT n = unwind_capture(1, 48, frames, NULL);
    int lua = 0;
    unsigned k = 0;
    for (unsigned i = 0; i < UL_CHAIN; i++) {
        chain[i] = 0xffffffffu;
    }
    for (USHORT j = 0; j < n; j++) {
        uintptr_t a = (uintptr_t)frames[j];
        if (a >= ul_lua_base && a < ul_lua_end) {
            lua = 1;
            break;
        }
        uint32_t rva = ul_rva(frames[j]);
        if (rva == 0xffffffffu) {
            continue;
        }
        if (!*display && rva >= 0xdb8580u && rva < 0xe1c019u && ul_display_rva(rva)) {
            *display = 1;
        }
        if (k < UL_CHAIN) {
            chain[k++] = rva;
        }
    }
    if (unwind_compare_on) {   /* native_gate_unwind_compare */
        void *old[48];
        const USHORT m = RtlCaptureStackBackTrace(0, 48, old, NULL);
        unwind_compare_note(UNWIND_TEST_UI_LUA, n + 1 > m, (uint32_t)ul_lua_in(old, m), (uint32_t)lua,
                            stats.issued);
    }
    return lua;
}

/* ---- Rows ---- */

/* One UI_LAZY_ROW: tick, target, the container's portable key, the chain, the arguments and the state. */
static void ul_record(unsigned target, const void *container, const uint32_t *chain, int blocked, int lua,
                      uint64_t a1, uint64_t a2, uint64_t state) {
    uint64_t runtime = 0, key = 0;
    unsigned klass = WORLD_KEY_NONE;
    if (container && read_local((const unsigned char *)container + 8, &runtime, 8) && runtime) {
        key = world_identity_key(runtime, &klass);
    }
    if (!key && lua && target != UL_NOTE) {   /* a waiting build has no key of its own */
        ++ul_unmapped;
    }
    if (!ul_ring) {
        return;
    }
    LONG64 index = InterlockedIncrement64(&ul_rows) - 1;
    ul_row_t *r = &ul_ring[(uint64_t)index % UL_RING];
    InterlockedExchange64(&r->ready, -1);
    r->tick = stats.issued;
    r->key = key;
    memcpy(r->chain, chain, sizeof(r->chain));
    r->target = (uint8_t)target;
    r->klass = (uint8_t)klass;
    r->blocked = (uint8_t)blocked;
    r->lua = (uint8_t)lua;
    r->a1 = a1;
    r->a2 = a2;
    r->state = state;
    r->other = GetCurrentThreadId() != ui_thread;
    InterlockedExchange64(&r->ready, index);
}
/* The container's state that decides the call's work, for the rows: the time it was last brought to, the next
 * trade update, the wares a waiting build's note holds, the wares in the table of its needs (all bits: none) with the
 * table's byte "up to date" above them, the money its production needs as it is kept, a ship's orders with the
 * current one's place above them, a container's reservations, or the cached unit total and its pending flag. */
static uint64_t ul_state_of(unsigned target, const void *container) {
    const unsigned char *c = container;
    uint64_t v = 0;
    uint32_t total = 0;
    uint8_t pending = 0;
    if (!c) {
        return 0;
    }
    if (target == UL_CARGO) {
        read_local(c + 0xa18, &v, 8);
    } else if (target == UL_TRADE) {
        read_local(c + 0x928, &v, 8);
    } else if (target == UL_BUILD) {
        read_local(c + 0xa58, &v, 8);
    } else if (target == UL_MAP) {
        v = 0;
    } else if (target == UL_NOTE) {
        const unsigned char *note = NULL;
        if (read_local(c + 0x340, &note, 8) && note) {
            read_local(note + 0x28, &v, 8);
        }
    } else if (target == UL_NEED) {
        const unsigned char *table = NULL;
        if (!read_local(c + X4_OFF_CONTAINER_NEEDS, &table, 8) || !table) {
            return UINT64_MAX;
        }
        read_local(table + X4_OFF_WARE_AMOUNTS_COUNT, &v, 8);
        read_local(c + X4_OFF_CONTAINER_NEEDS_CURRENT, &pending, 1);
        v |= (uint64_t)pending << 32;
    } else if (target == UL_MONEY) {
        read_local(c + X4_OFF_CONTAINER_PRODUCTION_MONEY, &v, 8);
    } else if (target == UL_ORDERS) {
        uint64_t orders[2] = {0, 0}, current = 0;
        read_local(c + X4_OFF_CONTROLLABLE_ORDERS, orders, 16);
        read_local(c + X4_OFF_CONTROLLABLE_CURRENT_ORDER_INDEX, &current, 8);
        v = (uint32_t)((orders[1] - orders[0]) >> 3) | current << 32;
    } else if (target >= UL_RESERVED) {
        uint64_t list[2] = {0, 0};
        read_local(c + UL_RESERVED_LIST, list, sizeof(list));
        v = (list[1] - list[0]) / UL_RESERVED_ENTRY;
    } else {
        read_local(c + 0x680, &total, 4);
        read_local(c + 0x684, &pending, 1);
        v = total | ((uint64_t)pending << 32);
    }
    return v;
}
