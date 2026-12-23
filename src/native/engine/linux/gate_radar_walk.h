/* Linux Gravidar Radar Walk ('lean' + pure IsClass(0x49) vtable cache) & Radar Warm (batch-16
 * parallel RB-tree prefetch + safe cached node lookup): the Linux ELF64 twin of Windows'
 * determinism/scripts/radar/radar_walk.h + x4/radar/lean_walk.h + x4/radar/warm_lookup.h.
 * Included by gate_gravidar.h after gate_gravidar_shadow.h.
 *
 * 100% simulation-identical (same collected objects in the exact same order; same GravidarMap
 * nodes returned under the caller's bucket lock).
 *
 * Verified X4 9.00 Linux ELF64 (611726 & 634655 via LX()) sites:
 *   - Gravidar::ScanSector CollectDescendants call: 0x1caf09e -> 0x10f23f0 (e8 4d 33 44 ff)
 *   - Component::CollectDescendants:                0x10f23f0
 *   - std::vector<void*>::push_back:                0xb1bc80  (rdi vec, rsi &val)
 *   - g_ComponentViewCacheIndex / mover bank:       0x3e7742c / 0x3e77430, children +0xf0 + (bank<<7)
 *   - Filter::Ask virtual slot (Itanium ABI):       +0x28 (slot 5)
 *   - CanContainObjects filter Ask:                 0x18e4730 (child->vt[0x1380/8](child) == filter+0x42)
 *   - Shared CanContainObjects true/false answers:  0x1089ed0 (mov $1,%eax; ret) / 0x1089f10 (xor %eax,%eax; ret)
 *   - Gravidar Accept filter Ask:                   0x14a8560 (IsClass(0x49) at vt+0x11f0, then vt+0x1ff8 == filter+0x42)
 *   - Gravidar::ScanSector static vector LEA:       0x1caeb70 (48 8d 05 <disp32> -> 0x4530af0)
 *   - GravidarMap::find_or_insert passive call:     0x1caf169 -> 0x10f4e10 (composed with gate_gravidar_shadow.h)
 *
 * Opt-out env vars:
 *   X4MP_LINUX_RADAR_WALK=0|off|false|check|lean_check (default: lean when gravidar_installed)
 *   X4MP_LINUX_RADAR_WARM=0|off|false                  (default: on when gravidar_installed) */
#ifndef X4MP_LINUX_GATE_RADAR_WALK_H
#define X4MP_LINUX_GATE_RADAR_WALK_H

#define LXRW_WALK_SITE_VA    0x1caf09eu
#define LXRW_WALK_FN_VA      0x10f23f0u
#define LXRW_PUSH_FN_VA      0xb1bc80u
#define LXRW_BANK_VA         0x3e7742cu
#define LXRW_BANK_MOVER_VA   0x3e77430u
#define LXRW_CHILDREN_OFF    0xf0u
#define LXRW_FILTER_SLOT     5u       /* +0x28 */
#define LXRW_CONTAIN_ASK_VA  0x18e4730u
#define LXRW_CONTAIN_SLOT    624u     /* +0x1380 */
#define LXRW_CONTAIN_WANT    0x42u
#define LXRW_ANSWER_YES_VA   0x1089ed0u
#define LXRW_ANSWER_NO_VA    0x1089f10u
#define LXRW_ACCEPT_ASK_VA   0x14a8560u
#define LXRW_ISCLASS_SLOT    574u     /* +0x11f0 */
#define LXRW_RADAR_VIS_SLOT  1023u    /* +0x1ff8 */
#define LXRW_ACCEPT_WANT     0x42u
#define LXRW_VEC_LEA_VA      0x1caeb70u

#define LXRW_CHUNK           16u
#define LXRW_CHECK_MAX       65536u
#define LXRW_IC49_SLOTS      256u
#define LXRW_WARM_BATCH      16u
#define LXRW_WARM_LEVELS     96u
#define LXRW_SKIP_FLAGS_OFF  0x1e4u
#define LXRW_TREES_OFF       0x3090u
#define LXRW_TREE_STRIDE     0x40u

enum {
    LXRW_OFF = 0,
    LXRW_ON = 1,
    LXRW_CHECK = 2,
    LXRW_LEAN = 3,
    LXRW_LEAN_CHECK = 4
};

typedef struct {
    void **begin, **end, **room;
} lxrw_vector;

typedef struct {
    void *filter;
    unsigned char after;
} lxrw_descend;

typedef unsigned char (*lxrw_filter_fn)(void *, void *);
typedef unsigned char (*lxrw_isclass_fn)(void *, unsigned);
typedef unsigned char (*lxrw_vis_fn)(void *);
typedef void *(*lxrw_push_fn)(lxrw_vector *, void **);
typedef void (*lxrw_walk_fn)(void *, lxrw_vector *, void *, lxrw_descend *, unsigned char);

typedef struct {
    const void *yes, *no;
    unsigned char stop_yes, stop_no;
} lxrw_known;

typedef struct {
    const void *vt;
    unsigned char is49;
} lxrw_ic49_entry;

