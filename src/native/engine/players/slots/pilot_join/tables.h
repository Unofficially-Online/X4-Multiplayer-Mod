/* Pilot join, part: the stock scalars, the rings, the stores and the pilot_state text (R3, R4). */

static uint64_t pjoin_stock_scalars[16];
static void pjoin_stock_pack(void) {
    uint64_t *v = pjoin_stock_scalars;
    memset(pjoin_stock_scalars, 0, sizeof(pjoin_stock_scalars));
    v[0] = pstk_flight;
    v[1] = pstk_flight_known;
    v[2] = pstk_cursor_tick;
    v[3] = pstk_frame_tick;
    v[4] = pstk_frame_hash;
    v[5] = pstk_aim_tick;
    v[6] = (uint64_t)pstk_aim_steer_replay | ((uint64_t)(pstk_aim_valid_replay != 0) << 8);
    v[7] = pstk_capture_start;
    v[8] = pstk_first_apply;
}
static void pjoin_stock_unpack(void) {
    const uint64_t *v = pjoin_stock_scalars;
    pstk_flight = (unsigned)v[0];
    pstk_flight_known = (unsigned)v[1];
    pstk_cursor_tick = v[2];
    pstk_frame_tick = v[3];
    pstk_frame_hash = v[4];
    pstk_aim_tick = v[5];
    pstk_aim_steer_replay = (unsigned char)v[6];
    pstk_aim_valid_replay = (int)((v[6] >> 8) & 1u);
    pstk_capture_start = v[7];
    pstk_first_apply = v[8];
}
static pstk_staged pjoin_pstk_ring[PILOT_SLOTS][PSTK_RING];
static pilot_staged pjoin_pilot_ring[PILOT_RING];
/* pilot_stock's rings and tables: in its Rust build they are Rust state whose address an accessor answers (no
 * constant for the table below): entries 1..8 start empty there; pjoin_held_bind fills them before use. */
#ifndef X4MP_RUST_PILOT_STOCK
#define PJOIN_STOCK(table) (table)
#define pjoin_held_bind() ((void)0)
#else
#define PJOIN_STOCK(table) NULL
#endif
/* The blobs, in a fixed order. The rings are copies filtered to apply ticks after T (pjoin_rings_pack). */
static pjoin_blob pjoin_blobs[] = {{"stock", pjoin_stock_scalars, sizeof(pjoin_stock_scalars)},
                                   {"frames", PJOIN_STOCK(pstk_slot_frames), sizeof(pstk_slot_frames)},
                                   {"held_states", PJOIN_STOCK(pstk_held_states), sizeof(pstk_held_states)},
                                   {"held_ranges", PJOIN_STOCK(pstk_held_ranges), sizeof(pstk_held_ranges)},
                                   {"fire_tick", PJOIN_STOCK(pstk_fire_tick), sizeof(pstk_fire_tick)},
                                   {"fire_on", PJOIN_STOCK(pstk_fire_on), sizeof(pstk_fire_on)},
                                   {"fire2_on", PJOIN_STOCK(pstk_fire2_on), sizeof(pstk_fire2_on)},
                                   {"aim", PJOIN_STOCK(pstk_aim_replay), sizeof(pstk_aim_replay)},
                                   {"cursor", PJOIN_STOCK(pstk_cursor_replay), sizeof(pstk_cursor_replay)},
                                   {"view_state", (void *)pview_state, sizeof(pview_state)},
                                   {"view_target", pview_target_replay, sizeof(pview_target_replay)},
                                   {"view_tick", pview_target_tick, sizeof(pview_target_tick)},
                                   {"seat_flags", pjoin_seat_flags, sizeof(pjoin_seat_flags)},
                                   {"pk_fields", pjoin_pk_fields, sizeof(pjoin_pk_fields)},
                                   {"pctl", pjoin_pctl, sizeof(pjoin_pctl)}};
