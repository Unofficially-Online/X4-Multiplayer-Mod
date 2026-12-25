/* Deterministic OOS Sector::Move stride, WakeTreeInsert wake staggering, and X4MP_AI_BUDGET
 * on the Linux X4 9.00 executable (611726 & 634655 via LX()). Included by gate_linux.c only.
 *
 * Linux twin of src/native/rust/engine/perf/oos_stride/{mod,dispatch,sites}.rs:
 *   1. U::Sector::Move (0x127cf40): skips off-stride OOS sectors (attention < 5) using portable
 *      world_identity_key via perf_engine's x4perf_oos_should_tick_sector (fail closed on key == 0).
 *   2. WakeTreeInsert (0x10f32f0): deterministically staggers OOS AI timed wakes via
 *      perf_engine's x4perf_oos_stagger_wake (matching Windows bit-for-bit when switches match).
 *   3. X4MP_AI_BUDGET (default 2 = 160 OOS wakes/tick on experimental; 0 = off; 1 = observe; 20..2000 = custom):
 *      runs right before AIDirector::Move (0x10e27a0, via gate_boot_hold.h or fallback entry hook),
 *      sorts due OOS wakes by ascending (wake_bits, entity_key), and deterministically defers
 *      excess OOS wakes across now + (1 + excess_idx % 8) * step_dt using X4's WakeTreeRebalanceForErase
 *      (0x10f26c0) and WakeTreeInsert trampoline (0x10f32f0).
 *
 * Installs lazily at boot_phase == 3 (zero pin conflicts with start-time hashes). When both
 * X4MP_OOS_STRIDE=0 and X4MP_AI_BUDGET=0, zero code sites are patched (zero-overhead no-op). */
#ifndef X4MP_LINUX_GATE_OOS_STRIDE_H
#define X4MP_LINUX_GATE_OOS_STRIDE_H

#define LX_OOS_SECTOR_MOVE_VA 0x127cf40u
#define LX_OOS_WAKE_INSERT_VA 0x10f32f0u
#define LX_OOS_WAKE_ERASE_VA 0x10f26c0u
#define LX_OOS_SECTOR_VTABLE_VA 0x3d1d850u

#define LX_OOS_HIGH_ATT_MIN 5
#define LX_OOS_MAX_SECTOR_HOPS 16u
#define LX_OOS_MAX_WAKE_WALK 2048u
#define LX_OOS_MAX_CANDIDATES 1024u
#define LX_OOS_MAX_TREE_DEPTH 64u
#define LX_OOS_DEFER_SPREAD 8u
#define LX_OOS_DEFAULT_BUDGET 160u
#define LX_OOS_MIN_BUDGET 20u
#define LX_OOS_MAX_BUDGET 2000u

/* Near-page layout for trampolines & jumps (4096 bytes). */
#define LX_OOS_JMP_SECTOR 0x00u
#define LX_OOS_TRAMP_SECTOR 0x20u
#define LX_OOS_JMP_WAKE 0x60u
#define LX_OOS_TRAMP_WAKE 0x80u
#define LX_OOS_JMP_AIMOVE 0xc0u
#define LX_OOS_TRAMP_AIMOVE 0xe0u

typedef void (*lx_oos_unary_fn)(void *);
typedef void *(*lx_oos_wake_insert_fn)(void *, double *, void **);

typedef struct {
    uint64_t wake_bits;
    uint64_t entity_key;
    unsigned char *ctx;
    unsigned char *node;
} lx_oos_wake_cand;

static const unsigned char lx_oos_sector_prologue[8] = {0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54};
static const unsigned char lx_oos_wake_prologue[7] = {0x41, 0x56, 0x41, 0x55, 0x49, 0x89, 0xf5};
static const unsigned char lx_oos_aimove_prologue[6] = {0x55, 0x48, 0x89, 0xe5, 0x41, 0x57};

static unsigned char *lx_oos_page;
static int lx_oos_sector_installed, lx_oos_wake_installed, lx_oos_aimove_installed;
static uint64_t lx_oos_sector_orig, lx_oos_sector_patched;
static uint64_t lx_oos_wake_orig, lx_oos_wake_patched;
static uint64_t lx_oos_aimove_orig, lx_oos_aimove_patched;
static unsigned lx_oos_refused;

