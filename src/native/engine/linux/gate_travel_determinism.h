/* Ordered & parallel deterministic Linux pathing jobs.
 *
 * Diverts RunPass's two pinned QueueJob calls (0x13e3e08, 0x13e3e80) and, unless X4MP_LINUX_PATH_PARALLEL=0,
 * RunPass's barrier wait (0x13e3ea3 -> 0x1a23cc0).
 *  - Inline mode (default only when X4MP_LINUX_PATH_PARALLEL=0 or in synthetic lxt_inline_dispatch tests):
 *    runs each batch thunk synchronously on the Pathing Manager thread in deterministic batch order.
 *  - Parallel mode (default on): records all batches during RunPass's QueueJob loop, then at the barrier wait
 *    runs the exact same agents across Pathing Manager + X4's idle JobThreads with:
 *      1. L2-resident runtime->(id,klass) cache (read-only across helpers, populated single-threaded on misses)
 *         plus actor_all lean hints (eliminating ~12 ms/step of 64 MB world_identities DRAM misses & TLS overhead);
 *      2. deterministic union-find grouping of formation members (agent+0xf40 -> formation+0x48..0x50, leader first)
 *         and any unmapped batch members, executed largest-group-first across helpers;
 *      3. deterministic command-queue splicing via X4's 0x16bb660 in exact inline task order 0..N-1.
 *    Falls back to inline execution if a pass cannot be laid out. Produces bit-identical simulation state to
 *    inline mode and Windows path_parallel. */
#define LXT_INLINE_SITE_A 0x13e3e08u
#define LXT_INLINE_SITE_B 0x13e3e80u
#define LXT_INLINE_QUEUE 0x1a55930u
#define LXT_INLINE_BODY 0x13e32f0u
#define LXT_INLINE_STUB 0xff0u
_Static_assert(LXT_INLINE_STUB + 14 <= GATE_PAGE, "inline jump fits the thunk page");
#define LXT_INLINE_DOMAIN 0x58344c5452415645ULL

/* Linux RunPass barrier wait and parallel pathing X4 9.00 (611726 & 634655 via LX()) facts. */
#define LXT_PPAR_WAIT_BLOCK_VA 0x13e3ea0u    /* aligned 8B word holding call 0x1a23cc0 at +3 */
#define LXT_PPAR_WAIT_SITE_VA 0x13e3ea3u     /* e8 <rel32 -> 0x1a23cc0> */
#define LXT_PPAR_SEM_WAIT_VA 0x1a23cc0u      /* XLib::Semaphore::Wait(sem) */
#define LXT_PPAR_READERS_VA 0x3e4fec0u       /* g_ComponentViewCacheReaders */
#define LXT_PPAR_READERS_ENTER_VA 0x1a44d40u /* ViewCacheReaders::Enter */
#define LXT_PPAR_READERS_LEAVE_VA 0x1a44da0u /* ViewCacheReaders::Leave */
#define LXT_PPAR_CMDQ_SPLICE_VA 0x16bb660u   /* EventSystem::SpliceCommands(std::list*) */
#define LXT_PPAR_FORMATION_OFF 0xf40u        /* NavigationAgent -> Formation* */
#define LXT_PPAR_FM_MEMBERS_OFF 0x48u        /* Formation -> std::vector<Agent*> {begin, end} */
#define LXT_PPAR_M_DT 0x388u                 /* PathingManager::dt (float) */
#define LXT_PPAR_M_TIME 0x390u               /* PathingManager::time (double) */
#define LXT_PPAR_M_JOBS 0x2e0u               /* PathingManager::pending_jobs (uint32_t) */
#define LXT_PPAR_M_BARRIER 0x2f8u            /* PathingManager::barrier_sem */
#define LXT_PPAR_M_LOCK 0x358u               /* PathingManager::jobs_lock (XLib::Mutex) */
#define LXT_PPAR_KIND1_KEPT 0x64u            /* kind 1 batch: indices <= 0x64 stay full */

/* Linux X4MP_FAST_CHEAP_LINEAR (611726 & 634655 via LX()) facts. */
#define LXT_FC_BANK_READ_VA 0x3e4fea8u
#define LXT_FC_BANK_WRITE_VA 0x3d8e254u
#define LXT_FC_ID_MAP_VA 0x3daa860u
#define LXT_FC_LINEAR_VTABLE_VA 0x3b624e0u
#define LXT_FC_UPDATE_FORM_VA 0x141fc40u
#define LXT_FC_ID_MAP_BLOCKS_OFF 0x60u
#define LXT_FC_CTX_CACHE_LEN 128u
#define LXT_FC_CTX_CACHE_MASK (LXT_FC_CTX_CACHE_LEN - 1u)
#define LXT_FC_CTX_CACHE_MIN_REF 4
#define LXT_FC_REF_COUNT_OFF 0x40u
#define LXT_FC_REF_STATE_OFF 0x44u
#define LXT_FC_STATE_BANKS_OFF 0xaf0u
#define LXT_FC_STATE_BANK_SIZE 0x1a0u
#define LXT_FC_FBANKS_OFF 0xe30u
#define LXT_FC_FBANK_SIZE 0x60u
#define LXT_FC_TRANS_OFF 0xef0u
#define LXT_FC_TRANS_SIZE 0x10u
#define LXT_FC_DEQUE_START_CUR 0x690u
#define LXT_FC_DEQUE_FINISH_CUR 0x6b0u
#define LXT_FC_PATH_FIRST_OFF 0x6d0u
#define LXT_FC_PATH_PENDING_OFF 0x6e8u
#define LXT_FC_CONTEXT_ID_OFF 0xf18u
#define LXT_FC_FLIGHT_MODEL_OFF 0xf30u
#define LXT_FC_FORM_PARENT_OFF 0xf38u
#define LXT_FC_FORMATION_OFF 0xf40u
#define LXT_FC_PENDING_EV_OFF 0xf50u
#define LXT_FC_SPEED_F34_OFF 0xf54u
#define LXT_FC_FIELD_F48_OFF 0xf68u
#define LXT_FC_FIELD_F60_OFF 0xf80u
#define LXT_FC_FLAG_F7A_OFF 0xf9au
typedef void (*lxt_fc_update_form_fn)(void *, double);

typedef struct {
    int enabled;
    size_t read_state_off, write_state_off;
    size_t read_fbank_off, write_fbank_off;
    size_t write_trans_off;
    const unsigned char *id_map;
    uintptr_t linear_vtable;
    lxt_fc_update_form_fn update_form;
} lxt_fc_ctx;

typedef struct {
    uint64_t ids[LXT_FC_CTX_CACHE_LEN];
} lxt_fc_cache;

#define LXT_PPAR_MAX_BATCHES 64u
#define LXT_PPAR_MAX_TASKS 131072u
#define LXT_PPAR_MAP 262144u
#define LXT_PPAR_MAX_HELPERS 15u
#define LXT_PPAR_TOKENS 8u
#define LXT_PPAR_KEY_CHUNK 256u
#define LXT_PPAR_LOOK 8u
#define LXT_PPAR_PAYLOAD 0xa0u
#define LXT_PPAR_SOLO_CHUNK 16u
#define LXT_PPAR_SPIN_LIMIT 256u
#define LXT_FUTEX_WAIT_PRIVATE 128
#define LXT_FUTEX_WAKE_PRIVATE 129
#define LXT_ID_CACHE_SETS 16384u             /* 16384 sets * 2 ways * 24B = 768 KB (95.4% hit rate) */
#define LXT_ID_CACHE_SLOTS (LXT_ID_CACHE_SETS * 2u)

enum {
    LXT_PPAR_PHASE_KEYS = 1,
    LXT_PPAR_PHASE_SYNC = 2,
    LXT_PPAR_PHASE_GROUPS = 3,
    LXT_PPAR_PHASE_TAIL = 4,
    LXT_PPAR_PHASE_DONE = 5
};

/* Linux PathingManager::RunPass parallel head+tail (path_pass) verified 611726 sites (via LX()). */
#define LXT_PPASS_SITE_VA       0x13e3899u /* mov 0x2d0(%rbx),%rax (7B inside aligned qword 0x13e3898) */
#define LXT_PPASS_BLOCK_VA      0x13e3898u
#define LXT_PPASS_RESUME_VA     0x13e38a0u /* fallback: continue original RunPass */
#define LXT_PPASS_DONE_VA       0x13e3648u /* handled: clear +0x398, clock_gettime, signal done sem */
#define LXT_PPASS_RW_WAIT_VA    0x1a44df0u /* WaitReadersZero(rw) */
#define LXT_PPASS_TEMPZONE_VA   0x3eb9730u /* global tempzone dirty flag tested at 0x13e3d78 */
#define LXT_PPASS_TZ_MUTEX_VA   0x3eb9700u /* tempzone mutex locked at 0x13e414d */
#define LXT_PPASS_TZ_PTR_VA     0x3eb96f0u /* tempzone object pointer at 0x13e4152 */
#define LXT_PPASS_TZ_BANK_VA    0x12021e0u /* view cache bank getter at 0x13e4168 */
#define LXT_PPASS_TZ_CLEAR_VA   0x1dc8de0u /* tempzone clear helper at 0x13e4195 */
#define LXT_PPASS_EV1_ALLOC_VA  0x1e23dc0u /* (0x20, 0x10) event 1 allocator */
#define LXT_PPASS_EV1_VTABLE_VA 0x3b65ac0u /* event 1 vtable */
#define LXT_PPASS_EV2_ALLOC_VA  0x1a448b0u /* (0x18, 0xe, 0) event 2 allocator */
#define LXT_PPASS_EV2_VTABLE_VA 0x3b2cc10u /* event 2 vtable */
#define LXT_PPASS_OP_NEW_VA     0x1a3dc40u /* operator new(0x40) for list node */
#define LXT_PPASS_LIST_HOOK_VA  0x2c52dc0u /* std::__detail::_List_node_base::_M_hook */
#define LXT_PPASS_M_RWLOCK      0xf0u
#define LXT_PPASS_M_RWMUTEX     0xf8u
#define LXT_PPASS_M_MAP_COUNT   0x288u     /* RB-tree (manager+0x260) node count (+0x28) */
#define LXT_PPASS_M_BATCH0_BEG  0x2b0u
#define LXT_PPASS_M_BATCH0_END  0x2b8u
#define LXT_PPASS_M_BATCH3_BEG  0x2c8u
#define LXT_PPASS_M_BATCH3_END  0x2d0u
#define LXT_PPASS_STUB_OFF      0x40u
#define LXT_PPASS_EV_MAX        4096u

static const unsigned char lxt_ppass_pin[14] = {
    0x48, 0x8b, 0x83, 0xd0, 0x02, 0x00, 0x00, /* mov 0x2d0(%rbx), %rax */
    0x4c, 0x8b, 0xbb, 0xc8, 0x02, 0x00, 0x00  /* mov 0x2c8(%rbx), %r15 */
};

typedef int (*lxt_inline_queue_fn)(void *, void *, void *, unsigned, unsigned);
typedef void (*lxt_inline_job_fn)(void *, void *);
typedef void (*lxt_ppar_wait_fn)(void *);
typedef void (*lxt_ppar_void_fn)(void *);
typedef void (*lxt_ppar_agent_fn)(void *, void *, float, double, unsigned char);

typedef struct lxt_cmd_list {
    struct lxt_cmd_list *next;
    struct lxt_cmd_list *prev;
    uint64_t size;
} lxt_cmd_list; /* libstdc++ std::list<Cmd> header (24 bytes) */

typedef struct {
    unsigned char *batch, *start, *cursor_after;
    uint64_t members, chain;
    uint32_t first, count, unmapped_first;
    unsigned ordinal;
    unsigned char third;
} lxt_ppar_job;

typedef struct {
    unsigned char *agent, *node;
    lxt_cmd_list list;
    uint32_t next;
    uint16_t batch;
    unsigned char cheap, mapped;
} lxt_ppar_task;

typedef struct {
    uint32_t first, last, count, pad;
} lxt_ppar_group;

typedef struct {
    unsigned char *agent;
    uint32_t task, epoch;
} lxt_ppar_slot;

typedef struct {
    uint64_t runtime, id;
    uint32_t gen, klass;
} lxt_id_cache_slot; /* 24 bytes; 2-way set = 48 bytes (single cache line) */

typedef struct {
    volatile int32_t next __attribute__((aligned(64)));
    volatile int32_t total, multi_groups;
    volatile int32_t refs __attribute__((aligned(64)));
    volatile int32_t phase __attribute__((aligned(64)));
    volatile int32_t key_next __attribute__((aligned(64)));
    volatile int32_t key_done __attribute__((aligned(64)));
    volatile int32_t key_chunks;
    volatile int32_t sync_next __attribute__((aligned(64)));
    volatile int32_t sync_done __attribute__((aligned(64)));
    volatile int32_t grp_rem __attribute__((aligned(64)));
    volatile int32_t tail_next __attribute__((aligned(64)));
    volatile int32_t tail_done __attribute__((aligned(64)));
    int ppass_mode;
} __attribute__((aligned(64))) lxt_ppar_token;

typedef struct {
    uint64_t runtime;
    uint32_t task;
    uint32_t flags; /* bit 0: c40 > -0.9999, bit 1: c49 && !c4a */
} lxt_ppass_ev_rec;

static uint64_t lxt_ppass_original, lxt_ppass_patched;
static int lxt_ppass_installed, lxt_ppass_restored;
static const char *lxt_ppass_stage = "idle";
static volatile int32_t lxt_ppass_wrong, lxt_ppass_ev_count, lxt_ppass_ev_overflow;
static size_t lxt_ppass_woff, lxt_ppass_roff;
static lxt_ppass_ev_rec lxt_ppass_evs[LXT_PPASS_EV_MAX];
static uint64_t lxt_ppass_own, lxt_ppass_moved, lxt_ppass_sizes, lxt_ppass_slot, lxt_ppass_walk,
        lxt_ppass_outside, lxt_ppass_events_sum, lxt_ppass_sum_us;

static uint64_t lxt_inline_original_first, lxt_inline_patched_first;
static unsigned __int128 lxt_inline_original_second, lxt_inline_patched_second;
static uint64_t lxt_ppar_wait_original, lxt_ppar_wait_patched;
static unsigned char *lxt_ppar_page;
static int lxt_inline_first_installed, lxt_inline_second_installed, lxt_ppar_wait_installed, lxt_inline_restored;
static uint64_t lxt_inline_tick = UINT64_MAX, lxt_inline_passes, lxt_inline_batches;
static unsigned lxt_inline_ordinal;
static const char *lxt_inline_stage = "idle";