/* Exact pinned instruction bytes (build-invariant: no RIP-relative addresses inside). */
static const unsigned char lxrw_contain_ask_pin[35] = {
    0x48, 0x85, 0xf6, 0x74, 0x1b, 0x48, 0x8b, 0x06, 0x53, 0x48, 0x89, 0xfb, 0x48, 0x89, 0xf7,
    0xff, 0x90, 0x80, 0x13, 0x00, 0x00, 0x38, 0x43, 0x42, 0x5b, 0x0f, 0x94, 0xc0, 0xc3, 0x0f,
    0x1f, 0x00, 0x31, 0xc0, 0xc3
};
static const unsigned char lxrw_answer_yes_pin[6] = {0xb8, 0x01, 0x00, 0x00, 0x00, 0xc3};
static const unsigned char lxrw_answer_no_pin[3]  = {0x31, 0xc0, 0xc3};
static const unsigned char lxrw_accept_ask_pin[83] = {
    0x48, 0x85, 0xf6, 0x74, 0x4b, 0x55, 0x48, 0x89, 0xfd, 0x53, 0x48, 0x89, 0xf3, 0x48, 0x89, 0xdf,
    0x48, 0x83, 0xec, 0x08, 0x48, 0x8b, 0x06, 0xbe, 0x49, 0x00, 0x00, 0x00, 0xff, 0x90, 0xf0, 0x11,
    0x00, 0x00, 0x84, 0xc0, 0x74, 0x1a, 0x48, 0x8b, 0x03, 0x48, 0x89, 0xdf, 0xff, 0x90, 0xf8, 0x1f,
    0x00, 0x00, 0x38, 0x45, 0x42, 0x0f, 0x94, 0xc0, 0x48, 0x83, 0xc4, 0x08, 0x5b, 0x5d, 0xc3, 0x90,
    0x48, 0x83, 0xc4, 0x08, 0x31, 0xc0, 0x5b, 0x5d, 0xc3, 0x0f, 0x1f, 0x80, 0x00, 0x00, 0x00, 0x00,
    0x31, 0xc0, 0xc3
};
static const unsigned char lxrw_walk_head_pin[24] = {
    0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x49, 0x89, 0xf5, 0x41, 0x54, 0x49,
    0x89, 0xd4, 0x55, 0x48, 0x89, 0xcd, 0x53, 0x48, 0x83, 0xec, 0x18, 0x45
};

/* Walk state */
static volatile LONG lxrw_mode;
static int lxrw_installed, lxrw_restored, lxrw_intact, lxrw_lean_pinned, lxrw_accept_pinned;
static int lxrw_env_checked;
static const char *lxrw_stage = "idle";
static unsigned char *lxrw_page;
static unsigned char lxrw_orig[5], lxrw_patched[5];
static volatile int64_t lxrw_walks, lxrw_children, lxrw_taken, lxrw_checked, lxrw_bad;
static volatile int64_t lxrw_known_cnt, lxrw_asked_cnt, lxrw_ic49_skip, lxrw_ic49_hit;
static uint64_t lxrw_failures;
static void *lxrw_own[LXRW_CHECK_MAX];
static lxrw_ic49_entry lxrw_ic49_cache[LXRW_IC49_SLOTS]; /* Gravidar thread only */

/* Test overrides */
static lxrw_push_fn lxrw_push_test;
static lxrw_walk_fn lxrw_native_test;
static int lxrw_bank_test = -1;
static const void *lxrw_contain_ask_test, *lxrw_yes_test, *lxrw_no_test, *lxrw_accept_ask_test;

/* Warm state */
static volatile LONG lxrw_warm_mode;
static int lxrw_warm_installed, lxrw_warm_own_hook, lxrw_warm_restored, lxrw_warm_intact;
static int lxrw_warm_env_checked;
static const char *lxrw_warm_stage = "idle";
static unsigned char lxrw_warm_orig[5], lxrw_warm_patched[5];
static void **lxrw_warm_vector;
static size_t lxrw_warm_next, lxrw_warm_last, lxrw_warm_to;
static void *lxrw_warm_worker;
static size_t lxrw_warm_cache_from, lxrw_warm_cache_len;
static uint64_t lxrw_warm_cache_id[LXRW_WARM_BATCH];
static unsigned char *lxrw_warm_cache_node[LXRW_WARM_BATCH];
static volatile int64_t lxrw_warm_calls, lxrw_warm_found, lxrw_warm_batches, lxrw_warm_warmed,
        lxrw_warm_levels, lxrw_warm_busy, lxrw_warm_direct;
static uint64_t lxrw_warm_failures;
static void **lxrw_warm_vector_test;
static lxgs_map_insert_fn lxrw_warm_insert_test;

static int lxrw_flag_parse(const char *env, int def) {
    if (!env || !env[0]) {
        return def;
    }
    if ((env[0] == '0' && env[1] == '\0') || !strcmp(env, "off") || !strcmp(env, "false")) {
        return LXRW_OFF;
    }
    if (!strcmp(env, "check")) {
        return LXRW_CHECK;
    }
    if (!strcmp(env, "lean_check")) {
        return LXRW_LEAN_CHECK;
    }
    if (!strcmp(env, "prefetch") || !strcmp(env, "on")) {
        return LXRW_ON;
    }
    return LXRW_LEAN;
}

static int lxrw_lean_pins_ok(void) {
    return !memcmp(LX(LXRW_CONTAIN_ASK_VA), lxrw_contain_ask_pin, sizeof(lxrw_contain_ask_pin)) &&
           !memcmp(LX(LXRW_ANSWER_YES_VA), lxrw_answer_yes_pin, sizeof(lxrw_answer_yes_pin)) &&
           !memcmp(LX(LXRW_ANSWER_NO_VA), lxrw_answer_no_pin, sizeof(lxrw_answer_no_pin));
}

static int lxrw_accept_pin_ok(void) {
    return !memcmp(LX(LXRW_ACCEPT_ASK_VA), lxrw_accept_ask_pin, sizeof(lxrw_accept_ask_pin));
}