static int lx_oos_attempted;
static int lx_aib_parsed;
static unsigned lx_aib_mode; /* 0 off, 1 observe, 2 active */
static unsigned lx_aib_budget;

static unsigned char *lx_oos_wake_tree;
static lx_oos_wake_cand lx_oos_cands[LX_OOS_MAX_CANDIDATES];
static volatile uint64_t lx_oos_w_stag, lx_oos_s_skip, lx_oos_s_calls;
static volatile uint64_t lx_aib_due_total, lx_aib_defer_total, lx_aib_peak_due;

static unsigned lx_oos_stride_mode_now(void) {
#ifdef X4_RUST_BRIDGE
    return (unsigned)x4perf_oos_stride_mode();
#else
    return 0u;
#endif
}

static void lx_aib_read_env(void) {
    if (lx_aib_parsed) {
        return;
    }
    lx_aib_parsed = 1;
    const char *env = getenv("X4MP_AI_BUDGET");
    if (!env || !env[0]) {
        lx_aib_mode = 2u;
        lx_aib_budget = LX_OOS_DEFAULT_BUDGET;
        return;
    }
    char *end = NULL;
    unsigned long v = strtoul(env, &end, 10);
    if (!end || *end != '\0') {
        lx_aib_mode = 0u;
        lx_aib_budget = 0u;
        return;
    }
    if (v == 1ul) {
        lx_aib_mode = 1u;
        lx_aib_budget = LX_OOS_DEFAULT_BUDGET;
    } else if (v == 2ul) {
        lx_aib_mode = 2u;
        lx_aib_budget = LX_OOS_DEFAULT_BUDGET;
    } else if (v >= LX_OOS_MIN_BUDGET && v <= LX_OOS_MAX_BUDGET) {
        lx_aib_mode = 2u;
        lx_aib_budget = (unsigned)v;
    } else {
        lx_aib_mode = 0u;
        lx_aib_budget = 0u;
    }
}

static unsigned lx_aib_mode_now(void) {
    lx_aib_read_env();
    return lx_aib_mode;
}

typedef struct {
    uint64_t rid;
    uint64_t key;
} lx_oos_sec_slot;

#define LX_OOS_SEC_CACHE_SLOTS 256u
static lx_oos_sec_slot lx_oos_sec_cache[LX_OOS_SEC_CACHE_SLOTS];

static uint64_t lx_oos_portable_key(uint64_t rid) {
    if (!rid) {
        return 0;
    }
    unsigned klass = WORLD_KEY_NONE;
    uint64_t key = world_identity_key(rid, &klass);
    return (key && klass != WORLD_KEY_NONE) ? key : 0;
}

/* Direct-mapped L1 cache for static sector runtime_id -> portable saved key (~150 sectors total). */
static inline uint64_t lx_oos_sector_key(uint64_t sector_rid) {
    if (!sector_rid) {
        return 0;
    }
    if (world_identity_sealed) {
        const unsigned slot = (unsigned)((sector_rid * 0x9e3779b97f4a7c15ULL) >> 56) & (LX_OOS_SEC_CACHE_SLOTS - 1u);
        if (lx_oos_sec_cache[slot].rid == sector_rid) {
            return lx_oos_sec_cache[slot].key;
        }
        unsigned klass = WORLD_KEY_NONE;
        uint64_t key = world_identity_key(sector_rid, &klass);
        if (key && klass == WORLD_KEY_SAVED) {
            lx_oos_sec_cache[slot].rid = sector_rid;
            lx_oos_sec_cache[slot].key = key;
            return key;
        }
        return (key && klass != WORLD_KEY_NONE) ? key : 0;
    }
    return lx_oos_portable_key(sector_rid);
}

static uint64_t lx_oos_entity_sector_rid(const unsigned char *entity) {
    const void *sector_vt = (const void *)LX(LX_OOS_SECTOR_VTABLE_VA);
    const unsigned char *cur = entity;
    for (unsigned hop = 0; hop < LX_OOS_MAX_SECTOR_HOPS && cur; hop++) {
        void *vt = NULL;
        if (!gate_read_local(cur, &vt, 8)) {
            break;
        }
        if (vt == sector_vt) {
            uint64_t rid = 0;
            return gate_read_local(cur + 8, &rid, 8) ? rid : 0;
        }
        const unsigned char *parent = NULL;
        if (!gate_read_local(cur + 0x70, &parent, 8)) {
            break;
        }
        cur = parent;
    }
    return 0;
}

