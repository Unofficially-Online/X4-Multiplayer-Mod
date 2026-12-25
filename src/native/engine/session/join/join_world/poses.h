#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: the settled pose restore and the cached parent keep after T+1 and T+2; GRAVP's shape
 * check. Included by session/join/join_world.h only. */

/* ---- The settled pose restore (GRAVP and VIEWP) ---- */

/* The session keeps a low-attention object's published pose stale in both views, and the joiner's load
 * publishes the live one during its first frames. After the boundaries of T+1 and T+2 the joiner puts the
 * session's pose back into each view of such an object, by runtime ID resolved at each boundary. */
/* the C twin's only */
static uint64_t join_runtime_of(const join_tables *mine, uint64_t portable); /* the second half */
/* in Rust: session/join/join_world/state.rs */
/* The rules, each learned from a split (see the history note). Every view of a GRAVP or VIEWP object whose
 * published attention is below JOIN_VIEWF_KEEP gets the session's pose back, by the view's slot. An entry
 * keeps its view's cached parent and drops for good once the view names another one (gravp_moved). The first
 * publication after the admission that differs is the load's and is mended (own0); any later one that is
 * neither the session's pose nor own0 is the engine's own, and the entry drops (gravp_moved_pose). The load's
 * publications are those of T+1 and T+2, one per view at most. The state belongs to the (object, slot) and is
 * shared by its entries (head). A publication seen at a later boundary is the engine's own, left and counted
 * (gravp_late). gravp_first= counts the first publications by distance from the session's pose:
 * < 1 m, < 100 m, < 1 km, < 10 km, more. */
/* The restore's set: built at the admission, applied on the main thread after the steps T+1 and T+2. */
static join_gravp_settled *join_gravp_set;
static uint32_t join_gravp_nset, join_gravp_setcap;
static uint64_t join_gravp_restored, join_gravp_checked, join_gravp_gone, join_gravp_moved,
        join_gravp_moved_pose;
static uint64_t join_gravp_first[5];
/* in Rust: session/join/join_world/poses_restore.rs */
static float join_gravp_dist(const unsigned char *own, const unsigned char *want) {
    float a[3], b[3];
    memcpy(a, own, 12);
    memcpy(b, want, 12);
    const float dx = a[0] - b[0], dy = a[1] - b[1], dz = a[2] - b[2], d2 = dx * dx + dy * dy + dz * dz;
    return d2 == d2 ? sqrtf(d2) : INFINITY; /* NaN counts as far */
}
/* GRAVP settled (native_gate_join_gravp_settled): the session keeps some objects of attention 3..5 stale too.
 * With the switch, a GRAVP object whose two views the session had equal, and every VIEWP object, is restored
 * below attention JOIN_GRAVP_SETTLED_KEEP as well; an object in flight stays under JOIN_VIEWF_KEEP; attention
 * 6 and more stay the joiner's. These entries (extra) are restored at the boundary after T+1 only, since a
 * fight soon makes the engine republish them; the low-attention ones keep the whole window. */
#define JOIN_GRAVP_SETTLED_KEEP 6u
#define JOIN_GRAVP_SETTLED_STEPS 1u
/* the load publishes at T+1 and T+2; later publications are the engine's own */
#define JOIN_GRAVP_LOAD_STEPS 2u
/* in Rust: session/join/join_world/state.rs */
static uint32_t join_gravp_step; /* the restore's boundary: steps after T (0: tests, every entry) */
static uint64_t join_gravp_late; /* status gravp_late=: views published anew at T+3 .. T+10, left */
static int join_gravp_settled_on;
/* in Rust: session/join/join_world/poses_restore.rs */
static int join_gravp_set_cmp(const void *a, const void *b) {
    const join_gravp_settled *x = a, *y = b;
    return x->runtime < y->runtime   ? -1
           : x->runtime > y->runtime ? 1
           : x->slot < y->slot       ? -1
                                     : x->slot > y->slot;
}
/* The set by (object, slot), each entry's head the first one of its object and slot (the holder of seen, own0
 * and dropped). */