static int lxrw_known_of(const lxrw_descend *descend, lxrw_known *k) {
    if (!descend || !descend->after || !descend->filter) {
        return 0;
    }
    const void *ask = lxrw_contain_ask_test ? lxrw_contain_ask_test
                      : lxrw_lean_pinned    ? (const void *)LX(LXRW_CONTAIN_ASK_VA)
                                            : NULL;
    if (!ask || (*(void ***)descend->filter)[LXRW_FILTER_SLOT] != ask) {
        return 0;
    }
    const unsigned char want = ((const unsigned char *)descend->filter)[LXRW_CONTAIN_WANT];
    k->yes = lxrw_yes_test ? lxrw_yes_test : (const void *)LX(LXRW_ANSWER_YES_VA);
    k->no = lxrw_no_test ? lxrw_no_test : (const void *)LX(LXRW_ANSWER_NO_VA);
    k->stop_yes = want == 1;
    k->stop_no = want == 0;
    return 1;
}

static int lxrw_accept_is_known(const void *accept, unsigned char *want_out) {
    if (!accept) {
        return 0;
    }
    const void *ask = lxrw_accept_ask_test ? lxrw_accept_ask_test
                      : lxrw_accept_pinned ? (const void *)LX(LXRW_ACCEPT_ASK_VA)
                                           : NULL;
    if (!ask || (*(void ***)accept)[LXRW_FILTER_SLOT] != ask) {
        return 0;
    }
    *want_out = ((const unsigned char *)accept)[LXRW_ACCEPT_WANT];
    return 1;
}

static inline unsigned char lxrw_ask(void *filter, void *object) {
    return ((lxrw_filter_fn)(*(void ***)filter)[LXRW_FILTER_SLOT])(filter, object);
}

static inline void lxrw_push(lxrw_vector *v, void *object, int own) {
    if (v->end != v->room) {
        *v->end++ = object;
        return;
    }
    if (own) {
        ++v->end;
        return;
    }
    void *value = object;
    (lxrw_push_test ? lxrw_push_test : (lxrw_push_fn)(void *)LX(LXRW_PUSH_FN_VA))(v, &value);
}

static inline unsigned char lxrw_is_class_49(void *child, void **vt) {
    const unsigned idx = (unsigned)(((uintptr_t)vt * 0x9e3779b97f4a7c15ULL) >> 56) & (LXRW_IC49_SLOTS - 1u);
    lxrw_ic49_entry *e = &lxrw_ic49_cache[idx];
    if (__builtin_expect(e->vt == (const void *)vt, 1)) {
        return e->is49;
    }
    const unsigned char ans = ((lxrw_isclass_fn)vt[LXRW_ISCLASS_SLOT])(child, 0x49u) != 0 ? 1u : 0u;
    e->vt = (const void *)vt;
    e->is49 = ans;
    return ans;
}

static inline void lxrw_ahead(void **at, void **end, size_t bank) {
    if (at + 8 < end && at[8]) {
        __builtin_prefetch(at[8]);
        __builtin_prefetch((unsigned char *)at[8] + LXRW_CHILDREN_OFF + bank);
    }
    if (at + 4 < end && at[4]) {
        __builtin_prefetch(*(void **)((unsigned char *)at[4] + LXRW_CHILDREN_OFF + bank));
    }
    if (at + 2 < end && at[2]) {
        void **const b = *(void ***)((unsigned char *)at[2] + LXRW_CHILDREN_OFF + bank),
                     **const e = *(void ***)((unsigned char *)at[2] + LXRW_CHILDREN_OFF + 8u + bank);
        if (b != e && b[0]) {
            __builtin_prefetch(b[0]);
            __builtin_prefetch((unsigned char *)b[0] + LXRW_CHILDREN_OFF + bank);
        }
    }
}

static void lxrw_run(void *component, lxrw_vector *out, void *accept, lxrw_descend *descend, size_t bank,
                     int own, int64_t *children, int64_t *taken) {
    void **at = *(void ***)((unsigned char *)component + LXRW_CHILDREN_OFF + bank),
         **const end = *(void ***)((unsigned char *)component + LXRW_CHILDREN_OFF + 8u + bank);
    for (void **p = at; p < end && p < at + 8; p++) {
        if (*p) {
            __builtin_prefetch(*p);
            __builtin_prefetch((unsigned char *)*p + LXRW_CHILDREN_OFF + bank);
        }
    }
    for (; at != end; at++) {
        void *const child = *at;
        lxrw_ahead(at, end, bank);
        if (!child) {
            continue;
        }
        ++*children;
        if (descend && !descend->after && lxrw_ask(descend->filter, child)) {
            continue;
        }
        if (lxrw_ask(accept, child)) {
            lxrw_push(out, child, own);
            ++*taken;
        }
        if (descend && descend->after && lxrw_ask(descend->filter, child)) {
            continue;
        }
        lxrw_run(child, out, accept, descend, bank, own, children, taken);
    }
}

typedef struct {
    lxrw_vector *out;
    void *accept;
    lxrw_descend *descend;
    const lxrw_known *k;
    const void *yes_fn;
    const void *no_fn;
    size_t bank;
    int acc_known;
    int own;
    unsigned char acc_want;
    int64_t children, taken, known, asked, ic_skip, ic_hit;
} lxrw_ctx;