static int lx_oos_is_player_sector_rid(uint64_t sector_rid) {
    if (!sector_rid) {
        return 0;
    }
    int have_cached = 0;
    for (unsigned i = 0; i < 8u; i++) {
        uint64_t cached = __atomic_load_n(&lx_view_player_sector_rids[i], __ATOMIC_RELAXED);
        if (cached) {
            have_cached = 1;
            if (cached == sector_rid) {
                return 1;
            }
        }
    }
    if (have_cached || !lx_view_count) {
        return 0;
    }
    for (unsigned i = 0; i < lx_view_count && i < 8u; i++) {
        if (lx_view_points[i]) {
            uint64_t vp_sec = lx_oos_entity_sector_rid((const unsigned char *)lx_view_points[i]);
            if (vp_sec == sector_rid) {
                return 1;
            }
        }
    }
    return 0;
}

static double lx_oos_step_dt(void) {
    double dt = gate_tick_dt();
    return (isfinite(dt) && dt > 0.0) ? dt : (1.0 / 60.0);
}

static unsigned char *lx_oos_tree_next(unsigned char *tree, unsigned char *node) {
    unsigned char *right = NULL;
    if (!gate_read_local(node + 0x10, &right, 8)) {
        return NULL;
    }
    if (right) {
        unsigned char *cur = right;
        for (unsigned d = 0; d < LX_OOS_MAX_TREE_DEPTH; d++) {
            unsigned char *left = NULL;
            if (!gate_read_local(cur + 0x08, &left, 8)) {
                return NULL;
            }
            if (!left) {
                return cur;
            }
            cur = left;
        }
        return NULL;
    }
    unsigned char *child = node;
    for (unsigned d = 0; d < LX_OOS_MAX_TREE_DEPTH; d++) {
        unsigned char *parent = NULL;
        if (!gate_read_local(child + 0x00, &parent, 8)) {
            return NULL;
        }
        if (!parent || parent == tree) {
            return tree;
        }
        unsigned char *pleft = NULL;
        if (!gate_read_local(parent + 0x08, &pleft, 8)) {
            return NULL;
        }
        if (pleft == child) {
            return parent;
        }
        child = parent;
    }
    return NULL;
}

static void lx_oos_sort_cands(lx_oos_wake_cand *cands, unsigned len) {
    for (unsigned gap = len / 2u; gap > 0u; gap /= 2u) {
        for (unsigned i = gap; i < len; i++) {
            lx_oos_wake_cand cur = cands[i];
            unsigned j = i;
            while (j >= gap) {
                lx_oos_wake_cand prev = cands[j - gap];
                if (prev.wake_bits < cur.wake_bits ||
                    (prev.wake_bits == cur.wake_bits && prev.entity_key <= cur.entity_key)) {
                    break;
                }
                cands[j] = prev;
                j -= gap;
            }
            cands[j] = cur;
        }
    }
}

/* Erase one node from director->wake_tree (0x10e3bed..0x10e3c38 exact mirror). */
static void lx_oos_tree_erase(unsigned char *tree, unsigned char *node) {
    unsigned char *next = lx_oos_tree_next(tree, node);
    if (!next) {
        return;
    }
    unsigned char *begin = *(unsigned char **)(tree + 0x20);
    if (begin == node) {
        *(unsigned char **)(tree + 0x20) = next;
    }
    ((lx_oos_unary_fn)(void *)LX(LX_OOS_WAKE_ERASE_VA))(node);
    memset(node, 0, 16);
    *(unsigned char **)(node + 0x10) = *(unsigned char **)(tree + 0x10);
    *(unsigned char **)(tree + 0x10) = node;
    --(*(uint64_t *)(tree + 0x28));
}