#define PJOIN_BLOBS (sizeof(pjoin_blobs) / sizeof(*pjoin_blobs))
#ifdef X4MP_RUST_PILOT_STOCK
static void pjoin_held_bind(void) {
    pjoin_blobs[1].data = pstk_slot_frames;
    pjoin_blobs[2].data = pstk_held_states;
    pjoin_blobs[3].data = pstk_held_ranges;
    pjoin_blobs[4].data = pstk_fire_tick;
    pjoin_blobs[5].data = pstk_fire_on;
    pjoin_blobs[6].data = pstk_fire2_on;
    pjoin_blobs[7].data = pstk_aim_replay;
    pjoin_blobs[8].data = pstk_cursor_replay;
}
#endif
static void pjoin_rings_pack(uint64_t t) {
    memset(pjoin_pstk_ring, 0, sizeof(pjoin_pstk_ring));
    memset(pjoin_pilot_ring, 0, sizeof(pjoin_pilot_ring));
    for (unsigned k = 0; k < PILOT_SLOTS; k++) {
        for (unsigned i = 0; i < PSTK_RING; i++) {
            if (pstk_ring[k][i].present && pstk_ring[k][i].tick > t) {
                pjoin_pstk_ring[k][i] = pstk_ring[k][i];
            }
        }
    }
    for (unsigned i = 0; i < PILOT_RING; i++) {
        if (pilot_ring[i].present && pilot_ring[i].tick > t) {
            pjoin_pilot_ring[i] = pilot_ring[i];
        }
    }
}
/* Every byte as two hex digits; -1 when it does not fit. */
static int pjoin_hex_raw(char *out, size_t capacity, int n, const unsigned char *data, size_t size) {
    static const char hex[] = "0123456789abcdef";
    if (n < 0 || (size_t)n + 2 * size >= capacity) {
        return -1;
    }
    for (size_t i = 0; i < size; i++) {
        out[n++] = hex[data[i] >> 4];
        out[n++] = hex[data[i] & 15];
    }
    out[n] = 0;
    return n;
}
/* Blob bytes that are all zero are written as "<name>=0" (most rings and frames are sparse). */
static int pjoin_hex_put(char *out, size_t capacity, int n, const unsigned char *data, size_t size) {
    size_t used = 0;
    while (used < size && !data[used]) {
        used++;
    }
    if (used == size) {
        return n + snprintf(out + n, capacity - (size_t)n, "0");
    }
    return pjoin_hex_raw(out, capacity, n, data, size);
}
/* players/slots/pilot_join_modules.h (R5, after presentation/ui/replay/ui_replay.h): the per-slot modules'
 * state at T. */
static int pjoin_m5_put(char *out, size_t capacity, int n, uint64_t t);
static void pjoin_m5_reset(void);
static int pjoin_m5_get(const char *name, size_t length, const char *value, size_t chars);
static int pjoin_m5_complete(uint64_t t);
static int pjoin_m5_check(void);
static int pjoin_m5_adopt_ships(void);
static void pjoin_m5_apply(void);
static uint32_t pjoin_m5_foot_state(void); /* slot 1's foot state at T as m5 carried it */
/* A seat's store holds X4's control banks (pslot_store_init: the image-base regions of PSLOT_CLASSES, in
 * table order); a region marked pointer (environment_zone: the zone d95180 compares) is a process address,
 * which travels as the zone's portable ID (a raw pointer once crashed the joiner).
 * to_portable 1: pointer -> portable (the saver); 0: back to the joiner's object (its find). 0 on a pointer
 * without a portable ID or a portable ID without an object here. */
static int pjoin_store_pointers(unsigned char *store, unsigned length, int to_portable) {
    unsigned n = 0;
    for (unsigned i = 0; i < VPL_REGION_COUNT; i++) {
        const vpl_region *r = &vpl_regions[i];
        if (r->base != VPL_BASE_IMAGE || !(PSLOT_CLASSES >> r->cls & 1u)) {
            continue;
        }
        if (n + r->size > length) {
            return 0;
        }
        if (r->pointer && r->size == 8) {
            uint64_t v = 0;
            memcpy(&v, store + n, 8);
            if (v) {
                if (to_portable) {
                    uint64_t runtime = 0;
                    if (!read_local((unsigned char *)(uintptr_t)v + 8, &runtime, 8) ||
                        !(v = world_identity_portable(runtime))) {
                        return 0;
                    }
                } else {
                    const uint64_t runtime = (v & CREATED_BIT) ? created_runtime_of(v) : pilot_reverse(v);
                    void *object = runtime && pdeath_find ? pdeath_find(pdeath_map, runtime, 4) : NULL;
                    if (!object) {
                        return 0;
                    }
                    /* environment_zone is an XLib::SharedPtr<U::Zone>; acquire an owned reference for the
                     * joiner's store and refuse to resurrect a component already queued on ReleaseList (state 3). */
                    {
                        LONG state = 0;
                        if (read_local((unsigned char *)object + 0x44, &state, 4)) {
                            if (state == 3) {
                                return 0;
                            }
                            if (state == 1 || state == 2) {
                                InterlockedCompareExchange((volatile LONG *)((unsigned char *)object + 0x44), 2, 1);
                                InterlockedIncrement((volatile LONG *)((unsigned char *)object + 0x40));
                            }
                        }
                    }
                    v = (uint64_t)(uintptr_t)object;
                }
            }
            memcpy(store + n, &v, 8);
        }
        n += r->size;
    }
    return n == length;
}
/* gate.pilot_join_state() on a saver in frame T: every blob (the stores per seated slot after them). 0 when
 * it does not fit. */
