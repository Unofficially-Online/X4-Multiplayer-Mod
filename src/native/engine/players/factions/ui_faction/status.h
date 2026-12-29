/* UI faction, part: receipt, refusals, status. */

/* ---- Receipt, refusals, status ---- */

/* The receipt's part; every client reads the same world. 'x' a slot without a faction, '?' a manager that
 * cannot be read, 'w-' no player:
 * UIFAC_1:b<counter>.<size>,f..,t..;<slot 1 b.f.t>,<slot 2 ..>;w<ships wait><taxi waits><loop reserve>.
 * <loadout bits>;[per-slot settings;]n<count>.<enabled>.<key and flag hash>;h<hash> */
static int uifac_frame_text(char *out, size_t capacity, int with_hash) {
    void *factions[PILOT_SLOTS] = {NULL};
    unsigned counts[UIFAC_KINDS][PILOT_SLOTS];
    int ok[UIFAC_KINDS] = {0};
    for (unsigned s = 1; s <= pilot_slot_count && s <= PILOT_SLOTS; s++) {
        factions[s - 1] = uitrade_slot_faction(s);
    }
    int n = snprintf(out, capacity, "UIFAC_1:");
    for (unsigned k = 1; k < UIFAC_KINDS && n > 0 && (size_t)n < capacity; k++) {
        int32_t counter = 0;
        uint64_t size = 0;
        ok[k] = uifac_walk(k, factions, counts[k], &counter, &size);
        n += ok[k] ? snprintf(out + n, capacity - (size_t)n, "%s%c%d.%llu", k > 1 ? "," : "",
                              uifac_kind_letter[k], (int)counter, (unsigned long long)size)
                   : snprintf(out + n, capacity - (size_t)n, "%s%c?", k > 1 ? "," : "", uifac_kind_letter[k]);
    }
    for (unsigned s = 0; s < pilot_slot_count && s < PILOT_SLOTS && n > 0 && (size_t)n < capacity; s++) {
        n += snprintf(out + n, capacity - (size_t)n, "%s", s ? "," : ";");
        if (!factions[s]) {
            n += snprintf(out + n, capacity - (size_t)n, "x");
            continue;
        }
        for (unsigned k = 1; k < UIFAC_KINDS && n > 0 && (size_t)n < capacity; k++) {
            n += ok[k] ? snprintf(out + n, capacity - (size_t)n, "%s%u", k > 1 ? "." : "", counts[k][s])
                       : snprintf(out + n, capacity - (size_t)n, "%s?", k > 1 ? "." : "");
        }
    }
    unsigned char flags[3] = {0};
    uint32_t loadout = 0;
    if (n > 0 && (size_t)n < capacity) {
        n += uifac_entity(flags, &loadout)
                     ? snprintf(out + n, capacity - (size_t)n, ";w%u%u%u.%08x", flags[0] != 0, flags[1] != 0,
                                flags[2] != 0, (unsigned)loadout)
                     : snprintf(out + n, capacity - (size_t)n, ";w-");
    }
    if (pss_armed && n > 0 && (size_t)n < capacity) {
        int more = pss_frame_text(out + n, capacity - (size_t)n);
        if (!more) {
            return 0;
        }
        n += more;
    }
    if (n > 0 && (size_t)n < capacity) {
        unsigned count = 0, on = 0;
        uint32_t hash = 0;
        int got = uifac_notify(&count, &on, &hash);
        if (got > 0) {
            n += snprintf(out + n, capacity - (size_t)n, ";n%u.%u.%08x", count, on, (unsigned)hash);
        } else {
            n += snprintf(out + n, capacity - (size_t)n, ";n%c", got < 0 ? '-' : '?');
        }
    }
    if (with_hash && n > 0 && (size_t)n < capacity) {
        n += snprintf(out + n, capacity - (size_t)n, ";h%016llx", (unsigned long long)uifac_hash);
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}
/* The refusals since the last call, "tick:what:why,..."; the ring empties as they are written. */
static int uifac_refusals_text(char *out, size_t capacity) {
    int n = 0;
    out[0] = 0;
    while (uifac_ring_tail != uifac_ring_head) {
        const uifac_refusal *r = &uifac_ring[uifac_ring_tail % UIFAC_RING];
        int more = snprintf(out + n, capacity - (size_t)n, "%s%llu:%s:%s", n ? "," : "",
                            (unsigned long long)r->tick, r->what, r->why);
        if (more < 0 || (size_t)more >= capacity - (size_t)n) {
            break;
        }
        n += more;
        ++uifac_ring_tail;
    }
    return n;
}
static int uifac_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_text(&row, "ui_faction", uifac_armed ? "armed" : "off");
    status_text(&row, "why", uifac_why);
    status_uint(&row, "claims", UIFAC_CLAIMS);
    status_i64(&row, "captured", uifac_captured);
    status_i64(&row, "refused", uifac_refused);
    status_key(&row, "out");
    status_append_i64(&row, uifac_records_out);
    status_append_text(&row, "/");
    status_append_i64(&row, uifac_parts_out);
    status_i64(&row, "dropped", uifac_dropped);
    status_key(&row, "in");
    status_append_i64(&row, uifac_records_in);
    status_append_text(&row, "/");
    status_append_i64(&row, uifac_parts_in);
    status_i64(&row, "torn", uifac_torn);
    status_i64(&row, "ran", uifac_ran);
    status_i64(&row, "skipped", uifac_skipped);
    status_key(&row, "scopes");
    status_append_i64(&row, uifac_scopes);
    status_append_text(&row, "/");
    status_append_i64(&row, uifac_scope_same);
    status_key(&row, "tokens");
    status_append_i64(&row, uifac_tokens_mapped);
    status_append_text(&row, "/");
    status_append_i64(&row, uifac_tokens_unknown);
    status_key(&row, "views");
    status_append_i64(&row, uifac_views);
    status_append_text(&row, "/");
    status_append_i64(&row, uifac_views_nested);
    status_append_text(&row, "/");
    status_append_i64(&row, uifac_views_refused);
    status_i64(&row, "reads", uifac_rules.reads);
    status_i64(&row, "friends", uifac_rules.friends);
    status_i64(&row, "owners", uifac_rules.owners);
    return status_end(&row);
}