static void join_gravp_set_heads(void) {
    if (join_gravp_nset > 1u) {
        qsort(join_gravp_set, join_gravp_nset, sizeof(*join_gravp_set), join_gravp_set_cmp);
    }
    for (uint32_t i = 0; i < join_gravp_nset; i++) {
        join_gravp_set[i].head = i && join_gravp_set[i - 1u].runtime == join_gravp_set[i].runtime &&
                                                 join_gravp_set[i - 1u].slot == join_gravp_set[i].slot
                                         ? join_gravp_set[i - 1u].head
                                         : i;
    }
}
static int join_gravp_attention_below(const join_tables *s, uint64_t portable, uint32_t keep) {
    uint32_t lo = 0, hi = s->nviewf;
    while (lo < hi) {
        uint32_t mid = lo + (hi - lo) / 2u;
        if (s->viewf[mid].portable < portable) {
            lo = mid + 1u;
        } else {
            hi = mid;
        }
    }
    if (lo >= s->nviewf || s->viewf[lo].portable != portable) {
        return 0; /* unknown: left to the joiner */
    }
    return s->viewf[lo].attention[0] < keep && (s->viewf[lo].attention[1] & ~JOIN_VIEWF_INFLIGHT) < keep;
}
static int join_gravp_low_attention(const join_tables *s, uint64_t portable) {
    return join_gravp_attention_below(s, portable, JOIN_VIEWF_KEEP);
}
/* GRAVP records are sorted by (portable, rel): the object's two views, both present and equal. */
static int join_gravp_views_equal(const join_tables *s, uint32_t i) {
    const join_gravp_rec *a = &s->gravp[i], *b = NULL;
    if (i + 1u < s->ngravp && s->gravp[i + 1u].portable == a->portable) {
        b = &s->gravp[i + 1u];
    } else if (i && s->gravp[i - 1u].portable == a->portable) {
        b = &s->gravp[i - 1u];
    }
    return b && b->rel != a->rel && (a->flags & b->flags & JOIN_GRAVP_PRESENT) &&
           !memcmp(a->pose, b->pose, sizeof(a->pose));
}
/* status gravp_settled=on:entries beyond the low-attention ones:entries classed by the live attention */
static uint64_t join_gravp_settled_extra;
/* GRAVP stale: the published attention word is as stale as the pose. So an object whose two views the session
 * had equal is classed by its live attention at T as well (ATTN): below JOIN_VIEWF_KEEP it is restored like a
 * low one, below JOIN_GRAVP_SETTLED_KEEP like a settled one. X4 publishes an object at a low live attention no
 * more, so one whose attention fell in the middle of a move keeps two different poses: below JOIN_VIEWF_KEEP
 * both views come back, equal or not. An object without an ATTN record, or one in flight at a higher live
 * attention, stays as it was. Rides on native_gate_join_gravp_settled. */
static uint64_t join_gravp_stale;
/* views left to the engine: a publication in progress at T (status gravp_settled's last number) */
static uint64_t join_gravp_progress;
/* in Rust: session/join/join_world/poses_restore.rs */
static uint32_t join_gravp_live_attention(const join_tables *s, uint64_t portable) {
    uint32_t lo = 0, hi = s->nattn;
    while (lo < hi) {
        const uint32_t mid = lo + (hi - lo) / 2u;
        if (s->attn[mid].portable < portable) {
            lo = mid + 1u;
        } else {
            hi = mid;
        }
    }
    return lo < s->nattn && s->attn[lo].portable == portable ? s->attn[lo].level : UINT32_MAX;
}
/* Whether the session has a publication of the object in progress at T: a one-shot cache specification
 * started in the frame of T (SPEC, sorted by portable ID and kind). A ship that changes its zone gets one,
 * and the session itself completes its two views at T+1, so the joiner's publication of T+1 is the session's
 * and must stay. */