static int pjoin_tables_state(char *out, size_t capacity, uint64_t t) {
    pjoin_held_bind();
    pjoin_stock_pack();
    pjoin_rings_pack(t);
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        pjoin_seat_pack(k);
    }
    pjoin_pk_pack();
    pjoin_pctl_pack();
    if (!pjoin_ofd_pack()) {
        return 0;
    }
    int n = snprintf(out, capacity, "v1/t%llx", (unsigned long long)t);
    for (unsigned b = 0; n > 0 && (size_t)n < capacity && b < PJOIN_BLOBS; b++) {
        n += snprintf(out + n, capacity - (size_t)n, "|%s=", pjoin_blobs[b].name);
        if (n <= 0 || (size_t)n >= capacity ||
            (n = pjoin_hex_put(out, capacity, n, pjoin_blobs[b].data, pjoin_blobs[b].size)) < 0) {
            return 0;
        }
    }
    /* The rings sparsely: one entry per present index (srK_I for slot K's stock ring, prI for the pilot
     * ring). */
    for (unsigned k = 0; n > 0 && (size_t)n < capacity && k < PILOT_SLOTS; k++) {
        for (unsigned i = 0; n > 0 && (size_t)n < capacity && i < PSTK_RING; i++) {
            if (!pjoin_pstk_ring[k][i].present) {
                continue;
            }
            n += snprintf(out + n, capacity - (size_t)n, "|sr%u_%u=", k, i);
            if (n <= 0 || (size_t)n >= capacity ||
                (n = pjoin_hex_put(out, capacity, n, (const unsigned char *)&pjoin_pstk_ring[k][i],
                                   sizeof(pstk_staged))) < 0) {
                return 0;
            }
        }
    }
    for (unsigned i = 0; n > 0 && (size_t)n < capacity && i < PILOT_RING; i++) {
        if (!pjoin_pilot_ring[i].present) {
            continue;
        }
        n += snprintf(out + n, capacity - (size_t)n, "|pr%u=", i);
        if (n <= 0 || (size_t)n >= capacity ||
            (n = pjoin_hex_put(out, capacity, n, (const unsigned char *)&pjoin_pilot_ring[i],
                               sizeof(pilot_staged))) < 0) {
            return 0;
        }
    }
    for (unsigned k = 2; n > 0 && (size_t)n < capacity && k <= PILOT_SLOTS; k++) {
        if (!(pslot_mask >> (k - 1) & 1u) || !pslots[k].player || !pslots[k].length ||
            pslots[k].length > VPL_BLOCK_MAX) {
            continue;
        }
        static unsigned char portable[VPL_BLOCK_MAX];
        memcpy(portable, pslots[k].store, pslots[k].length);
        if (!pjoin_store_pointers(portable, pslots[k].length, 1)) {
            return 0;
        }
        n += snprintf(out + n, capacity - (size_t)n, "|store%u=", k);
        if (n <= 0 || (size_t)n >= capacity ||
            (n = pjoin_hex_put(out, capacity, n, portable, pslots[k].length)) < 0) {
            return 0;
        }
    }
    for (unsigned k = 2; pslot_first_stores && n > 0 && (size_t)n < capacity && k <= PILOT_SLOTS;
         k++) { /* native_gate_pilot_first_stores */
        if (!(pslot_mask >> (k - 1) & 1u) || !pslots[k].first_length ||
            pslots[k].first_length > VPL_BLOCK_MAX) {
            continue;
        }
        static unsigned char portable[VPL_BLOCK_MAX];
        memcpy(portable, pslots[k].first, pslots[k].first_length);
        if (!pjoin_store_pointers(portable, pslots[k].first_length, 1)) {
            return 0;
        }
        n += snprintf(out + n, capacity - (size_t)n, "|first%u=", k);
        if (n <= 0 || (size_t)n >= capacity ||
            (n = pjoin_hex_put(out, capacity, n, portable, pslots[k].first_length)) < 0) {
            return 0;
        }
    }
    for (unsigned k = 2; n > 0 && (size_t)n < capacity && k <= PILOT_SLOTS; k++) {
        if (!pjoin_ofd_count[k] || pjoin_ofd_count[k] > PJOIN_OFD_MAX) {
            continue;
        }
        n += snprintf(out + n, capacity - (size_t)n, "|ofd%u=", k);
        if (n <= 0 || (size_t)n >= capacity ||
            (n = pjoin_hex_raw(out, capacity, n, (const unsigned char *)pjoin_ofd[k],
                               pjoin_ofd_count[k] * sizeof(pjoin_ofd_entry))) < 0) {
            return 0;
        }
    }
    if (n > 0 && (size_t)n < capacity && (n = pjoin_m5_put(out, capacity, n, t)) < 0) {
        return 0; /* R5 */
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}
__attribute__((unused)) static int pjoin_hex_get(const char *hex, size_t chars, unsigned char *data,
                                                 size_t size) {
    if (chars == 1 && hex[0] == '0') {
        memset(data, 0, size);
        return 1;
    }
    if (chars != 2 * size) {
        return 0;
    }
    for (size_t i = 0; i < size; i++) {
        unsigned v = 0;
        for (int j = 0; j < 2; j++) {
            char c = hex[2 * i + j];
            v <<= 4;
            if (c >= '0' && c <= '9') {
                v |= (unsigned)(c - '0');
            } else if (c >= 'a' && c <= 'f') {
                v |= (unsigned)(c - 'a' + 10);
            } else {
                return 0;
            }
        }
        data[i] = (unsigned char)v;
    }
    return 1;
}
/* A joiner (R3, R4): the text back into staging; applied by pjoin_tables_apply once the seats exist. 1
 * parsed, every blob present once with its exact size; 0 refused (pjoin_resume_why). */