/* Parallel pathing runtime state (allocated lazily once). */
static lxt_ppar_job lxt_ppar_jobs[LXT_PPAR_MAX_BATCHES];
static unsigned lxt_ppar_count, lxt_ppar_pass_batches, lxt_ppar_helpers;
static uint32_t lxt_ppar_ntasks, lxt_ppar_ngroups, lxt_ppar_multi_groups, lxt_ppar_map_epoch,
        lxt_ppar_map_mask = LXT_PPAR_MAP - 1u;
static float lxt_ppar_dt;
static double lxt_ppar_time;
static uint32_t lxt_ppar_cur_gen;
static int lxt_ppar_sealed;
static lxt_ppar_task *lxt_ppar_tasks;
static uint32_t *lxt_ppar_parent, *lxt_ppar_root_group, *lxt_ppar_schedule;
static lxt_ppar_group *lxt_ppar_groups;
static lxt_ppar_slot *lxt_ppar_map;
static uint64_t *lxt_ppar_ids, *lxt_ppar_runtimes;
static uint32_t *lxt_ppar_klass;
static unsigned char **lxt_ppar_leaders, *lxt_ppar_missed;
static lxt_id_cache_slot *lxt_id_cache;
static lxt_ppar_token lxt_ppar_tokens[LXT_PPAR_TOKENS + 1];
static volatile int32_t lxt_ppar_lists_state __attribute__((aligned(64))); /* 0 pending, 1 ready, 2 done/inline */
static uint64_t lxt_ppar_passes, lxt_ppar_inline_fallbacks, lxt_ppar_cache_hits, lxt_ppar_cache_misses;
static uint64_t lxt_ppar_last_us, lxt_ppar_sum_us, lxt_ppar_last_groups, lxt_ppar_last_helpers;
static lxt_fc_ctx lxt_fc_pass;
static volatile uint64_t lxt_fc_solo_hits, lxt_fc_form_hits, lxt_fc_fallbacks;
static int lxt_fc_env_cached; /* 0 unread, 1 disabled, 2 enabled */

/* Forward declarations of modules included later in gate_linux.c. */
static int laa_call_state(void);
static int laa_stub_ok(void);
static void laa_agent_update(void *self, void *commands, float dt, double time, unsigned char cheap);
static void laa_set_agent_hint(const void *agent, uint64_t id, unsigned klass);
static int actor_all_on(void);
static int path_transform_observer_parallel_enter(void);
static void path_transform_observer_parallel_leave(int entered);
static unsigned lxwl_native_workers;
static int lxf_installed, path_transform_observer_installed, path_transform_sim;
static int lxf_has_registered(void);
static unsigned lxb_configured;

static int lxt_fc_env_enabled(void) {
    if (lxt_fc_env_cached) {
        return lxt_fc_env_cached == 2;
    }
    const char *env = getenv("X4MP_FAST_CHEAP_LINEAR");
    if (!env || !env[0]) {
        lxt_fc_env_cached = 2; /* default ON (100% bit-identical stationary LinearFlightControlModel fast path) */
    } else if ((env[0] == '0' && env[1] == '\0') || strcmp(env, "off") == 0 || strcmp(env, "false") == 0) {
        lxt_fc_env_cached = 1;
    } else {
        lxt_fc_env_cached = 2;
    }
    return lxt_fc_env_cached == 2;
}

static void lxt_fc_capture_pass(void) {
    memset(&lxt_fc_pass, 0, sizeof(lxt_fc_pass));
    /* Safe under native_gate_path_transforms='sim': lxt_fc_try only handles stationary cheap==1
     * LinearFlightControlModel agents with no active waypoints/transitions, which never query
     * wreck hierarchy transforms (0x18a2900). Still disabled in diagnostic 'observe' mode. */
    if (!lxt_fc_env_enabled() || (lxf_installed && lxf_has_registered()) || lxb_configured ||
        (path_transform_observer_installed && !path_transform_sim)) {
        return;
    }
    uint32_t bank_read = *(const volatile uint32_t *)LX(LXT_FC_BANK_READ_VA);
    uint32_t bank_write = *(const volatile uint32_t *)LX(LXT_FC_BANK_WRITE_VA);
    const unsigned char *id_map = *(const unsigned char *const *)LX(LXT_FC_ID_MAP_VA);
    if (bank_read > 1u || bank_write > 1u || bank_read == bank_write || !id_map) {
        return;
    }
    lxt_fc_pass.enabled = 1;
    lxt_fc_pass.read_state_off = LXT_FC_STATE_BANKS_OFF + (size_t)bank_read * LXT_FC_STATE_BANK_SIZE;
    lxt_fc_pass.write_state_off = LXT_FC_STATE_BANKS_OFF + (size_t)bank_write * LXT_FC_STATE_BANK_SIZE;
    lxt_fc_pass.read_fbank_off = LXT_FC_FBANKS_OFF + (size_t)bank_read * LXT_FC_FBANK_SIZE;
    lxt_fc_pass.write_fbank_off = LXT_FC_FBANKS_OFF + (size_t)bank_write * LXT_FC_FBANK_SIZE;
    lxt_fc_pass.write_trans_off = LXT_FC_TRANS_OFF + (size_t)bank_write * LXT_FC_TRANS_SIZE;
    lxt_fc_pass.id_map = id_map;
    lxt_fc_pass.linear_vtable = (uintptr_t)LX(LXT_FC_LINEAR_VTABLE_VA);
    lxt_fc_pass.update_form = (lxt_fc_update_form_fn)(void *)LX(LXT_FC_UPDATE_FORM_VA);
}

static inline const unsigned char *lxt_fc_id_map_lookup(const unsigned char *id_map, uint64_t id) {
    if (!id_map || !id || (id >> 41) != 0) {
        return NULL;
    }
    const uint32_t slot = (uint32_t)id & 0x1ffffffu;
    if (!slot) {
        return NULL;
    }
    const uint32_t index = slot - 1u;
    const uint32_t block_idx = index >> 20u;
    if (block_idx >= 32u) {
        return NULL;
    }
    const unsigned char *block = *(const unsigned char *const *)(id_map + LXT_FC_ID_MAP_BLOCKS_OFF +
                                                                 (size_t)block_idx * 8u);
    if (!block) {
        return NULL;
    }
    const uint32_t local = index & 0xfffffu;
    const uint32_t bucket_idx = local / 3u;
    const uint32_t entry = local % 3u;
    const unsigned char *bucket = block + (size_t)bucket_idx * 0x20u;
    const uint32_t flags = *(const uint32_t *)(bucket + 0x1cu);
    const uint32_t nibble = (flags >> (16u + 4u * entry)) & 0xfu;
    if ((nibble & 5u) != 5u) {
        return NULL;
    }
    const uint16_t gen_stored = *(const uint16_t *)(bucket + 0x18u + (size_t)entry * 2u);
    const uint16_t gen_wanted = (uint16_t)((id >> 25) & 0xffffu);
    if (gen_stored != gen_wanted) {
        return NULL;
    }
    return *(const unsigned char *const *)(bucket + (size_t)entry * 8u);
}

/* Bit-identical fast path for cheap == 1 LinearFlightControlModel agents (solo & formation).
 * Returns: 0 = fallback (agent untouched), 1 = HitSolo, 2 = HitFormation. */
static inline int lxt_fc_try(const lxt_fc_ctx *ctx, lxt_fc_cache *cache, unsigned char *agent, double time) {
    if (!ctx->enabled || !agent) {
        return 0;
    }
    const unsigned char *model = *(const unsigned char *const *)(agent + LXT_FC_FLIGHT_MODEL_OFF);
    if (!model || *(const uintptr_t *)model != ctx->linear_vtable) {
        return 0;
    }
    const int has_form = (*(const uintptr_t *)(agent + LXT_FC_FORM_PARENT_OFF) != 0) ||
                         (*(const uintptr_t *)(agent + LXT_FC_FORMATION_OFF) != 0);
    if (has_form && !ctx->update_form) {
        return 0;
    }
    if (*(const uint64_t *)(agent + ctx->write_trans_off) != 0 ||
        *(const uint8_t *)(agent + LXT_FC_FLAG_F7A_OFF) != 0 ||
        *(const uint64_t *)(agent + LXT_FC_DEQUE_START_CUR) !=
                *(const uint64_t *)(agent + LXT_FC_DEQUE_FINISH_CUR) ||
        *(const uint64_t *)(agent + LXT_FC_FIELD_F48_OFF) != 0) {
        return 0;
    }
    if (*(const uint16_t *)(agent + ctx->read_fbank_off + 0x5bu) != 0) {
        return 0;
    }
    uint32_t f34_bits;
    float abs_f34;
    memcpy(&f34_bits, agent + LXT_FC_SPEED_F34_OFF, 4);
    f34_bits &= 0x7fffffffu;
    memcpy(&abs_f34, &f34_bits, 4);
    if (!(abs_f34 < 1e-4f)) {
        return 0;
    }
    const unsigned char *wp_begin = *(const unsigned char *const *)(agent + LXT_FC_PATH_FIRST_OFF);
    const unsigned char *wp_end = *(const unsigned char *const *)(agent + LXT_FC_PATH_FIRST_OFF + 8u);
    if (wp_begin != wp_end) {
        if (!wp_begin) {
            return 0;
        }
        double exp_t;
        memcpy(&exp_t, wp_begin + 0x80u, 8);
        if (exp_t > -0.9999 && !(exp_t >= time)) {
            return 0;
        }
    } else {
        const unsigned char *p_begin = *(const unsigned char *const *)(agent + LXT_FC_PATH_PENDING_OFF);
        const unsigned char *p_end = *(const unsigned char *const *)(agent + LXT_FC_PATH_PENDING_OFF + 8u);
        if (p_begin != p_end && (!p_begin || *(const uint8_t *)(p_begin + 0x79u) != 0 ||
                                 *(const uint64_t *)(agent + LXT_FC_FIELD_F60_OFF) != 0)) {
            return 0;
        }
    }
    const uint64_t context_id = *(const uint64_t *)(agent + LXT_FC_CONTEXT_ID_OFF);
    if (!context_id) {
        return 0;
    }
    const size_t cslot = ((size_t)context_id ^ ((size_t)context_id >> 7)) & LXT_FC_CTX_CACHE_MASK;
    if (cache->ids[cslot] != context_id) {
        const unsigned char *obj = lxt_fc_id_map_lookup(ctx->id_map, context_id);
        if (!obj || *(const uint32_t *)(obj + LXT_FC_REF_STATE_OFF) != 2u) {
            return 0;
        }
        const int32_t rc = *(const int32_t *)(obj + LXT_FC_REF_COUNT_OFF);
        if (rc < 2) {
            return 0;
        }
        if (rc >= LXT_FC_CTX_CACHE_MIN_REF) {
            cache->ids[cslot] = context_id;
        }
    }
    /* All guards passed: apply bit-identical writes. */
    const unsigned char *r_state = agent + ctx->read_state_off;
    unsigned char *w_state = agent + ctx->write_state_off;
    *(uint32_t *)(w_state + 0xc8u) = 3u;
    *(uint32_t *)(w_state + 0xccu) = 1u;
    if (*(const uint64_t *)(r_state + 0xb8u) == 0) {
        memcpy(w_state + 0x00u, r_state + 0x00u, 0x60u);
        memcpy(w_state + 0x90u, r_state + 0x90u, 0x20u);
        *(uint64_t *)(w_state + 0xb8u) = 0;
        *(uint64_t *)(w_state + 0xb0u) = context_id;
    }
    uint16_t c29;
    memcpy(&c29, w_state + 0x159u, 2);
    if ((c29 & 0xffu) != 0 && (c29 >> 8) != 0) {
        uint16_t z = 0;
        memcpy(w_state + 0x159u, &z, 2);
    }
    if (has_form) {
        ctx->update_form(agent, time);
        return 2;
    }
    unsigned char *w_fbank = agent + ctx->write_fbank_off;
    *(uint64_t *)(w_fbank + 0x00u) = 0;
    *(uint8_t *)(w_fbank + 0x5au) = 0;
    uint16_t f50;
    memcpy(&f50, agent + LXT_FC_PENDING_EV_OFF, 2);
    memcpy(w_fbank + 0x5bu, &f50, 2);
    if (f50 != 0) {
        uint16_t z = 0;
        memcpy(agent + LXT_FC_PENDING_EV_OFF, &z, 2);
    }
    return 1;
}

/* The boot agent hook and optional path budget patch precede this arm call.
 * Normalize only their verified owned bytes in a private copy, then require
 * the original SHA for every byte of the complete batch body. */
static int lxt_inline_body_pin(void) {
    unsigned char body[0x24b];
    memcpy(body, LX(LXT_INLINE_BODY), sizeof(body));
    if (laa_agent_installed) {
        if (laa_call_state() != 1 || !laa_stub_ok()) {
            return 0;
        }
        int32_t original_displacement = (int32_t)(LX_AGENT_UPDATE_VA - (LX_AGENT_CALL_VA + 5));
        memcpy(body + (LX_AGENT_CALL_VA + 1 - LXT_INLINE_BODY), &original_displacement,
               sizeof(original_displacement));
    }
    if (pbud_installed) {
        if (!pbud_owned()) {
            return 0;
        }
        memcpy(body + (LX_PBUD_SITE - LXT_INLINE_BODY), lx_pbud_native, sizeof(lx_pbud_native));
    }
    return hash_ok(body, sizeof(body), "3222ca2e412f8df6cc8db1c64295b34b0f0ce1c377a01a6a329430d6cb0f2229");
}

/* Check the fields consumed by the pinned zero-cleanup thunk path. */
static int lxt_inline_payload_ok(const void *payload, const void *body) {
    void *batch = NULL, *function = NULL;
    uint64_t adjustment = 1, cleanup = 1;
    return payload && gate_read_local(payload, &batch, 8) &&
           gate_read_local((const unsigned char *)payload + 8, &function, 8) &&
           gate_read_local((const unsigned char *)payload + 0x10, &adjustment, 8) &&
           gate_read_local((const unsigned char *)payload + 0x20, &cleanup, 8) && batch && function == body &&
           adjustment == 0 && cleanup == 0;
}

static int lxt_inline_pending_ok(void *path_manager, uint32_t expected_pending) {
    uint32_t pending = 0, count = 0, maximum = 0;
    unsigned char *manager = path_manager;
    return manager && InterlockedCompareExchange(&path_pass_open, 0, 0) &&
           gate_read_local(manager + 0x2e0, &pending, 4) && gate_read_local(manager + 0x350, &count, 4) &&
           gate_read_local(manager + 0x354, &maximum, 4) && pending == expected_pending && maximum == 1 &&
           count <= 1;
}