#define JOIN_SPEC_ONE_SHOT 7u
/* in Rust: session/join/join_world/poses_restore.rs */
static int join_spec_in_progress(const join_tables *s, uint64_t portable) {
    uint32_t lo = 0, hi = s->nspec;
    double now = 0, last = 0;
    while (lo < hi) {
        const uint32_t mid = lo + (hi - lo) / 2u;
        const join_spec_rec *r = &s->spec[mid];
        if (r->portable < portable || (r->portable == portable && r->kind < JOIN_SPEC_ONE_SHOT)) {
            lo = mid + 1u;
        } else {
            hi = mid;
        }
    }
    if (lo >= s->nspec || s->spec[lo].portable != portable || s->spec[lo].kind != JOIN_SPEC_ONE_SHOT) {
        return 0;
    }
    memcpy(&now, &s->gate.game, 8);
    memcpy(&last, &s->spec[lo].last, 8);
    return last > now - 0.05 && last < now + 0.05; /* a frame is 1/30 s */
}
/* How the restore takes an object: 1 through the whole window, 2 at the first boundary only (extra), 0 not
 * (the joiner's own). equal: the session's two views hold one pose. *stale: classed by the live attention
 * where the published one left it out. At a low live attention two different poses are a publication that
 * stopped half way, for good (a ship that flew on, or a fighter moved from a carrier's pad into its storage:
 * one view the pad, the other the storage); that is not in flight. */
static int join_gravp_class(const join_tables *s, uint64_t portable, int equal, int *stale) {
    *stale = 0;
    if (join_gravp_settled_on && join_spec_in_progress(s, portable)) {
        /* the session completes it at T+1 */
        ++join_gravp_progress;
        return 0;
    }
    if (join_gravp_low_attention(s, portable)) {
        return 1;
    }
    if (!join_gravp_settled_on) {
        return 0;
    }
    const uint32_t live = join_gravp_live_attention(s, portable);
    if (live < JOIN_VIEWF_KEEP) {
        *stale = 1;
        return 1;
    }
    if (!equal) {
        return 0; /* in flight */
    }
    if (join_gravp_attention_below(s, portable, JOIN_GRAVP_SETTLED_KEEP)) {
        return 2;
    }
    if (live < JOIN_GRAVP_SETTLED_KEEP) {
        *stale = 1;
        return 2;
    }
    return 0;
}
static void join_gravp_settled_build(const join_tables *s, const join_tables *mine) {
    const uint32_t cur = join_view_index();
    free(join_gravp_set);
    join_gravp_set = NULL;
    join_gravp_nset = join_gravp_setcap = 0;
    join_gravp_restored = join_gravp_checked = join_gravp_gone = join_gravp_moved = 0;
    join_gravp_moved_pose = join_gravp_late = 0;
    memset(join_gravp_first, 0, sizeof(join_gravp_first));
    join_gravp_settled_extra = join_gravp_stale = 0;
    join_gravp_progress = 0;
    for (uint32_t i = 0; i < s->ngravp; i++) {
        const join_gravp_rec *a = &s->gravp[i];
        int stale = 0;
        if (!(a->flags & JOIN_GRAVP_PRESENT) || a->rel > 1u) {
            continue;
        }
        const int klass = join_gravp_class(
                s, a->portable, join_gravp_low_attention(s, a->portable) || join_gravp_views_equal(s, i),
                &stale);
        if (!klass) {
            continue;
        }
        const int low = klass == 1;
        const uint64_t runtime = join_runtime_of(mine, a->portable);
        join_gravp_settled e = {runtime, cur ^ a->rel, 0u, a->pose, NULL, {0}, 0, !low, 0u};
        if (runtime && !JOIN_PUSH(join_gravp_set, join_gravp_nset, join_gravp_setcap, e)) {
            join_gravp_set_heads();
            return;
        }
        if (runtime && !low) {
            ++join_gravp_settled_extra;
        }
        if (runtime && stale) {
            ++join_gravp_stale;
        }
    }
    /* VIEWP: the other zone-held objects' settled poses, both slots */
    for (uint32_t i = 0; i < s->nviewp; i++) {
        int stale = 0;
        const int klass = join_gravp_class(s, s->viewp[i].portable, 1, &stale);
        if (!klass) {
            continue;
        }
        const int low = klass == 1;
        const uint64_t runtime = join_runtime_of(mine, s->viewp[i].portable);
        if (runtime && !low) {
            join_gravp_settled_extra += 2u;
        }
        if (runtime && stale) {
            join_gravp_stale += 2u;
        }
        for (uint32_t v = 0; v < 2u && runtime; v++) {
            join_gravp_settled e = {runtime, v, 0u, s->viewp[i].pose, NULL, {0}, 0, !low, 0u};
            if (!JOIN_PUSH(join_gravp_set, join_gravp_nset, join_gravp_setcap, e)) {
                join_gravp_set_heads();
                return;
            }
        }
    }
    join_gravp_set_heads();
}