static void lxrw_plan_chunk(void **at, void **stop, const lxrw_ctx *ctx, signed char *how,
                            unsigned char *acc) {
    const lxrw_known *k = ctx->k;
    const int acc_known = ctx->acc_known;
    const size_t bank = ctx->bank;
    for (void **p = at; p < stop; p++) {
        if (*p) {
            __builtin_prefetch(*p);
        }
    }
    for (void **p = at; p < stop; p++) {
        void *const c = *p;
        signed char h = -1;
        unsigned char a49 = 1;
        if (c) {
            void **const vt = *(void ***)c;
            if (k) {
                const void *const fn = vt[LXRW_CONTAIN_SLOT];
                h = fn == k->yes ? (signed char)k->stop_yes : fn == k->no ? (signed char)k->stop_no : -1;
            }
            if (acc_known) {
                a49 = lxrw_is_class_49(c, vt);
            }
            if (h != 1) {
                __builtin_prefetch((unsigned char *)c + LXRW_CHILDREN_OFF + bank);
            }
        }
        how[p - at] = h;
        acc[p - at] = a49;
    }
    for (void **p = at; p < stop; p++) {
        if (*p && how[p - at] != 1) {
            void **const b = *(void ***)((unsigned char *)*p + LXRW_CHILDREN_OFF + bank),
                         **const e = *(void ***)((unsigned char *)*p + LXRW_CHILDREN_OFF + 8u + bank);
            if (b != e) {
                __builtin_prefetch(b);
            } else if (how[p - at] == 0) {
                how[p - at] = 2; /* known-descend but empty children vector: skip recursive call */
            }
        }
    }
}

static void lxrw_run_lean(void *component, lxrw_ctx *ctx) {
    const size_t bank = ctx->bank;
    void **at = *(void ***)((unsigned char *)component + LXRW_CHILDREN_OFF + bank),
         **const end = *(void ***)((unsigned char *)component + LXRW_CHILDREN_OFF + 8u + bank);
    const int acc_known = ctx->acc_known;
    const unsigned char acc_want = ctx->acc_want;
    lxrw_descend *const descend = ctx->descend;
    while (at != end) {
        void **const stop = (size_t)(end - at) > LXRW_CHUNK ? at + LXRW_CHUNK : end;
        signed char how[LXRW_CHUNK];
        unsigned char acc[LXRW_CHUNK];
        lxrw_plan_chunk(at, stop, ctx, how, acc);
        for (void **p = at; p < stop; p++) {
            void *const child = *p;
            if (!child) {
                continue;
            }
            ++ctx->children;
            if (descend && !descend->after && lxrw_ask(descend->filter, child)) {
                continue;
            }
            int take = 0;
            if (acc_known) {
                if (acc[p - at]) {
                    ++ctx->ic_hit;
                    void **const vt = *(void ***)child;
                    const void *vfn = vt[LXRW_RADAR_VIS_SLOT];
                    if (vfn == ctx->yes_fn) {
                        take = (1u == acc_want);
                    } else if (vfn == ctx->no_fn) {
                        take = (0u == acc_want);
                    } else {
                        take = (((lxrw_vis_fn)vfn)(child) == acc_want);
                    }
                } else {
                    ++ctx->ic_skip;
                }
            } else {
                take = lxrw_ask(ctx->accept, child) != 0;
            }
            if (take) {
                lxrw_push(ctx->out, child, ctx->own);
                ++ctx->taken;
            }
            const signed char h = how[p - at];
            if (descend && descend->after) {
                if (h >= 0) {
                    ++ctx->known;
                    if (h != 0) {
                        continue; /* h == 1: stop descending; h == 2: empty children */
                    }
                } else {
                    ++ctx->asked;
                    if (lxrw_ask(descend->filter, child)) {
                        continue;
                    }
                }
            } else if (h == 2) {
                continue;
            }
            lxrw_run_lean(child, ctx);
        }
        at = stop;
    }
}

static size_t lxrw_bank(void) {
    if (lxrw_bank_test >= 0) {
        return (size_t)lxrw_bank_test << 7;
    }
    uint32_t mover = 0;
    unsigned char *tls = gate_tls_self();
    if (tls) {
        memcpy(&mover, tls + GATE_TLS_LINUX_VIEW, 4);
    }
    return (size_t)*(const volatile uint32_t *)LX(mover ? LXRW_BANK_MOVER_VA : LXRW_BANK_VA) << 7;
}