static void lxt_inline_fatal(void) {
    static const char diagnostic[] = "X4LAN LINUX_TRAVEL_INLINE_FATAL dispatch mismatch; exiting 190\n";
    ssize_t written = write(STDERR_FILENO, diagnostic,
                            sizeof(diagnostic) - 1); /* glibc's warn_unused_result ignores a (void) cast */
    (void)written;
    _exit(190);
}

/* ---- Parallel deterministic pathing helpers ---- */

static int lxt_ppar_tables(void) {
    if (lxt_ppar_tasks) {
        return 1;
    }
    lxt_ppar_tasks = calloc(LXT_PPAR_MAX_TASKS, sizeof(*lxt_ppar_tasks));
    lxt_ppar_parent = calloc(LXT_PPAR_MAX_TASKS, sizeof(*lxt_ppar_parent));
    lxt_ppar_root_group = calloc(LXT_PPAR_MAX_TASKS, sizeof(*lxt_ppar_root_group));
    lxt_ppar_schedule = calloc(LXT_PPAR_MAX_TASKS, sizeof(*lxt_ppar_schedule));
    lxt_ppar_groups = calloc(LXT_PPAR_MAX_TASKS, sizeof(*lxt_ppar_groups));
    lxt_ppar_map = calloc(LXT_PPAR_MAP, sizeof(*lxt_ppar_map));
    lxt_ppar_ids = calloc(LXT_PPAR_MAX_TASKS, sizeof(*lxt_ppar_ids));
    lxt_ppar_runtimes = calloc(LXT_PPAR_MAX_TASKS, sizeof(*lxt_ppar_runtimes));
    lxt_ppar_klass = calloc(LXT_PPAR_MAX_TASKS, sizeof(*lxt_ppar_klass));
    lxt_ppar_leaders = calloc(LXT_PPAR_MAX_TASKS, sizeof(*lxt_ppar_leaders));
    lxt_ppar_missed = calloc(LXT_PPAR_MAX_TASKS, sizeof(*lxt_ppar_missed));
    lxt_id_cache = calloc(LXT_ID_CACHE_SLOTS, sizeof(*lxt_id_cache));
    if (!lxt_ppar_tasks || !lxt_ppar_parent || !lxt_ppar_root_group || !lxt_ppar_schedule || !lxt_ppar_groups ||
        !lxt_ppar_map || !lxt_ppar_ids || !lxt_ppar_runtimes || !lxt_ppar_klass || !lxt_ppar_leaders ||
        !lxt_ppar_missed || !lxt_id_cache) {
        free(lxt_ppar_tasks);
        free(lxt_ppar_parent);
        free(lxt_ppar_root_group);
        free(lxt_ppar_schedule);
        free(lxt_ppar_groups);
        free(lxt_ppar_map);
        free(lxt_ppar_ids);
        free(lxt_ppar_runtimes);
        free(lxt_ppar_klass);
        free(lxt_ppar_leaders);
        free(lxt_ppar_missed);
        free(lxt_id_cache);
        lxt_ppar_tasks = NULL;
        return 0;
    }
    return 1;
}

static inline uint32_t lxt_ppar_find(uint32_t x) {
    while (lxt_ppar_parent[x] != x) {
        lxt_ppar_parent[x] = lxt_ppar_parent[lxt_ppar_parent[x]];
        x = lxt_ppar_parent[x];
    }
    return x;
}

static inline void lxt_ppar_union(uint32_t a, uint32_t b) {
    a = lxt_ppar_find(a);
    b = lxt_ppar_find(b);
    if (a == b) {
        return;
    }
    if (a < b) {
        lxt_ppar_parent[b] = a;
    } else {
        lxt_ppar_parent[a] = b;
    }
}

static inline unsigned lxt_ppar_slot_of(const unsigned char *agent) {
    return (unsigned)lockstep_mix((uint64_t)(uintptr_t)agent) & lxt_ppar_map_mask;
}

static inline void lxt_ppar_map_put(unsigned char *agent, uint32_t task) {
    for (unsigned s = lxt_ppar_slot_of(agent), n = 0; n <= lxt_ppar_map_mask;
         n++, s = (s + 1u) & lxt_ppar_map_mask) {
        lxt_ppar_slot *e = &lxt_ppar_map[s];
        if (e->epoch != lxt_ppar_map_epoch) {
            e->agent = agent;
            e->task = task;
            e->epoch = lxt_ppar_map_epoch;
            return;
        }
        if (e->agent == agent) {
            return;
        }
    }
}

static inline int lxt_ppar_map_get(const unsigned char *agent, uint32_t *task) {
    for (unsigned s = lxt_ppar_slot_of(agent), n = 0; n <= lxt_ppar_map_mask;
         n++, s = (s + 1u) & lxt_ppar_map_mask) {
        const lxt_ppar_slot *e = &lxt_ppar_map[s];
        if (e->epoch != lxt_ppar_map_epoch) {
            return 0;
        }
        if (e->agent == agent) {
            *task = e->task;
            return 1;
        }
    }
    return 0;
}

static inline unsigned lxt_id_cache_set(uint64_t runtime) {
    return (unsigned)((runtime * 0x9e3779b97f4a7c15ULL) >> (64u - 14u)) & (LXT_ID_CACHE_SETS - 1u);
}

/* L2-resident identity cache query for Movement worker's path_det_walk (when Pathing Manager is idle
 * after join). Avoids 64 MB world_identities DRAM misses on batch index shifts. Opt out with
 * X4MP_LINUX_PATH_DET_ID_CACHE=0. */
static int lxt_pd_cache_env; /* 0 unread, 1 off, 2 on */
static uint64_t lxt_id_cache_query(uint64_t runtime, unsigned *klass) {
    if (!runtime) {
        *klass = WORLD_KEY_NONE;
        return 0;
    }
    if (!lxt_pd_cache_env) {
        const char *env = getenv("X4MP_LINUX_PATH_DET_ID_CACHE");
        lxt_pd_cache_env = (!env || !env[0] ||
                            (!(env[0] == '0' && env[1] == '\0') && strcmp(env, "off") != 0 &&
                             strcmp(env, "false") != 0))
                                   ? 2
                                   : 1;
    }
    if (lxt_pd_cache_env == 2 && lxt_id_cache) {
        const uint32_t gen = (uint32_t)world_identity_generation();
        const int sealed = world_identity_sealed != 0;
        const lxt_id_cache_slot *set = &lxt_id_cache[lxt_id_cache_set(runtime) * 2u];
        const lxt_id_cache_slot *hit = NULL;
        if (set[0].runtime == runtime) {
            hit = &set[0];
        } else if (set[1].runtime == runtime) {
            hit = &set[1];
        }
        if (hit && ((hit->klass == WORLD_KEY_SAVED && sealed) ||
                    (hit->klass != WORLD_KEY_SAVED && hit->gen == gen))) {
            *klass = hit->klass;
            return hit->id;
        }
    }
    return world_identity_key(runtime, klass);
}

static int lxt_ppar_walk_lists(void) {
    uint32_t t = 0;
    const uint64_t n_full = pbud_n ? (uint64_t)pbud_n : 100u;
    unsigned char *node_of[LXT_PPAR_MAX_BATCHES], *sentinel_of[LXT_PPAR_MAX_BATCHES];
    unsigned char cheap_of[LXT_PPAR_MAX_BATCHES];
    for (unsigned b = 0; b < lxt_ppar_pass_batches; b++) {
        lxt_ppar_job *j = &lxt_ppar_jobs[b];
        unsigned char *batch = j->batch;
        uint64_t members = *(uint64_t *)(batch + 8);
        unsigned char *sentinel = *(unsigned char **)(batch + 0x10);
        unsigned char *node = *(unsigned char **)(batch + 0x18);
        if (!sentinel || members > LXT_PPAR_MAX_TASKS || t + members > LXT_PPAR_MAX_TASKS) {
            return 0;
        }
        if (node == sentinel) {
            node = *(unsigned char **)(sentinel + 8);
        }
        j->start = node;
        j->first = t;
        j->count = (uint32_t)members;
        j->cursor_after = NULL;
        j->unmapped_first = UINT32_MAX;
        j->members = members;
        j->chain = lockstep_seed(LXT_INLINE_DOMAIN, stats.issued, j->ordinal, 0, 0, 0);
        node_of[b] = node;
        sentinel_of[b] = sentinel;
        cheap_of[b] = 0;
        t += (uint32_t)members;
    }
    for (uint32_t i = 0, left = lxt_ppar_pass_batches; left;) {
        left = 0;
        for (unsigned b = 0; b < lxt_ppar_pass_batches; b++) {
            lxt_ppar_job *j = &lxt_ppar_jobs[b];
            if (i >= j->count) {
                continue;
            }
            ++left;
            unsigned char *sentinel = sentinel_of[b], *node = node_of[b];
            if (node == sentinel) {
                node = *(unsigned char **)(sentinel + 8);
            }
            unsigned char *agent = node ? *(unsigned char **)(node + 0x10) : NULL;
            if (!node || node == sentinel || !agent) {
                return 0;
            }
            lxt_ppar_task *k = &lxt_ppar_tasks[j->first + i];
            k->agent = agent;
            k->node = node;
            k->batch = (uint16_t)b;
            k->cheap = cheap_of[b];
            k->next = UINT32_MAX;
            k->mapped = 0;
            unsigned char *next = *(unsigned char **)(node + 8);
            if (next == sentinel) {
                next = *(unsigned char **)(sentinel + 8);
            }
            if (!cheap_of[b] && (j->batch[0] == 0 || i > LXT_PPAR_KIND1_KEPT) && i >= n_full - 1u) {
                cheap_of[b] = 1;
                j->cursor_after = next;
            }
            node_of[b] = next;
            __builtin_prefetch(next);
        }
        ++i;
    }
    lxt_ppar_ntasks = t;
    return 1;
}

/* Parallel key & formation leader discovery (+ optional kind-3 check) across helpers. */
static void lxt_ppar_keys_range(uint32_t lo, uint32_t hi, int check_kind3) {
    unsigned char *ring_object[4u * LXT_PPAR_LOOK], *ring_formation[4u * LXT_PPAR_LOOK];
    unsigned char **ring_begin[4u * LXT_PPAR_LOOK];
    unsigned char *ring_model[4u * LXT_PPAR_LOOK];
    uint64_t ring_runtime[4u * LXT_PPAR_LOOK];
    const uint32_t gen = lxt_ppar_cur_gen;
    const int sealed = lxt_ppar_sealed;
    /* Tiny per-worker vtable->is_kind3 cache eliminates ~10,000 indirect calls/tick. */
    const void *k3_vt[16];
    signed char k3_val[16];
    if (check_kind3) {
        memset(k3_vt, 0, sizeof(k3_vt));
    }
    for (uint32_t s = lo; s < hi + 3u * LXT_PPAR_LOOK; s++) {
        if (s < hi) {
            const unsigned char *a = lxt_ppar_tasks[s].agent;
            __builtin_prefetch(a + LXW_AGENT_OWNER);
            __builtin_prefetch(a + LXT_PPAR_FORMATION_OFF);
        }
        if (s >= lo + LXT_PPAR_LOOK && s - LXT_PPAR_LOOK < hi) {
            const uint32_t i = s - LXT_PPAR_LOOK, r = i & (4u * LXT_PPAR_LOOK - 1u);
            const unsigned char *a = lxt_ppar_tasks[i].agent;
            unsigned char *object = *(unsigned char *const *)(a + LXW_AGENT_OWNER);
            unsigned char *f = *(unsigned char *const *)(a + LXT_PPAR_FORMATION_OFF);
            ring_object[r] = object;
            ring_formation[r] = f;
            if (object) {
                __builtin_prefetch(object + 8);
            }
            if (f) {
                __builtin_prefetch(f + LXT_PPAR_FM_MEMBERS_OFF);
            }
            if (check_kind3) {
                unsigned char *m = *(unsigned char *const *)(a + LXT_FC_FLIGHT_MODEL_OFF);
                ring_model[r] = m;
                if (m) {
                    __builtin_prefetch(m);
                }
            }
        }
        if (s >= lo + 2u * LXT_PPAR_LOOK && s - 2u * LXT_PPAR_LOOK < hi) {
            const uint32_t i = s - 2u * LXT_PPAR_LOOK, r = i & (4u * LXT_PPAR_LOOK - 1u);
            uint64_t runtime = ring_object[r] ? *(const uint64_t *)(ring_object[r] + 8) : 0;
            ring_runtime[r] = runtime;
            if (runtime) {
                __builtin_prefetch(&lxt_id_cache[lxt_id_cache_set(runtime) * 2u]);
            }
            unsigned char **begin = NULL;
            if (ring_formation[r]) {
                unsigned char **b0 = *(unsigned char ***)(ring_formation[r] + LXT_PPAR_FM_MEMBERS_OFF);
                unsigned char **b1 = *(unsigned char ***)(ring_formation[r] + LXT_PPAR_FM_MEMBERS_OFF + 8);
                if (b0 && b1 > b0) {
                    begin = b0;
                    __builtin_prefetch(b0);
                }
            }
            ring_begin[r] = begin;
        }
        if (s >= lo + 3u * LXT_PPAR_LOOK) {
            const uint32_t i = s - 3u * LXT_PPAR_LOOK, r = i & (4u * LXT_PPAR_LOOK - 1u);
            lxt_ppar_task *k = &lxt_ppar_tasks[i];
            if (check_kind3) {
                unsigned char *model = ring_model[r];
                int is3 = 0;
                if (model) {
                    const void *vt = *(const void *const *)model;
                    unsigned slot = (unsigned)(((uintptr_t)vt * 0x9e3779b97f4a7c15ULL) >> 60) & 15u;
                    if (__builtin_expect(k3_vt[slot] == vt, 1)) {
                        is3 = k3_val[slot];
                    } else {
                        is3 = (*(int (**)(void *))((const unsigned char *)vt + 0x80u))(model) == 3 ? 1 : 0;
                        k3_vt[slot] = vt;
                        k3_val[slot] = (signed char)is3;
                    }
                }
                if (__builtin_expect(is3 != (int)lxt_ppar_jobs[k->batch].third, 0)) {
                    __atomic_fetch_add(&lxt_ppass_wrong, 1, __ATOMIC_RELAXED);
                }
            }
            uint64_t runtime = ring_runtime[r];
            uint64_t id = 0;
            unsigned klass = WORLD_KEY_NONE;
            unsigned char missed = 0;
            if (runtime) {
                const lxt_id_cache_slot *set = &lxt_id_cache[lxt_id_cache_set(runtime) * 2u];
                const lxt_id_cache_slot *hit = NULL;
                if (set[0].runtime == runtime) {
                    hit = &set[0];
                } else if (set[1].runtime == runtime) {
                    hit = &set[1];
                }
                if (hit && ((hit->klass == WORLD_KEY_SAVED && sealed) ||
                            (hit->klass != WORLD_KEY_SAVED && hit->gen == gen))) {
                    id = hit->id;
                    klass = hit->klass;
                } else {
                    id = world_identity_key(runtime, &klass);
                    missed = 1;
                }
            }
            k->mapped = id != 0;
            lxt_ppar_ids[i] = id;
            lxt_ppar_runtimes[i] = runtime;
            lxt_ppar_klass[i] = klass;
            lxt_ppar_missed[i] = missed;
            lxt_ppar_leaders[i] = ring_begin[r] ? ring_begin[r][0] : NULL;
            k->list.next = &k->list;
            k->list.prev = &k->list;
            k->list.size = 0;
        }
    }
}