static uint64_t pjoin_tables_t;
static unsigned char pjoin_store_rx[PILOT_SLOTS + 1][VPL_BLOCK_MAX],
        pjoin_first_rx[PILOT_SLOTS + 1][VPL_BLOCK_MAX];
static unsigned pjoin_store_rx_len[PILOT_SLOTS + 1], pjoin_first_rx_len[PILOT_SLOTS + 1];
static int pjoin_tables_parse(const char *text) {
    pjoin_held_bind();
    unsigned long long t = 0;
    int used = 0, r5 = 0;
    unsigned seen = 0;
    memset(pjoin_store_rx_len, 0, sizeof(pjoin_store_rx_len));
    memset(pjoin_first_rx_len, 0, sizeof(pjoin_first_rx_len));
    memset(pjoin_ofd_rx_count, 0, sizeof(pjoin_ofd_rx_count));
    memset(pjoin_pstk_ring, 0, sizeof(pjoin_pstk_ring));
    memset(pjoin_pilot_ring, 0, sizeof(pjoin_pilot_ring));
    pjoin_m5_reset();
    if (!text || sscanf(text, "v1/t%llx%n", &t, &used) != 1) {
        pjoin_resume_why = "state_head";
        return 0;
    }
    text += used;
    while (*text == '|') {
        const char *name = ++text, *eq = strchr(text, '=');
        if (!eq) {
            pjoin_resume_why = "state_entry";
            return 0;
        }
        const char *value = eq + 1, *end = strchr(value, '|');
        if (!end) {
            end = value + strlen(value);
        }
        unsigned b = 0;
        for (; b < PJOIN_BLOBS; b++) {
            if ((size_t)(eq - name) == strlen(pjoin_blobs[b].name) &&
                !memcmp(name, pjoin_blobs[b].name, (size_t)(eq - name))) {
                break;
            }
        }
        if (b < PJOIN_BLOBS) {
            if (seen >> b & 1u ||
                !pjoin_hex_get(value, (size_t)(end - value), pjoin_blobs[b].data, pjoin_blobs[b].size)) {
                pjoin_resume_why = "state_blob";
                return 0;
            }
            seen |= 1u << b;
        } else if (name[0] == 's' && name[1] == 'r') {
            unsigned k = 0, i = 0;
            if (sscanf(name, "sr%u_%u=", &k, &i) != 2 || k >= PILOT_SLOTS || i >= PSTK_RING ||
                pjoin_pstk_ring[k][i].present ||
                !pjoin_hex_get(value, (size_t)(end - value), (unsigned char *)&pjoin_pstk_ring[k][i],
                               sizeof(pstk_staged)) ||
                !pjoin_pstk_ring[k][i].present) {
                pjoin_resume_why = "state_ring";
                return 0;
            }
        } else if (name[0] == 'p' && name[1] == 'r') {
            unsigned i = 0;
            if (sscanf(name, "pr%u=", &i) != 1 || i >= PILOT_RING || pjoin_pilot_ring[i].present ||
                !pjoin_hex_get(value, (size_t)(end - value), (unsigned char *)&pjoin_pilot_ring[i],
                               sizeof(pilot_staged)) ||
                !pjoin_pilot_ring[i].present) {
                pjoin_resume_why = "state_ring";
                return 0;
            }
        } else if ((r5 = pjoin_m5_get(name, (size_t)(eq - name), value, (size_t)(end - value))) >= 0) {
            if (!r5) {
                return 0;
            }
        } else if (!strncmp(name, "first", 5)) { /* native_gate_pilot_first_stores: a slot's first store */
            unsigned k = 0;
            if (sscanf(name, "first%u=", &k) != 1 || k < 2 || k > PILOT_SLOTS || pjoin_first_rx_len[k] ||
                (end - value) % 2 || (size_t)(end - value) / 2 > VPL_BLOCK_MAX || !(end - value) ||
                !pjoin_hex_get(value, (size_t)(end - value), pjoin_first_rx[k], (size_t)(end - value) / 2)) {
                pjoin_resume_why = "state_first";
                return 0;
            }
            pjoin_first_rx_len[k] = (unsigned)(end - value) / 2;
        } else if (eq - name >= 3 && !memcmp(name, "ofd", 3)) {
            unsigned k = 0;
            int valid = eq > name + 3;
            for (const char *p = name + 3; p < eq; p++) {
                if (*p < '0' || *p > '9' || k > PILOT_SLOTS) {
                    valid = 0;
                    break;
                }
                k = k * 10u + (unsigned)(*p - '0');
            }
            const size_t chars = (size_t)(end - value);
            if (!valid || k < 2 || k > PILOT_SLOTS || pjoin_ofd_rx_count[k] || !chars ||
                chars % (2 * sizeof(pjoin_ofd_entry)) ||
                chars / (2 * sizeof(pjoin_ofd_entry)) > PJOIN_OFD_MAX ||
                !pjoin_hex_get(value, chars, (unsigned char *)pjoin_ofd_rx[k], chars / 2)) {
                pjoin_resume_why = "state_ofd";
                return 0;
            }
            pjoin_ofd_rx_count[k] = (unsigned)(chars / (2 * sizeof(pjoin_ofd_entry)));
        } else {
            unsigned k = 0;
            if (sscanf(name, "store%u=", &k) != 1 || k < 2 || k > PILOT_SLOTS || pjoin_store_rx_len[k] ||
                (end - value) % 2 || (size_t)(end - value) / 2 > VPL_BLOCK_MAX || !(end - value) ||
                !pjoin_hex_get(value, (size_t)(end - value), pjoin_store_rx[k], (size_t)(end - value) / 2)) {
                pjoin_resume_why = "state_store";
                return 0;
            }
            pjoin_store_rx_len[k] = (unsigned)(end - value) / 2;
        }
        text = end;
    }
    if (*text || seen != (1u << PJOIN_BLOBS) - 1u) {
        pjoin_resume_why = "state_missing";
        return 0;
    }
    if (!pjoin_m5_complete(t)) {
        return 0;
    }
    pjoin_tables_t = t;
    return 1;
}