static __attribute__((noinline)) void lxrw_entry(void *component, lxrw_vector *out, void *accept,
                                                 lxrw_descend *descend, unsigned char clear) {
    const lxrw_walk_fn native =
            lxrw_native_test ? lxrw_native_test : (lxrw_walk_fn)(void *)LX(LXRW_WALK_FN_VA);
    const LONG mode = __atomic_load_n(&lxrw_mode, __ATOMIC_ACQUIRE);
    if (mode == LXRW_OFF) {
        native(component, out, accept, descend, clear);
        return;
    }
    int64_t children = 0, taken = 0, known = 0, asked = 0, ic_skip = 0, ic_hit = 0;
    __atomic_fetch_add(&lxrw_walks, 1, __ATOMIC_RELAXED);
    const int lean = (mode == LXRW_LEAN || mode == LXRW_LEAN_CHECK);
    lxrw_known k;
    const lxrw_known *kp = (lean && lxrw_known_of(descend, &k)) ? &k : NULL;
    unsigned char acc_want = 0;
    const int acc_known = lean && lxrw_accept_is_known(accept, &acc_want);
    const size_t bank = lxrw_bank();
    lxrw_ctx ctx;
    memset(&ctx, 0, sizeof(ctx));
    ctx.accept = accept;
    ctx.descend = descend;
    ctx.k = kp;
    ctx.yes_fn = lxrw_yes_test ? lxrw_yes_test : (lxrw_lean_pinned ? (const void *)LX(LXRW_ANSWER_YES_VA) : NULL);
    ctx.no_fn = lxrw_no_test ? lxrw_no_test : (lxrw_lean_pinned ? (const void *)LX(LXRW_ANSWER_NO_VA) : NULL);
    ctx.bank = bank;
    ctx.acc_known = acc_known;
    ctx.acc_want = acc_want;
    if (mode == LXRW_ON || mode == LXRW_LEAN) {
        if (clear) {
            out->end = out->begin;
        }
        if (lean) {
            ctx.out = out;
            ctx.own = 0;
            lxrw_run_lean(component, &ctx);
            children = ctx.children;
            taken = ctx.taken;
            known = ctx.known;
            asked = ctx.asked;
            ic_skip = ctx.ic_skip;
            ic_hit = ctx.ic_hit;
        } else {
            lxrw_run(component, out, accept, descend, bank, 0, &children, &taken);
        }
    } else {
        lxrw_vector mine = {lxrw_own, lxrw_own, lxrw_own + LXRW_CHECK_MAX};
        if (lean) {
            ctx.out = &mine;
            ctx.own = 1;
            lxrw_run_lean(component, &ctx);
            children = ctx.children;
            taken = ctx.taken;
            known = ctx.known;
            asked = ctx.asked;
            ic_skip = ctx.ic_skip;
            ic_hit = ctx.ic_hit;
        } else {
            lxrw_run(component, &mine, accept, descend, bank, 1, &children, &taken);
        }
        const size_t had = clear ? 0 : (size_t)(out->end - out->begin);
        native(component, out, accept, descend, clear);
        const size_t n = (size_t)(out->end - out->begin) - had;
        __atomic_fetch_add(&lxrw_checked, 1, __ATOMIC_RELAXED);
        if ((int64_t)n != taken ||
            (n <= LXRW_CHECK_MAX && memcmp(out->begin + had, lxrw_own, n * sizeof(void *)) != 0)) {
            __atomic_fetch_add(&lxrw_bad, 1, __ATOMIC_SEQ_CST);
            __atomic_store_n(&lxrw_mode, LXRW_OFF, __ATOMIC_SEQ_CST);
            lxrw_stage = "differs";
            ++lxrw_failures;
        }
    }
    __atomic_fetch_add(&lxrw_children, children, __ATOMIC_RELAXED);
    __atomic_fetch_add(&lxrw_taken, taken, __ATOMIC_RELAXED);
    if (known) {
        __atomic_fetch_add(&lxrw_known_cnt, known, __ATOMIC_RELAXED);
    }
    if (asked) {
        __atomic_fetch_add(&lxrw_asked_cnt, asked, __ATOMIC_RELAXED);
    }
    if (ic_skip) {
        __atomic_fetch_add(&lxrw_ic49_skip, ic_skip, __ATOMIC_RELAXED);
    }
    if (ic_hit) {
        __atomic_fetch_add(&lxrw_ic49_hit, ic_hit, __ATOMIC_RELAXED);
    }
}

/* ---- Radar Warm: batch-16 parallel RB-tree prefetch + safe cached node return ---- */

static void **lxrw_warm_vector_at(void) {
    unsigned char *lea = LX(LXRW_VEC_LEA_VA);
    if (!lea || lea[0] != 0x48 || lea[1] != 0x8d || lea[2] != 0x05) {
        return NULL;
    }
    int32_t rel = 0;
    memcpy(&rel, lea + 3, 4);
    return (void **)(lea + 7 + rel);
}

static inline const uint64_t *lxrw_warm_step(const uint64_t *node, uint64_t id, int64_t *warmed,
                                             unsigned char **found_node) {
    const uint64_t key = node[4];
    if (id < key) {
        return (const uint64_t *)node[1];
    }
    if (id > key) {
        return (const uint64_t *)node[2];
    }
    const unsigned char *unit = (const unsigned char *)node[5];
    if (unit) {
        __builtin_prefetch(unit);
        __builtin_prefetch(unit + 0x40);
        __builtin_prefetch(unit + 0x60);
    }
    *found_node = (unsigned char *)(uintptr_t)node;
    ++*warmed;
    return NULL;
}

static void lxrw_warm_search(unsigned char *worker, size_t caller_bucket, void *const *objects, size_t n) {
    struct {
        size_t index;
        uint64_t id;
        const uint64_t *node;
        unsigned char *found_node;
    } s[LXRW_WARM_BATCH];
    pthread_mutex_t *acquired[LXRW_WARM_BATCH];
    unsigned n_acq = 0;
    uint64_t held_mask[4] = {0, 0, 0, 0};
    held_mask[caller_bucket >> 6] |= (1ULL << (caller_bucket & 63u));

    const size_t take = n < LXRW_WARM_BATCH ? n : LXRW_WARM_BATCH;
    for (size_t i = 0; i < take; i++) {
        lxrw_warm_cache_id[i] = 0;
        lxrw_warm_cache_node[i] = NULL;
        const unsigned char *o = (const unsigned char *)objects[i];
        if (o) {
            __builtin_prefetch(o);
            __builtin_prefetch(o + LXRW_SKIP_FLAGS_OFF);
        }
    }
    unsigned m = 0;
    int64_t busy = 0;
    for (size_t i = 0; i < take; i++) {
        const unsigned char *o = (const unsigned char *)objects[i];
        if (!o || (*(const uint32_t *)(o + LXRW_SKIP_FLAGS_OFF) & 0x20000u)) {
            continue;
        }
        const uint64_t id = *(const uint64_t *)(o + 8);
        const size_t b = (size_t)(id & 255u);
        const uint64_t bit = 1ULL << (b & 63u);
        if (!(held_mask[b >> 6] & bit)) {
            pthread_mutex_t *mtx = (pthread_mutex_t *)(worker + LXG_BUCKETS + b * LXG_BUCKET_STRIDE + 8u);
            if (pthread_mutex_trylock(mtx) != 0) {
                ++busy;
                continue;
            }
            held_mask[b >> 6] |= bit;
            acquired[n_acq++] = mtx;
        }
        const uint64_t *root = *(const uint64_t *const *)(worker + LXRW_TREES_OFF + b * LXRW_TREE_STRIDE + 8u);
        if (!root) {
            continue;
        }
        __builtin_prefetch(root);
        s[m].index = i;
        s[m].id = id;
        s[m].node = root;
        s[m].found_node = NULL;
        ++m;
    }
    int64_t warmed = 0, levels = 0;
    for (unsigned round = 0, active = m; active && round < LXRW_WARM_LEVELS; round++) {
        active = 0;
        for (unsigned j = 0; j < m; j++) {
            const uint64_t *node = s[j].node;
            if (!node) {
                continue;
            }
            ++levels;
            const uint64_t *next = lxrw_warm_step(node, s[j].id, &warmed, &s[j].found_node);
            if (next) {
                __builtin_prefetch(next);
                ++active;
            }
            s[j].node = next;
        }
    }
    for (unsigned j = 0; j < m; j++) {
        if (s[j].found_node) {
            lxrw_warm_cache_id[s[j].index] = s[j].id;
            lxrw_warm_cache_node[s[j].index] = s[j].found_node;
        }
    }
    for (unsigned a = 0; a < n_acq; a++) {
        pthread_mutex_unlock(acquired[a]);
    }
    ++lxrw_warm_batches;
    if (warmed) {
        lxrw_warm_warmed += warmed;
    }
    if (levels) {
        lxrw_warm_levels += levels;
    }
    if (busy) {
        lxrw_warm_busy += busy;
    }
}