static inline void lxt_futex_wait(volatile int32_t *addr, int32_t expected) {
    (void)syscall(SYS_futex, (int32_t *)(uintptr_t)addr, LXT_FUTEX_WAIT_PRIVATE, expected, NULL, NULL, 0);
}
static inline void lxt_futex_wait_ms(volatile int32_t *addr, int32_t expected, long ms) {
    struct timespec ts;
    ts.tv_sec = ms / 1000;
    ts.tv_nsec = (ms % 1000) * 1000000L;
    (void)syscall(SYS_futex, (int32_t *)(uintptr_t)addr, LXT_FUTEX_WAIT_PRIVATE, expected, &ts, NULL, 0);
}
static inline void lxt_futex_wake_all(volatile int32_t *addr) {
    (void)syscall(SYS_futex, (int32_t *)(uintptr_t)addr, LXT_FUTEX_WAKE_PRIVATE, INT_MAX, NULL, NULL, 0);
}

static void lxt_ppar_lists_reset(void) {
    __atomic_store_n(&lxt_ppar_lists_state, 0, __ATOMIC_RELEASE);
}
static void lxt_ppar_lists_signal(int32_t st) {
    __atomic_store_n(&lxt_ppar_lists_state, st, __ATOMIC_RELEASE);
    lxt_futex_wake_all(&lxt_ppar_lists_state);
}
static int32_t lxt_ppar_lists_wait(void) {
    for (unsigned spins = 0; spins < LXT_PPAR_SPIN_LIMIT; spins++) {
        int32_t st = __atomic_load_n(&lxt_ppar_lists_state, __ATOMIC_ACQUIRE);
        if (st != 0) {
            return st;
        }
        YieldProcessor();
    }
    int32_t st = __atomic_load_n(&lxt_ppar_lists_state, __ATOMIC_ACQUIRE);
    if (st == 0) {
        lxt_futex_wait_ms(&lxt_ppar_lists_state, 0, 50);
        st = __atomic_load_n(&lxt_ppar_lists_state, __ATOMIC_ACQUIRE);
    }
    return st;
}
static unsigned char *lxt_ppar_cursor_after(const unsigned char *batch) {
    for (unsigned b = 0; b < lxt_ppar_pass_batches; b++) {
        if (lxt_ppar_jobs[b].batch == batch) {
            return lxt_ppar_jobs[b].cursor_after;
        }
    }
    return NULL;
}

static void lxt_ppar_keys_work(lxt_ppar_token *t) {
    const int32_t chunks = __atomic_load_n(&t->key_chunks, __ATOMIC_ACQUIRE);
    const int check_kind3 = t->ppass_mode;
    for (;;) {
        int32_t c = __atomic_fetch_add(&t->key_next, 1, __ATOMIC_RELAXED);
        if (c >= chunks) {
            break;
        }
        const uint32_t lo = (uint32_t)c * LXT_PPAR_KEY_CHUNK;
        const uint32_t hi = lo + LXT_PPAR_KEY_CHUNK < lxt_ppar_ntasks ? lo + LXT_PPAR_KEY_CHUNK : lxt_ppar_ntasks;
        lxt_ppar_keys_range(lo, hi, check_kind3);
        if (__atomic_add_fetch(&t->key_done, 1, __ATOMIC_ACQ_REL) == chunks) {
            lxt_futex_wake_all(&t->key_done);
        }
    }
}

/* Phase 1B (path_pass): parallel RunPass pre-pass agent sync (0x13e3ac0..0x13e3d04).
 * Exact memory reads/writes; rare event triggers recorded for deterministic RB-tree-order emit. */
static void lxt_ppass_sync_range(uint32_t lo, uint32_t hi) {
    const size_t woff = lxt_ppass_woff, roff = lxt_ppass_roff;
    for (uint32_t i = lo; i < hi; i++) {
        if (i + 8u < hi) {
            unsigned char *na = lxt_ppar_tasks[i + 8u].agent;
            __builtin_prefetch(na + woff + 0xc40u);
            __builtin_prefetch(na + roff + 0x140u);
            __builtin_prefetch(na + 0x480u);
            __builtin_prefetch(na + 0xf70u);
        }
        unsigned char *a = lxt_ppar_tasks[i].agent;
        double c40;
        memcpy(&c40, a + woff + 0xc40u, 8);
        const uint32_t ev1 = (c40 > -0.9999) ? 1u : 0u;
        const uint32_t ev2 = (a[woff + 0xc49u] != 0 && a[woff + 0xc4au] == 0) ? 2u : 0u;
        if (__builtin_expect((ev1 | ev2) != 0, 0)) {
            int32_t idx = __atomic_fetch_add(&lxt_ppass_ev_count, 1, __ATOMIC_RELAXED);
            if (idx >= 0 && (unsigned)idx < LXT_PPASS_EV_MAX) {
                unsigned char *obj = *(unsigned char *const *)(a + LXW_AGENT_OWNER);
                lxt_ppass_evs[idx].runtime = obj ? *(const uint64_t *)(obj + 8) : 0;
                lxt_ppass_evs[idx].task = i;
                lxt_ppass_evs[idx].flags = ev1 | ev2;
            } else {
                __atomic_store_n(&lxt_ppass_ev_overflow, 1, __ATOMIC_RELAXED);
            }
        }
        double rtime, held;
        memcpy(&rtime, a + roff + 0x178u, 8);
        memcpy(&held, a + 0x4b8u, 8);
        if (rtime > held) {
            memcpy(a + 0x340u, a + roff, 0x19cu);
        }
        a[0xf78u] = (*(const uint64_t *)(a + 0xf70u) != 0) ? 1u : 0u;
    }
}

static void lxt_ppass_sync_work(lxt_ppar_token *t) {
    const int32_t chunks = __atomic_load_n(&t->key_chunks, __ATOMIC_ACQUIRE);
    for (;;) {
        int32_t c = __atomic_fetch_add(&t->sync_next, 1, __ATOMIC_RELAXED);
        if (c >= chunks) {
            break;
        }
        const uint32_t lo = (uint32_t)c * LXT_PPAR_KEY_CHUNK;
        const uint32_t hi = lo + LXT_PPAR_KEY_CHUNK < lxt_ppar_ntasks ? lo + LXT_PPAR_KEY_CHUNK : lxt_ppar_ntasks;
        lxt_ppass_sync_range(lo, hi);
        if (__atomic_add_fetch(&t->sync_done, 1, __ATOMIC_ACQ_REL) == chunks) {
            lxt_futex_wake_all(&t->sync_done);
        }
    }
}

/* Phase 3 (path_pass): parallel RunPass tail waypoint count write (0x13e3f00..0x13e3f36). */
static void lxt_ppass_tail_range(uint32_t lo, uint32_t hi) {
    const size_t woff = lxt_ppass_woff;
    for (uint32_t i = lo; i < hi; i++) {
        if (i + 8u < hi) {
            unsigned char *na = lxt_ppar_tasks[i + 8u].agent;
            __builtin_prefetch(na + 0x6d0u);
            __builtin_prefetch(na + woff + 0xbb0u, 1);
        }
        unsigned char *a = lxt_ppar_tasks[i].agent;
        int64_t b0, e0, b1, e1;
        memcpy(&b0, a + 0x6d0u, 8);
        memcpy(&e0, a + 0x6d8u, 8);
        memcpy(&b1, a + 0x6e8u, 8);
        memcpy(&e1, a + 0x6f0u, 8);
        const uint64_t cnt = (uint64_t)(((e0 - b0) >> 4) + ((e1 - b1) >> 4)) * 0x8e38e38e38e38e39ULL;
        memcpy(a + woff + 0xbb0u, &cnt, 8);
    }
}

static void lxt_ppass_tail_work(lxt_ppar_token *t) {
    const int32_t chunks = __atomic_load_n(&t->key_chunks, __ATOMIC_ACQUIRE);
    for (;;) {
        int32_t c = __atomic_fetch_add(&t->tail_next, 1, __ATOMIC_RELAXED);
        if (c >= chunks) {
            break;
        }
        const uint32_t lo = (uint32_t)c * LXT_PPAR_KEY_CHUNK;
        const uint32_t hi = lo + LXT_PPAR_KEY_CHUNK < lxt_ppar_ntasks ? lo + LXT_PPAR_KEY_CHUNK : lxt_ppar_ntasks;
        lxt_ppass_tail_range(lo, hi);
        if (__atomic_add_fetch(&t->tail_done, 1, __ATOMIC_ACQ_REL) == chunks) {
            lxt_futex_wake_all(&t->tail_done);
        }
    }
}

static void lxt_ppar_walk_finish(void) {
    const uint32_t t = lxt_ppar_ntasks;
    const uint32_t gen = lxt_ppar_cur_gen;
    uint32_t size = 1024u;
    while (size < 2u * t && size < LXT_PPAR_MAP) {
        size <<= 1;
    }
    lxt_ppar_map_mask = size - 1u;
    if (++lxt_ppar_map_epoch == 0) {
        memset(lxt_ppar_map, 0, sizeof(*lxt_ppar_map) * LXT_PPAR_MAP);
        lxt_ppar_map_epoch = 1;
    }
    const int all = actor_all_on();
    uint64_t misses = 0;
    for (uint32_t i = 0; i < t; i++) {
        if (i + 8 < t) {
            __builtin_prefetch(&lxt_ppar_map[lxt_ppar_slot_of(lxt_ppar_tasks[i + 8].agent)]);
        }
        if (lxt_ppar_missed[i]) {
            ++misses;
            uint64_t rt = lxt_ppar_runtimes[i];
            if (rt) {
                lxt_id_cache_slot *set = &lxt_id_cache[lxt_id_cache_set(rt) * 2u];
                lxt_id_cache_slot *ce = &set[0];
                if (set[0].runtime == rt) {
                    ce = &set[0];
                } else if (set[1].runtime == rt || set[1].runtime == 0) {
                    ce = &set[1];
                } else if (set[0].runtime != 0) {
                    /* Evict way 0 to way 1 (simple 2-way FIFO/MRU). */
                    set[1] = set[0];
                    ce = &set[0];
                }
                ce->runtime = rt;
                ce->id = lxt_ppar_ids[i];
                ce->gen = gen;
                ce->klass = lxt_ppar_klass[i];
            }
        }
        lxt_ppar_task *k = &lxt_ppar_tasks[i];
        lxt_ppar_parent[i] = i;
        lxt_ppar_map_put(k->agent, i);
        if (!k->mapped || !all) {
            lxt_ppar_job *j = &lxt_ppar_jobs[k->batch];
            if (j->unmapped_first == UINT32_MAX) {
                j->unmapped_first = i;
            } else {
                lxt_ppar_union(j->unmapped_first, i);
            }
        }
    }
    lxt_ppar_cache_misses += misses;
    lxt_ppar_cache_hits += (uint64_t)t - misses;

    for (uint32_t i = 0; i < t; i++) {
        unsigned char *leader = lxt_ppar_leaders[i];
        uint32_t leader_task;
        if (leader && leader != lxt_ppar_tasks[i].agent && lxt_ppar_map_get(leader, &leader_task)) {
            lxt_ppar_union(leader_task, i);
        }
    }
    uint32_t ng = 0;
    for (uint32_t i = 0; i < t; i++) {
        uint32_t r = lxt_ppar_find(i);
        if (r == i) {
            lxt_ppar_root_group[r] = ng;
            lxt_ppar_groups[ng].first = i;
            lxt_ppar_groups[ng].last = i;
            lxt_ppar_groups[ng].count = 1;
            ++ng;
        } else {
            lxt_ppar_group *g = &lxt_ppar_groups[lxt_ppar_root_group[r]];
            lxt_ppar_tasks[g->last].next = i;
            g->last = i;
            ++g->count;
        }
    }
    lxt_ppar_ngroups = ng;
    /* Schedule multi-agent groups first (largest first) so long formation chains start immediately. */
    uint32_t out = 0;
    for (uint32_t g = 0; g < ng; g++) {
        if (lxt_ppar_groups[g].count > 1u) {
            lxt_ppar_schedule[out++] = g;
        }
    }
    /* Insertion sort the few multi-agent groups descending by count. */
    for (uint32_t i = 1; i < out; i++) {
        uint32_t g = lxt_ppar_schedule[i];
        uint32_t cnt = lxt_ppar_groups[g].count;
        uint32_t p = i;
        while (p > 0 && lxt_ppar_groups[lxt_ppar_schedule[p - 1]].count < cnt) {
            lxt_ppar_schedule[p] = lxt_ppar_schedule[p - 1];
            --p;
        }
        lxt_ppar_schedule[p] = g;
    }
    lxt_ppar_multi_groups = out;
    for (uint32_t g = 0; g < ng; g++) {
        if (lxt_ppar_groups[g].count <= 1u) {
            lxt_ppar_schedule[out++] = g;
        }
    }
}

