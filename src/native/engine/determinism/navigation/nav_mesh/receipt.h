/* Nav meshes, part: the receipt and the hot join's terms. */

/* ---- The receipt and the hot join ---- */

static unsigned char *join_object(uint64_t runtime); /* session/join/join_world.h */
#ifdef X4_RUST_BRIDGE
extern int32_t x4sown_object_left_out(uintptr_t object);
#endif
/* The object is there, and in no sector one PC decides for (perf/sector_owner): its builds are that PC's own. */
static int nmesh_exists_native(uint64_t id) {
    const void *object = join_object(id);
#ifdef X4_RUST_BRIDGE
    return object && !x4sown_object_left_out((uintptr_t)object);
#else
    return object != NULL;
#endif
}
/* The object is there, wherever it lies. */
static int nmesh_is_there_native(uint64_t id) {
    return join_object(id) != NULL;
}
/* Index of v in the sorted terms, or -1. */
static int64_t nmesh_term_find(const uint64_t *a, uint32_t n, uint64_t v) {
    uint32_t lo = 0, hi = n;
    while (lo < hi) {
        uint32_t mid = lo + (hi - lo) / 2u;
        if (a[mid] < v) {
            lo = mid + 1u;
        } else {
            hi = mid;
        }
    }
    return lo < n && a[lo] == v ? (int64_t)lo : -1;
}
/* The folded terms, sorted, each once (the array grows). */
static void nmesh_known_add(uint64_t term) {
    uint32_t lo = 0, hi = nmesh_nknown;
    while (lo < hi) {
        uint32_t mid = lo + (hi - lo) / 2u;
        if (nmesh_known[mid] < term) {
            lo = mid + 1u;
        } else {
            hi = mid;
        }
    }
    if (lo < nmesh_nknown && nmesh_known[lo] == term) {
        return;
    }
    if (nmesh_nknown == nmesh_known_cap) {
        uint32_t cap = nmesh_known_cap ? nmesh_known_cap * 2u : 64u;
        uint64_t *grown = realloc(nmesh_known, (size_t)cap * sizeof(*grown));
        if (!grown) {
            return;
        }
        nmesh_known = grown;
        nmesh_known_cap = cap;
    }
    memmove(nmesh_known + lo + 1, nmesh_known + lo, (size_t)(nmesh_nknown - lo) * sizeof(*nmesh_known));
    nmesh_known[lo] = term;
    ++nmesh_nknown;
}
/* The hot join's terms let go (a new arming). */
static void nmesh_join_forget(void) {
    free(nmesh_known);
    free(nmesh_skip);
    free(nmesh_skip_used);
    nmesh_known = nmesh_skip = NULL;
    nmesh_skip_used = NULL;
    nmesh_nknown = nmesh_known_cap = nmesh_nskip = 0;
    nmesh_skip_until = nmesh_skipped = nmesh_slots_quiet = 0;
}
/* 'async': a hot join's T (every session client at its save tick; a joiner at its admission, from 0). A
 * build in flight at T is released at T; builds taken from T to T + NMESH_JOIN_WINDOW are built inside their
 * join. */
static void nmesh_window_set(uint64_t from, uint64_t until) {
    if (!nmesh_lock_ready) {
        return;
    }
    EnterCriticalSection(&nmesh_lock);
    nmesh_win_on = 1;
    nmesh_win_from = from;
    nmesh_win_until = until;
    LeaveCriticalSection(&nmesh_lock);
}
/* gate.nav_mesh_window(T): 1 set ('async'), 0 refused. */
static int nmesh_window_at(uint64_t t) {
    if (!nmesh_installed || nmesh_mode != NMESH_ASYNC) {
        return 0;
    }
    nmesh_window_set(t, t + NMESH_JOIN_WINDOW);
    return 1;
}
/* Hot join: the receipt, its build count and the folded terms (gated modes; the saver's package). */
static int nmesh_join_state(uint64_t *receipt, uint64_t *builds, const uint64_t **terms, uint32_t *n) {
    if (!nmesh_installed || !nmesh_gated_mode()) {
        return 0;
    }
    *receipt = nmesh_receipt;
    *builds = nmesh_receipt_builds;
    *terms = nmesh_known;
    *n = nmesh_nknown;
    return 1;
}
/* A joiner's admission: the session's receipt and count, its terms left out once each at the joins up to
 * until. 'async': its builds up to until inside their joins (its catch-up as in 'sync'). */
static int nmesh_join_adopt(uint64_t receipt, uint64_t builds, const uint64_t *terms, uint32_t n,
                            uint64_t until) {
    if (!nmesh_installed || !nmesh_gated_mode()) {
        return 0;
    }
    uint64_t *skip = n ? malloc((size_t)n * sizeof(*skip)) : NULL;
    unsigned char *used = n ? calloc(n, 1) : NULL;
    if (n && (!skip || !used)) {
        free(skip);
        free(used);
        return 0;
    }
    if (n) {
        memcpy(skip, terms, (size_t)n * sizeof(*skip));
    }
    free(nmesh_skip);
    free(nmesh_skip_used);
    nmesh_skip = skip;
    nmesh_skip_used = used;
    nmesh_nskip = n;
    nmesh_skip_until = until;
    nmesh_skipped = 0;
    for (uint32_t i = 0; i < n; i++) {
        nmesh_known_add(terms[i]);
    }
    nmesh_receipt = receipt;
    nmesh_receipt_builds = builds;
    if (nmesh_mode == NMESH_ASYNC) {
        nmesh_window_set(0, until);
    }
    return 1;
}
/* The receipt for the declared state (gated modes; 'async' names its model). */
static int nmesh_frame_text(char *out, size_t cap) {
    if (!nmesh_installed || !nmesh_gated_mode()) {
        return 0;
    }
    int n = nmesh_mode == NMESH_ASYNC
                    ? snprintf(out, cap, "NMESH_A1:%08x:%llu:%016llx", nmesh_model_hash(),
                               (unsigned long long)nmesh_receipt_builds, (unsigned long long)nmesh_receipt)
                    : snprintf(out, cap, "NMESH_1:%llu:%016llx", (unsigned long long)nmesh_receipt_builds,
                               (unsigned long long)nmesh_receipt);
    return n > 0 && (size_t)n < cap ? n : 0;
}
