/* Nav octrees, part: agreement through the input wire. */

/* ---- Agreement through the input wire ---- */

static noct_order_entry *noct_entry(uint64_t index) {
    return &noct_order[index & (NOCT_ORDER - 1)];
}
/* Built here, or no longer asked for (the record of that generation is gone). Under the lock. */
static int noct_index_done(uint64_t index) {
    const noct_order_entry *e = noct_entry(index);
    const noct_record *r = noct_find(e->key);
    if (!r || r->gen != e->gen) {
        return 1;
    }
    return r->state == NOCT_R_BUILT || r->state == NOCT_R_NOOP || r->state == NOCT_R_VISIBLE;
}
/* First join: the requests still in the native sets (+0x310 flag 0, +0x350 flag 1: count +0x28,
 * first node +0x20; node parent +0, left +8, right +0x10, ID +0x20) and the one the thread holds,
 * under the sets' lock +0x2e0 (taken after the module's lock, as the pops do). */
static int noct_enumerate(unsigned char *cache) {
    CRITICAL_SECTION *sets = (CRITICAL_SECTION *)(cache + X4_OFF_NAV_OCTREE_CACHE_REQUESTS_LOCK);
    int ok = 1;
    EnterCriticalSection(sets);
    for (unsigned flag = 0; flag < 2 && ok; flag++) {
        unsigned char *set = noct_requests(cache, flag), *node = NULL;
        uint64_t count = 0;
        if (!created_read(set + X4_OFF_X4_POOLED_TREE_COUNT, &count, 8) ||
            !created_read(set + X4_OFF_X4_POOLED_TREE_FIRST, &node, 8) || count > NOCT_RECORDS) {
            ok = 0;
            break;
        }
        for (uint64_t k = 0; k < count; k++) {
            uint64_t id = 0;
            unsigned char *next = NULL;
            if (!node || node == set || !created_read(node + 0x20, &id, 8)) {
                ok = 0;
                break;
            }
            noct_note_request(id, flag);
            noct_snap_note(
                    id, flag); /* the snapshot of an earlier request: this join's state, taken at the next */
            if (!created_read(node + 0x10, &next, 8)) {
                ok = 0;
                break;
            }
            if (next) {
                unsigned char *left = NULL;
                while (created_read(next + 8, &left, 8) && left) {
                    next = left;
                }
                node = next;
                continue;
            }
            unsigned char *parent = NULL, *child = node;
            for (unsigned depth = 0;; depth++) {
                unsigned char *pl = NULL;
                if (depth > 128 || !created_read(child, &parent, 8) || !parent ||
                    !created_read(parent + 8, &pl, 8)) {
                    ok = 0;
                    break;
                }
                if (pl == child) {
                    break;
                }
                child = parent;
            }
            if (!ok) {
                break;
            }
            node = parent;
        }
    }
    LeaveCriticalSection(sets);
    if (ok && noct_held && !noct_find(noct_held_id * 2 + noct_held_flag)) {
        noct_note_request(noct_held_id, noct_held_flag);
        noct_snap_note(noct_held_id, noct_held_flag);
    }
    return ok ? 1 : noct_fail("request_sets");
}
static int noct_fresh_order(const void *a, const void *b) {
    const noct_fresh_entry *x = a, *y = b;
    if (x->klass != y->klass) {
        return x->klass < y->klass ? -1 : 1;
    }
    if (x->portable != y->portable) {
        return x->portable < y->portable ? -1 : 1;
    }
    return (x->key & 1)<(y->key & 1) ? -1 : (x->key & 1)>(y->key & 1);
}
static uint64_t noct_fnv(uint64_t hash, uint64_t value) {
    for (unsigned i = 0; i < 8; i++) {
        hash ^= (value >> (8 * i)) & 0xffu;
        hash *= 0x100000001b3ull;
    }
    return hash;
}
/* An early local request must remain visible in the receipt after the other client catches up. */
static uint64_t noct_keys_fold(uint64_t hash, unsigned klass, uint64_t portable, uint64_t flag,
                               uint64_t tick) {
    return noct_fnv(noct_fnv(noct_fnv(noct_fnv(hash, klass), portable), flag), tick);
}
/* The records opened since the last join get the next indices; keyless ones show natively. Under the lock. */
static int noct_assign(uint64_t tick) {
    static noct_fresh_entry list[NOCT_FRESH];
    unsigned n = 0;
    for (unsigned i = 0; i < noct_fresh_count; i++) {
        noct_record *r = noct_find(noct_fresh[i]);
        if (!r || r->index || !noct_is_live(r)) {
            continue;
        }
        int seen = 0;
        for (unsigned j = 0; j < n && !seen; j++) {
            seen = list[j].key == r->key;
        }
        if (seen) {
            continue;
        }
        unsigned klass = WORLD_KEY_NONE;
        uint64_t portable = world_identity_key(r->key >> 1, &klass);
        if (klass == WORLD_KEY_NONE) { /* no portable identity: as native */
            r->state = NOCT_R_VISIBLE;
            --noct_live;
            ++noct_local_records;
            for (unsigned h = noct_hidden_count; h-- > 0;) {
                if (noct_hidden[h].key == r->key) {
                    noct_hidden_drop(h);
                }
            }
            continue;
        }
        if (noct_was_absent(portable, klass, r->key & 1u)) { /* all others have its number and do not ask */
            --noct_requested;
            noct_told_late(r->key);
            continue;
        }
        list[n++] = (noct_fresh_entry){r->key, portable, r->gen, klass, 0};
    }
    noct_fresh_count = 0;
    for (unsigned i = 0; i < noct_named_count; i++) { /* told by an owner: a number on every PC, also without the object */
        const noct_fresh_entry *own = &noct_named[i];
        const noct_record *r = noct_find(own->key);
        unsigned at = 0;
        while (at < n && (list[at].klass != own->klass || list[at].portable != own->portable ||
                          ((list[at].key ^ own->key) & 1u))) {
            ++at;
        }
        if (at == n && n < NOCT_FRESH) {
            list[n++] = (noct_fresh_entry){own->key, own->portable, r ? r->gen : 0, own->klass, 0};
        }
        if (at < n) {
            list[at].told = 1;
        }
    }
    noct_named_count = 0;
    for (unsigned i = 0; i < noct_stays_count; i++) { /* looked at by all, and as it was here (shapes.h) */
        const noct_fresh_entry *own = &noct_stays_as[i];
        unsigned at = 0;
        while (at < n && (list[at].klass != own->klass || list[at].portable != own->portable ||
                          ((list[at].key ^ own->key) & 1u))) {
            ++at;
        }
        if (at == n && n < NOCT_FRESH) {
            list[n++] = *own; /* of no record: nothing to build or to show */
        }
    }
    noct_stays_count = 0;
    qsort(list, n, sizeof(*list), noct_fresh_order);
    for (unsigned i = 0; i < n; i++) {
        if (noct_next_index - noct_shown_index >= NOCT_ORDER) {
            return noct_fail("order_full");
        }
        noct_record *r = list[i].told == NOCT_STAYS ? NULL : noct_find(list[i].key);
        if (r) {
            r->index = noct_next_index + 1;
        }
        noct_order_told[noct_next_index & (NOCT_ORDER - 1)] = list[i].told;
        *noct_entry(noct_next_index) = (noct_order_entry){
                .key = list[i].key, .gen = list[i].gen, .assigned = tick, .agreed = 0, .shown = 0};
        noct_keys_hash =
                noct_keys_fold(noct_keys_hash, list[i].klass, list[i].portable, list[i].key & 1, tick);
        ++noct_next_index;
    }
    return 1;
}
/* This client's report: 20 bytes as 40 hex characters, or 0 when every index is shown. MoveWorker. */
static int noct_report_text(char *out, size_t cap) {
    if (noct_mode != NOCT_AGREED || !noct_installed || !noct_lock_ready || cap < 2 * NOCT_REPORT_BYTES + 1) {
        return 0;
    }
    unsigned char bytes[NOCT_REPORT_BYTES];
    memset(bytes, 0, sizeof(bytes));
    int any;
    EnterCriticalSection(&noct_lock);
    any = noct_shown_index < noct_next_index;
    if (any) {
        if (noct_local_w < noct_shown_index) {
            noct_local_w = noct_shown_index;
        }
        while (noct_local_w < noct_next_index && noct_index_done(noct_local_w)) {
            ++noct_local_w;
        }
        noct_reports_short += noct_is_short(noct_local_w);
        uint32_t w = (uint32_t)noct_local_w;
        memcpy(bytes, &w, 4);
        for (unsigned b = 0; b < NOCT_REPORT_BITS && noct_local_w + 1 + b < noct_next_index; b++) {
            if (noct_index_done(noct_local_w + 1 + b)) {
                bytes[4 + b / 8] |= (unsigned char)(1u << (b % 8));
            }
        }
    }
    LeaveCriticalSection(&noct_lock);
    if (!any) {
        return 0;
    }
    for (unsigned i = 0; i < NOCT_REPORT_BYTES; i++) {
        snprintf(out + 2 * i, 3, "%02x", bytes[i]);
    }
    return 2 * NOCT_REPORT_BYTES;
}
static int noct_slot_covers(const noct_slot_report *rep, uint64_t index) {
    if (!rep->seen) {
        return 0;
    }
    if (index < rep->w) {
        return 1;
    }
    if (index == rep->w) {
        return 0;
    }
    uint64_t b = index - rep->w - 1;
    return b < NOCT_REPORT_BITS && (rep->bits[b / 8] >> (b % 8) & 1u);
}
static int noct_hex_byte(const char *h, unsigned char *v) {
    unsigned x = 0;
    for (unsigned i = 0; i < 2; i++) {
        char c = h[i];
        unsigned d = c >= '0' && c <= '9'   ? (unsigned)(c - '0')
                     : c >= 'a' && c <= 'f' ? (unsigned)(c - 'a' + 10)
                                            : 16;
        if (d > 15) {
            return 0;
        }
        x = x << 4 | d;
    }
    *v = (unsigned char)x;
    return 1;
}
/* Admission of tick A, every client with the identical blobs: payloads are the slots' octree
 * sections, comma separated ('' for none). silent: bit k-1 for a slot whose blob is not its own
 * client's (a stand-in carries nothing; header). An index every other slot covers is agreed and shows
 * at the join of A. The receipt joins the declared state. payloads "apart": the players are in different
 * sectors, and each PC shows its octrees by itself from here on. MoveWorker. */