static void lxt_ppar_run_group(const lxt_ppar_group *G, unsigned char *tls, lxt_fc_cache *fc_cache,
                               uint64_t *solo_cnt, uint64_t *form_cnt, uint64_t *fb_cnt) {
    uint64_t saved_time, saved_previous, saved_rng, zero = 0;
    uint32_t saved_view, zero_view = 0;
    memcpy(&saved_time, tls + GATE_TLS_LINUX_TIME, 8);
    memcpy(&saved_previous, tls + GATE_TLS_LINUX_PREVIOUS_TIME, 8);
    memcpy(&saved_rng, tls + GATE_TLS_LINUX_RNG, 8);
    memcpy(&saved_view, tls + GATE_TLS_LINUX_VIEW, 4);
    memcpy(tls + GATE_TLS_LINUX_TIME, &zero, 8);
    memcpy(tls + GATE_TLS_LINUX_PREVIOUS_TIME, &zero, 8);
    memcpy(tls + GATE_TLS_LINUX_VIEW, &zero_view, 4);
    const lxt_ppar_agent_fn update =
            laa_agent_installed ? laa_agent_update : (lxt_ppar_agent_fn)(void *)LX(LX_AGENT_UPDATE_VA);
    const int all = actor_all_on();
    for (uint32_t i = G->first; i != UINT32_MAX; i = lxt_ppar_tasks[i].next) {
        lxt_ppar_task *k = &lxt_ppar_tasks[i];
        if (k->cheap && lxt_fc_pass.enabled) {
            int fc = lxt_fc_try(&lxt_fc_pass, fc_cache, k->agent, lxt_ppar_time);
            if (fc == 1) {
                ++(*solo_cnt);
                continue;
            }
            if (fc == 2) {
                ++(*form_cnt);
                continue;
            }
            ++(*fb_cnt);
        }
        lxt_ppar_job *j = &lxt_ppar_jobs[k->batch];
        const int carries = !k->mapped || !all;
        uint64_t word = carries ? j->chain : lockstep_seed(LXT_INLINE_DOMAIN, stats.issued, j->ordinal, 0, 0, 0);
        memcpy(tls + GATE_TLS_LINUX_RNG, &word, 8);
        if (k->mapped) {
            laa_set_agent_hint(k->agent, lxt_ppar_ids[i], lxt_ppar_klass[i]);
        }
        update(k->agent, &k->list, lxt_ppar_dt, lxt_ppar_time, k->cheap);
        laa_set_agent_hint(NULL, 0, 0);
        if (carries) {
            memcpy(&j->chain, tls + GATE_TLS_LINUX_RNG, 8);
        }
    }
    memcpy(tls + GATE_TLS_LINUX_TIME, &saved_time, 8);
    memcpy(tls + GATE_TLS_LINUX_PREVIOUS_TIME, &saved_previous, 8);
    memcpy(tls + GATE_TLS_LINUX_VIEW, &saved_view, 4);
    memcpy(tls + GATE_TLS_LINUX_RNG, &saved_rng, 8);
}

static void lxt_ppar_work(lxt_ppar_token *t) {
    unsigned char *tls = gate_tls_self();
    if (!tls) {
        return;
    }
    lxt_fc_cache fc_cache;
    memset(&fc_cache, 0, sizeof(fc_cache));
    uint64_t solo_cnt = 0, form_cnt = 0, fb_cnt = 0;
    const int32_t total = __atomic_load_n(&t->total, __ATOMIC_ACQUIRE);
    const int32_t multi = __atomic_load_n(&t->multi_groups, __ATOMIC_ACQUIRE);
    for (;;) {
        int32_t cur = __atomic_load_n(&t->next, __ATOMIC_RELAXED);
        if (cur >= total) {
            break;
        }
        int32_t step = cur < multi ? 1 : (int32_t)LXT_PPAR_SOLO_CHUNK;
        int32_t lo = __atomic_fetch_add(&t->next, step, __ATOMIC_RELAXED);
        if (lo >= total) {
            break;
        }
        int32_t hi = lo + step;
        if (hi > total) {
            hi = total;
        }
        for (int32_t i = lo; i < hi; i++) {
            lxt_ppar_run_group(&lxt_ppar_groups[lxt_ppar_schedule[i]], tls, &fc_cache, &solo_cnt, &form_cnt,
                               &fb_cnt);
        }
    }
    if (solo_cnt) {
        __atomic_fetch_add(&lxt_fc_solo_hits, solo_cnt, __ATOMIC_RELAXED);
    }
    if (form_cnt) {
        __atomic_fetch_add(&lxt_fc_form_hits, form_cnt, __ATOMIC_RELAXED);
    }
    if (fb_cnt) {
        __atomic_fetch_add(&lxt_fc_fallbacks, fb_cnt, __ATOMIC_RELAXED);
    }
}

static void lxt_ppar_wait_phase_change(lxt_ppar_token *t, int32_t cur) {
    for (unsigned spins = 0; __atomic_load_n(&t->phase, __ATOMIC_ACQUIRE) == cur; spins++) {
        if (spins < LXT_PPAR_SPIN_LIMIT) {
            YieldProcessor();
        } else {
            lxt_futex_wait(&t->phase, cur);
        }
    }
}

static void lxt_ppar_helper(void *arg) {
    lxt_ppar_token *t = (lxt_ppar_token *)arg;
#ifdef X4_RUST_BRIDGE
    {
        static void *lxt_pinned_tls[32];
        static uint32_t lxt_pinned_gen;
        const uint32_t cur_gen = __atomic_load_n(&lx_perf_session_gen, __ATOMIC_RELAXED);
        if (__atomic_load_n(&lxt_pinned_gen, __ATOMIC_ACQUIRE) != cur_gen) {
            for (unsigned i = 0; i < 32u; i++) {
                __atomic_store_n(&lxt_pinned_tls[i], NULL, __ATOMIC_RELAXED);
            }
            __atomic_store_n(&lxt_pinned_gen, cur_gen, __ATOMIC_RELEASE);
        }
        void *self_tls = gate_tls_self();
        if (self_tls && stats.active) {
            for (unsigned i = 0; i < 32u; i++) {
                void *slot = __atomic_load_n(&lxt_pinned_tls[i], __ATOMIC_RELAXED);
                if (slot == self_tls) {
                    break;
                }
                if (!slot) {
                    if (__atomic_compare_exchange_n(&lxt_pinned_tls[i], &slot, self_tls, 0,
                                                    __ATOMIC_ACQ_REL, __ATOMIC_RELAXED)) {
                        (void)x4perf_affinity_pin_sim_worker_thread();
                        break;
                    }
                    if (slot == self_tls) {
                        break;
                    }
                }
            }
        }
    }
#endif
    if (__atomic_load_n(&t->phase, __ATOMIC_ACQUIRE) == LXT_PPAR_PHASE_KEYS) {
        lxt_ppar_keys_work(t);
    }
    lxt_ppar_wait_phase_change(t, LXT_PPAR_PHASE_KEYS);
    if (t->ppass_mode) {
        int32_t ph = __atomic_load_n(&t->phase, __ATOMIC_ACQUIRE);
        if (ph == LXT_PPAR_PHASE_DONE) {
            goto out;
        }
        if (ph == LXT_PPAR_PHASE_SYNC) {
            lxt_ppass_sync_work(t);
            lxt_ppar_wait_phase_change(t, LXT_PPAR_PHASE_SYNC);
        }
        ph = __atomic_load_n(&t->phase, __ATOMIC_ACQUIRE);
        if (ph == LXT_PPAR_PHASE_DONE) {
            goto out;
        }
        if (ph == LXT_PPAR_PHASE_GROUPS) {
            lxt_ppar_work(t);
            if (__atomic_sub_fetch(&t->grp_rem, 1, __ATOMIC_ACQ_REL) == 0) {
                lxt_futex_wake_all(&t->grp_rem);
            }
            lxt_ppar_wait_phase_change(t, LXT_PPAR_PHASE_GROUPS);
        }
        if (__atomic_load_n(&t->phase, __ATOMIC_ACQUIRE) == LXT_PPAR_PHASE_TAIL) {
            lxt_ppass_tail_work(t);
        }
    } else {
        lxt_ppar_work(t);
    }
out:
    if (__atomic_sub_fetch(&t->refs, 1, __ATOMIC_ACQ_REL) == 0) {
        lxt_futex_wake_all(&t->refs);
    }
}

static lxt_ppar_token *lxt_ppar_token_take(void) {
    for (unsigned i = 0; i < LXT_PPAR_TOKENS; i++) {
        int32_t expected = 0;
        if (__atomic_compare_exchange_n(&lxt_ppar_tokens[i].refs, &expected, 1, 0, __ATOMIC_ACQ_REL,
                                        __ATOMIC_RELAXED)) {
            return &lxt_ppar_tokens[i];
        }
    }
    __atomic_store_n(&lxt_ppar_tokens[LXT_PPAR_TOKENS].refs, 1, __ATOMIC_RELEASE);
    return &lxt_ppar_tokens[LXT_PPAR_TOKENS];
}

static void lxt_ppar_run_inline_fallback(unsigned char *manager, unsigned n) {
    unsigned char *tls = gate_tls_self();
    const lxt_inline_job_fn job = (lxt_inline_job_fn)(void *)LX(LX_PATH_JOB_VA);
    void *body = LX(LXT_INLINE_BODY);
    ++lxt_ppar_inline_fallbacks;
    for (unsigned b = 0; b < n; b++) {
        uint64_t payload[5] = {0};
        payload[0] = (uint64_t)(uintptr_t)lxt_ppar_jobs[b].batch;
        payload[1] = (uint64_t)(uintptr_t)body;
        uint64_t old_time, old_previous, old_rng, zero = 0;
        uint32_t old_view, zero_view = 0;
        uint64_t seed = lockstep_seed(LXT_INLINE_DOMAIN, stats.issued, lxt_ppar_jobs[b].ordinal, 0, 0, 0);
        memcpy(&old_time, tls + GATE_TLS_LINUX_TIME, 8);
        memcpy(&old_previous, tls + GATE_TLS_LINUX_PREVIOUS_TIME, 8);
        memcpy(&old_rng, tls + GATE_TLS_LINUX_RNG, 8);
        memcpy(&old_view, tls + GATE_TLS_LINUX_VIEW, 4);
        memcpy(tls + GATE_TLS_LINUX_TIME, &zero, 8);
        memcpy(tls + GATE_TLS_LINUX_PREVIOUS_TIME, &zero, 8);
        memcpy(tls + GATE_TLS_LINUX_RNG, &seed, 8);
        memcpy(tls + GATE_TLS_LINUX_VIEW, &zero_view, 4);
        int observer_scope = path_transform_observer_scope_enter();
        job(payload, NULL);
        path_transform_observer_scope_leave(observer_scope);
        memcpy(tls + GATE_TLS_LINUX_TIME, &old_time, 8);
        memcpy(tls + GATE_TLS_LINUX_PREVIOUS_TIME, &old_previous, 8);
        memcpy(tls + GATE_TLS_LINUX_RNG, &old_rng, 8);
        memcpy(tls + GATE_TLS_LINUX_VIEW, &old_view, 4);
    }
    ((lxt_ppar_wait_fn)(void *)LX(LXT_PPAR_SEM_WAIT_VA))(manager + LXT_PPAR_M_BARRIER);
}

