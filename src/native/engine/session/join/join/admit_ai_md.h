/* Join part: wake tree, wake vectors and MD heap restored. Included by session/join/join.h only. */

#ifndef X4MP_RUST_JOIN /* the part's C; Rust: src/native/rust/engine/session/join/join */

/* ---- The AI contexts and timed wakes restored ---- */

/* Admission helpers, on the main thread with the MoveWorker idle. Each returns 0 only for a strict
 * refusal. */
typedef struct {
    join_ctx_rec key;
    uintptr_t ctx;
    uint32_t count;
} join_ctx_slot;
static int join_ctx_slot_cmp(const void *a, const void *b) {
    return join_ctx_cmp(&((const join_ctx_slot *)a)->key, &((const join_ctx_slot *)b)->key);
}
static join_ctx_slot *join_ctx_find(join_ctx_slot *slots, uint32_t n, const join_ctx_rec *key) {
    uint32_t lo = 0, hi = n;
    while (lo < hi) {
        uint32_t mid = (lo + hi) / 2;
        int c = join_ctx_cmp(&slots[mid].key, key);
        if (!c) {
            while (mid && !join_ctx_cmp(&slots[mid - 1].key, key)) {
                --mid;
            }
            return &slots[mid];
        }
        if (c < 0) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    return NULL;
}
/* The first context of this key not taken yet in this pass, repeated keys taken in turn; the first one again
 * when every one is taken (more captured entries than contexts: the caller's consistency checks count it). */
static join_ctx_slot *join_ctx_take(join_ctx_slot *slots, uint32_t n, const join_ctx_rec *key) {
    join_ctx_slot *first = join_ctx_find(slots, n, key), *s = first;
    if (!s) {
        return NULL;
    }
    for (; s < slots + n && !join_ctx_cmp(&s->key, key); s++) {
        if (!s->count) {
            ++s->count;
            return s;
        }
    }
    ++first->count;
    return first;
}
/* X4's own request: the context goes to the end of the wake list the director's index names (a full list grows),
 * unless it stands in that list already. */
static void join_wake_request_native(unsigned char *director, uintptr_t ctx) {
    ((void (*)(void *, uintptr_t))(void *)(X4P(X4_RVA_AI_DIRECTOR_REQUEST_WAKE)))(director, ctx);
}
static void (*join_wake_request)(unsigned char *, uintptr_t) = join_wake_request_native; /* tests replace it */
static int join_admit_ai(const join_engine *e) {
    uintptr_t *list = NULL;
    uint32_t listed = 0, n = 0, cap = 0;
    join_ctx_slot *slots = NULL;
    int strict = join_rx.mode == JOIN_STRICT;
    char why[320];
    /* The joiner's contexts: the global list, as the session's capture read it (join_capture_ctx). */
    if (!join_ctx_list(e, &list, &listed)) {
        snprintf(why, sizeof(why), "contexts:%s", join_fault);
        return join_fail_rx(JOIN_WHY_CAPTURE, why);
    }
    for (uint32_t p = 0; p < listed; p++) {
        join_ctx_slot s;
        unsigned flags;
        memset(&s, 0, sizeof(s));
        if (!join_ctx_key(e, list[p], &s.key, &flags)) {
            join_note_ctx("ctx", p, list[p]);
            free(list);
            free(slots);
            snprintf(why, sizeof(why), "contexts:%s", join_fault);
            return join_fail_rx(JOIN_WHY_CAPTURE, why);
        }
        s.ctx = list[p];
        if (!JOIN_PUSH(slots, n, cap, s)) {
            free(list);
            free(slots);
            return join_fail_rx(JOIN_WHY_CAPTURE, "memory");
        }
    }
    free(list);
    qsort(slots, n, sizeof(*slots), join_ctx_slot_cmp);
    /* Context keys: the joiner's multiset against the session's; the first unpaired ones of each side as
     * rows. */
    uint32_t i = 0, j = 0;
    unsigned extra_rows = 0, missing_rows = 0;
    while (i < n || j < join_rx.t.nctx) {
        int c = i == n ? 1 : j == join_rx.t.nctx ? -1 : join_ctx_cmp(&slots[i].key, &join_rx.t.ctx[j]);
        if (!c) {
            ++i;
            ++j;
            continue;
        }
        if (c < 0 ? extra_rows++ < JOIN_ROW_SIDE : missing_rows++ < JOIN_ROW_SIDE) {
            const join_ctx_rec *k = c < 0 ? &slots[i].key : &join_rx.t.ctx[j];
            char name[96];
            uintptr_t ctx = c < 0 ? slots[i].ctx : 0, entity = 0;
            uint64_t runtime = 0;
            if (!ctx) {
                for (uint32_t p = 0; p < n && k->script; p++) {
                    if (slots[p].key.script == k->script) {
                        ctx = slots[p].ctx;
                        break;
                    } /* a name for the hash */
                }
            }
            if (!ctx || !join_script_name(ctx, name)) {
                snprintf(name, sizeof(name), "?");
            }
            if (c < 0) {
                if (join_read((void *)(ctx + JOIN_CTX_ENTITY), &entity, 8) && entity) {
                    (void)join_read((void *)(entity + 8), &runtime, 8);
                }
                join_row(
                        "ctx side=joiner class=%u owner=%016llx script=%016llx version=%u name=%s ctx=%llx entity=%llx entity_id=%llx",
                        k->klass, (unsigned long long)k->owner, (unsigned long long)k->script, k->version,
                        name, JOIN_P(ctx), JOIN_P(entity), (unsigned long long)runtime);
            } else {
                join_row("ctx side=session class=%u owner=%016llx script=%016llx version=%u name=%s",
                         k->klass, (unsigned long long)k->owner, (unsigned long long)k->script, k->version,
                         name);
            }
        }
        if (c < 0) {
            ++join_rx.ctx_extra;
            ++i;
        } else {
            ++join_rx.ctx_missing;
            ++j;
        }
    }
    for (uint32_t k = 1; k < n; k++) {
        if (!join_ctx_cmp(&slots[k - 1].key, &slots[k].key)) {
            ++join_rx.ctx_ambiguous;
        }
    }
    if (strict && (join_rx.ctx_extra || join_rx.ctx_missing)) {
        free(slots);
        return join_fail_rx(JOIN_WHY_MISMATCH, "contexts_differ");
    }
    /* Timed wakes: empty the tree through the engine's erase, refill in the captured order. */
    uintptr_t header = (uintptr_t)(e->director + JOIN_DIR_TREE), node = 0;
    for (unsigned guard = 0; guard < JOIN_MAX_RECORDS; guard++) {
        if (!join_read((void *)(header + JOIN_TREE_FIRST), &node, 8)) {
            free(slots);
            return join_fail_rx(JOIN_WHY_CAPTURE, "tree");
        }
        if (!node || node == header) {
            break;
        }
        uintptr_t ctx = 0;
        void *next = NULL;
        if (!join_read((void *)(node + JOIN_NODE_CTX), &ctx, 8)) {
            free(slots);
            return join_fail_rx(JOIN_WHY_CAPTURE, "tree");
        }
        e->erase((void *)header, &next, (void *)node);
        if (ctx) {
            double none = -1.0;
            uint32_t zero = 0;
            memcpy((void *)(ctx + JOIN_CTX_DUE), &none, 8);
            memcpy((void *)(ctx + JOIN_CTX_REASON), &zero, 4);
            memcpy((void *)(ctx + JOIN_CTX_NODE), &header, 8);
        }
        ++join_rx.wake_erased;
    }
    for (uint32_t k = 0; k < join_rx.t.nwake; k++) {
        const join_wake_rec *w = &join_rx.t.wake[k];
        join_ctx_rec key = {w->owner, w->script, w->klass, w->version};
        join_ctx_slot *s = join_ctx_take(slots, n, &key); /* repeated keys: counted ambiguous above */
        if (!s) {
            ++join_rx.wake_missing;
            continue;
        }
        double due = join_double(w->due);
        void *out = NULL;
        uintptr_t ctx = s->ctx;
        e->insert((void *)header, &out, &due, &ctx);
        memcpy((void *)(ctx + JOIN_CTX_NODE), &out, 8);
        memcpy((void *)(ctx + JOIN_CTX_DUE), &w->due, 8);
        memcpy((void *)(ctx + JOIN_CTX_REASON), &w->reason, 4);
        ++join_rx.wake_applied;
    }
    for (uint32_t k = 0; k < n; k++) {
        slots[k].count = 0;
    }
    /* Wake masks: none outside the wake vectors, as on the session. A context keeps its mask set until Move
     * runs it and asks for no second place in a vector while it is set, so a context queued in the boot would
     * never queue again. The session's queued contexts get their masks back below. */
    for (uint32_t k = 0; k < n; k++) {
        uint32_t mask = 0, zero = 0;
        if (join_read((void *)(slots[k].ctx + JOIN_CTX_MASK), &mask, 4) && mask) {
            memcpy((void *)(slots[k].ctx + JOIN_CTX_MASK), &zero, 4);
            ++join_rx.mask_cleared;
        }
    }
    /* Wake vectors: emptied, then the captured contexts in the captured order, by X4's own request. X4 uses the two in
     * turn and its load queues into the first only, so the one the session's contexts stand in may have no room here. */
    for (uint32_t v = 0; v < 2; v++) {
        unsigned char *vec = e->director + JOIN_DIR_VEC + v * 0x18u;
        uintptr_t vb = 0, ve = 0;
        if (!join_read(vec, &vb, 8) || !join_read(vec + 8, &ve, 8) || ve < vb) {
            free(slots);
            return join_fail_rx(JOIN_WHY_CAPTURE, "vectors");
        }
        uint64_t size = (ve - vb) / 8, used = 0;
        for (uint64_t p = 0; p < size; p++) {
            uintptr_t ctx = *(uintptr_t *)(vb + p * 8);
            if (ctx) {
                int64_t none = -1;
                memcpy((void *)(ctx + JOIN_CTX_VEC + v * 8u), &none, 8);
            }
            *(uintptr_t *)(vb + p * 8) = 0;
        }
        memcpy(vec + 8, &vb, 8);
        memcpy(e->director + JOIN_DIR_VEC_INDEX, &v, 4);
        for (uint32_t k = 0; k < join_rx.t.nvec; k++) {
            const join_vec_rec *r = &join_rx.t.vec[k];
            if (r->vector != v) {
                continue;
            }
            join_ctx_rec key = {r->owner, r->script, r->klass, r->version};
            join_ctx_slot *s = join_ctx_take(slots, n, &key);
            if (!s) {
                ++join_rx.vec_missing;
                continue;
            }
            int64_t index = -1;
            join_wake_request(e->director, s->ctx);
            if (!join_read((void *)(s->ctx + JOIN_CTX_VEC + v * 8u), &index, 8) || index != (int64_t)used) {
                ++join_rx.vec_missing;
                continue;
            }
            memcpy((void *)(s->ctx + JOIN_CTX_MASK), &r->mask, 4);
            ++used;
            ++join_rx.vec_applied;
        }
    }
    memcpy(e->director + JOIN_DIR_VEC_INDEX, &join_rx.t.gate.vec_index, 4);
    free(slots);
    if (join_rx.vec_missing) { /* it would run in the session's next step and not here: a join that parts at once */
        snprintf(why, sizeof(why), "waiting_scripts:%llu", (unsigned long long)join_rx.vec_missing);
        return join_fail_rx(JOIN_WHY_MISMATCH, why);
    }
    if (strict && join_rx.wake_missing) {
        return join_fail_rx(JOIN_WHY_MISMATCH, "wakes_unplaced");
    }
    return 1;
}

/* ---- The MD heap restored ---- */

/* A joiner's heap entry at the admission: its key (time and seq zeroed for the pairing), the entry as loaded,
 * paired or not. */
typedef struct {
    join_md_rec key;
    unsigned char entry[24];
    uint32_t paired;
} join_md_live;
static int join_md_live_cmp(const void *a, const void *b) {
    return join_md_keysort(&((const join_md_live *)a)->key, &((const join_md_live *)b)->key);
}
/* The first fields (1 name, 2 + root, 3 + ordinal) of two keys. */
static int join_md_prefix(const join_md_rec *x, const join_md_rec *y, unsigned fields) {
    if (x->name != y->name) {
        return x->name < y->name ? -1 : 1;
    }
    if (fields > 1 && x->root != y->root) {
        return x->root < y->root ? -1 : 1;
    }
    if (fields > 2 && x->ordinal != y->ordinal) {
        return x->ordinal < y->ordinal ? -1 : 1;
    }
    return 0;
}
static int join_md_live_has(const join_md_live *live, uint32_t m, const join_md_rec *k, unsigned fields) {
    uint32_t lo = 0, hi = m;
    while (lo < hi) {
        uint32_t mid = lo + (hi - lo) / 2;
        int c = join_md_prefix(&live[mid].key, k, fields);
        if (!c) {
            return 1;
        }
        if (c < 0) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    return 0;
}
/* The save rounds a cue's time to six significant digits: a loaded activation within that of the
 * session's. */
static int join_activation_close(double loaded, double session) {
    return isfinite(loaded) && isfinite(session) && fabs(loaded - session) <= 5.0001e-6 * fabs(session);
}
/* A joiner cue's key parts for the logs: the static path; an instance's root creator ('inst:' when the
 * creator is an instance), the root's index among the creator's created entries and the list's length, the
 * sub-cue slots from the root down. Pointer values included; never in a package. */
static void join_cue_detail(const join_engine *e, uintptr_t cue, char *out, size_t cap) {
    uintptr_t def = 0, root = 0, creator = 0, cdef = 0;
    uint64_t k = 0;
    char path[160], cpath[160], slots[64];
    size_t used = 0;
    if (!join_read((void *)(cue + JOIN_CUE_DEF), &def, 8) || !def) {
        snprintf(out, cap, "path=? cue=%llx", JOIN_P(cue));
        return;
    }
    if (!join_static_path(e, def, &k, path, sizeof(path))) {
        snprintf(path, sizeof(path), "?");
    }
    if (def == cue || !join_read((void *)(cue + JOIN_CUE_ROOT), &root, 8) || !root) {
        snprintf(out, cap, "path=%s cue=%llx%s", path, JOIN_P(cue), def == cue ? "" : " root=?");
        return;
    }
    unsigned path_slots[16], depth = 0;
    for (uintptr_t cur = cue; cur != root && depth < 16;) {
        uintptr_t parent = 0;
        uint32_t count = 0;
        if (!join_read((void *)(cur + JOIN_CUE_PARENT), &parent, 8) || !parent) {
            break;
        }
        int64_t slot = join_vector_index(parent + JOIN_CUE_CHILDREN, cur, 0, &count);
        path_slots[depth++] = slot < 0 ? 9999u : (unsigned)slot;
        cur = parent;
    }
    slots[0] = 0;
    for (unsigned i = depth; i-- > 0;) {
        char part[16];
        int n = snprintf(part, sizeof(part), "%s%u", used ? "." : "", path_slots[i]);
        used = join_append(slots, sizeof(slots), used, part, (size_t)n);
    }
    uint32_t count = 0;
    int64_t index = -3;
    cpath[0] = 0;
    if (join_read((void *)(root + JOIN_CUE_CREATOR), &creator, 8) && creator) {
        index = join_vector_index(creator + JOIN_CUE_INSTANCES, root, 1, &count);
        if (!join_read((void *)(creator + JOIN_CUE_DEF), &cdef, 8) || !cdef ||
            !join_static_path(e, cdef, &k, cpath, sizeof(cpath))) {
            snprintf(cpath, sizeof(cpath), "?");
        }
    }
    snprintf(out, cap, "path=%s cue=%llx root_cue=%llx creator=%s%s index=%lld/%u slots=%s", path,
             JOIN_P(cue), JOIN_P(root), creator && cdef && cdef != creator ? "inst:" : "",
             creator ? cpath : "none", (long long)index, count, depth ? slots : "-");
}
/* A session record's static path: a joiner static cue with that path key, if the key cache holds one. */
static void join_name_text(const join_engine *e, uint64_t name, char *out, size_t cap) {
    snprintf(out, cap, "?");
    for (unsigned i = 0; i < JOIN_ROOTS; i++) {
        if (join_statics[i].at && join_statics[i].key == name) {
            uint64_t k = 0;
            if (!join_static_path(e, join_statics[i].at, &k, out, cap) || k != name) {
                snprintf(out, cap, "?");
            }
            return;
        }
    }
}
static int join_admit_md(const join_engine *e) {
    uintptr_t begin = 0, end = 0;
    int strict = join_rx.mode == JOIN_STRICT;
    if (!join_read(e->scheduler + JOIN_MD_HEAP, &begin, 8) ||
        !join_read(e->scheduler + JOIN_MD_HEAP + 8, &end, 8) || end < begin || (end - begin) % 24) {
        return join_fail_rx(JOIN_WHY_CAPTURE, "md_heap");
    }
    uint32_t n = (uint32_t)((end - begin) / 24), m = 0, nmd = join_rx.t.nmd;
    join_md_live *live = n ? calloc(n, sizeof(*live)) : NULL;
    if (n && !live) {
        return join_fail_rx(JOIN_WHY_CAPTURE, "memory");
    }
    join_keys_reset();
    for (uint32_t i = 0; i < n; i++) {
        unsigned char *entry = (unsigned char *)(begin + (uintptr_t)i * 24);
        uintptr_t cue = 0;
        memcpy(&cue, entry + 16, 8);
        if (!cue) {
            continue; /* a cancelled entry: dropped below */
        }
        memcpy(live[m].entry, entry, 24);
        memcpy(&live[m].key.kind, entry + 12, 4);
        if (!join_cue_key(e, cue, &live[m].key)) {
            char why[320];
            double time;
            uint32_t seq;
            memcpy(&time, entry, 8);
            memcpy(&seq, entry + 8, 4);
            join_note_record("md#%u,kind=%u,seq=%u,time=%.17g,cue=%llx", i, live[m].key.kind, seq, time,
                             JOIN_P(cue));
            snprintf(why, sizeof(why), "cue_key:%s", join_fault);
            free(live);
            join_keys_reset();
            return join_fail_rx(JOIN_WHY_CAPTURE, why);
        }
        ++m;
    }
    join_md_rec *want = nmd ? malloc(nmd * sizeof(*want)) : NULL;
    unsigned char *taken = nmd ? calloc(nmd, 1) : NULL;
    if (nmd && (!want || !taken)) {
        free(live);
        free(want);
        free(taken);
        join_keys_reset();
        return join_fail_rx(JOIN_WHY_CAPTURE, "memory");
    }
    if (nmd) {
        memcpy(want, join_rx.t.md, nmd * sizeof(*want));
    }
    qsort(want, nmd, sizeof(*want), join_md_keysort);
    /* Pair by key; within one key the captured entries are taken in (time, seq) order. */
    for (uint32_t i = 0; i < m; i++) {
        live[i].key.time = 0, live[i].key.seq = 0;
    }
    qsort(live, m, sizeof(*live), join_md_live_cmp);
    uint32_t i = 0, j = 0, out;
    while (i < m || j < nmd) {
        int c = i == m ? 1 : j == nmd ? -1 : join_md_keycmp(&live[i].key, &want[j]);
        if (c < 0) {
            ++join_rx.md_extra;
            ++i;
            continue;
        }
        if (c > 0) {
            ++join_rx.md_missing;
            ++j;
            continue;
        }
        if (j + 1 < nmd && !join_md_keycmp(&want[j], &want[j + 1]) && (want[j].time != want[j + 1].time)) {
            ++join_rx.md_ambiguous;
        }
        memcpy(live[i].entry, &want[j].time, 8);
        memcpy(live[i].entry + 8, &want[j].seq, 4);
        live[i].key.time = want[j].time;
        live[i].key.seq = want[j].seq;
        /* The activation as the session had it (the save rounded it); further off than that rounding is a
         * difference. */
        if (live[i].key.activation != want[j].activation) {
            uintptr_t cue;
            memcpy(&cue, live[i].entry + 16, 8);
            if (join_activation_close(join_double(live[i].key.activation), join_double(want[j].activation))) {
                ++join_rx.md_activation_fixed;
            } else {
                ++join_rx.md_activation_far;
            }
            memcpy((void *)(cue + JOIN_CUE_ACTIVATION), &want[j].activation, 8);
            live[i].key.activation = want[j].activation;
        }
        live[i].paired = 1;
        taken[j] = 1;
        ++join_rx.md_applied;
        ++i;
        ++j;
    }
    /* Each unpaired session entry by the first key part the joiner has no counterpart for: name (no such
     * static cue on the heap), root (the cue's root instance), ordinal (its sub-cue slots), else kind or
     * state. */
    for (uint32_t k = 0; k < nmd; k++) {
        if (taken[k]) {
            continue;
        }
        unsigned part = !join_md_live_has(live, m, &want[k], 1)   ? 0
                        : !join_md_live_has(live, m, &want[k], 2) ? 1
                        : !join_md_live_has(live, m, &want[k], 3) ? 2
                                                                  : 3;
        ++join_rx.md_diff[part];
    }
    /* Samples with every key part: the first unpaired entries of each side in key order; both lists are
     * sorted by name, so the same names come first when a key part differs for many. */
    {
        unsigned rows = 0;
        char text[160], detail[300];
        for (uint32_t k = 0; k < nmd && rows < JOIN_ROW_SIDE; k++) {
            if (taken[k]) {
                continue;
            }
            const join_md_rec *r = &want[k];
            join_name_text(e, r->name, text, sizeof(text));
            join_row(
                    "md side=session name=%016llx root=%016llx ordinal=%08x kind=%u state=%u activation=%.17g time=%.17g seq=%u path=%s",
                    (unsigned long long)r->name, (unsigned long long)r->root, r->ordinal, r->kind, r->state,
                    join_double(r->activation), join_double(r->time), r->seq, text);
            ++rows;
        }
        rows = 0;
        for (uint32_t k = 0; k < m && rows < JOIN_ROW_SIDE; k++) {
            if (live[k].paired) {
                continue;
            }
            const join_md_rec *r = &live[k].key;
            double time;
            uint32_t seq;
            uintptr_t cue;
            memcpy(&time, live[k].entry, 8);
            memcpy(&seq, live[k].entry + 8, 4);
            memcpy(&cue, live[k].entry + 16, 8);
            join_cue_detail(e, cue, detail, sizeof(detail));
            join_row(
                    "md side=joiner name=%016llx root=%016llx ordinal=%08x kind=%u state=%u activation=%.17g time=%.17g seq=%u %s",
                    (unsigned long long)r->name, (unsigned long long)r->root, r->ordinal, r->kind, r->state,
                    join_double(r->activation), time, seq, detail);
            ++rows;
        }
    }
    join_keys_reset();
    free(taken);
    if (strict &&
        (join_rx.md_extra || join_rx.md_missing || join_rx.md_ambiguous || join_rx.md_activation_far)) {
        free(live);
        free(want);
        return join_fail_rx(JOIN_WHY_MISMATCH,
                            join_rx.md_activation_far && !join_rx.md_extra && !join_rx.md_missing
                                    ? "md_activation_far"
                                    : "md_heap_differs");
    }
    /* The heap: matched entries sorted by (time, seq), a sorted array being a valid min-heap; cancelled
     * entries gone, and in report mode the joiner's unmatched entries too (md_dropped): cues X4 instantiates
     * on every load, which the session ran at its own load long before T. The rows above still name each
     * one. */
    join_md_rec *order = m ? malloc(m * sizeof(*order)) : NULL;
    if (m && !order) {
        free(live);
        free(want);
        return join_fail_rx(JOIN_WHY_CAPTURE, "memory");
    }
    uint32_t kept = 0;
    for (uint32_t k = 0; k < m; k++) {
        if (!live[k].paired) {
            ++join_rx.md_dropped;
            continue;
        }
        memcpy(&order[kept].time, live[k].entry, 8);
        memcpy(&order[kept].seq, live[k].entry + 8, 4);
        order[kept].name = k;
        ++kept;
    }
    qsort(order, kept, sizeof(*order), join_md_order);
    for (uint32_t k = 0; k < kept; k++) {
        memcpy((unsigned char *)begin + (uintptr_t)k * 24, live[order[k].name].entry, 24);
    }
    out = kept;
    *(uintptr_t *)(e->scheduler + JOIN_MD_HEAP + 8) = begin + (uintptr_t)out * 24;
    memcpy(e->md_seq, &join_rx.t.gate.md_seq, 4);
    free(live);
    free(want);
    free(order);
    return 1;
}
#endif /* X4MP_RUST_JOIN */