/* ---- The view switches (diagnostic) ---- */

/* in Rust: session/join/join_world/state.rs */
/* native_gate_join_view_skip (diagnostic, a joiner): view-bank writes of the admission left out. 1 VIEWF
 * (written only with native_gate_join_viewf_write), 2 VIEWK, 4 the pose restores after T+1, 8 GRAVD. A bank
 * written settled that X4 does not republish would alternate once the gate stops. */
static unsigned join_view_skip;
/* native_gate_join_viewf_write (diagnostic, off): the joiner writes the session's VIEWF words. With them a
 * joiner's window alternated two camera views after its STOP; the census is the same without them. The
 * package still carries VIEWF: the restore selects its low-attention objects by the session's published
 * attention. */
static int join_viewf_write;
/* native_gate_join_viewf_bits (diagnostic, 0): without join_viewf_write, only these bits of the session's
 * VIEWF flag words, never on a kept object. PropagateCacheFlags republishes a view's part only while the
 * view's word holds its bit: 1 the cached parent, 2 the children, 8 the pose, 0x40 the attention. */
static uint32_t join_viewf_bits;

/* ---- The cached parent keep (GRAVD keep) ---- */

/* A view's cached parent is a counted reference: X4 takes one on the new parent and gives the old one back.
 * The store takes and gives references as the engine does, but keeps an old parent's last reference (status
 * gravd_keep's last number): a count too high only keeps an object's memory, a count too low frees it under
 * an owner. */
#define JOIN_REF_COUNT 0x40u
#define JOIN_REF_STATE 0x44u
#define JOIN_KEEP_LIVE_PARENT 0x70u /* a component's live parent */
#define JOIN_KEEP_VIEW_WORD 0x3cu /* a view block's flags word */
/* in Rust: session/join/join_world/state.rs */
static uint64_t join_parent_last;
/* in Rust: session/join/join_world/poses_restore.rs */
/* One reference given back as the engine does. 0: it is the last one and stays; -1: the count does not read. */
static int join_ref_give(unsigned char *object) {
    LONG seen = 0;
    if (!object || !join_read(object + JOIN_REF_COUNT, &seen, 4)) {
        return -1;
    }
    volatile LONG *count = (volatile LONG *)(object + JOIN_REF_COUNT);
    for (;;) {
        seen = *count;
        if (seen <= 1) {
            return 0;
        }
        if (InterlockedCompareExchange(count, seen - 1, seen) == seen) {
            return 1;
        }
    }
}
/* in Rust: session/join/join_world/poses_restore.rs */
static int join_view_parent_set(unsigned char *slot, unsigned char *want) {
    unsigned char *have = NULL;
    LONG seen = 0;
    if (!join_read(slot, &have, 8) || have == want) {
        return 0;
    }
    if (want && !join_read(want + JOIN_REF_COUNT, &seen, 4)) {
        return 0;
    }
    if (want) {
        (void)InterlockedCompareExchange((volatile LONG *)(want + JOIN_REF_STATE), 2, 1);
        (void)InterlockedIncrement((volatile LONG *)(want + JOIN_REF_COUNT));
    }
    memcpy(slot, &want, 8);
    join_parent_last += !join_ref_give(have);
    return 1;
}
/* in Rust: session/join/join_world/state.rs */
/* GRAVD keep (rides on native_gate_join_gravp_settled): the joiner's first publication after its load writes
 * the live parent over the current view's, undoing the admission where the session's view was stale. So for
 * every ship at a low live attention (ATTN below JOIN_VIEWF_KEEP) the admission's cached parents go back
 * after the steps T+1 and T+2 where a publication changed them, with the view word of the session's
 * unpublished view (VIEWK), unless the ship's live parent changed in that step. Status gravd_keep=entries:put
 * back:dropped:last references kept. */