/* Called on Gravidar's passive unit lookup (0x1caf169, bucket lock ALREADY held by caller).
 * Composes cleanly with lxg_shadow_map_insert_passive when gravidar_shadow is active. */
static __attribute__((noinline)) unsigned char *lxrw_warm_lookup(void *tree, const uint64_t *id_ptr) {
    const lxgs_map_insert_fn original =
            lxrw_warm_insert_test ? lxrw_warm_insert_test : (lxgs_map_insert_fn)(void *)LX(LXGS_MAP_INSERT_VA);
    if (!__atomic_load_n(&lxrw_warm_mode, __ATOMIC_ACQUIRE) || !tree || !id_ptr) {
        return original(tree, id_ptr);
    }
    const uint64_t id = *id_ptr;
    const size_t bucket = (size_t)(id & 255u);
    unsigned char *worker = (unsigned char *)tree - (LXRW_TREES_OFF + bucket * LXRW_TREE_STRIDE);
    void **vec = lxrw_warm_vector_test ? lxrw_warm_vector_test : lxrw_warm_vector;
    if (!vec || (!lxrw_warm_insert_test && *(void **)worker != (void *)LX(LX_GRAVIDAR_VTABLE)) ||
        *(const int *)(worker + 0x44) == 2) {
        return original(tree, id_ptr);
    }
    ++lxrw_warm_calls;
    void **b = (void **)vec[0], **e = (void **)vec[1];
    const size_t n = (b && e > b) ? (size_t)(e - b) : 0;
    size_t i = lxrw_warm_next;
    while (i < n) {
        const unsigned char *o = (const unsigned char *)b[i];
        if (o && !(*(const uint32_t *)(o + LXRW_SKIP_FLAGS_OFF) & 0x20000u)) {
            if (*(const uint64_t *)(o + 8) == id) {
                break;
            }
            break;
        }
        ++i;
    }
    if (i >= n || !b[i] || *(const uint64_t *)((const unsigned char *)b[i] + 8) != id) {
        for (i = 0; i < n; i++) {
            const unsigned char *o = (const unsigned char *)b[i];
            if (o && !(*(const uint32_t *)(o + LXRW_SKIP_FLAGS_OFF) & 0x20000u) &&
                *(const uint64_t *)(o + 8) == id) {
                break;
            }
        }
    }
    if (i < n) {
        ++lxrw_warm_found;
        if (!i || i <= lxrw_warm_last || lxrw_warm_to > n || lxrw_warm_worker != worker) {
            lxrw_warm_to = i;
            lxrw_warm_cache_len = 0;
        }
        if (i >= lxrw_warm_to) {
            const size_t from = i;
            const size_t to = from + LXRW_WARM_BATCH < n ? from + LXRW_WARM_BATCH : n;
            const size_t len = to - from;
            lxrw_warm_search(worker, bucket, b + from, len);
            lxrw_warm_worker = worker;
            lxrw_warm_cache_from = from;
            lxrw_warm_cache_len = len;
            if (to < n && b[to]) {
                __builtin_prefetch(b[to]);
            }
            lxrw_warm_to = to;
        }
        lxrw_warm_last = i;
        lxrw_warm_next = i + 1;
        if (!lxrw_warm_insert_test && lxrw_warm_worker == worker && i >= lxrw_warm_cache_from &&
            i < lxrw_warm_cache_from + lxrw_warm_cache_len) {
            const size_t slot = i - lxrw_warm_cache_from;
            unsigned char *node = lxrw_warm_cache_node[slot];
            if (node && lxrw_warm_cache_id[slot] == id && (slot == 0 || gravidar_in_frame)) {
                /* Under caller's held bucket lock: confirm node still holds this key & non-null unit. */
                if (*(const uint64_t *)(node + 0x20) == id && *(void *const *)(node + 0x28) != NULL) {
                    ++lxrw_warm_direct;
                    return node;
                }
            }
        }
    }
    return original(tree, id_ptr);
}

/* ---- Install, ownership check, restore, auto-arm & Lua methods ---- */