/* Pre-AIDirector::Move OOS AI wake budget pass (deterministic across peers with same budget). */
static void lx_oos_before_ai_move(void *director) {
    if (!lx_aib_mode || !lx_aib_budget || !stats.active || boot_phase != 3 ||
        GetCurrentThreadId() != ui_thread || !director) {
        return;
    }
    unsigned char *tree = (unsigned char *)director + 0x1c0u;
    unsigned char *tls = gate_tls_self();
    if (!tls) {
        return;
    }
    double now = 0.0;
    memcpy(&now, tls + GATE_TLS_LINUX_TIME, 8);
    if (!isfinite(now) || now <= 0.0) {
        return;
    }
    unsigned char *node = NULL;
    if (!gate_read_local(tree + 0x20, &node, 8) || !node || node == tree) {
        return;
    }

    unsigned oos_count = 0;
    uint64_t total_oos_due = 0;
    for (unsigned walk = 0; walk < LX_OOS_MAX_WAKE_WALK && node && node != tree; walk++) {
        double wake_time = 0.0;
        if (!gate_read_local(node + 0x20, &wake_time, 8) || !isfinite(wake_time) || wake_time > now) {
            break;
        }
        unsigned char *ctx = NULL;
        unsigned char *entity = NULL;
        if (gate_read_local(node + 0x28, &ctx, 8) && ctx &&
            gate_read_local(ctx + 0x120, &entity, 8) && entity) {
            uint64_t entity_rid = 0;
            if (gate_read_local(entity + 0x08, &entity_rid, 8)) {
                uint64_t entity_key = lx_oos_portable_key(entity_rid);
                uint64_t sector_rid = lx_oos_entity_sector_rid(entity);
                uint64_t sector_key = lx_oos_sector_key(sector_rid);
                unsigned char *owned_node = NULL;
                if (entity_key && sector_key && !lx_oos_is_player_sector_rid(sector_rid) &&
                    gate_read_local(ctx + 0x1a8, &owned_node, 8) && owned_node == node) {
                    ++total_oos_due;
                    if (oos_count < LX_OOS_MAX_CANDIDATES) {
                        uint64_t wbits = 0;
                        memcpy(&wbits, &wake_time, 8);
                        lx_oos_cands[oos_count].wake_bits = wbits;
                        lx_oos_cands[oos_count].entity_key = entity_key;
                        lx_oos_cands[oos_count].ctx = ctx;
                        lx_oos_cands[oos_count].node = node;
                        ++oos_count;
                    }
                }
            }
        }
        node = lx_oos_tree_next(tree, node);
    }

    if (total_oos_due) {
        __atomic_fetch_add(&lx_aib_due_total, total_oos_due, __ATOMIC_RELAXED);
        uint64_t prev = __atomic_load_n(&lx_aib_peak_due, __ATOMIC_RELAXED);
        while (total_oos_due > prev &&
               !__atomic_compare_exchange_n(&lx_aib_peak_due, &prev, total_oos_due, 1, __ATOMIC_RELAXED,
                                            __ATOMIC_RELAXED)) {
        }
    }
    if (oos_count <= lx_aib_budget) {
        return;
    }
    const unsigned excess = oos_count - lx_aib_budget;
    if (lx_aib_mode == 1u) {
        __atomic_fetch_add(&lx_aib_defer_total, excess, __ATOMIC_RELAXED);
        return;
    }
    lx_oos_sort_cands(lx_oos_cands, oos_count);
    const double step_dt = lx_oos_step_dt();
    const lx_oos_wake_insert_fn orig_insert =
            lx_oos_wake_installed ? (lx_oos_wake_insert_fn)(void *)(lx_oos_page + LX_OOS_TRAMP_WAKE)
                                  : (lx_oos_wake_insert_fn)(void *)LX(LX_OOS_WAKE_INSERT_VA);
    uint64_t deferred = 0;
    for (unsigned idx = 0; idx < excess; idx++) {
        const lx_oos_wake_cand *c = &lx_oos_cands[lx_aib_budget + idx];
        unsigned char *cur_node = NULL;
        if (!gate_read_local(c->ctx + 0x1a8, &cur_node, 8) || cur_node != c->node) {
            continue;
        }
        const uint64_t slot_ahead = 1u + (uint64_t)(idx % LX_OOS_DEFER_SPREAD);
        double new_wake = now + (double)slot_ahead * step_dt;
        if (!isfinite(new_wake) || new_wake <= now) {
            continue;
        }
        lx_oos_tree_erase(tree, c->node);
        double wake_val = new_wake;
        void *ctx_slot = c->ctx;
        void *ins_node = orig_insert(tree, &wake_val, &ctx_slot);
        if (ins_node) {
            *(void **)(c->ctx + 0x1a8) = ins_node;
            *(double *)(c->ctx + 0x190) = new_wake;
            ++deferred;
        }
    }
    if (deferred) {
        __atomic_fetch_add(&lx_aib_defer_total, deferred, __ATOMIC_RELAXED);
    }
}