static int noct_agree_text(uint64_t tick, unsigned clients, const char *payloads, unsigned silent, char *out,
                           size_t cap) {
    if (noct_mode != NOCT_AGREED || !noct_installed || !noct_lock_ready || !payloads || clients < 1 ||
        clients > GATE_CLIENTS_MAX) {
        return 0;
    }
    if (!strcmp(payloads, "apart")) {
        EnterCriticalSection(&noct_lock);
        noct_go_apart();
        LeaveCriticalSection(&noct_lock);
        const int length = snprintf(out, cap, "OCT_1|apart");
        return length > 0 && (size_t)length < cap ? length : 0;
    }
    silent &= clients >= 32 ? ~0u : (1u << clients) - 1u;
    if (silent == (clients >= 32 ? ~0u : (1u << clients) - 1u)) {
        return 0; /* nobody plays: no admission to agree on */
    }
    noct_slot_report parsed[GATE_CLIENTS_MAX];
    int has[GATE_CLIENTS_MAX];
    memset(has, 0, sizeof(has));
    const char *at = payloads;
    for (unsigned k = 0; k < clients; k++) {
        size_t n = strcspn(at, ",");
        if (n == 2 * NOCT_REPORT_BYTES) {
            unsigned char bytes[NOCT_REPORT_BYTES];
            int ok = 1;
            for (unsigned i = 0; i < NOCT_REPORT_BYTES && ok; i++) {
                ok = noct_hex_byte(at + 2 * i, &bytes[i]);
            }
            if (!ok) {
                return 0;
            }
            uint32_t w;
            memcpy(&w, bytes, 4);
            parsed[k].w = w;
            memcpy(parsed[k].bits, bytes + 4, sizeof(parsed[k].bits));
            parsed[k].seen = 1;
            has[k] = 1;
        } else if (n) {
            return 0;
        }
        at += n;
        if (k + 1 < clients) {
            if (*at != ',') {
                return 0;
            }
            ++at;
        }
    }
    if (*at) {
        return 0;
    }
    EnterCriticalSection(&noct_lock);
    for (unsigned k = 0; k < clients; k++) {
        if (has[k] && (!noct_slot_reports[k].seen || parsed[k].w >= noct_slot_reports[k].w)) {
            noct_slot_reports[k] = parsed[k];
            ++noct_reports;
        }
    }
    noct_silent = silent;
    for (uint64_t i = noct_shown_index; i < noct_next_index; i++) {
        noct_order_entry *e = noct_entry(i);
        if (e->agreed) {
            continue;
        }
        int all = 1;
        for (unsigned k = 0; k < clients && all; k++) {
            all = (silent >> k & 1u) || noct_slot_covers(&noct_slot_reports[k], i);
        }
        if (all) {
            e->agreed = 1;
            ++noct_agreed_total;
            if (silent) {
                ++noct_unheard;
            }
        }
    }
    int n = snprintf(out, cap, "OCT_1|%llu|%llu|%llu|%llu|%016llx", (unsigned long long)tick,
                     (unsigned long long)noct_shown_index, (unsigned long long)noct_agreed_total,
                     (unsigned long long)noct_next_index, (unsigned long long)noct_keys_hash);
    LeaveCriticalSection(&noct_lock);
    return n > 0 && (size_t)n < cap ? n : 0;
}