static int lxrw_ensure_page(void) {
    if (lxrw_page) {
        return 1;
    }
    lxrw_page = gate_near_page(LX(LXRW_WALK_SITE_VA));
    if (!lxrw_page) {
        return 0;
    }
    memset(lxrw_page, 0xcc, GATE_PAGE);
    lxw_jump_write(lxrw_page + 0x00, (void *)lxrw_entry);
    lxw_jump_write(lxrw_page + 0x10, (void *)lxrw_warm_lookup);
    if (mprotect(lxrw_page, GATE_PAGE, PROT_READ | PROT_EXEC)) {
        munmap(lxrw_page, GATE_PAGE);
        lxrw_page = NULL;
        return 0;
    }
    return 1;
}

static int lxrw_walk_arm(int mode) {
    if (mode < LXRW_ON || mode > LXRW_LEAN_CHECK || !image) {
        if (!lxrw_installed) {
            lxrw_stage = "state";
        }
        return 0;
    }
    if (mode >= LXRW_LEAN) {
        lxrw_lean_pinned = lxrw_lean_pins_ok();
        lxrw_accept_pinned = lxrw_accept_pin_ok();
    }
    if (lxrw_installed) {
        if (!lxrw_failures) {
            __atomic_store_n(&lxrw_mode, mode, __ATOMIC_SEQ_CST);
        }
        return 1;
    }
    if (memcmp(LX(LXRW_WALK_FN_VA), lxrw_walk_head_pin, sizeof(lxrw_walk_head_pin)) != 0) {
        lxrw_stage = "pins";
        return 0;
    }
    if (!lxrw_ensure_page()) {
        lxrw_stage = "page";
        return 0;
    }
    if (!lxgs_prepare_call5(LXRW_WALK_SITE_VA, LXRW_WALK_FN_VA, lxrw_page + 0x00, lxrw_orig, lxrw_patched)) {
        lxrw_stage = "site";
        return 0;
    }
    lxrw_failures = 0;
    lxrw_restored = 0;
    memset(lxrw_ic49_cache, 0, sizeof(lxrw_ic49_cache));
    __atomic_store_n(&lxrw_mode, mode, __ATOMIC_SEQ_CST);
    if (!lxgs_call5_swap(LX(LXRW_WALK_SITE_VA), lxrw_orig, lxrw_patched)) {
        __atomic_store_n(&lxrw_mode, LXRW_OFF, __ATOMIC_SEQ_CST);
        lxrw_stage = "cas";
        return 0;
    }
    lxrw_installed = lxrw_intact = 1;
    lxrw_stage = "armed";
    return 1;
}

static int lxrw_warm_arm(void) {
    if (lxrw_warm_installed) {
        if (!lxrw_warm_failures) {
            __atomic_store_n(&lxrw_warm_mode, 1, __ATOMIC_SEQ_CST);
        }
        return 1;
    }
    if (!image) {
        lxrw_warm_stage = "state";
        return 0;
    }
    void **vec = lxrw_warm_vector_at();
    if (!vec) {
        lxrw_warm_stage = "pins";
        return 0;
    }
    lxrw_warm_vector = vec;
    lxrw_warm_next = lxrw_warm_last = lxrw_warm_to = 0;
    lxrw_warm_cache_len = 0;
    lxrw_warm_worker = NULL;
    lxrw_warm_failures = 0;
    lxrw_warm_restored = 0;
    if (lxgs_installed) {
        /* Shadow already hooks 0x1caf169 and delegates to lxrw_warm_lookup. */
        lxrw_warm_own_hook = 0;
        lxrw_warm_installed = lxrw_warm_intact = 1;
        __atomic_store_n(&lxrw_warm_mode, 1, __ATOMIC_SEQ_CST);
        lxrw_warm_stage = "armed_shadow";
        return 1;
    }
    if (!lxrw_ensure_page()) {
        lxrw_warm_stage = "page";
        return 0;
    }
    if (!lxgs_prepare_call5(LXGS_PASSIVE_CREATE_CALL_VA, LXGS_MAP_INSERT_VA, lxrw_page + 0x10, lxrw_warm_orig,
                            lxrw_warm_patched)) {
        lxrw_warm_stage = "site";
        return 0;
    }
    __atomic_store_n(&lxrw_warm_mode, 1, __ATOMIC_SEQ_CST);
    if (!lxgs_call5_swap(LX(LXGS_PASSIVE_CREATE_CALL_VA), lxrw_warm_orig, lxrw_warm_patched)) {
        __atomic_store_n(&lxrw_warm_mode, 0, __ATOMIC_SEQ_CST);
        lxrw_warm_stage = "cas";
        return 0;
    }
    lxrw_warm_own_hook = 1;
    lxrw_warm_installed = lxrw_warm_intact = 1;
    lxrw_warm_stage = "armed";
    return 1;
}

static void lxrw_warm_handover_to_shadow(void) {
    if (!lxrw_warm_own_hook) {
        return;
    }
    if (lxgs_call5_swap(LX(LXGS_PASSIVE_CREATE_CALL_VA), lxrw_warm_patched, lxrw_warm_orig)) {
        lxrw_warm_own_hook = 0;
        lxrw_warm_stage = "armed_shadow";
    }
}