static void lxt_ppar_wait(void *sem) {
    unsigned char *manager = *(unsigned char **)LX(LX_PATH_MANAGER_VA);
    if (!lxt_ppar_wait_installed || !lxt_ppar_count || !manager || sem != (void *)(manager + LXT_PPAR_M_BARRIER)) {
        ((lxt_ppar_wait_fn)(void *)LX(LXT_PPAR_SEM_WAIT_VA))(sem);
        return;
    }
    const unsigned n = lxt_ppar_count;
    lxt_ppar_count = 0;
    lxt_ppar_pass_batches = n;
    LARGE_INTEGER t0, t1;
    QueryPerformanceCounter(&t0);
    memcpy(&lxt_ppar_dt, manager + LXT_PPAR_M_DT, 4);
    memcpy(&lxt_ppar_time, manager + LXT_PPAR_M_TIME, 8);
    lxt_ppar_cur_gen = (uint32_t)world_identity_generation();
    lxt_ppar_sealed = world_identity_sealed;
    if (!lxt_ppar_tables() || !lxt_ppar_walk_lists()) {
        lxt_ppar_lists_signal(2);
        lxt_ppar_run_inline_fallback(manager, n);
        return;
    }
    if (lxt_ppar_ntasks == 0) {
        lxt_ppar_lists_signal(2);
        ((lxt_ppar_void_fn)(void *)LX(LX_MUTEX_LOCK_VA))(manager + LXT_PPAR_M_LOCK);
        uint32_t jobs = *(uint32_t *)(manager + LXT_PPAR_M_JOBS);
        *(uint32_t *)(manager + LXT_PPAR_M_JOBS) = jobs > n ? jobs - n : 0;
        ((lxt_ppar_void_fn)(void *)LX(LX_MUTEX_UNLOCK_VA))(manager + LXT_PPAR_M_LOCK);
        ++lxt_ppar_passes;
        return;
    }
    lean_mode = 1;
    lxt_ppar_token *tok = lxt_ppar_token_take();
    tok->ppass_mode = 0;
    __atomic_store_n(&tok->next, 0, __ATOMIC_RELAXED);
    __atomic_store_n(&tok->total, 0, __ATOMIC_RELAXED);
    __atomic_store_n(&tok->multi_groups, 0, __ATOMIC_RELAXED);
    __atomic_store_n(&tok->key_next, 0, __ATOMIC_RELAXED);
    __atomic_store_n(&tok->key_done, 0, __ATOMIC_RELAXED);
    const int32_t chunks = (int32_t)((lxt_ppar_ntasks + LXT_PPAR_KEY_CHUNK - 1u) / LXT_PPAR_KEY_CHUNK);
    __atomic_store_n(&tok->key_chunks, chunks, __ATOMIC_RELAXED);
    __atomic_store_n(&tok->phase, LXT_PPAR_PHASE_KEYS, __ATOMIC_RELEASE);

    unsigned want = lxt_ppar_ntasks > 1u ? lxt_ppar_ntasks - 1u : 0u;
    unsigned max_h = lxt_ppar_helpers;
    /* Reserve headroom for Pathing Manager + overlapped Gravidar + system noise on <=8 vCPU hosts. */
    if (gravidar_pending && max_h > 2u) {
        if (lxwl_native_workers <= 6u && max_h > 4u) {
            max_h = 4u;
        } else {
            --max_h;
        }
    }
    const char *h_env = getenv("X4MP_LINUX_PATH_HELPERS");
    if (h_env && h_env[0] >= '0' && h_env[0] <= '9') {
        unsigned override_h = (unsigned)strtoul(h_env, NULL, 10);
        if (override_h <= LXT_PPAR_MAX_HELPERS) {
            max_h = override_h;
        }
    }
    unsigned helpers = tok == &lxt_ppar_tokens[LXT_PPAR_TOKENS]
                               ? 0u
                               : (max_h < want ? max_h : want);
    unsigned queued = 0;
    void *jtm = *(void **)LX(LX_FS_JTM_VA);
    if (jtm && helpers > 0) {
        const lxt_inline_queue_fn qfn = (lxt_inline_queue_fn)(void *)LX(LXT_INLINE_QUEUE);
        void *job_thunk = (void *)LX(LX_PATH_JOB_VA);
        unsigned char payload[LXT_PPAR_PAYLOAD] __attribute__((aligned(16)));
        for (unsigned h = 0; h < helpers; h++) {
            memset(payload, 0, sizeof(payload));
            *(void **)payload = tok;
            *(void **)(payload + 8) = (void *)lxt_ppar_helper;
            __atomic_fetch_add(&tok->refs, 1, __ATOMIC_ACQ_REL);
            if (qfn(jtm, job_thunk, payload, 1, 0) < 0) {
                __atomic_fetch_sub(&tok->refs, 1, __ATOMIC_RELEASE);
                break;
            }
            ++queued;
        }
    }

    /* Parallel key/formation discovery multiplies DRAM MLP across all helpers before grouping. */
    lxt_ppar_keys_work(tok);
    for (unsigned spins = 0;;) {
        int32_t done = __atomic_load_n(&tok->key_done, __ATOMIC_ACQUIRE);
        if (done >= chunks) {
            break;
        }
        if (spins < LXT_PPAR_SPIN_LIMIT) {
            YieldProcessor();
            ++spins;
        } else {
            lxt_futex_wait(&tok->key_done, done);
        }
    }
    lxt_ppar_walk_finish();
    lxt_ppar_lists_signal(1); /* batch lists frozen & id_cache read-only: Movement worker may precollect */

    ((lxt_ppar_void_fn)(void *)LX(LXT_PPAR_READERS_ENTER_VA))(LX(LXT_PPAR_READERS_VA));
    int par_scope = path_transform_observer_parallel_enter();
    lxt_fc_capture_pass();
    __atomic_store_n(&tok->multi_groups, (int32_t)lxt_ppar_multi_groups, __ATOMIC_RELAXED);
    __atomic_store_n(&tok->total, (int32_t)lxt_ppar_ngroups, __ATOMIC_RELEASE);
    __atomic_store_n(&tok->phase, LXT_PPAR_PHASE_GROUPS, __ATOMIC_RELEASE);
    lxt_futex_wake_all(&tok->phase);

    lxt_ppar_work(tok);
    /* Single barrier: release our own ref and wait until all helper JobThreads exit lxt_ppar_helper
     * (guarantees all groups completed AND JobThreads are parked cleanly for fork_save). */
    __atomic_fetch_sub(&tok->refs, 1, __ATOMIC_ACQ_REL);
    for (unsigned spins = 0;;) {
        int32_t rem = __atomic_load_n(&tok->refs, __ATOMIC_ACQUIRE);
        if (rem <= 0) {
            break;
        }
        if (spins < LXT_PPAR_SPIN_LIMIT) {
            YieldProcessor();
            ++spins;
        } else {
            lxt_futex_wait(&tok->refs, rem);
        }
    }
    path_transform_observer_parallel_leave(par_scope);
    ((lxt_ppar_void_fn)(void *)LX(LXT_PPAR_READERS_LEAVE_VA))(LX(LXT_PPAR_READERS_VA));

    /* Splice every non-empty command list into X4's global queue in exact inline task order. */
    const lxt_ppar_void_fn splice_fn = (lxt_ppar_void_fn)(void *)LX(LXT_PPAR_CMDQ_SPLICE_VA);
    for (uint32_t i = 0; i < lxt_ppar_ntasks; i++) {
        if (lxt_ppar_tasks[i].list.size != 0) {
            splice_fn(&lxt_ppar_tasks[i].list);
        }
    }
    /* Update each batch's resume cursor exactly as UpdateBatch does. */
    for (unsigned b = 0; b < n; b++) {
        if (lxt_ppar_jobs[b].cursor_after) {
            *(unsigned char **)(lxt_ppar_jobs[b].batch + 0x18) = lxt_ppar_jobs[b].cursor_after;
        }
    }
    /* Decrement pending batch job counter back to 0 under manager's lock. */
    ((lxt_ppar_void_fn)(void *)LX(LX_MUTEX_LOCK_VA))(manager + LXT_PPAR_M_LOCK);
    uint32_t jobs = *(uint32_t *)(manager + LXT_PPAR_M_JOBS);
    *(uint32_t *)(manager + LXT_PPAR_M_JOBS) = jobs > n ? jobs - n : 0;
    ((lxt_ppar_void_fn)(void *)LX(LX_MUTEX_UNLOCK_VA))(manager + LXT_PPAR_M_LOCK);

    QueryPerformanceCounter(&t1);
    lxt_ppar_last_us = ft_us(t0, t1);
    lxt_ppar_sum_us += lxt_ppar_last_us;
    lxt_ppar_last_groups = lxt_ppar_ngroups;
    lxt_ppar_last_helpers = queued;
    ++lxt_ppar_passes;
}

/* ---- Linux path_pass: parallel RunPass head + updates + tail (0x13e3899..0x13e3f8d) ---- */

static int lxt_ppass_ev_cmp(const void *a, const void *b) {
    const lxt_ppass_ev_rec *p = (const lxt_ppass_ev_rec *)a, *q = (const lxt_ppass_ev_rec *)b;
    if (p->runtime != q->runtime) {
        return p->runtime < q->runtime ? -1 : 1;
    }
    return p->task < q->task ? -1 : (p->task > q->task ? 1 : 0);
}

static void lxt_ppass_emit_events(unsigned n_evs) {
    if (!n_evs) {
        return;
    }
    if (n_evs > 1u) {
        qsort(lxt_ppass_evs, n_evs, sizeof(*lxt_ppass_evs), lxt_ppass_ev_cmp);
    }
    typedef void *(*ev1_alloc_fn)(size_t, size_t);
    typedef void *(*ev2_alloc_fn)(size_t, size_t, size_t);
    typedef void *(*op_new_fn)(size_t);
    typedef void (*list_hook_fn)(void *, void *);
    const ev1_alloc_fn ev1_alloc = (ev1_alloc_fn)(void *)LX(LXT_PPASS_EV1_ALLOC_VA);
    const ev2_alloc_fn ev2_alloc = (ev2_alloc_fn)(void *)LX(LXT_PPASS_EV2_ALLOC_VA);
    const op_new_fn op_new = (op_new_fn)(void *)LX(LXT_PPASS_OP_NEW_VA);
    const list_hook_fn list_hook = (list_hook_fn)(void *)LX(LXT_PPASS_LIST_HOOK_VA);
    void *ev1_vt = LX(LXT_PPASS_EV1_VTABLE_VA);
    void *ev2_vt = LX(LXT_PPASS_EV2_VTABLE_VA);
    const size_t woff = lxt_ppass_woff;
    const double now = lxt_ppar_time;
    const uint64_t neg_one = 0xbff0000000000000ULL;

    lxt_cmd_list list;
    list.next = &list;
    list.prev = &list;
    list.size = 0;

    for (unsigned e = 0; e < n_evs; e++) {
        unsigned char *a = lxt_ppar_tasks[lxt_ppass_evs[e].task].agent;
        const uint64_t rid = lxt_ppass_evs[e].runtime;
        if (lxt_ppass_evs[e].flags & 1u) {
            double c40;
            memcpy(&c40, a + woff + 0xc40u, 8);
            unsigned char *ev = (unsigned char *)ev1_alloc(0x20u, 0x10u);
            *(void **)ev = ev1_vt;
            *(uint32_t *)(ev + 8) = 0;
            *(uint64_t *)(ev + 0x10) = 0;
            memcpy(ev + 0x18, &c40, 8);
            unsigned char *node = (unsigned char *)op_new(0x40u);
            memset(node + 0x10, 0, 0x30u);
            list_hook(node, &list);
            ++list.size;
            *(uint32_t *)(node + 0x10) = 3u;
            *(uint64_t *)(node + 0x18) = rid;
            *(void **)(node + 0x20) = ev;
            memcpy(node + 0x28, &now, 8);
            memcpy(a + woff + 0xc40u, &neg_one, 8);
        }
        if (lxt_ppass_evs[e].flags & 2u) {
            unsigned char *ev = (unsigned char *)ev2_alloc(0x18u, 0xeu, 0);
            *(void **)ev = ev2_vt;
            *(uint32_t *)(ev + 8) = 0;
            *(uint64_t *)(ev + 0x10) = 0;
            unsigned char *node = (unsigned char *)op_new(0x40u);
            memset(node + 0x10, 0, 0x30u);
            list_hook(node, &list);
            ++list.size;
            *(uint32_t *)(node + 0x10) = 3u;
            *(uint64_t *)(node + 0x18) = rid;
            *(void **)(node + 0x20) = ev;
            memcpy(node + 0x28, &now, 8);
            a[woff + 0xc4au] = 1u;
        }
    }
    lxt_ppass_events_sum += list.size;
    ((lxt_ppar_void_fn)(void *)LX(LXT_PPAR_CMDQ_SPLICE_VA))(&list);
}

static int lxt_ppass_record(unsigned char *manager) {
    unsigned n = 0;
    const size_t begs[2] = {LXT_PPASS_M_BATCH0_BEG, LXT_PPASS_M_BATCH3_BEG};
    const size_t ends[2] = {LXT_PPASS_M_BATCH0_END, LXT_PPASS_M_BATCH3_END};
    for (unsigned v = 0; v < 2; v++) {
        unsigned char *batch = *(unsigned char **)(manager + begs[v]);
        unsigned char *end = *(unsigned char **)(manager + ends[v]);
        for (; batch < end; batch += 0x20) {
            if (n >= LXT_PPAR_MAX_BATCHES) {
                return 0;
            }
            lxt_ppar_job *j = &lxt_ppar_jobs[n];
            memset(j, 0, sizeof(*j));
            j->batch = batch;
            memcpy(&j->members, batch + 8, 8);
            j->third = (unsigned char)v;
            j->ordinal = ++n;
        }
    }
    lxt_ppar_pass_batches = n;
    return n != 0;
}