/* Detour for U::Sector::Move (0x127cf40): skip off-stride OOS sectors deterministically. */
static __attribute__((noinline)) void lx_oos_sector_move_hook(void *sector) {
    if (stats.active && boot_phase == 3 && GetCurrentThreadId() == ui_thread && sector) {
        int32_t attention = LX_OOS_HIGH_ATT_MIN;
        uint64_t sector_rid = 0;
        if (gate_read_local((const unsigned char *)sector + 0x1ec, &attention, 4) &&
            gate_read_local((const unsigned char *)sector + 0x08, &sector_rid, 8)) {
#ifdef X4_RUST_BRIDGE
            uint64_t sector_key = lx_oos_sector_key(sector_rid);
            if (sector_key && !lx_oos_is_player_sector_rid(sector_rid) &&
                !x4perf_oos_should_tick_sector(stats.issued, sector_key, attention)) {
                __atomic_fetch_add(&lx_oos_s_skip, 1, __ATOMIC_RELAXED);
                return;
            }
#endif
            if (attention < LX_OOS_HIGH_ATT_MIN) {
                __atomic_fetch_add(&lx_oos_s_calls, 1, __ATOMIC_RELAXED);
            }
        }
    }
    ((lx_oos_unary_fn)(void *)(lx_oos_page + LX_OOS_TRAMP_SECTOR))(sector);
}