static void lxrw_env_once(void) {
    if (!gravidar_installed || !stats.active) {
        return;
    }
    if (!lxrw_env_checked) {
        lxrw_env_checked = 1;
        if (!lxrw_installed) {
            const int want = lxrw_flag_parse(getenv("X4MP_LINUX_RADAR_WALK"), LXRW_LEAN);
            if (want != LXRW_OFF) {
                (void)lxrw_walk_arm(want);
            }
        }
    }
    if (!lxrw_warm_env_checked) {
        lxrw_warm_env_checked = 1;
        if (!lxrw_warm_installed) {
            const char *env = getenv("X4MP_LINUX_RADAR_WARM");
            const int want = (!env || !env[0]) ||
                             (!(env[0] == '0' && env[1] == '\0') && strcmp(env, "off") != 0 &&
                              strcmp(env, "false") != 0);
            if (want) {
                (void)lxrw_warm_arm();
            }
        }
    }
}

static int lxrw_owned(void) {
    if (lxrw_installed && memcmp(LX(LXRW_WALK_SITE_VA), lxrw_patched, 5) != 0) {
        lxrw_intact = 0;
        lxrw_stage = "site_changed";
        ++lxrw_failures;
        return 0;
    }
    if (lxrw_warm_own_hook && memcmp(LX(LXGS_PASSIVE_CREATE_CALL_VA), lxrw_warm_patched, 5) != 0) {
        lxrw_warm_intact = 0;
        lxrw_warm_stage = "site_changed";
        ++lxrw_warm_failures;
        return 0;
    }
    return 1;
}

static void lxrw_restore(void) {
    if (lxrw_warm_installed) {
        __atomic_store_n(&lxrw_warm_mode, 0, __ATOMIC_SEQ_CST);
        if (lxrw_warm_own_hook) {
            if (memcmp(LX(LXGS_PASSIVE_CREATE_CALL_VA), lxrw_warm_orig, 5) == 0 ||
                lxgs_call5_swap(LX(LXGS_PASSIVE_CREATE_CALL_VA), lxrw_warm_patched, lxrw_warm_orig)) {
                lxrw_warm_own_hook = 0;
            } else {
                lxrw_warm_stage = "restore_foreign";
                lxrw_warm_intact = 0;
            }
        }
        if (!lxrw_warm_own_hook) {
            lxrw_warm_installed = 0;
            lxrw_warm_restored = 1;
            lxrw_warm_stage = "restored";
        }
    }
    if (lxrw_installed) {
        __atomic_store_n(&lxrw_mode, LXRW_OFF, __ATOMIC_SEQ_CST);
        if (memcmp(LX(LXRW_WALK_SITE_VA), lxrw_orig, 5) == 0 ||
            lxgs_call5_swap(LX(LXRW_WALK_SITE_VA), lxrw_patched, lxrw_orig)) {
            lxrw_installed = 0;
            lxrw_restored = 1;
            lxrw_stage = "restored";
        } else {
            lxrw_stage = "restore_foreign";
            lxrw_intact = 0;
        }
    }
}

static int lxrw_walk_status(char *out, size_t capacity) {
    const LONG m = __atomic_load_n(&lxrw_mode, __ATOMIC_ACQUIRE);
    const char *mname = m == LXRW_LEAN         ? "lean"
                        : m == LXRW_LEAN_CHECK ? "lean_check"
                        : m == LXRW_ON         ? "on"
                        : m == LXRW_CHECK      ? "check"
                                               : "off";
    int n = snprintf(out, capacity,
                     "installed=%d mode=%s intact=%d stage=%s walks=%lld children=%lld taken=%lld "
                     "checked=%lld bad=%lld failures=%llu restored=%d known=%lld asked=%lld "
                     "lean_pins=%d accept_pin=%d ic49_skip=%lld ic49_hit=%lld",
                     lxrw_installed, mname, lxrw_intact, lxrw_stage, (long long)lxrw_walks,
                     (long long)lxrw_children, (long long)lxrw_taken, (long long)lxrw_checked,
                     (long long)lxrw_bad, (unsigned long long)lxrw_failures, lxrw_restored,
                     (long long)lxrw_known_cnt, (long long)lxrw_asked_cnt, lxrw_lean_pinned,
                     lxrw_accept_pinned, (long long)lxrw_ic49_skip, (long long)lxrw_ic49_hit);
    return n > 0 && (size_t)n < capacity ? n : 0;
}

static int lxrw_warm_status(char *out, size_t capacity) {
    int n = snprintf(out, capacity,
                     "installed=%d mode=%s intact=%d stage=%s calls=%lld found=%lld batches=%lld "
                     "warmed=%lld levels=%lld busy=%lld direct=%lld failures=%llu restored=%d",
                     lxrw_warm_installed, __atomic_load_n(&lxrw_warm_mode, __ATOMIC_ACQUIRE) ? "on" : "off",
                     lxrw_warm_intact, lxrw_warm_stage, (long long)lxrw_warm_calls, (long long)lxrw_warm_found,
                     (long long)lxrw_warm_batches, (long long)lxrw_warm_warmed, (long long)lxrw_warm_levels,
                     (long long)lxrw_warm_busy, (long long)lxrw_warm_direct,
                     (unsigned long long)lxrw_warm_failures, lxrw_warm_restored);
    return n > 0 && (size_t)n < capacity ? n : 0;
}

static int lua_radar_walk(lua_State *L) {
    double m = p_lua_tonumber(L, 1);
    int mode = (isfinite(m) && floor(m) == m && m >= 1 && m <= 4) ? (int)m : LXRW_LEAN;
    p_lua_pushnumber(L, accept_ui() && lxrw_walk_arm(mode) ? 1 : 0);
    return 1;
}

static int lua_radar_walk_status(lua_State *L) {
    char out[512];
    int n = accept_ui() ? lxrw_walk_status(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

static int lua_radar_warm(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() && lxrw_warm_arm() ? 1 : 0);
    return 1;
}

static int lua_radar_warm_status(lua_State *L) {
    char out[512];
    int n = accept_ui() ? lxrw_warm_status(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

#endif