static __attribute__((noinline)) int lxt_ppass_run(unsigned char *manager) {
    if (!lxt_ppass_installed || !lxt_ppar_wait_installed || !travel_inline_installed || !stats.active ||
        boot_phase != 3 || !manager) {
        ++lxt_ppass_outside;
        return 0;
    }
    uint32_t wb = *(const volatile uint32_t *)LX(LXT_FC_BANK_WRITE_VA);
    uint32_t rb = *(const volatile uint32_t *)LX(LXT_FC_BANK_READ_VA);
    if (wb > 1u || rb > 1u) {
        ++lxt_ppass_outside;
        return 0;
    }
    LARGE_INTEGER t0, t1;
    QueryPerformanceCounter(&t0);
    if (!lxt_ppass_record(manager)) {
        ++lxt_ppass_walk;
        return 0;
    }
    uint64_t total_members = 0;
    for (unsigned b = 0; b < lxt_ppar_pass_batches; b++) {
        total_members += lxt_ppar_jobs[b].members;
    }
    if (total_members == 0 || total_members != *(const uint64_t *)(manager + LXT_PPASS_M_MAP_COUNT)) {
        ++lxt_ppass_sizes;
        return 0;
    }
    memcpy(&lxt_ppar_dt, manager + LXT_PPAR_M_DT, 4);
    memcpy(&lxt_ppar_time, manager + LXT_PPAR_M_TIME, 8);
    lxt_ppar_cur_gen = (uint32_t)world_identity_generation();
    lxt_ppar_sealed = world_identity_sealed;
    if (!lxt_ppar_tables() || !lxt_ppar_walk_lists() || lxt_ppar_ntasks == 0) {
        ++lxt_ppass_walk;
        return 0;
    }

    lxt_ppass_woff = (size_t)wb * 0x1a0u;
    lxt_ppass_roff = (size_t)rb * 0x1a0u;
    __atomic_store_n(&lxt_ppass_wrong, 0, __ATOMIC_RELAXED);
    __atomic_store_n(&lxt_ppass_ev_count, 0, __ATOMIC_RELAXED);
    __atomic_store_n(&lxt_ppass_ev_overflow, 0, __ATOMIC_RELAXED);

    lean_mode = 1;
    lxt_ppar_token *tok = lxt_ppar_token_take();
    tok->ppass_mode = 1;
    const int32_t chunks = (int32_t)((lxt_ppar_ntasks + LXT_PPAR_KEY_CHUNK - 1u) / LXT_PPAR_KEY_CHUNK);
    __atomic_store_n(&tok->next, 0, __ATOMIC_RELAXED);
    __atomic_store_n(&tok->total, 0, __ATOMIC_RELAXED);
    __atomic_store_n(&tok->multi_groups, 0, __ATOMIC_RELAXED);
    __atomic_store_n(&tok->key_next, 0, __ATOMIC_RELAXED);
    __atomic_store_n(&tok->key_done, 0, __ATOMIC_RELAXED);
    __atomic_store_n(&tok->key_chunks, chunks, __ATOMIC_RELAXED);
    __atomic_store_n(&tok->sync_next, 0, __ATOMIC_RELAXED);
    __atomic_store_n(&tok->sync_done, 0, __ATOMIC_RELAXED);
    __atomic_store_n(&tok->tail_next, 0, __ATOMIC_RELAXED);
    __atomic_store_n(&tok->tail_done, 0, __ATOMIC_RELAXED);
    __atomic_store_n(&tok->phase, LXT_PPAR_PHASE_KEYS, __ATOMIC_RELEASE);

    unsigned want = lxt_ppar_ntasks > 1u ? lxt_ppar_ntasks - 1u : 0u;
    unsigned max_h = lxt_ppar_helpers;
    if (gravidar_pending && max_h > 2u) {
        if (lxwl_native_workers <= 6u && max_h > 4u) {
            max_h = 4u;
        } else {
            --max_h;
        }
    }
    const char *h_env = getenv("X4MP_LINUX_PATH_HELPERS");
    if (h_env && h_env[0] >= '0' && h_env[0] <= '9') {
        unsigned override_h = (unsigned)strtoul(h_env, NULL, 10);
        if (override_h <= LXT_PPAR_MAX_HELPERS) {
            max_h = override_h;
        }
    }
    unsigned helpers = tok == &lxt_ppar_tokens[LXT_PPAR_TOKENS]
                               ? 0u
                               : (max_h < want ? max_h : want);
    unsigned queued = 0;
    void *jtm = *(void **)LX(LX_FS_JTM_VA);
    if (jtm && helpers > 0) {
        const lxt_inline_queue_fn qfn = (lxt_inline_queue_fn)(void *)LX(LXT_INLINE_QUEUE);
        void *job_thunk = (void *)LX(LX_PATH_JOB_VA);
        unsigned char payload[LXT_PPAR_PAYLOAD] __attribute__((aligned(16)));
        for (unsigned h = 0; h < helpers; h++) {
            memset(payload, 0, sizeof(payload));
            *(void **)payload = tok;
            *(void **)(payload + 8) = (void *)lxt_ppar_helper;
            __atomic_fetch_add(&tok->refs, 1, __ATOMIC_ACQ_REL);
            if (qfn(jtm, job_thunk, payload, 1, 0) < 0) {
                __atomic_fetch_sub(&tok->refs, 1, __ATOMIC_RELEASE);
                break;
            }
            ++queued;
        }
    }

    /* Phase 1: parallel key/formation discovery + kind-3 batch check (zero writes to X4 objects). */
    lxt_ppar_keys_work(tok);
    for (unsigned spins = 0;;) {
        int32_t done = __atomic_load_n(&tok->key_done, __ATOMIC_ACQUIRE);
        if (done >= chunks) {
            break;
        }
        if (spins < LXT_PPAR_SPIN_LIMIT) {
            YieldProcessor();
            ++spins;
        } else {
            lxt_futex_wait(&tok->key_done, done);
        }
    }
    if (__atomic_load_n(&lxt_ppass_wrong, __ATOMIC_ACQUIRE) != 0) {
        /* An agent switched flight model kind 3 <-> other: fall back cleanly to X4's RunPass. */
        __atomic_store_n(&tok->phase, LXT_PPAR_PHASE_DONE, __ATOMIC_RELEASE);
        lxt_futex_wake_all(&tok->phase);
        __atomic_fetch_sub(&tok->refs, 1, __ATOMIC_ACQ_REL);
        for (unsigned spins = 0;;) {
            int32_t rem = __atomic_load_n(&tok->refs, __ATOMIC_ACQUIRE);
            if (rem <= 0) {
                break;
            }
            if (spins < LXT_PPAR_SPIN_LIMIT) {
                YieldProcessor();
                ++spins;
            } else {
                lxt_futex_wait(&tok->refs, rem);
            }
        }
        ++lxt_ppass_moved;
        return 0;
    }

    /* Phase 1B: release helpers into parallel pre-pass sync (0x13e3ac0..0x13e3d04) while Pathing
     * Manager overlaps lxt_ppar_walk_finish() (zero data overlap: walk_finish uses Phase 1 outputs). */
    __atomic_store_n(&tok->phase, LXT_PPAR_PHASE_SYNC, __ATOMIC_RELEASE);
    lxt_futex_wake_all(&tok->phase);
    lxt_ppar_walk_finish();
    /* Batch lists are frozen and lxt_id_cache is now read-only: wake Movement worker to precollect. */
    lxt_ppar_lists_signal(1);
    lxt_ppass_sync_work(tok);
    for (unsigned spins = 0;;) {
        int32_t done = __atomic_load_n(&tok->sync_done, __ATOMIC_ACQUIRE);
        if (done >= chunks) {
            break;
        }
        if (spins < LXT_PPAR_SPIN_LIMIT) {
            YieldProcessor();
            ++spins;
        } else {
            lxt_futex_wait(&tok->sync_done, done);
        }
    }
    /* Emit any rare pre-pass events in ascending runtime-ID order. */
    int32_t ev_cnt = __atomic_load_n(&lxt_ppass_ev_count, __ATOMIC_ACQUIRE);
    if (ev_cnt > 0) {
        if (__atomic_load_n(&lxt_ppass_ev_overflow, __ATOMIC_ACQUIRE)) {
            ev_cnt = (int32_t)LXT_PPASS_EV_MAX;
        }
        lxt_ppass_emit_events((unsigned)ev_cnt);
    }

    /* Downgrade rwlock (manager+0xf0) from write to read (0x13e3d66..0x13e3d73). */
    __atomic_fetch_add((int32_t *)(manager + LXT_PPASS_M_RWLOCK), 1, __ATOMIC_SEQ_CST);
    ((lxt_ppar_void_fn)(void *)LX(LX_MUTEX_UNLOCK_VA))(manager + LXT_PPASS_M_RWMUTEX);

    /* Exact mirror of 0x13e3d78..0x13e41a9: check tempzone dirty flag if non-zero. */
    if (*(const volatile uint32_t *)LX(LXT_PPASS_TEMPZONE_VA) != 0) {
        void *tz_mtx = LX(LXT_PPASS_TZ_MUTEX_VA);
        ((lxt_ppar_void_fn)(void *)LX(LX_MUTEX_LOCK_VA))(tz_mtx);
        unsigned char *tz = *(unsigned char **)LX(LXT_PPASS_TZ_PTR_VA);
        if (tz && !(tz[0x1e6u] & 2u)) {
            uint32_t bank = ((uint32_t (*)(void))(void *)LX(LXT_PPASS_TZ_BANK_VA))();
            uint32_t fl = *(const uint32_t *)(tz + 0x11cu + ((size_t)bank << 7));
            if (!(fl & 0x40000u) && (fl & 0x10000u)) {
                ((lxt_ppar_void_fn)(void *)LX(LXT_PPASS_TZ_CLEAR_VA))(LX(LXT_PPASS_TZ_PTR_VA));
                __atomic_exchange_n((uint32_t *)LX(LXT_PPASS_TEMPZONE_VA), 0u, __ATOMIC_SEQ_CST);
            }
        }
        ((lxt_ppar_void_fn)(void *)LX(LX_MUTEX_UNLOCK_VA))(tz_mtx);
    }

    /* Phase 2: parallel agent updates (exact same as lxt_ppar_wait). */
    if (stats.issued != lxt_inline_tick) {
        lxt_inline_tick = stats.issued;
        lxt_inline_ordinal = lxt_ppar_pass_batches;
        ++lxt_inline_passes;
    }
    lxt_inline_batches += lxt_ppar_pass_batches;

    ((lxt_ppar_void_fn)(void *)LX(LXT_PPAR_READERS_ENTER_VA))(LX(LXT_PPAR_READERS_VA));
    int par_scope = path_transform_observer_parallel_enter();
    lxt_fc_capture_pass();
    __atomic_store_n(&tok->multi_groups, (int32_t)lxt_ppar_multi_groups, __ATOMIC_RELAXED);
    __atomic_store_n(&tok->total, (int32_t)lxt_ppar_ngroups, __ATOMIC_RELEASE);
    __atomic_store_n(&tok->grp_rem, (int32_t)(queued + 1u), __ATOMIC_RELEASE);
    __atomic_store_n(&tok->phase, LXT_PPAR_PHASE_GROUPS, __ATOMIC_RELEASE);
    lxt_futex_wake_all(&tok->phase);

    lxt_ppar_work(tok);
    if (__atomic_sub_fetch(&tok->grp_rem, 1, __ATOMIC_ACQ_REL) > 0) {
        for (unsigned spins = 0;;) {
            int32_t rem = __atomic_load_n(&tok->grp_rem, __ATOMIC_ACQUIRE);
            if (rem <= 0) {
                break;
            }
            if (spins < LXT_PPAR_SPIN_LIMIT) {
                YieldProcessor();
                ++spins;
            } else {
                lxt_futex_wait(&tok->grp_rem, rem);
            }
        }
    }
    path_transform_observer_parallel_leave(par_scope);
    ((lxt_ppar_void_fn)(void *)LX(LXT_PPAR_READERS_LEAVE_VA))(LX(LXT_PPAR_READERS_VA));

    /* Splice command lists in exact task order & update batch resume cursors. */
    const lxt_ppar_void_fn splice_fn = (lxt_ppar_void_fn)(void *)LX(LXT_PPAR_CMDQ_SPLICE_VA);
    for (uint32_t i = 0; i < lxt_ppar_ntasks; i++) {
        if (lxt_ppar_tasks[i].list.size != 0) {
            splice_fn(&lxt_ppar_tasks[i].list);
        }
    }
    for (unsigned b = 0; b < lxt_ppar_pass_batches; b++) {
        if (lxt_ppar_jobs[b].cursor_after) {
            *(unsigned char **)(lxt_ppar_jobs[b].batch + 0x18) = lxt_ppar_jobs[b].cursor_after;
        }
    }

    /* Upgrade rwlock (manager+0xf0) from read back to write (0x13e3ead..0x13e3ec2). */
    ((lxt_ppar_void_fn)(void *)LX(LXT_PPAR_READERS_LEAVE_VA))(manager + LXT_PPASS_M_RWLOCK);
    ((lxt_ppar_void_fn)(void *)LX(LX_MUTEX_LOCK_VA))(manager + LXT_PPASS_M_RWMUTEX);
    ((lxt_ppar_void_fn)(void *)LX(LXT_PPASS_RW_WAIT_VA))(manager + LXT_PPASS_M_RWLOCK);

    /* Phase 3: parallel tail waypoint counts (0x13e3f00..0x13e3f36). */
    __atomic_store_n(&tok->phase, LXT_PPAR_PHASE_TAIL, __ATOMIC_RELEASE);
    lxt_futex_wake_all(&tok->phase);
    lxt_ppass_tail_work(tok);

    /* Wait for all helpers to finish Phase 3 and park cleanly before releasing write lock. */
    __atomic_fetch_sub(&tok->refs, 1, __ATOMIC_ACQ_REL);
    for (unsigned spins = 0;;) {
        int32_t rem = __atomic_load_n(&tok->refs, __ATOMIC_ACQUIRE);
        if (rem <= 0) {
            break;
        }
        if (spins < LXT_PPAR_SPIN_LIMIT) {
            YieldProcessor();
            ++spins;
        } else {
            lxt_futex_wait(&tok->refs, rem);
        }
    }

    /* Unlock write lock (0x13e3f71..0x13e3f88). */
    __atomic_fetch_add((int32_t *)(manager + LXT_PPASS_M_RWLOCK), 1, __ATOMIC_SEQ_CST);
    ((lxt_ppar_void_fn)(void *)LX(LX_MUTEX_UNLOCK_VA))(manager + LXT_PPASS_M_RWMUTEX);
    ((lxt_ppar_void_fn)(void *)LX(LXT_PPAR_READERS_LEAVE_VA))(manager + LXT_PPASS_M_RWLOCK);

    QueryPerformanceCounter(&t1);
    lxt_ppar_last_us = ft_us(t0, t1);
    lxt_ppar_sum_us += lxt_ppar_last_us;
    lxt_ppass_sum_us += lxt_ppar_last_us;
    lxt_ppar_last_groups = lxt_ppar_ngroups;
    lxt_ppar_last_helpers = queued;
    ++lxt_ppar_passes;
    ++lxt_ppass_own;
    lxt_ppass_stage = "done";
    return 1;
}

static int lxt_inline_dispatch(lxt_inline_queue_fn queue, lxt_inline_job_fn job, void *body,
                               unsigned char *tls, void *manager, void *callback, void *payload,
                               unsigned category, unsigned priority) {
    if (!travel_inline_installed || !stats.active || boot_phase != 3) {
        return queue(manager, callback, payload, category, priority);
    }
    const int parallel = lxt_ppar_wait_installed && lxt_ppar_count < LXT_PPAR_MAX_BATCHES;
    const uint32_t expect_pending = parallel ? (uint32_t)(lxt_ppar_count + 1u) : 1u;
    if (callback != (void *)job || manager != *(void **)LX(LX_FS_JTM_VA) || category != 1 || priority != 0 ||
        !tls || !lxt_inline_pending_ok(*(void **)LX(LX_PATH_MANAGER_VA), expect_pending) ||
        !lxt_inline_payload_ok(payload, body)) {
        lxt_inline_fatal();
    }
    if (stats.issued != lxt_inline_tick) {
        lxt_inline_tick = stats.issued;
        lxt_inline_ordinal = 0;
        ++lxt_inline_passes;
    }
    if (parallel) {
        lxt_ppar_job *j = &lxt_ppar_jobs[lxt_ppar_count++];
        j->batch = *(unsigned char *const *)payload;
        j->ordinal = ++lxt_inline_ordinal;
        ++lxt_inline_batches;
        return 0;
    }
    uint64_t old_time, old_previous, old_rng, zero = 0;
    uint32_t old_view, zero_view = 0;
    uint64_t seed = lockstep_seed(LXT_INLINE_DOMAIN, stats.issued, ++lxt_inline_ordinal, 0, 0, 0);
    memcpy(&old_time, tls + GATE_TLS_LINUX_TIME, 8);
    memcpy(&old_previous, tls + GATE_TLS_LINUX_PREVIOUS_TIME, 8);
    memcpy(&old_rng, tls + GATE_TLS_LINUX_RNG, 8);
    memcpy(&old_view, tls + GATE_TLS_LINUX_VIEW, 4);
    memcpy(tls + GATE_TLS_LINUX_TIME, &zero, 8);
    memcpy(tls + GATE_TLS_LINUX_PREVIOUS_TIME, &zero, 8);
    memcpy(tls + GATE_TLS_LINUX_RNG, &seed, 8);
    memcpy(tls + GATE_TLS_LINUX_VIEW, &zero_view, 4);
    int observer_scope = path_transform_observer_scope_enter();
    job(payload, NULL);
    path_transform_observer_scope_leave(observer_scope);
    memcpy(tls + GATE_TLS_LINUX_TIME, &old_time, 8);
    memcpy(tls + GATE_TLS_LINUX_PREVIOUS_TIME, &old_previous, 8);
    memcpy(tls + GATE_TLS_LINUX_RNG, &old_rng, 8);
    memcpy(tls + GATE_TLS_LINUX_VIEW, &old_view, 4);
    ++lxt_inline_batches;
    /* Both pinned callers discard eax; this value is not a scheduler handle. */
    return 0;
}

static int lxt_inline_queue(void *manager, void *callback, void *payload, unsigned category,
                            unsigned priority) {
    return lxt_inline_dispatch((lxt_inline_queue_fn)(void *)LX(LXT_INLINE_QUEUE),
                               (lxt_inline_job_fn)(void *)LX(LX_PATH_JOB_VA), LX(LXT_INLINE_BODY),
                               gate_tls_self(), manager, callback, payload, category, priority);
}

static void lxt_inline_thunk_write(unsigned char *page) {
    lxw_jump_write(page + LXT_INLINE_STUB, (void *)lxt_inline_queue);
}

static void lxt_inline_restore(void) {
    if (!travel_inline_installed) {
        return;
    }
    if (lxt_ppass_installed &&
        gate_code_swap64(LX(LXT_PPASS_BLOCK_VA), lxt_ppass_patched, lxt_ppass_original)) {
        lxt_ppass_installed = 0;
        lxt_ppass_restored = 1;
        lxt_ppass_stage = "restored";
    }
    if (lxt_ppar_wait_installed &&
        gate_code_swap64(LX(LXT_PPAR_WAIT_BLOCK_VA), lxt_ppar_wait_patched, lxt_ppar_wait_original)) {
        lxt_ppar_wait_installed = 0;
    }
    if (lxt_inline_first_installed &&
        gate_code_swap64(LX(LXT_INLINE_SITE_A), lxt_inline_patched_first, lxt_inline_original_first)) {
        lxt_inline_first_installed = 0;
    }
    if (lxt_inline_second_installed &&
        gate_code_swap128(LX(LXT_INLINE_SITE_B), lxt_inline_patched_second, lxt_inline_original_second)) {
        lxt_inline_second_installed = 0;
    }
    lxt_inline_restored = !lxt_inline_first_installed && !lxt_inline_second_installed &&
                          !lxt_ppar_wait_installed && !lxt_ppass_installed;
    if (lxt_inline_restored) {
        travel_inline_installed = 0;
    }
}

