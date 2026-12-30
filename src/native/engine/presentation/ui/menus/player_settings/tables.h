/* Player settings, part: the slots' factions and tables, filled in the pass the same on every
 * client; the ;P receipt, the state rows and the PLAYER_SETTINGS row. */

/* ---- Slots: their factions and tables, in the pass, the same on every client ---- */

/* Slot k's table from X4's player's own fields, the saved bytes while a scope holds a slot's values in them:
 * the regions as they are, the ware vector rebuilt through X4's own push_back, the rest of the block zero. */
static int pss_fill(unsigned k) {
    pss_slot_t *s = &pss_slots[k];
    if (!pss_player()) {
        return 0;
    }
    memset(s->values, 0, PSS_BLOCK);
    for (unsigned r = 0; r < PSS_REGIONS; r++) {
        if (r != PSS_R_WARES) {
            memcpy(s->values + pss_regions[r].at, pss_canonical(pss_regions[r].at), pss_regions[r].size);
        }
    }
    unsigned char *vec = s->values + PSS_AT_WARES;
    uint64_t four = 4;
    memcpy(vec + 0x20, &four, 8); /* empty, inline */
    const unsigned char *own = pss_canonical(PSS_AT_WARES);
    uint64_t cap = 0, size = pss_vec_size(own);
    memcpy(&cap, own + 0x20, 8);
    const unsigned char *data = cap == 4 ? own : (const unsigned char *)pss_load_ptr(own);
    for (uint64_t i = 0; i < size && data; i++) {
        void *ware = pss_load_ptr(data + 8 * i);
        pss_fn.push_back(vec, &ware);
        InterlockedIncrement64(&pss_fill_wares);
    }
    s->filled = 1;
    InterlockedIncrement64(&pss_fills);
    return 1;
}
/* Each slot's faction now, and its table filled when the faction is first known. */
static void pss_refresh(void) {
    void *player = pss_true_player_faction();
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        pss_slot_t *s = &pss_slots[k];
        void *f = k <= pilot_slot_count ? uitrade_slot_faction(k) : NULL;
        s->faction = f;
        if (f && f != player && !s->filled) {
            pss_fill(k);
        }
        s->used = f && f != player && s->filled;
    }
}

/* ---- Receipt, state, status ---- */

/* ;P<k>:<flags>.<level>.<wares>.<paint>.<clothing>.<logo>,.. for slots 2..N, x when not in use: a slot's own
 * values only. */
