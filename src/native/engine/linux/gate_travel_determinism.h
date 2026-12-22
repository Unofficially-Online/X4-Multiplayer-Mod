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
    LXT_PPAR_PHASE_GROUPS = 2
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
} __attribute__((aligned(64))) lxt_ppar_token;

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

/* Parallel key & formation leader discovery across helpers, using the read-only L2 identity cache. */
static void lxt_ppar_keys_range(uint32_t lo, uint32_t hi) {
    unsigned char *ring_object[4u * LXT_PPAR_LOOK], *ring_formation[4u * LXT_PPAR_LOOK];
    unsigned char **ring_begin[4u * LXT_PPAR_LOOK];
    uint64_t ring_runtime[4u * LXT_PPAR_LOOK];
    const uint32_t gen = lxt_ppar_cur_gen;
    const int sealed = lxt_ppar_sealed;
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
static inline void lxt_futex_wake_all(volatile int32_t *addr) {
    (void)syscall(SYS_futex, (int32_t *)(uintptr_t)addr, LXT_FUTEX_WAKE_PRIVATE, INT_MAX, NULL, NULL, 0);
}

static void lxt_ppar_keys_work(lxt_ppar_token *t) {
    const int32_t chunks = __atomic_load_n(&t->key_chunks, __ATOMIC_ACQUIRE);
    for (;;) {
        int32_t c = __atomic_fetch_add(&t->key_next, 1, __ATOMIC_RELAXED);
        if (c >= chunks) {
            break;
        }
        const uint32_t lo = (uint32_t)c * LXT_PPAR_KEY_CHUNK;
        const uint32_t hi = lo + LXT_PPAR_KEY_CHUNK < lxt_ppar_ntasks ? lo + LXT_PPAR_KEY_CHUNK : lxt_ppar_ntasks;
        lxt_ppar_keys_range(lo, hi);
        if (__atomic_add_fetch(&t->key_done, 1, __ATOMIC_ACQ_REL) == chunks) {
            lxt_futex_wake_all(&t->key_done);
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

static void lxt_ppar_helper(void *arg) {
    lxt_ppar_token *t = (lxt_ppar_token *)arg;
    if (__atomic_load_n(&t->phase, __ATOMIC_ACQUIRE) == LXT_PPAR_PHASE_KEYS) {
        lxt_ppar_keys_work(t);
    }
    for (unsigned spins = 0; __atomic_load_n(&t->phase, __ATOMIC_ACQUIRE) == LXT_PPAR_PHASE_KEYS; spins++) {
        if (spins < LXT_PPAR_SPIN_LIMIT) {
            YieldProcessor();
        } else {
            lxt_futex_wait(&t->phase, LXT_PPAR_PHASE_KEYS);
        }
    }
    lxt_ppar_work(t);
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
        lxt_ppar_run_inline_fallback(manager, n);
        return;
    }
    if (lxt_ppar_ntasks == 0) {
        ((lxt_ppar_void_fn)(void *)LX(LX_MUTEX_LOCK_VA))(manager + LXT_PPAR_M_LOCK);
        uint32_t jobs = *(uint32_t *)(manager + LXT_PPAR_M_JOBS);
        *(uint32_t *)(manager + LXT_PPAR_M_JOBS) = jobs > n ? jobs - n : 0;
        ((lxt_ppar_void_fn)(void *)LX(LX_MUTEX_UNLOCK_VA))(manager + LXT_PPAR_M_LOCK);
        ++lxt_ppar_passes;
        return;
    }
    lean_mode = 1;
    lxt_ppar_token *tok = lxt_ppar_token_take();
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
    lxt_inline_restored = !lxt_inline_first_installed && !lxt_inline_second_installed && !lxt_ppar_wait_installed;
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
    /* Parallel mode is an optional acceleration on top of ordered pathing; fail closed to inline if unavailable. */
    (void)lxt_ppar_arm_wait();
    lxt_inline_stage = lxt_ppar_wait_installed ? "armed_parallel" : "armed";
    return 1;
}

static int lua_travel_determinism(lua_State *L) {
    p_lua_pushnumber(L, lxt_inline_arm());
    return 1;
}
static int lua_travel_determinism_status(lua_State *L) {
    char out[512];
    int n = accept_ui()
                    ? snprintf(
                              out, sizeof(out),
                              "armed=%d installed=%d tick=%llu passes=%llu batches=%u total_batches=%llu"
                              " parallel=%d helpers=%u ppasses=%llu pfallbacks=%llu pgroups=%llu pus=%llu/%llu"
                              " id_cache=%llu/%llu fc=%d/%llu/%llu/%llu restored=%d failures=0 stage=%s",
                              travel_inline_installed, travel_inline_installed,
                              (unsigned long long)lxt_inline_tick, (unsigned long long)lxt_inline_passes,
                              lxt_inline_ordinal, (unsigned long long)lxt_inline_batches, lxt_ppar_wait_installed,
                              lxt_ppar_helpers, (unsigned long long)lxt_ppar_passes,
                              (unsigned long long)lxt_ppar_inline_fallbacks,
                              (unsigned long long)lxt_ppar_last_groups, (unsigned long long)lxt_ppar_last_us,
                              (unsigned long long)lxt_ppar_sum_us, (unsigned long long)lxt_ppar_cache_hits,
                              (unsigned long long)lxt_ppar_cache_misses, lxt_fc_pass.enabled,
                              (unsigned long long)lxt_fc_solo_hits, (unsigned long long)lxt_fc_form_hits,
                              (unsigned long long)lxt_fc_fallbacks, lxt_inline_restored, lxt_inline_stage)
                    : 0;
    if (n > 0 && (size_t)n < sizeof(out)) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