static int lxt_inline_owned(void) {
    if (!travel_inline_installed) {
        return 1;
    }
    uint64_t first_word;
    unsigned __int128 second_word;
    memcpy(&first_word, LX(LXT_INLINE_SITE_A), 8);
    memcpy(&second_word, LX(LXT_INLINE_SITE_B), 16);
    if (first_word != lxt_inline_patched_first || second_word != lxt_inline_patched_second) {
        return 0;
    }
    if (lxt_ppar_wait_installed) {
        uint64_t wait_word;
        memcpy(&wait_word, LX(LXT_PPAR_WAIT_BLOCK_VA), 8);
        if (wait_word != lxt_ppar_wait_patched) {
            return 0;
        }
    }
    if (lxt_ppass_installed) {
        uint64_t pass_word;
        memcpy(&pass_word, LX(LXT_PPASS_BLOCK_VA), 8);
        if (pass_word != lxt_ppass_patched) {
            return 0;
        }
    }
    return 1;
}

static int lxt_ppass_arm(void) {
    const char *env = getenv("X4MP_LINUX_PATH_PASS");
    if (env && ((env[0] == '0' && env[1] == '\0') || !strcmp(env, "off") || !strcmp(env, "false"))) {
        lxt_ppass_stage = "disabled";
        return 1;
    }
    if (!lxt_ppar_wait_installed || !lxt_ppar_page) {
        lxt_ppass_stage = "no_ppar";
        return 0;
    }
    if (memcmp(LX(LXT_PPASS_SITE_VA), lxt_ppass_pin, sizeof(lxt_ppass_pin)) != 0) {
        lxt_ppass_stage = "pins";
        return 0;
    }
    unsigned char *stub = lxt_ppar_page + LXT_PPASS_STUB_OFF;
    intptr_t dist = (intptr_t)stub - (intptr_t)LX(LXT_PPASS_SITE_VA + 5u);
    if (dist < INT32_MIN || dist > INT32_MAX) {
        lxt_ppass_stage = "dist";
        return 0;
    }
    unsigned char *block = LX(LXT_PPASS_BLOCK_VA);
    memcpy(&lxt_ppass_original, block, 8);
    lxt_ppass_patched = lxt_ppass_original;
    unsigned char *pb = (unsigned char *)&lxt_ppass_patched;
    int32_t rel = (int32_t)dist;
    pb[1] = 0xe9;
    memcpy(pb + 2, &rel, 4);
    pb[6] = 0x90;
    pb[7] = 0x90;
    if (!gate_code_swap64(block, lxt_ppass_original, lxt_ppass_patched)) {
        lxt_ppass_stage = "cas";
        return 0;
    }
    lxt_ppass_installed = 1;
    lxt_ppass_restored = 0;
    lxt_ppass_stage = "armed";
    return 1;
}

static int lxt_ppar_arm_wait(void) {
    const char *env = getenv("X4MP_LINUX_PATH_PARALLEL");
    if (env && !strcmp(env, "0")) {
        return 1; /* explicitly disabled: stay inline */
    }
    unsigned char *block = LX(LXT_PPAR_WAIT_BLOCK_VA);
    if (block[3] != 0xe8) {
        return 0;
    }
    int32_t orig_rel = 0;
    memcpy(&orig_rel, block + 4, 4);
    if ((uintptr_t)LX(LXT_PPAR_WAIT_SITE_VA + 5u) + (intptr_t)orig_rel !=
        (uintptr_t)LX(LXT_PPAR_SEM_WAIT_VA)) {
        return 0;
    }
    if (!lxt_ppar_page) {
        lxt_ppar_page = gate_near_page(LX(LXT_PPAR_WAIT_SITE_VA));
        if (!lxt_ppar_page) {
            return 0;
        }
        memset(lxt_ppar_page, 0xcc, GATE_PAGE);
        lxw_jump_write(lxt_ppar_page, (void *)lxt_ppar_wait);
        /* Write path_pass trampoline at lxt_ppar_page + LXT_PPASS_STUB_OFF (54 bytes):
         *   mov %rbx,%rdi; movabs $lxt_ppass_run,%rax; call *%rax; test %eax,%eax; jne +0x15;
         *   mov 0x2d0(%rbx),%rax; jmp [rip+0] -> LX(0x13e38a0);
         *   .done: jmp [rip+0] -> LX(0x13e3648) */
        unsigned char *s = lxt_ppar_page + LXT_PPASS_STUB_OFF;
        const void *fn = (const void *)lxt_ppass_run;
        const void *resume_va = LX(LXT_PPASS_RESUME_VA);
        const void *done_va = LX(LXT_PPASS_DONE_VA);
        s[0] = 0x48; s[1] = 0x89; s[2] = 0xdf; /* mov %rbx, %rdi */
        s[3] = 0x48; s[4] = 0xb8;              /* movabs fn, %rax */
        memcpy(s + 5, &fn, 8);
        s[13] = 0xff; s[14] = 0xd0;            /* call *%rax */
        s[15] = 0x85; s[16] = 0xc0;            /* test %eax, %eax */
        s[17] = 0x75; s[18] = 0x15;            /* jne +0x15 (.done) */
        memcpy(s + 19, lxt_ppass_pin, 7);      /* mov 0x2d0(%rbx), %rax */
        lxw_jump_write(s + 26, (void *)(uintptr_t)resume_va); /* 14B */
        lxw_jump_write(s + 40, (void *)(uintptr_t)done_va);   /* 14B */
        if (mprotect(lxt_ppar_page, GATE_PAGE, PROT_READ | PROT_EXEC)) {
            munmap(lxt_ppar_page, GATE_PAGE);
            lxt_ppar_page = NULL;
            return 0;
        }
    }
    intptr_t dist = (intptr_t)lxt_ppar_page - (intptr_t)LX(LXT_PPAR_WAIT_SITE_VA + 5u);
    if (dist < INT32_MIN || dist > INT32_MAX) {
        return 0;
    }
    memcpy(&lxt_ppar_wait_original, block, 8);
    lxt_ppar_wait_patched = lxt_ppar_wait_original;
    int32_t rel = (int32_t)dist;
    memcpy((unsigned char *)&lxt_ppar_wait_patched + 4, &rel, 4);
    /* Size helpers from JTM native workers (default 6 on 8-vCPU host), capped at LXT_PPAR_MAX_HELPERS. */
    unsigned workers = lxwl_native_workers;
    if (!workers) {
        long ncpu = sysconf(_SC_NPROCESSORS_ONLN);
        workers = ncpu > 2 ? (unsigned)(ncpu - 2) : 1u;
    }
    if (workers > LXT_PPAR_MAX_HELPERS) {
        workers = LXT_PPAR_MAX_HELPERS;
    }
    lxt_ppar_helpers = workers;
    lxt_ppar_count = 0;
    if (!gate_code_swap64(block, lxt_ppar_wait_original, lxt_ppar_wait_patched)) {
        return 0;
    }
    lxt_ppar_wait_installed = 1;
    return 1;
}

static int lxt_inline_arm(void) {
    if (travel_inline_installed) {
        return stats.active && !tsnap_installed && lxt_inline_first_installed &&
               lxt_inline_second_installed && lxt_inline_owned();
    }
    lxt_inline_stage = "state";
    if (!stats.active || !boot_mode || boot_phase || stats.issued || GetCurrentThreadId() != ui_thread ||
        !thunk || !path_installed || !(path_options & 1) || !(path_det_mask & PATH_DET_BUDGET_BIT) ||
        tsnap_installed) {
        return 0;
    }
    lxt_inline_stage = "runpass_pin";
    if (!hash_ok(LX(0x13e3d86), 0x116, "bf41201f69cd1aac19d13349ef89eec5ae943392b05a4db95b76dcb6b340579c")) {
        return 0;
    }
    lxt_inline_stage = "batch_pin";
    if (!lxt_inline_body_pin()) {
        return 0;
    }
    lxt_inline_stage = "completion_pins";
    if (!hash_ok(LX(0x13c45c0), 0x36, "8a95d70d88b3e3fcda8d82e34592726184e102a6c5113f865650ecf67baa849b") ||
        !hash_ok(LX(0x13e91d8), 0xa9, "a3634bde30e731d984d0e138d90f2357c9210961c4b5a0ed9b5c3fa845be961f") ||
        !hash_ok(LX(0x1a23520), 0x40, "45527f113535fa1e3702f38c5d5d96b8be073d0f7d814468702b9b0336221e09") ||
        !hash_ok(LX(0x1a23be0), 0x6a, "2f7e3764d17dc9ff4269fd115a22ed3ec472a7612846d55b6b33a0e771c7f7bd")) {
        return 0;
    }
    memcpy(&lxt_inline_original_first, LX(LXT_INLINE_SITE_A), 8);
    memcpy(&lxt_inline_original_second, LX(LXT_INLINE_SITE_B), 16);
    lxt_inline_patched_first = lxt_inline_original_first;
    lxt_inline_patched_second = lxt_inline_original_second;
    lxt_inline_stage = "displacement";
    intptr_t first_distance = (intptr_t)(thunk + LXT_INLINE_STUB) - (intptr_t)LX(0x13e3e0f);
    intptr_t second_distance = (intptr_t)(thunk + LXT_INLINE_STUB) - (intptr_t)LX(0x13e3e89);
    if (first_distance < INT32_MIN || first_distance > INT32_MAX || second_distance < INT32_MIN ||
        second_distance > INT32_MAX) {
        return 0;
    }
    int32_t first_displacement = (int32_t)first_distance;
    int32_t second_displacement = (int32_t)second_distance;
    memcpy((unsigned char *)&lxt_inline_patched_first + 3, &first_displacement, 4);
    memcpy((unsigned char *)&lxt_inline_patched_second + 5, &second_displacement, 4);
    lxt_inline_stage = "swap";
    lxt_inline_restored = 0;
    travel_inline_installed = 1;
    lxt_inline_first_installed =
            gate_code_swap64(LX(LXT_INLINE_SITE_A), lxt_inline_original_first, lxt_inline_patched_first);
    lxt_inline_second_installed =
            lxt_inline_first_installed &&
            gate_code_swap128(LX(LXT_INLINE_SITE_B), lxt_inline_original_second, lxt_inline_patched_second);
    if (!lxt_inline_second_installed) {
        lxt_inline_restore();
        return 0;
    }
    /* Parallel mode & path_pass are optional accelerations on top of ordered pathing; fail closed if unavailable. */
    if (lxt_ppar_arm_wait() && lxt_ppar_wait_installed) {
        (void)lxt_ppass_arm();
    }
    lxt_inline_stage = lxt_ppass_installed     ? "armed_path_pass"
                       : lxt_ppar_wait_installed ? "armed_parallel"
                                                 : "armed";
    return 1;
}

static int lua_path_pass_status(lua_State *L) {
    char out[512];
    int n = accept_ui()
                    ? snprintf(out, sizeof(out),
                               "mode=%s installed=%d own=%llu moved=%llu sizes=%llu slot=%llu walk=%llu "
                               "outside=%llu events=%llu sum_us=%llu restored=%d stage=%s failures=0",
                               lxt_ppass_installed ? "own" : "off", lxt_ppass_installed,
                               (unsigned long long)lxt_ppass_own, (unsigned long long)lxt_ppass_moved,
                               (unsigned long long)lxt_ppass_sizes, (unsigned long long)lxt_ppass_slot,
                               (unsigned long long)lxt_ppass_walk, (unsigned long long)lxt_ppass_outside,
                               (unsigned long long)lxt_ppass_events_sum, (unsigned long long)lxt_ppass_sum_us,
                               lxt_ppass_restored, lxt_ppass_stage)
                    : 0;
    if (n > 0 && (size_t)n < sizeof(out)) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

static int lua_travel_determinism(lua_State *L) {
    p_lua_pushnumber(L, lxt_inline_arm());
    return 1;
}
static int lua_travel_determinism_status(lua_State *L) {
    char out[640];
    int n = accept_ui()
                    ? snprintf(
                              out, sizeof(out),
                              "armed=%d installed=%d tick=%llu passes=%llu batches=%u total_batches=%llu"
                              " parallel=%d helpers=%u ppasses=%llu pfallbacks=%llu pgroups=%llu pus=%llu/%llu"
                              " id_cache=%llu/%llu fc=%d/%llu/%llu/%llu"
                              " ppass=%d/%llu/%llu/%llu/%llu/%llu/%llu/%s pstamp=%llu/%llu/%llu restored=%d failures=0 stage=%s",
                              travel_inline_installed, travel_inline_installed,
                              (unsigned long long)lxt_inline_tick, (unsigned long long)lxt_inline_passes,
                              lxt_inline_ordinal, (unsigned long long)lxt_inline_batches, lxt_ppar_wait_installed,
                              lxt_ppar_helpers, (unsigned long long)lxt_ppar_passes,
                              (unsigned long long)lxt_ppar_inline_fallbacks,
                              (unsigned long long)lxt_ppar_last_groups, (unsigned long long)lxt_ppar_last_us,
                              (unsigned long long)lxt_ppar_sum_us, (unsigned long long)lxt_ppar_cache_hits,
                              (unsigned long long)lxt_ppar_cache_misses, lxt_fc_pass.enabled,
                              (unsigned long long)lxt_fc_solo_hits, (unsigned long long)lxt_fc_form_hits,
                              (unsigned long long)lxt_fc_fallbacks,
                              lxt_ppass_installed, (unsigned long long)lxt_ppass_own,
                              (unsigned long long)lxt_ppass_moved, (unsigned long long)lxt_ppass_sizes,
                              (unsigned long long)lxt_ppass_slot, (unsigned long long)lxt_ppass_walk,
                              (unsigned long long)lxt_ppass_outside, lxt_ppass_stage,
                              (unsigned long long)lxp_pstamp_lists, (unsigned long long)lxp_pstamp_steps,
                              (unsigned long long)lxp_pstamp_late_sum,
                              lxt_inline_restored, lxt_inline_stage)
                    : 0;
    if (n > 0 && (size_t)n < sizeof(out)) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