static int pss_frame_text(char *out, size_t capacity) {
    int n = snprintf(out, capacity, ";P");
    for (unsigned k = 2; k <= pilot_slot_count && k <= PILOT_SLOTS && n > 0 && (size_t)n < capacity; k++) {
        pss_slot_t *s = &pss_slots[k];
        if (!s->used) {
            n += snprintf(out + n, capacity - (size_t)n, "%s%u:x", k > 2 ? "," : "", k);
            continue;
        }
        const unsigned char *v = s->values;
        uint32_t level;
        memcpy(&level, v + PSS_AT_LEVEL, 4);
        char paint[PSS_ID_MAX], cloth[PSS_ID_MAX], logo[160];
        unsigned personal = 0;
        pss_theme_id(pss_load_ptr(v + PSS_AT_PAINT), paint, sizeof(paint));
        pss_theme_id(pss_load_ptr(v + PSS_AT_CLOTHING), cloth, sizeof(cloth));
        pss_logo(s->faction, logo, sizeof(logo), &personal);
        n += snprintf(out + n, capacity - (size_t)n, "%s%u:%u%u%u.%08x.%llu.%08x.%08x.%08x%u",
                      k > 2 ? "," : "", k, v[PSS_AT_WAITS] != 0, v[PSS_AT_WAITS + 1] != 0,
                      v[PSS_AT_RESERVE] != 0, (unsigned)level,
                      (unsigned long long)pss_vec_size(v + PSS_AT_WARES),
                      paint[0] ? (unsigned)pss_fnv32(paint) : 0u, cloth[0] ? (unsigned)pss_fnv32(cloth) : 0u,
                      logo[0] ? (unsigned)pss_fnv32(logo) : 0u, personal);
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}
/* The faction family's ;w, X4's player's waits, cargo reservation and level, while a scope holds a slot's
 * values in X4's player's fields: X4's own, saved. 1 answered, 0 no scope, so the fields are X4's. */
static int pss_entity_own(unsigned char flags[3], uint32_t *loadout) {
    if (!pss_armed || !pss_swap_slot || !pss_swap_player) {
        return 0;
    }
    flags[0] = pss_saved[PSS_AT_WAITS];
    flags[1] = pss_saved[PSS_AT_WAITS + 1];
    flags[2] = pss_saved[PSS_AT_RESERVE];
    memcpy(loadout, pss_saved + PSS_AT_LEVEL, 4);
    return 1;
}
/* Readable, per slot: slot 1 X4's player's own values, slots 2..N their tables. */
static int pss_state_text(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_separate(&row);
    status_append_text(&row, "");
    for (unsigned k = 1; k <= pilot_slot_count && k <= PILOT_SLOTS && status_fits(&row); k++) {
        const unsigned char *v;
        unsigned char own[PSS_BLOCK];
        void *faction;
        if (k == 1) {
            if (!pss_player()) {
                status_append_text(&row, k > 1 ? " " : "");
                status_append_text(&row, "slot=1");
                status_word(&row, "none");
                continue;
            }
            memset(own, 0, sizeof(own));
            for (unsigned r = 0; r < PSS_REGIONS; r++) {
                memcpy(own + pss_regions[r].at, pss_canonical(pss_regions[r].at), pss_regions[r].size);
            }
            v = own;
            faction = pss_true_player_faction();
        } else {
            if (!pss_slots[k].used) {
                status_uint(&row, "slot", k);
                status_word(&row, "x");
                continue;
            }
            v = pss_slots[k].values;
            faction = pss_slots[k].faction;
        }
        float level;
        memcpy(&level, v + PSS_AT_LEVEL, 4);
        char paint[PSS_ID_MAX], cloth[PSS_ID_MAX], logo[96];
        unsigned personal = 0;
        pss_theme_id(pss_load_ptr(v + PSS_AT_PAINT), paint, sizeof(paint));
        pss_theme_id(pss_load_ptr(v + PSS_AT_CLOTHING), cloth, sizeof(cloth));
        pss_logo(faction, logo, sizeof(logo), &personal);
        status_append_text(&row, k > 1 ? " " : "");
        status_append_text(&row, "slot=");
        status_append_uint(&row, k);
        status_key(&row, "wait");
        status_append_uint(&row, v[PSS_AT_WAITS] != 0);
        status_append_text(&row, "/");
        status_append_uint(&row, v[PSS_AT_WAITS + 1] != 0);
        status_flag(&row, "reserve", v[PSS_AT_RESERVE]);
        status_fixed(&row, "loadout", (double)level, 3);
        status_u64(&row, "illegal", pss_vec_size(v + PSS_AT_WARES));
        status_text(&row, "paint", paint[0] ? paint : "-");
        status_text(&row, "clothing", cloth[0] ? cloth : "-");
        status_key(&row, "logo");
        status_append_text(&row, logo[0] ? logo : "-");
        status_append_text(&row, personal ? "/personal" : "");
    }
    return status_end(&row);
}
/* Slot k's paint and clothing theme IDs (the spawn check's expected values; k=1 X4's player). */
static void pss_themes_of(unsigned k, char *paint, char *cloth, size_t cap) {
    paint[0] = cloth[0] = 0;
    const unsigned char *pv = NULL, *cv = NULL;
    if (k == 1) {
        pv = pss_canonical(PSS_AT_PAINT);
        cv = pss_canonical(PSS_AT_CLOTHING);
    } else if (k <= PILOT_SLOTS && pss_slots[k].used) {
        pv = pss_slots[k].values + PSS_AT_PAINT;
        cv = pss_slots[k].values + PSS_AT_CLOTHING;
    }
    if (pv) {
        pss_theme_id(pss_load_ptr(pv), paint, cap);
    }
    if (cv) {
        pss_theme_id(pss_load_ptr(cv), cloth, cap);
    }
}
/* The PLAYER_SETTINGS status row. */
static int pss_status(char *out, size_t capacity) {
    unsigned used = 0, filled = 0;
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        used += pss_slots[k].used != 0;
        filled += pss_slots[k].filled != 0;
    }
    status_row row = status_begin(out, capacity);
    status_text(&row, "player_settings", pss_stage);
    status_text(&row, "why", pss_why);
    status_key(&row, "slots");
    status_append_uint(&row, used);
    status_append_text(&row, "/");
    status_append_uint(&row, filled);
    status_key(&row, "fills");
    status_append_i64(&row, pss_fills);
    status_append_text(&row, "/");
    status_append_i64(&row, pss_fill_wares);
    status_key(&row, "swaps");
    status_append_i64(&row, pss_swaps[PSS_K_APPLY]);
    status_append_text(&row, "/");
    status_append_i64(&row, pss_swaps[PSS_K_VIEW]);
    status_append_text(&row, "/");
    status_append_i64(&row, pss_swaps[PSS_K_PRESENT]);
    status_key(&row, "refused");
    status_append_i64(&row, pss_refused);
    status_append_text(&row, "/");
    status_append_text(&row, pss_refused_region);
    status_i64(&row, "swap_refused", pss_swap_refused);
    status_key(&row, "reads");
    status_append_text(&row, "paint:");
    status_append_i64(&row, pss_reads_slot[0]);
    status_append_text(&row, "/");
    status_append_i64(&row, pss_reads_player[0]);
    status_append_text(&row, "/");
    status_append_i64(&row, pss_reads_stock[0]);
    status_append_text(&row, ",clothing:");
    status_append_i64(&row, pss_reads_slot[1]);
    status_append_text(&row, "/");
    status_append_i64(&row, pss_reads_player[1]);
    status_append_text(&row, "/");
    status_append_i64(&row, pss_reads_stock[1]);
    status_append_text(&row, ",illegal:");
    status_append_i64(&row, pss_reads_slot[2]);
    status_append_text(&row, "/");
    status_append_i64(&row, pss_reads_player[2]);
    status_append_text(&row, "/");
    status_append_i64(&row, pss_reads_stock[2]);
    status_i64(&row, "rewrites", pss_rewrites);
    status_i64(&row, "exchanged", pss_exchanged);
    status_text(&row, "own", pss_own_id[0] ? pss_own_id : "-");
    status_int(&row, "installed", pss_installed);
    status_int(&row, "restored", pss_restored);
    return status_end(&row);
}