static join_gravd_keep_rec *join_gravd_keep;
static uint32_t join_gravd_nkeep, join_gravd_keepcap;
static uint64_t join_gravd_kept, join_gravd_keep_dropped;
/* in Rust: session/join/join_world/poses_restore.rs */
static int join_viewk_word(const join_tables *s, uint64_t portable, uint32_t rel, uint32_t *word) {
    uint32_t lo = 0, hi = s->nviewk;
    while (lo < hi) {
        const uint32_t mid = lo + (hi - lo) / 2u;
        const join_viewk_rec *r = &s->viewk[mid];
        if (r->portable < portable || (r->portable == portable && r->rel < rel)) {
            lo = mid + 1u;
        } else {
            hi = mid;
        }
    }
    if (lo >= s->nviewk || s->viewk[lo].portable != portable || s->viewk[lo].rel != rel ||
        s->viewk[lo].flags) {
        return 0;
    }
    *word = s->viewk[lo].vflags;
    return 1;
}
static void join_gravd_keep_build(const join_tables *s, const join_tables *mine) {
    const uint32_t cur = join_view_index();
    free(join_gravd_keep);
    join_gravd_keep = NULL;
    join_gravd_nkeep = join_gravd_keepcap = 0;
    join_gravd_kept = join_gravd_keep_dropped = 0;
    if (!join_gravp_settled_on) {
        return;
    }
    for (uint32_t i = 0; i < s->ngravd; i++) {
        const join_gravd_rec *r = &s->gravd[i];
        join_gravd_keep_rec e;
        memset(&e, 0, sizeof(e));
        if ((r->flags & JOIN_GRAVD_UNMAPPED) || r->rel > 1u ||
            join_gravp_live_attention(s, r->portable) >= JOIN_VIEWF_KEEP) {
            continue;
        }
        if (join_spec_in_progress(s, r->portable)) {
            continue; /* the session completes this publication at T+1: the engine's */
        }
        e.runtime = join_runtime_of(mine, r->portable);
        e.slot = cur ^ r->rel;
        unsigned char *object = join_object(e.runtime);
        if (!object || !join_read(object + JOIN_KEEP_LIVE_PARENT, &e.live, 8)) {
            continue;
        }
        if (!(r->flags & JOIN_GRAVD_NONE) && !(e.want = join_runtime_of(mine, r->parent))) {
            continue;
        }
        e.has_word = (uint32_t)join_viewk_word(s, r->portable, r->rel, &e.word);
        if (!JOIN_PUSH(join_gravd_keep, join_gravd_nkeep, join_gravd_keepcap, e)) {
            return;
        }
    }
}
/* After a step of the load's publications (T+1, T+2), before the poses' restore. */
static void join_gravd_keep_apply(void) {
    for (uint32_t i = 0; i < join_gravd_nkeep; i++) {
        join_gravd_keep_rec *e = &join_gravd_keep[i];
        unsigned char *live = NULL, *have = NULL;
        if (e->dropped) {
            continue;
        }
        unsigned char *object = join_object(e->runtime), *want = e->want ? join_object(e->want) : NULL;
        if (!object || (e->want && !want) || !join_read(object + JOIN_KEEP_LIVE_PARENT, &live, 8)) {
            e->dropped = 1;
            continue;
        }
        if (live != e->live) {
            /* the ship changed its parent in this step: the engine's own */
            e->dropped = 1;
            ++join_gravd_keep_dropped;
            continue;
        }
        unsigned char *slot = object + JOIN_VIEW_SLOTS + (size_t)e->slot * 0x80u;
        if (!join_read(slot, &have, 8) || have == want) {
            continue;
        }
        if (!join_view_parent_set(slot, want)) {
            continue;
        }
        ++join_gravd_kept;
        if (e->has_word) {
            (void)join_poke((uintptr_t)(slot + JOIN_KEEP_VIEW_WORD), &e->word, 4);
        }
    }
}
/* Each entry's view's cached parent at the end of the admission, after GRAVD wrote the ships' ones. */
static void join_gravp_settled_parents(void) {
    for (uint32_t i = 0; i < join_gravp_nset; i++) {
        unsigned char *object = join_object(join_gravp_set[i].runtime), *parent = NULL;
        if (object &&
            join_read(object + JOIN_VIEW_SLOTS + (size_t)join_gravp_set[i].slot * 0x80u, &parent, 8)) {
            join_gravp_set[i].parent = parent;
        }
    }
}
static void join_gravp_restore(void) {
    if (join_view_skip & 4u) {
        return;
    }
    for (uint32_t i = 0; i < join_gravp_nset; i++) {
        /* h: the state of the object's slot */
        join_gravp_settled *e = &join_gravp_set[i], *h = &join_gravp_set[e->head];
        if (h->dropped || (e->extra && join_gravp_step > JOIN_GRAVP_SETTLED_STEPS)) {
            continue;
        }
        unsigned char *object = join_object(e->runtime);
        const unsigned char *want = e->pose;
        if (!object) {
            ++join_gravp_gone;
            continue;
        }
        unsigned char *parent = NULL;
        if (!join_read(object + JOIN_VIEW_SLOTS + (size_t)e->slot * 0x80u, &parent, 8)) {
            continue;
        }
        if (parent != e->parent) {
            /* republished by the engine */
            h->dropped = 1;
            ++join_gravp_moved;
            continue;
        }
        unsigned char *pose = NULL, own[0x40];
        if (!join_read(object + JOIN_VIEW_SLOTS + (size_t)e->slot * 0x80u + JOIN_VIEW_POSE, &pose, 8) ||
            !pose || !join_read(pose, own, sizeof(own))) {
            continue;
        }
        ++join_gravp_checked;
        if (!memcmp(own, want, sizeof(own))) {
            continue; /* the session's pose */
        }
        if (join_gravp_step > JOIN_GRAVP_LOAD_STEPS) {
            /* after the load's frames: the engine's own */
            h->dropped = 1;
            ++join_gravp_late;
            continue;
        }
        if (!h->seen) {
            /* the slot's first publication since the admission: the load's */
            const float d = join_gravp_dist(own, want);
            ++join_gravp_first[d < 1.0f ? 0 : d < 100.0f ? 1 : d < 1000.0f ? 2 : d < 10000.0f ? 3 : 4];
            memcpy(h->own0, own, sizeof(own));
            h->seen = 1;
        } else if (memcmp(own, h->own0, sizeof(own))) {
            /* the engine's own */
            h->dropped = 1;
            ++join_gravp_moved_pose;
            continue;
        }
        if (join_poke((uintptr_t)pose, want, 0x40)) {
            ++join_gravp_restored;
        }
    }
}

/* ---- GRAVP's shape check ---- */

/* in Rust: session/join/join_world/shapes_census.rs */
/* GRAVP by (portable, rel), each once; rel 0 or 1, known flags, no bytes without a pose. */
static int join_gravp_shape(const join_gravp_rec *g, uint32_t n) {
    for (uint32_t i = 0; i < n; i++) {
        const join_gravp_rec *r = &g[i];
        if (!r->portable || r->rel > 1u || (r->flags & ~JOIN_GRAVP_PRESENT) ||
            (i && join_gravp_cmp(&g[i - 1], r) >= 0)) {
            return 0;
        }
        if (!(r->flags & JOIN_GRAVP_PRESENT)) {
            for (unsigned b = 0; b < sizeof(r->pose); b++) {
                if (r->pose[b]) {
                    return 0;
                }
            }
        }
    }
    return 1;
}
#endif