/* Detour for WakeTreeInsert (0x10f32f0): stagger OOS AI timed wakes deterministically. */
static __attribute__((noinline)) void *lx_oos_wake_insert_hook(void *tree, double *wake_time_ptr,
                                                               void **ctx_slot_ptr) {
    if (tree && GetCurrentThreadId() == ui_thread) {
        lx_oos_wake_tree = (unsigned char *)tree;
    }
#ifdef X4_RUST_BRIDGE
    if (stats.active && boot_phase == 3 && GetCurrentThreadId() == ui_thread && wake_time_ptr &&
        ctx_slot_ptr && x4perf_oos_stride_mode() != 0) {
        double orig_wake = 0.0;
        unsigned char *ctx = NULL;
        if (gate_read_local(wake_time_ptr, &orig_wake, 8) && gate_read_local(ctx_slot_ptr, &ctx, 8) && ctx) {
            unsigned char *entity = NULL;
            if (gate_read_local(ctx + 0x120, &entity, 8) && entity) {
                int32_t attention = LX_OOS_HIGH_ATT_MIN;
                uint64_t entity_rid = 0;
                /* asked of the session's list of players' sectors, not of this PC's attention */
                if (gate_read_local(entity + 0x1ec, &attention, 4) &&
                    gate_read_local(entity + 0x08, &entity_rid, 8)) {
                    uint64_t entity_key = lx_oos_portable_key(entity_rid);
                    uint64_t sector_rid = lx_oos_entity_sector_rid(entity);
                    uint64_t sector_key = lx_oos_sector_key(sector_rid);
                    if (entity_key && sector_key && !lx_oos_is_player_sector_rid(sector_rid)) {
                        double next_wake = x4perf_oos_stagger_wake(orig_wake, lx_oos_step_dt(), sector_key,
                                                                   entity_key, attention);
                        uint64_t obits = 0, nbits = 0;
                        memcpy(&obits, &orig_wake, 8);
                        memcpy(&nbits, &next_wake, 8);
                        if (nbits != obits) {
                            __atomic_fetch_add(&lx_oos_w_stag, 1, __ATOMIC_RELAXED);
                            *wake_time_ptr = next_wake;
                            double cur_ctx_wake = 0.0;
                            if (gate_read_local(ctx + 0x190, &cur_ctx_wake, 8)) {
                                uint64_t cbits = 0;
                                memcpy(&cbits, &cur_ctx_wake, 8);
                                if (cbits == obits) {
                                    *(double *)(ctx + 0x190) = next_wake;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
#endif
    return ((lx_oos_wake_insert_fn)(void *)(lx_oos_page + LX_OOS_TRAMP_WAKE))(tree, wake_time_ptr,
                                                                              ctx_slot_ptr);
}

/* Fallback detour for AIDirector::Move (0x10e27a0) when boot_hold is not armed. */
static __attribute__((noinline)) void lx_oos_aimove_hook(void *director) {
    LARGE_INTEGER t0, t1;
    QueryPerformanceCounter(&t0);
    lx_oos_before_ai_move(director);
    ((lx_oos_unary_fn)(void *)(lx_oos_page + LX_OOS_TRAMP_AIMOVE))(director);
    QueryPerformanceCounter(&t1);
    lx_sb_add_move_us(ft_us(t0, t1));
}

static int lx_oos_patch_entry(uintptr_t va, unsigned jmp_off, const unsigned char *expect, size_t expect_len,
                              uint64_t *orig_out, uint64_t *patched_out) {
    unsigned char *entry = LX(va);
    if (!entry || memcmp(entry, expect, expect_len) != 0) {
        return 0;
    }
    intptr_t dist = (intptr_t)(lx_oos_page + jmp_off) - (intptr_t)(entry + 5);
    if (dist < INT32_MIN || dist > INT32_MAX) {
        return 0;
    }
    uint64_t orig = rd64(entry);
    uint64_t patched = orig;
    unsigned char *p = (unsigned char *)&patched;
    p[0] = 0xe9;
    int32_t rel = (int32_t)dist;
    memcpy(p + 1, &rel, 4);
    for (size_t i = 5; i < expect_len; i++) {
        p[i] = 0x90;
    }
    if (!gate_code_swap64(entry, orig, patched)) {
        return 0;
    }
    *orig_out = orig;
    *patched_out = patched;
    return 1;
}

static int lx_oos_prepare_page(void) {
    if (lx_oos_page) {
        return 1;
    }
    unsigned char *page = gate_near_page(LX(LX_OOS_WAKE_INSERT_VA));
    if (!page) {
        return 0;
    }
    memset(page, 0xcc, GATE_PAGE);
    /* Sector::Move jump + trampoline (8B prologue) */
    lxw_jump_write(page + LX_OOS_JMP_SECTOR, (void *)lx_oos_sector_move_hook);
    memcpy(page + LX_OOS_TRAMP_SECTOR, lx_oos_sector_prologue, sizeof(lx_oos_sector_prologue));
    lxw_jump_write(page + LX_OOS_TRAMP_SECTOR + sizeof(lx_oos_sector_prologue),
                   LX(LX_OOS_SECTOR_MOVE_VA) + sizeof(lx_oos_sector_prologue));
    /* WakeTreeInsert jump + trampoline (7B prologue) */
    lxw_jump_write(page + LX_OOS_JMP_WAKE, (void *)lx_oos_wake_insert_hook);
    memcpy(page + LX_OOS_TRAMP_WAKE, lx_oos_wake_prologue, sizeof(lx_oos_wake_prologue));
    lxw_jump_write(page + LX_OOS_TRAMP_WAKE + sizeof(lx_oos_wake_prologue),
                   LX(LX_OOS_WAKE_INSERT_VA) + sizeof(lx_oos_wake_prologue));
    /* AIDirector::Move fallback jump + trampoline (6B prologue) */
    lxw_jump_write(page + LX_OOS_JMP_AIMOVE, (void *)lx_oos_aimove_hook);
    memcpy(page + LX_OOS_TRAMP_AIMOVE, lx_oos_aimove_prologue, sizeof(lx_oos_aimove_prologue));
    lxw_jump_write(page + LX_OOS_TRAMP_AIMOVE + sizeof(lx_oos_aimove_prologue),
                   LX(LX_BOOT_HOLD_MOVE_VA) + sizeof(lx_oos_aimove_prologue));
    if (mprotect(page, GATE_PAGE, PROT_READ | PROT_EXEC)) {
        munmap(page, GATE_PAGE);
        return 0;
    }
    lx_oos_page = page;
    return 1;
}

/* Called on admitted ticks once boot_phase == 3; installs lazily with zero start-time pin conflicts. */
static void lx_oos_ensure_installed(void) {
    if (lx_oos_attempted || !stats.active || boot_phase != 3) {
        return;
    }
    lx_oos_attempted = 1;
    lx_aib_read_env();
    const unsigned oos_mode = lx_oos_stride_mode_now();
    if (!oos_mode && !lx_aib_mode) {
        return;
    }
    if (!lx_oos_prepare_page()) {
        ++lx_oos_refused;
        return;
    }
    if (oos_mode) {
        if (lx_oos_patch_entry(LX_OOS_SECTOR_MOVE_VA, LX_OOS_JMP_SECTOR, lx_oos_sector_prologue,
                               sizeof(lx_oos_sector_prologue), &lx_oos_sector_orig, &lx_oos_sector_patched)) {
            lx_oos_sector_installed = 1;
        } else {
            ++lx_oos_refused;
        }
        if (lx_oos_patch_entry(LX_OOS_WAKE_INSERT_VA, LX_OOS_JMP_WAKE, lx_oos_wake_prologue,
                               sizeof(lx_oos_wake_prologue), &lx_oos_wake_orig, &lx_oos_wake_patched)) {
            lx_oos_wake_installed = 1;
        } else {
            ++lx_oos_refused;
        }
    }
    if (lx_aib_mode && !boot_hold_installed) {
        if (lx_oos_patch_entry(LX_BOOT_HOLD_MOVE_VA, LX_OOS_JMP_AIMOVE, lx_oos_aimove_prologue,
                               sizeof(lx_oos_aimove_prologue), &lx_oos_aimove_orig, &lx_oos_aimove_patched)) {
            lx_oos_aimove_installed = 1;
        } else {
            ++lx_oos_refused;
        }
    }
}

static int lx_oos_owned(void) {
    return (!lx_oos_sector_installed || rd64(LX(LX_OOS_SECTOR_MOVE_VA)) == lx_oos_sector_patched) &&
           (!lx_oos_wake_installed || rd64(LX(LX_OOS_WAKE_INSERT_VA)) == lx_oos_wake_patched) &&
           (!lx_oos_aimove_installed || rd64(LX(LX_BOOT_HOLD_MOVE_VA)) == lx_oos_aimove_patched);
}

static void lx_oos_restore(void) {
    lx_oos_attempted = 0;
    memset(lx_oos_sec_cache, 0, sizeof(lx_oos_sec_cache));
    if (lx_oos_sector_installed &&
        gate_code_swap64(LX(LX_OOS_SECTOR_MOVE_VA), lx_oos_sector_patched, lx_oos_sector_orig)) {
        lx_oos_sector_installed = 0;
    }
    if (lx_oos_wake_installed &&
        gate_code_swap64(LX(LX_OOS_WAKE_INSERT_VA), lx_oos_wake_patched, lx_oos_wake_orig)) {
        lx_oos_wake_installed = 0;
    }
    if (lx_oos_aimove_installed &&
        gate_code_swap64(LX(LX_BOOT_HOLD_MOVE_VA), lx_oos_aimove_patched, lx_oos_aimove_orig)) {
        lx_oos_aimove_installed = 0;
    }
}

static int lua_oos_stride_status(lua_State *L) {
    char out[512];
    lx_aib_read_env();
    int n = snprintf(out, sizeof(out),
                     "oos_mode=%u sector_hook=%d wake_hook=%d aimove_hook=%d refused=%u "
                     "w_stag=%llu s_skip=%llu s_oos_calls=%llu "
                     "aib_mode=%u aib_bgt=%u aib_due=%llu aib_def=%llu aib_peak=%llu",
                     lx_oos_stride_mode_now(), lx_oos_sector_installed, lx_oos_wake_installed,
                     lx_oos_aimove_installed, lx_oos_refused, (unsigned long long)lx_oos_w_stag,
                     (unsigned long long)lx_oos_s_skip, (unsigned long long)lx_oos_s_calls, lx_aib_mode,
                     lx_aib_budget, (unsigned long long)lx_aib_due_total,
                     (unsigned long long)lx_aib_defer_total, (unsigned long long)lx_aib_peak_due);
    if (n > 0 && (size_t)n < sizeof(out)) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

#endif
