/* View points on Native Linux ELF64 (611726 & 634655): the Linux twin of
 * determinism/attention/view_points/view_points.h (native_gate_view_points).
 * Computes each component's attention level as the maximum across all latched player view points
 * (every player's ship / dead slot's suit in slot order, or player 1 / its ship without pilot slots),
 * using a stand-in U::Universe record with zero cameras and the evaluated view point at +0x238.
 *
 * Verified ELF64 611726 sites (all mapped in build_table_linux.h for 634655):
 *   - U::Component::SetAttention = 0x189efa0 (delta +256):
 *       +0x1ec int32 current attention, +0xd1 uint8 in_universe, vtable +0x1640 ComputeAttention.
 *       slot-712 call at 0x189f170 (16B-aligned, 6B ff 90 40 16 00 00) -> ff 15 <disp32> via page.
 *   - U::Component::ConnectTo SetAttention call at 0x18aac06 (5B e8 95 43 ff ff, delta +256) ->
 *       near stub calling lx_view_connect_attention.
 *   - 21 RIP-relative 7-byte g_Universe (0x3db6948) loads across all ComputeAttention implementations
 *     and HasCameraAnchor (all delta +256 on 634655), retargeted to lx_view_page + LX_VIEW_PAGE_SLOT.
 *   - view_triggers: 7 e8 calls + 2 e9 tail-jmps to SetAttention in camera/cutscene handlers.
 *   - view_ui: client-local scope detection (present, render, ui, camera event posting 0x1937090..0x193850e).
 *
 * Stop reason 97 on patch/code tampering. Included by gate_linux.c after gate_pilot_lifecycle.h. */

#define LX_VIEW_STOP_REASON 97u
#define LX_VIEW_MAX 8u
#define LX_VIEW_LEVELS 10u
#define LX_VIEW_POINT_FLOOR 9
#define LX_VIEW_MASK_ALL ((1u << LX_VIEW_MAX) - 1u)
#define LX_VIEW_CHAIN_DEPTH 24u
#define LX_VIEW_ROWS 4096u
#define LX_VIEW_STACK 24u

#define LX_VIEW_SET_ATTN_VA 0x189efa0u
#define LX_VIEW_COMPUTE_CALL_VA 0x189f170u
#define LX_VIEW_CONNECT_CALL_VA 0x18aac06u
#define LX_VIEW_CAMERA_POST_LO 0x1937090u
#define LX_VIEW_CAMERA_POST_HI 0x193850eu

#define LX_VIEW_COMP_IN_UNIVERSE 0xd1u
#define LX_VIEW_COMP_POSE 0x108u /* verified in 611726 @ 0x18a2bc4: mov 0x108(%rax,%rbx,1),%rax */
#define LX_VIEW_COMP_ATTENTION 0x1ecu
#define LX_VIEW_COMP_COMPUTE_VT 0x1640u
#define LX_VIEW_SECTOR_VTABLE_VA 0x3d1d850u
#define LX_VIEW_SPLIT_SETTLE_TICK 45u /* matches Windows SPLIT_SETTLE_TICK */

/* Near page layout (4096 bytes, RWX split via mprotect? No: slot/shadow need RW and stubs need RX ->
 * use 2 pages = 8192 bytes: page 0 = RX code stubs, page 1 = RW slot + stand-in universe!). */
#define LX_VIEW_PAGE_BYTES (GATE_PAGE * 2u)
#define LX_VIEW_CODE_CONNECT 0x00u /* jmp [rip+0] -> lx_view_connect_attention (14B) */
#define LX_VIEW_CODE_CALL 0x20u    /* 8-byte pointer to lx_view_attention (in RX page for ff 15) */
#define LX_VIEW_DATA_OFF GATE_PAGE
#define LX_VIEW_SLOT_OFF (LX_VIEW_DATA_OFF + 0x00u)   /* 8-byte active g_Universe* slot */
#define LX_VIEW_SHADOW_OFF (LX_VIEW_DATA_OFF + 0x100u) /* 2048-byte zeroed stand-in U::Universe */
#define LX_VIEW_SHADOW_BYTES 0x800u

enum {
    LX_VIEW_OFF = 0,
    LX_VIEW_PLAYERS = 1,
    LX_VIEW_OBSERVE = 2
};

enum {
    LX_VIEW_SRC_PLAYER = 0,
    LX_VIEW_SRC_SHIP = 1
};

enum {
    LX_VIEW_TRIG_OFF = 0,
    LX_VIEW_TRIG_BLOCK = 1,
    LX_VIEW_TRIG_OBSERVE = 2
};

enum {
    LX_VIEW_UI_OFF = 0,
    LX_VIEW_UI_BLOCK = 1,
    LX_VIEW_UI_OBSERVE = 2
};

enum {
    LX_VIEW_UI_PRESENT = 0,
    LX_VIEW_UI_VIEW = 1,
    LX_VIEW_UI_DISPATCH = 2,
    LX_VIEW_UI_RENDER = 3,
    LX_VIEW_UI_SLOT6 = 4,
    LX_VIEW_UI_CAMERA = 5
};

typedef int (*lx_view_compute_fn)(void *);
typedef void (*lx_view_set_attn_fn)(void *, int);

static const uint32_t lx_view_universe_loads[21] = {
        0x131e2a2u, /* Positional::ComputeAttention */
        0x145f131u, /* Object::ComputeAttention */
        0x145f18du, /* Object::ComputeAttention */
        0x145f1dfu, /* Object::ComputeAttention */
        0x145f247u, /* Object::ComputeAttention */
        0x145f473u, /* Object::ComputeAttention */
        0x1863581u, /* Controllable::ComputeAttention */
        0x12f0aa2u, /* Room::ComputeAttention */
        0x114e996u, /* Zone::ComputeAttention */
        0x114ea1bu, /* Zone::ComputeAttention */
        0x114eb6bu, /* Zone::ComputeAttention */
        0x12948adu, /* Sector::ComputeAttention */
        0x1294919u, /* Sector::ComputeAttention */
        0x1294965u, /* Sector::ComputeAttention */
        0x18e9e00u, /* Cluster::ComputeAttention */
        0x10ed678u, /* WalkableModule::ComputeAttention */
        0x10ed6fdu, /* WalkableModule::ComputeAttention */
        0x180fc39u, /* CutsceneAnchor::ComputeAttention */
        0x18c72d0u, /* Component::HasCameraAnchor */
        0x18c7341u, /* Component::HasCameraAnchor */
        0x16146a7u, /* Gate::ComputeAttention */
};
#define LX_VIEW_LOADS (sizeof(lx_view_universe_loads) / sizeof(*lx_view_universe_loads))

/* 7 direct call returns + 2 tail-jmp sites to SetAttention (0x189efa0). */
static const uint32_t lx_view_trigger_calls[7] = {
        0x129d952u, /* Ship::OnCameraEntered */
        0x129d385u, /* Ship::OnCameraLeft */
        0x114a8c4u, /* Zone/Highway OnCameraEntered/Left */
        0xff34beu,  /* Cutscene shot 1 */
        0x1021c0cu, /* Cutscene shot 2 */
        0x10266c2u, /* Cutscene shot 3 */
        0x1027719u, /* Cutscene shot 4 */
};
static const uint32_t lx_view_trigger_jmps[2] = {
        0x114a8deu, /* Zone/Highway tail-jmp */
        0x18f1152u, /* Cluster::OnCameraLeft tail-jmp */
};

static const unsigned char lx_view_call_orig[6] = {0xff, 0x90, 0x40, 0x16, 0x00, 0x00};

typedef struct {
    uint64_t tick, id;
    int evaluated, camera, current;
    uint32_t caller;
} lx_view_row_t;

static pthread_mutex_t lx_view_lock;
static int lx_view_lock_ready;

static int lx_view_mode, lx_view_installed, lx_view_restored;
static volatile LONG lx_view_active;
static volatile LONG64 lx_view_failures, lx_view_foreign;
static const char *lx_view_stage = "idle";

static unsigned char *lx_view_page;
static uint32_t lx_view_load_orig[LX_VIEW_LOADS], lx_view_load_patched[LX_VIEW_LOADS];
static unsigned lx_view_loads_on;
static unsigned char lx_view_call_patched[6];
static int lx_view_call_on;
static unsigned char lx_view_connect_orig[5], lx_view_connect_patched[5];
static int lx_view_connect_on, lx_view_connect_enable = 1;
static volatile LONG64 lx_view_connect_calls, lx_view_connect_raises;

/* Latched view points (shared with gate_mining_camera.h, gate_shape.h, gate_ship_bodies.h, gate_gate_sweep.h). */
static void *lx_view_points[LX_VIEW_MAX];
static void *lx_view_zones[LX_VIEW_MAX];
static uint64_t lx_view_ids[LX_VIEW_MAX];
static unsigned char lx_view_slots[LX_VIEW_MAX];
static unsigned lx_view_count, lx_view_latched, lx_view_latched_source, lx_view_suits;

/* Options & filter state */
static int lx_view_source_mode = LX_VIEW_SRC_PLAYER, lx_view_source_armed;
static unsigned lx_view_slot_mask = LX_VIEW_MASK_ALL;
static int lx_view_present_mode;
static int lx_view_trigger_mode, lx_view_ui_mode, lx_view_rows_armed;
static unsigned lx_view_depth, lx_view_refreshing;

/* Telemetry counters */
static uint64_t lx_view_tick = UINT64_MAX;
static uint64_t lx_view_calls, lx_view_evals, lx_view_differ, lx_view_first_differ;
static uint64_t lx_view_frame_calls, lx_view_frame_evals, lx_view_frame_differ;
static uint64_t lx_view_frame_levels[LX_VIEW_LEVELS];
static uint64_t lx_view_refreshes, lx_view_latches, lx_view_unreadable;
static uint64_t lx_view_ship_misses, lx_view_masked, lx_view_nobody, lx_view_point_floors;
static unsigned lx_view_nobody_mask;
static uint64_t lx_view_trigger_counts[9], lx_view_trigger_blocked;
static uint64_t lx_view_ui_counts[6], lx_view_ui_blocked, lx_view_ui_local;
static lx_view_row_t lx_view_rows_ring[LX_VIEW_ROWS];
static uint64_t lx_view_rows_count;

/* Test overrides */
static lx_view_set_attn_fn lx_view_set_attn_override;
static unsigned (*lx_view_stack_override)(uint32_t *vas, unsigned cap);
static int lx_view_set_attn_pin_ok, lx_view_fast_failed;
static uint64_t lx_view_fast_checks;

static void lx_view_lock_init(void) {
    if (!lx_view_lock_ready) {
        pthread_mutexattr_t attr;
        pthread_mutexattr_init(&attr);
        pthread_mutexattr_settype(&attr, PTHREAD_MUTEX_RECURSIVE);
        pthread_mutex_init(&lx_view_lock, &attr);
        pthread_mutexattr_destroy(&attr);
        lx_view_lock_ready = 1;
    }
}

static void *volatile *lx_view_universe_slot(void) {
    return (void *volatile *)(lx_view_page + LX_VIEW_SLOT_OFF);
}

static void *lx_view_standin(void) {
    return lx_view_page + LX_VIEW_SHADOW_OFF;
}

static void **lx_view_standin_player(void) {
    return (void **)(lx_view_page + LX_VIEW_SHADOW_OFF + 0x238u);
}

static void *lx_view_live_universe(void) {
    void *u = NULL;
    return gate_read_local(LX(LX_UNIVERSE_VA), &u, 8) ? u : NULL;
}

static int lx_view_comp_attention(void *obj, int *out) {
    int32_t v = 0;
    if (!obj || !gate_read_local((unsigned char *)obj + LX_VIEW_COMP_ATTENTION, &v, 4)) {
        return 0;
    }
    *out = (int)v;
    return 1;
}

static int lx_view_comp_in_universe(void *obj) {
    unsigned char v = 0;
    return obj && gate_read_local((unsigned char *)obj + LX_VIEW_COMP_IN_UNIVERSE, &v, 1) && v != 0;
}

static void *lx_view_comp_parent(void *obj) {
    void *p = NULL;
    return obj && gate_read_local((unsigned char *)obj + 0x70u, &p, 8) ? p : NULL;
}

static void *lx_view_zone_of(void *obj) {
    return obj ? lxmc_ancestor(obj, X4_CLASS_ZONE) : NULL; /* U::Zone class ID = 0x6d */
}

static void lx_view_set_attention(void *obj, int level) {
    if (lx_view_set_attn_override) {
        lx_view_set_attn_override(obj, level);
    } else {
        ((lx_view_set_attn_fn)(void *)LX(LX_VIEW_SET_ATTN_VA))(obj, level);
    }
}

static void lx_view_recompute(void *obj) {
    ++lx_view_refreshing;
    lx_view_set_attention(obj, 1);
    --lx_view_refreshing;
}

static void lx_view_refresh_chain(void *obj) {
    for (unsigned d = 0; obj && d < LX_VIEW_CHAIN_DEPTH; d++) {
        if (lx_view_comp_in_universe(obj)) {
            lx_view_recompute(obj);
            ++lx_view_refreshes;
        }
        obj = lx_view_comp_parent(obj);
    }
}

static void lx_view_raise_chain(void *parent) {
    void *chain[LX_VIEW_CHAIN_DEPTH];
    unsigned n = 0;
    for (void *link = parent; link && n < LX_VIEW_CHAIN_DEPTH; link = lx_view_comp_parent(link)) {
        chain[n++] = link;
    }
    while (n) {
        void *link = chain[--n];
        if (lx_view_comp_in_universe(link)) {
            lx_view_recompute(link);
        }
    }
}

static int lx_view_point_chain_has(void *obj) {
    void *pts[LX_VIEW_MAX];
    unsigned n = 0;
    lx_view_lock_init();
    pthread_mutex_lock(&lx_view_lock);
    if (lx_view_latched) {
        n = lx_view_count < LX_VIEW_MAX ? lx_view_count : LX_VIEW_MAX;
        memcpy(pts, lx_view_points, n * sizeof(void *));
    }
    pthread_mutex_unlock(&lx_view_lock);
    for (unsigned i = 0; i < n; i++) {
        void *link = pts[i];
        for (unsigned d = 0; link && d < LX_VIEW_CHAIN_DEPTH; d++) {
            if (link == obj) {
                return 1;
            }
            link = lx_view_comp_parent(link);
        }
    }
    return 0;
}

static unsigned lx_view_capture_stack(uint32_t *vas, unsigned cap) {
    if (lx_view_stack_override) {
        return lx_view_stack_override(vas, cap);
    }
    void *raw[LX_VIEW_STACK];
    unsigned want = cap < LX_VIEW_STACK ? cap : LX_VIEW_STACK;
    int got = backtrace(raw, (int)want);
    unsigned n = 0;
    for (int i = 0; i < got && n < cap; i++) {
        uintptr_t p = (uintptr_t)raw[i];
        if (image && p >= (uintptr_t)image) {
            size_t rva = X4R(raw[i]);
            if (rva < 0x3000000u) {
                vas[n++] = (uint32_t)(LX_IMAGE_BASE + rva);
            }
        }
    }
    return n;
}

static int lx_view_trigger_match(const uint32_t *vas, unsigned n) {
    for (unsigned f = 0; f < n; f++) {
        uint32_t va = vas[f];
        for (unsigned i = 0; i < 7u; i++) {
            if (va == lx_view_trigger_calls[i]) {
                return (int)i;
            }
        }
    }
    return -1;
}

static int lx_view_ui_scope_detect(const uint32_t *vas, unsigned n) {
    if (GetCurrentThreadId() != ui_thread || lx_view_refreshing) {
        return -1;
    }
    if (InterlockedCompareExchange(&lx_pres_open, 0, 0)) {
        return LX_VIEW_UI_PRESENT;
    }
    if (InterlockedCompareExchange(&lx_rrng_in_slot, 0, 0)) {
        return LX_VIEW_UI_RENDER;
    }
    if (InterlockedCompareExchange(&lx_uirep_ui_depth, 0, 0) > 0 &&
        !InterlockedCompareExchange(&rid_probe_frame, 0, 0)) {
        return LX_VIEW_UI_SLOT6;
    }
    for (unsigned i = 0; i < n; i++) {
        if (vas[i] >= LX_VIEW_CAMERA_POST_LO && vas[i] < LX_VIEW_CAMERA_POST_HI) {
            return LX_VIEW_UI_CAMERA;
        }
    }
    return -1;
}

static void lx_view_roll(void) {
    if (lx_view_tick == stats.issued) {
        return;
    }
    lx_view_tick = stats.issued;
    lx_view_frame_calls = lx_view_frame_evals = lx_view_frame_differ = 0;
    memset(lx_view_frame_levels, 0, sizeof(lx_view_frame_levels));
}

static int lx_view_evaluate(lx_view_compute_fn native, void *obj) {
    void *volatile *slot = lx_view_universe_slot();
    void **player = lx_view_standin_player();
    void *standin = lx_view_standin();
    void *saved_slot = *slot;
    void *saved_player = *player;
    void *pts[LX_VIEW_MAX];
    unsigned n = 0;
    if (lx_view_latched) {
        n = lx_view_count < LX_VIEW_MAX ? lx_view_count : LX_VIEW_MAX;
        memcpy(pts, lx_view_points, n * sizeof(void *));
    } else {
        void *u = lx_view_live_universe();
        void *p = NULL;
        if (u && gate_read_local((unsigned char *)u + 0x238u, &p, 8) && p) {
            pts[0] = p;
            n = 1;
        }
    }
    int best = 0;
    unsigned counted = 0;
    ++lx_view_depth;
    *slot = standin;
    for (unsigned i = 0; i < n; i++) {
        *player = pts[i];
        *slot = standin;
        int r = native(obj);
        ++lx_view_evals;
        ++lx_view_frame_evals;
        ++counted;
        if (pts[i] == obj && r < LX_VIEW_POINT_FLOOR) {
            r = LX_VIEW_POINT_FLOOR;
            ++lx_view_point_floors;
        }
        if (r > best) {
            best = r;
        }
    }
    if (!counted) {
        *player = NULL;
        *slot = standin;
        best = native(obj);
        ++lx_view_evals;
        ++lx_view_frame_evals;
    }
    --lx_view_depth;
    *player = saved_player;
    *slot = saved_slot;
    return best;
}

static int lx_view_attention_locked(lx_view_compute_fn native, void *obj, uint32_t direct_caller_va) {
    void *universe = lx_view_live_universe();
    void *volatile *slot = lx_view_universe_slot();
    if (!lx_view_depth) {
        *slot = universe;
    }
    if (!InterlockedCompareExchange(&lx_view_active, 0, 0)) {
        return native(obj);
    }
    lx_view_roll();
    ++lx_view_calls;
    ++lx_view_frame_calls;

    uint32_t stack[LX_VIEW_STACK];
    unsigned stack_n = 0;
    const int in_play = !boot_mode || boot_phase == 3;
    const int need_stack = (lx_view_trigger_mode || lx_view_ui_mode) && in_play;
    int fast_used = 0;
    if (need_stack && lx_scope_fast_enabled() && !lx_view_stack_override && !lx_view_rows_armed &&
        !lx_view_fast_failed && direct_caller_va != 0u && lx_view_depth == 0u) {
        stack[0] = direct_caller_va;
        stack_n = 1u;
        fast_used = 1;
        const uint64_t chk = ++lx_view_fast_checks;
        if (chk <= 16u || (chk & 255u) == 0u) {
            uint32_t vstack[LX_VIEW_STACK];
            const unsigned vn = lx_view_capture_stack(vstack, LX_VIEW_STACK);
            ++lx_scope_view_verified;
            const int f_trig = lx_view_trigger_mode ? lx_view_trigger_match(stack, 1u) : -1;
            const int v_trig = lx_view_trigger_mode ? lx_view_trigger_match(vstack, vn) : -1;
            const int f_ui = lx_view_ui_mode ? lx_view_ui_scope_detect(stack, 1u) : -1;
            const int v_ui = lx_view_ui_mode ? lx_view_ui_scope_detect(vstack, vn) : -1;
            if (f_trig != v_trig || f_ui != v_ui) {
                lx_view_fast_failed = 1;
                memcpy(stack, vstack, vn * sizeof(uint32_t));
                stack_n = vn;
                fast_used = 0;
            }
        } else {
            ++lx_scope_view_spared;
        }
    }
    if (need_stack && !fast_used) {
        stack_n = lx_view_capture_stack(stack, LX_VIEW_STACK);
    }
    if (lx_view_trigger_mode && (!boot_mode || boot_phase == 3)) {
        int idx = lx_view_trigger_match(stack, stack_n);
        if (idx >= 0) {
            ++lx_view_trigger_counts[idx];
            if (lx_view_trigger_mode == LX_VIEW_TRIG_BLOCK) {
                int cur = 0;
                if (lx_view_comp_attention(obj, &cur)) {
                    ++lx_view_trigger_blocked;
                    return cur;
                }
                ++lx_view_unreadable;
            }
        }
    }
    if (lx_view_ui_mode && (!boot_mode || boot_phase == 3)) {
        int scope = lx_view_ui_scope_detect(stack, stack_n);
        if (scope >= 0) {
            ++lx_view_ui_counts[scope];
            uint64_t rid = 0;
            if (obj && gate_read_local((unsigned char *)obj + 8, &rid, 8) && rid && rid_local_of(rid)) {
                ++lx_view_ui_local;
            } else if (lx_view_ui_mode == LX_VIEW_UI_BLOCK) {
                int cur = 0;
                if (lx_view_comp_attention(obj, &cur)) {
                    ++lx_view_ui_blocked;
                    return cur;
                }
                ++lx_view_unreadable;
            }
        }
    }

    int result = lx_view_evaluate(native, obj);
    int camera = -1;
    int evaluated = result;
    if (lx_view_mode == LX_VIEW_OBSERVE) {
        void *saved = *slot;
        *slot = universe;
        camera = native(obj);
        *slot = saved;
        if (camera != result) {
            ++lx_view_differ;
            ++lx_view_frame_differ;
            if (!lx_view_first_differ) {
                lx_view_first_differ = stats.issued;
            }
        }
        result = camera;
    }
    if (lx_view_rows_armed) {
        uint64_t id = 0;
        int cur = -1;
        if (obj) {
            gate_read_local((unsigned char *)obj + 8, &id, 8);
            lx_view_comp_attention(obj, &cur);
        }
        if (cur != result) {
            lx_view_rows_ring[lx_view_rows_count % LX_VIEW_ROWS] = (lx_view_row_t){
                    stats.issued, id, evaluated, camera, cur, stack_n ? stack[0] : 0u};
            ++lx_view_rows_count;
        }
    }
    ++lx_view_frame_levels[result >= 0 && result < (int)LX_VIEW_LEVELS ? result : 0];
    return result;
}

static __attribute__((noinline)) int lx_view_attention(void *obj) {
    void **vtable = NULL;
    lx_view_compute_fn native = NULL;
    if (!obj || !gate_read_local(obj, &vtable, 8) || !vtable ||
        !gate_read_local((unsigned char *)vtable + LX_VIEW_COMP_COMPUTE_VT, &native, 8) || !native) {
        return 0;
    }
    uint32_t direct_caller_va = 0u;
    if (lx_scope_fast_enabled() && !lx_view_fast_failed && image) {
        if (lx_view_set_attn_pin_ok == 0) {
            static const unsigned char sa_pro[15] = {0x41, 0x55, 0x41, 0x54, 0x55, 0x89, 0xf5, 0x53,
                                                     0x48, 0x89, 0xfb, 0x48, 0x83, 0xec, 0x18};
            unsigned char *sa = (unsigned char *)LX(LX_VIEW_SET_ATTN_VA);
            lx_view_set_attn_pin_ok = (sa && memcmp(sa, sa_pro, sizeof(sa_pro)) == 0) ? 1 : -1;
        }
        if (lx_view_set_attn_pin_ok == 1) {
            void *ret0 = __builtin_return_address(0);
            void *fp0 = __builtin_frame_address(0);
            if (ret0 == (void *)LX(LX_VIEW_COMPUTE_CALL_VA + 6u) && fp0 &&
                *(void **)((unsigned char *)fp0 + 8u) == ret0) {
                void *sa_caller = *(void **)((unsigned char *)fp0 + 0x48u);
                if ((uintptr_t)sa_caller >= (uintptr_t)image) {
                    size_t rva = X4R(sa_caller);
                    if (rva < 0x3000000u) {
                        direct_caller_va = (uint32_t)(LX_IMAGE_BASE + rva);
                    }
                }
            }
        }
    }
    lx_view_lock_init();
    pthread_mutex_lock(&lx_view_lock);
    if (GetCurrentThreadId() != ui_thread) {
        InterlockedIncrement64(&lx_view_foreign);
    }
    int r = lx_view_attention_locked(native, obj, direct_caller_va);
    pthread_mutex_unlock(&lx_view_lock);
    return r;
}

static __attribute__((noinline)) void lx_view_connect_attention(void *obj, int level) {
    InterlockedIncrement64(&lx_view_connect_calls);
    if (level == 1 && lx_view_connect_enable && lx_view_mode == LX_VIEW_PLAYERS &&
        InterlockedCompareExchange(&lx_view_active, 0, 0) && obj && lx_view_point_chain_has(obj)) {
        void *parent = lx_view_comp_parent(obj);
        if (parent) {
            lx_view_raise_chain(parent);
            InterlockedIncrement64(&lx_view_connect_raises);
        }
    }
    lx_view_set_attention(obj, level);
}

/* ---- Atomic code patching helpers ---- */

static int lx_view_swap32(unsigned char *at, uint32_t expected, uint32_t desired) {
    uintptr_t page = (uintptr_t)at & ~(uintptr_t)(GATE_PAGE - 1u);
    if (mprotect((void *)page, GATE_PAGE, PROT_READ | PROT_WRITE | PROT_EXEC)) {
        return 0;
    }
    uint32_t cur = expected;
    int ok = __atomic_compare_exchange_n((uint32_t *)at, &cur, desired, 0, __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST);
    mprotect((void *)page, GATE_PAGE, PROT_READ | PROT_EXEC);
    return ok;
}

static int lx_view_swap_window(uint32_t va, unsigned len, const unsigned char *expected,
                               const unsigned char *desired) {
    uint32_t line = va & ~15u;
    unsigned off = va - line;
    if (off + len > 16u) {
        return 0;
    }
    unsigned char cur[16], want[16];
    if (!gate_read_local(LX(line), cur, 16) || memcmp(cur + off, expected, len)) {
        return 0;
    }
    memcpy(want, cur, 16);
    memcpy(want + off, desired, len);
    unsigned __int128 e, v;
    memcpy(&e, cur, 16);
    memcpy(&v, want, 16);
    return gate_code_swap128(LX(line), e, v);
}

static int lx_view_pins(void) {
    /* 1. All 21 g_Universe RIP-relative loads */
    uintptr_t univ_addr = (uintptr_t)LX(LX_UNIVERSE_VA);
    for (unsigned i = 0; i < LX_VIEW_LOADS; i++) {
        unsigned char b[7];
        if (!gate_read_local(LX(lx_view_universe_loads[i]), b, 7) || b[0] != 0x48 || b[1] != 0x8b ||
            (b[2] & 0xc7u) != 0x05u) {
            return 0;
        }
        int32_t disp = 0;
        memcpy(&disp, b + 3, 4);
        uintptr_t target = (uintptr_t)(LX(lx_view_universe_loads[i]) + 7) + (intptr_t)disp;
        if (target != univ_addr) {
            return 0;
        }
    }
    /* 2. SetAttention slot-712 call */
    unsigned char call6[6];
    if (!gate_read_local(LX(LX_VIEW_COMPUTE_CALL_VA), call6, 6) || memcmp(call6, lx_view_call_orig, 6)) {
        return 0;
    }
    /* 3. ConnectTo SetAttention call */
    unsigned char conn5[5];
    int32_t cdisp = 0;
    if (!gate_read_local(LX(LX_VIEW_CONNECT_CALL_VA), conn5, 5) || conn5[0] != 0xe8) {
        return 0;
    }
    memcpy(&cdisp, conn5 + 1, 4);
    if ((uintptr_t)(LX(LX_VIEW_CONNECT_CALL_VA) + 5) + (intptr_t)cdisp != (uintptr_t)LX(LX_VIEW_SET_ATTN_VA)) {
        return 0;
    }
    return 1;
}

static int lx_view_trigger_sites_ok(void) {
    uintptr_t set_attn = (uintptr_t)LX(LX_VIEW_SET_ATTN_VA);
    for (unsigned i = 0; i < 7u; i++) {
        unsigned char b[5];
        int32_t d = 0;
        if (!gate_read_local(LX(lx_view_trigger_calls[i]) - 5, b, 5) || b[0] != 0xe8) {
            return 0;
        }
        memcpy(&d, b + 1, 4);
        if ((uintptr_t)LX(lx_view_trigger_calls[i]) + (intptr_t)d != set_attn) {
            return 0;
        }
    }
    for (unsigned i = 0; i < 2u; i++) {
        unsigned char b[5];
        int32_t d = 0;
        if (!gate_read_local(LX(lx_view_trigger_jmps[i]), b, 5) || b[0] != 0xe9) {
            return 0;
        }
        memcpy(&d, b + 1, 4);
        if ((uintptr_t)(LX(lx_view_trigger_jmps[i]) + 5) + (intptr_t)d != set_attn) {
            return 0;
        }
    }
    return 1;
}

static unsigned char *lx_view_alloc_pages(void) {
    uintptr_t anchor = (uintptr_t)LX(0x145f0c0u) & ~(uintptr_t)(GATE_PAGE - 1u);
    for (uintptr_t step = 0x10000u; step < 0x60000000u; step += 0x10000u) {
        for (int sign = -1; sign <= 1; sign += 2) {
            uintptr_t cand = sign < 0 ? anchor - step : anchor + step;
            void *p = mmap((void *)cand, LX_VIEW_PAGE_BYTES, PROT_READ | PROT_WRITE,
                           MAP_PRIVATE | MAP_ANONYMOUS | MAP_FIXED_NOREPLACE, -1, 0);
            if (p == MAP_FAILED) {
                continue;
            }
            intptr_t d = (intptr_t)p - (intptr_t)anchor;
            if (d > INT32_MIN + 0x2000000 && d < INT32_MAX - 0x2000000) {
                return (unsigned char *)p;
            }
            munmap(p, LX_VIEW_PAGE_BYTES);
        }
    }
    return NULL;
}

static void lx_view_restore(void) {
    InterlockedExchange(&lx_view_active, 0);
    for (unsigned i = 0; i < LX_VIEW_MAX; i++) {
        __atomic_store_n(&lx_view_player_sector_rids[i], 0ULL, __ATOMIC_RELAXED);
        __atomic_store_n(&lx_view_player_sector_keys[i], 0ULL, __ATOMIC_RELAXED);
    }
    if (!lx_view_installed) {
        return;
    }
    int ok = 1;
    if (lx_view_connect_on) {
        if (lx_view_swap_window(LX_VIEW_CONNECT_CALL_VA, 5, lx_view_connect_patched, lx_view_connect_orig)) {
            lx_view_connect_on = 0;
        } else {
            ok = 0;
        }
    }
    if (lx_view_call_on) {
        if (lx_view_swap_window(LX_VIEW_COMPUTE_CALL_VA, 6, lx_view_call_patched, lx_view_call_orig)) {
            lx_view_call_on = 0;
        } else {
            ok = 0;
        }
    }
    for (unsigned i = 0; i < LX_VIEW_LOADS; i++) {
        if (lx_view_loads_on & (1u << i)) {
            if (lx_view_swap32(LX(lx_view_universe_loads[i]) + 3, lx_view_load_patched[i], lx_view_load_orig[i])) {
                lx_view_loads_on &= ~(1u << i);
            } else {
                ok = 0;
            }
        }
    }
    if (ok) {
        lx_view_installed = 0;
        lx_view_restored = 1;
        lx_view_stage = "restored";
    } else {
        lx_view_stage = "restore";
    }
}

static int lx_view_arm(int mode) {
    if (lx_view_installed) {
        return stats.active && lx_view_mode == mode;
    }
    if ((mode != LX_VIEW_PLAYERS && mode != LX_VIEW_OBSERVE) || !stats.active || (boot_mode && boot_phase) ||
        stats.issued || GetCurrentThreadId() != ui_thread) {
        lx_view_stage = "late";
        return 0;
    }
    if (!lx_view_pins()) {
        lx_view_stage = "pins";
        return 0;
    }
    if (!lx_view_page) {
        lx_view_page = lx_view_alloc_pages();
    }
    if (!lx_view_page) {
        lx_view_stage = "page";
        return 0;
    }
    /* Prepare code page (page 0) and data page (page 1). */
    if (mprotect(lx_view_page, GATE_PAGE, PROT_READ | PROT_WRITE) ||
        mprotect(lx_view_page + LX_VIEW_DATA_OFF, GATE_PAGE, PROT_READ | PROT_WRITE)) {
        lx_view_stage = "page";
        return 0;
    }
    memset(lx_view_page, 0xcc, GATE_PAGE);
    static const unsigned char jmp_abs[6] = {0xff, 0x25, 0, 0, 0, 0};
    void *conn_fn = (void *)lx_view_connect_attention;
    void *attn_fn = (void *)lx_view_attention;
    memcpy(lx_view_page + LX_VIEW_CODE_CONNECT, jmp_abs, 6);
    memcpy(lx_view_page + LX_VIEW_CODE_CONNECT + 6, &conn_fn, 8);
    memcpy(lx_view_page + LX_VIEW_CODE_CALL, &attn_fn, 8);
    if (mprotect(lx_view_page, GATE_PAGE, PROT_READ | PROT_EXEC)) {
        lx_view_stage = "page";
        return 0;
    }
    memset(lx_view_page + LX_VIEW_DATA_OFF, 0, GATE_PAGE);
    *lx_view_universe_slot() = lx_view_live_universe();

    /* Pre-warm glibc backtrace on the UI thread before admission. */
    void *bt_warm[2];
    backtrace(bt_warm, 2);

    /* Compute displacements & verify all fit in int32_t before patching anything. */
    uintptr_t slot_addr = (uintptr_t)(lx_view_page + LX_VIEW_SLOT_OFF);
    for (unsigned i = 0; i < LX_VIEW_LOADS; i++) {
        memcpy(&lx_view_load_orig[i], LX(lx_view_universe_loads[i]) + 3, 4);
        intptr_t d = (intptr_t)slot_addr - (intptr_t)(LX(lx_view_universe_loads[i]) + 7);
        if (d != (intptr_t)(int32_t)d) {
            lx_view_stage = "range";
            return 0;
        }
        lx_view_load_patched[i] = (uint32_t)(int32_t)d;
    }
    intptr_t call_d = (intptr_t)(lx_view_page + LX_VIEW_CODE_CALL) - (intptr_t)(LX(LX_VIEW_COMPUTE_CALL_VA) + 6);
    intptr_t conn_d = (intptr_t)(lx_view_page + LX_VIEW_CODE_CONNECT) - (intptr_t)(LX(LX_VIEW_CONNECT_CALL_VA) + 5);
    if (call_d != (intptr_t)(int32_t)call_d || conn_d != (intptr_t)(int32_t)conn_d) {
        lx_view_stage = "range";
        return 0;
    }
    lx_view_call_patched[0] = 0xff;
    lx_view_call_patched[1] = 0x15;
    int32_t call_r32 = (int32_t)call_d;
    memcpy(lx_view_call_patched + 2, &call_r32, 4);

    memcpy(lx_view_connect_orig, LX(LX_VIEW_CONNECT_CALL_VA), 5);
    lx_view_connect_patched[0] = 0xe8;
    int32_t conn_r32 = (int32_t)conn_d;
    memcpy(lx_view_connect_patched + 1, &conn_r32, 4);

    lx_view_lock_init();
    lx_view_mode = mode;
    lx_view_count = lx_view_latched = lx_view_latched_source = lx_view_suits = 0;
    for (unsigned i = 0; i < LX_VIEW_MAX; i++) {
        __atomic_store_n(&lx_view_player_sector_rids[i], 0ULL, __ATOMIC_RELAXED);
        __atomic_store_n(&lx_view_player_sector_keys[i], 0ULL, __ATOMIC_RELAXED);
    }
    __atomic_store_n(&lx_view_satt_would_split, 0ULL, __ATOMIC_RELAXED);
    lx_view_tick = UINT64_MAX;
    lx_view_calls = lx_view_evals = lx_view_differ = lx_view_first_differ = 0;
    lx_view_frame_calls = lx_view_frame_evals = lx_view_frame_differ = 0;
    memset(lx_view_frame_levels, 0, sizeof(lx_view_frame_levels));
    lx_view_refreshes = lx_view_latches = lx_view_unreadable = lx_view_point_floors = 0;
    lx_view_connect_calls = lx_view_connect_raises = 0;
    lx_view_failures = lx_view_foreign = 0;
    lx_view_loads_on = 0;
    lx_view_call_on = lx_view_connect_on = 0;
    lx_view_installed = 1;

    for (unsigned i = 0; i < LX_VIEW_LOADS; i++) {
        if (!lx_view_swap32(LX(lx_view_universe_loads[i]) + 3, lx_view_load_orig[i], lx_view_load_patched[i])) {
            lx_view_restore();
            lx_view_stage = "load_patch";
            return 0;
        }
        lx_view_loads_on |= 1u << i;
    }
    if (!lx_view_swap_window(LX_VIEW_COMPUTE_CALL_VA, 6, lx_view_call_orig, lx_view_call_patched)) {
        lx_view_restore();
        lx_view_stage = "call_patch";
        return 0;
    }
    lx_view_call_on = 1;
    if (!lx_view_swap_window(LX_VIEW_CONNECT_CALL_VA, 5, lx_view_connect_orig, lx_view_connect_patched)) {
        lx_view_restore();
        lx_view_stage = "connect_patch";
        return 0;
    }
    lx_view_connect_on = 1;
    lx_view_restored = 0;
    lx_view_stage = "armed";
    InterlockedExchange(&lx_view_active, 1);
    return 1;
}

static int lx_view_owned(void) {
    if (!lx_view_installed) {
        return 1;
    }
    for (unsigned i = 0; i < LX_VIEW_LOADS; i++) {
        uint32_t cur = 0;
        if (!gate_read_local(LX(lx_view_universe_loads[i]) + 3, &cur, 4) || cur != lx_view_load_patched[i]) {
            return 0;
        }
    }
    unsigned char call6[6], conn5[5];
    if (!gate_read_local(LX(LX_VIEW_COMPUTE_CALL_VA), call6, 6) || memcmp(call6, lx_view_call_patched, 6)) {
        return 0;
    }
    if (!gate_read_local(LX(LX_VIEW_CONNECT_CALL_VA), conn5, 5) || memcmp(conn5, lx_view_connect_patched, 5)) {
        return 0;
    }
    return 1;
}

static int lx_view_check(void) {
    if (!lx_view_installed) {
        return 1;
    }
    if (!lx_view_owned()) {
        lx_view_stage = "site_lost";
        InterlockedIncrement64(&lx_view_failures);
        return 0;
    }
    return 1;
}

/* ---- Split-Attention bubble planner bridge (Linux twin of viewpoints_latch.rs) ---- */

static inline uint32_t lx_view_fold_sector_id(uint64_t key) {
    if (!key) {
        return 0u;
    }
    uint32_t folded = (uint32_t)key ^ (uint32_t)(key >> 32);
    return folded ? folded : 1u;
}

static uint64_t lx_view_entity_sector_rid(const unsigned char *entity) {
    const void *sector_vt = (const void *)LX(LX_VIEW_SECTOR_VTABLE_VA);
    const unsigned char *cur = entity;
    for (unsigned hop = 0; hop < LX_VIEW_CHAIN_DEPTH && cur; hop++) {
        void *vt = NULL;
        if (!gate_read_local(cur, &vt, 8)) {
            break;
        }
        if (vt == sector_vt) {
            uint64_t rid = 0;
            return gate_read_local(cur + 8, &rid, 8) ? rid : 0ULL;
        }
        const unsigned char *parent = NULL;
        if (!gate_read_local(cur + 0x70u, &parent, 8)) {
            break;
        }
        cur = parent;
    }
    return 0ULL;
}

static void lx_view_point_pos(void *obj, float out[3]) {
    out[0] = out[1] = out[2] = 0.0f;
    if (!obj) {
        return;
    }
    void *pose_ptr = NULL;
    if (!gate_read_local((const unsigned char *)obj + LX_VIEW_COMP_POSE, &pose_ptr, 8) || !pose_ptr) {
        return;
    }
    float pos[3] = {0.0f, 0.0f, 0.0f};
    if (!gate_read_local(pose_ptr, pos, sizeof(pos))) {
        return;
    }
    out[0] = isfinite(pos[0]) ? pos[0] : 0.0f;
    out[1] = isfinite(pos[1]) ? pos[1] : 0.0f;
    out[2] = isfinite(pos[2]) ? pos[2] : 0.0f;
}

static void lx_view_satt_apply(uint64_t tick, void **pts, void **zones, uint64_t *ids, unsigned char *slots,
                               unsigned *count) {
#ifdef X4_RUST_BRIDGE
    const uint32_t satt_mode = x4perf_satt_mode();
    const int oos_active = (x4perf_oos_stride_mode() != 0u) || (lx_aib_mode_now() != 0u);
    if ((satt_mode == 0u && !oos_active) || !count || *count == 0u) {
        return;
    }
    const uint32_t local_slot = stats.slot;
    const unsigned total = *count < LX_VIEW_MAX ? *count : LX_VIEW_MAX;
    for (unsigned i = 0; i < LX_VIEW_MAX; i++) {
        if (i >= total) {
            __atomic_store_n(&lx_view_player_sector_rids[i], 0ULL, __ATOMIC_RELAXED);
            __atomic_store_n(&lx_view_player_sector_keys[i], 0ULL, __ATOMIC_RELAXED);
            continue;
        }
        const uint32_t slot = (uint32_t)slots[i];
        if (slot != 0u) {
            const uint64_t sec_rid = lx_view_entity_sector_rid((const unsigned char *)pts[i]);
            unsigned klass = WORLD_KEY_NONE;
            uint64_t sec_key = sec_rid ? world_identity_key(sec_rid, &klass) : 0ULL;
            if (klass == WORLD_KEY_NONE) {
                sec_key = 0ULL;
            }
            __atomic_store_n(&lx_view_player_sector_rids[i], sec_rid, __ATOMIC_RELAXED);
            __atomic_store_n(&lx_view_player_sector_keys[i], sec_key, __ATOMIC_RELAXED);
            const uint32_t sector_id = lx_view_fold_sector_id(sec_key);
            float pos[3] = {0.0f, 0.0f, 0.0f};
            if (satt_mode != 0u) {
                lx_view_point_pos(pts[i], pos);
            }
            x4perf_satt_update_player(slot, sector_id, pos[0], pos[1], pos[2], tick);
        } else {
            __atomic_store_n(&lx_view_player_sector_rids[i], 0ULL, __ATOMIC_RELAXED);
            __atomic_store_n(&lx_view_player_sector_keys[i], 0ULL, __ATOMIC_RELAXED);
        }
    }
    if (satt_mode == 0u || tick < LX_VIEW_SPLIT_SETTLE_TICK || local_slot == 0u) {
        return;
    }
    unsigned write = 0u, would_split = 0u;
    for (unsigned read = 0; read < total; read++) {
        const uint32_t slot = (uint32_t)slots[read];
        const int keep = (slot == local_slot) || (x4perf_satt_in_local_bubble(local_slot, slot) != 0u);
        if (!keep) {
            ++would_split;
        }
        if (satt_mode == 2u && keep) {
            if (write != read) {
                pts[write] = pts[read];
                zones[write] = zones[read];
                ids[write] = ids[read];
                slots[write] = slots[read];
            }
            ++write;
        }
    }
    if (satt_mode == 2u) {
        for (unsigned i = write; i < total; i++) {
            pts[i] = NULL;
            zones[i] = NULL;
            ids[i] = 0ULL;
            slots[i] = 0u;
        }
        *count = write;
    }
    if (would_split) {
        __atomic_fetch_add(&lx_view_satt_would_split, (uint64_t)would_split, __ATOMIC_RELAXED);
    }
#else
    (void)tick;
    (void)pts;
    (void)zones;
    (void)ids;
    (void)slots;
    (void)count;
#endif
}

/* ---- Per-frame latch ---- */

static int lx_view_frame(uint64_t tick) {
    if (!lx_view_installed || !stats.active || GetCurrentThreadId() != ui_thread) {
        return 0;
    }
    void *new_pts[LX_VIEW_MAX];
    void *new_zones[LX_VIEW_MAX];
    uint64_t new_ids[LX_VIEW_MAX];
    unsigned char new_slots[LX_VIEW_MAX];
    unsigned new_n = 0, new_src = 0, new_suits = 0, nobody_mask = 0;

    if (lx_pilot_slot_count > 0) {
        new_src = 1; /* slots */
        for (unsigned i = 0; i < lx_pilot_slot_count && i < LX_VIEW_MAX; i++) {
            if (lx_view_present_mode && (lx_pilot_absent_mask & (1u << i))) {
                ++lx_view_nobody;
                nobody_mask |= 1u << i;
                continue;
            }
            if (!((lx_view_slot_mask >> i) & 1u)) {
                ++lx_view_masked;
                continue;
            }
            void *obj = lx_pilot_slots[i].resolved ? (void *)lx_pilot_slots[i].object : NULL;
            uint64_t want = lx_pilot_slots[i].runtime;
            int suit = 0;
            if (!obj && lx_pdeath_armed && i >= 1u && lx_pdeath_slots[i].state == LX_PDEATH_SUITED &&
                lx_pslots[i + 1u].seated && lx_pslots[i + 1u].ship && lx_pslots[i + 1u].runtime) {
                obj = lx_pslots[i + 1u].ship;
                want = lx_pslots[i + 1u].runtime;
                suit = 1;
            }
            if (!obj) {
                continue;
            }
            uint64_t live_id = 0;
            if (!gate_read_local((unsigned char *)obj + 8, &live_id, 8) || live_id != want) {
                ++lx_view_unreadable;
                continue;
            }
            new_pts[new_n] = obj;
            new_zones[new_n] = lx_view_zone_of(obj);
            new_ids[new_n] = live_id;
            new_slots[new_n] = (unsigned char)(i + 1u);
            if (suit) {
                ++new_suits;
            }
            ++new_n;
        }
    } else {
        void *u = lx_view_live_universe();
        void *player = NULL;
        if (u && gate_read_local((unsigned char *)u + 0x238u, &player, 8) && player) {
            if (!(lx_view_slot_mask & 1u)) {
                ++lx_view_masked;
            } else {
                void *obj = player;
                new_src = 2; /* player */
                if (lx_view_source_mode == LX_VIEW_SRC_SHIP) {
                    void *parent = lx_view_comp_parent(player);
                    void *ship = parent ? lxmc_ancestor(parent, 0x49) : NULL;
                    if (ship) {
                        obj = ship;
                        new_src = 3; /* ship */
                    } else {
                        ++lx_view_ship_misses;
                    }
                }
                uint64_t id = 0;
                if (gate_read_local((unsigned char *)obj + 8, &id, 8) && id) {
                    new_pts[0] = obj;
                    new_zones[0] = lx_view_zone_of(obj);
                    new_ids[0] = id;
                    new_slots[0] = 1u;
                    new_n = 1;
                }
            }
        }
    }

    lx_view_satt_apply(tick, new_pts, new_zones, new_ids, new_slots, &new_n);

    void *old_pts[LX_VIEW_MAX];
    void *old_zones[LX_VIEW_MAX];
    unsigned old_n = 0;
    int changed = 0;

    lx_view_lock_init();
    pthread_mutex_lock(&lx_view_lock);
    old_n = lx_view_latched ? lx_view_count : 0;
    if (old_n) {
        memcpy(old_pts, lx_view_points, old_n * sizeof(void *));
        memcpy(old_zones, lx_view_zones, old_n * sizeof(void *));
    }
    if (!lx_view_latched || old_n != new_n) {
        changed = 1;
    } else {
        for (unsigned i = 0; i < new_n; i++) {
            if (lx_view_ids[i] != new_ids[i] || lx_view_zones[i] != new_zones[i]) {
                changed = 1;
                break;
            }
        }
    }
    memcpy(lx_view_points, new_pts, new_n * sizeof(void *));
    memcpy(lx_view_zones, new_zones, new_n * sizeof(void *));
    memcpy(lx_view_ids, new_ids, new_n * sizeof(uint64_t));
    memcpy(lx_view_slots, new_slots, new_n * sizeof(unsigned char));
    lx_view_count = new_n;
    lx_view_latched = 1;
    lx_view_latched_source = new_src;
    lx_view_suits = new_suits;
    lx_view_nobody_mask = nobody_mask;
    ++lx_view_latches;
    pthread_mutex_unlock(&lx_view_lock);

    if (changed && lx_view_mode == LX_VIEW_PLAYERS) {
        for (unsigned i = 0; i < new_n; i++) {
            lx_view_refresh_chain(new_pts[i]);
        }
        for (unsigned i = 0; i < old_n; i++) {
            int kept = 0;
            for (unsigned j = 0; j < new_n; j++) {
                if (old_zones[i] && old_zones[i] == new_zones[j]) {
                    kept = 1;
                    break;
                }
            }
            if (!kept && old_zones[i]) {
                lx_view_refresh_chain(old_zones[i]);
            }
        }
    }
    return 1;
}

static int lx_view_status(char *out, size_t cap) {
    int fresh = lx_view_tick == stats.issued;
    char ids[LX_VIEW_MAX * 18 + 2] = "-";
    int k = 0;
    for (unsigned i = 0; i < lx_view_count && i < LX_VIEW_MAX; i++) {
        k += snprintf(ids + k, sizeof(ids) - (size_t)k, "%s%llx", i ? "," : "",
                      (unsigned long long)lx_view_ids[i]);
    }
    char levels[LX_VIEW_LEVELS * 21 + 1];
    int m = 0;
    for (unsigned i = 1; i < LX_VIEW_LEVELS; i++) {
        m += snprintf(levels + m, sizeof(levels) - (size_t)m, "%s%llu", i > 1 ? "/" : "",
                      (unsigned long long)(fresh ? lx_view_frame_levels[i] : 0));
    }
    int n = snprintf(
            out, cap,
            "mode=%s armed=%ld installed=%d frame=%llu source=%s viewpoints=%u ids=%s calls=%llu "
            "evaluations=%llu levels=%s differ=%llu total_calls=%llu total_evaluations=%llu "
            "total_differ=%llu first_differ=%llu refreshes=%llu latches=%llu unreadable=%llu "
            "foreign=%lld restored=%d stage=%s failures=%lld triggers=%s:%llu/%llu/%llu/%llu/%llu "
            "blocked=%llu source_mode=%s ship_misses=%llu cutscene=%llu/%llu/%llu/%llu callers=- "
            "callers_other=0 ui=%s:%llu/%llu/%llu/%llu/%llu/%llu ui_blocked=%llu ui_local=%llu "
            "mask=%x masked=%llu sector_moves=0 phantoms=0/0 moves=0 gone=0 point_floor=%llu "
            "connect=%d/%lld/%lld suits=%u present=%d nobody=%x/%llu",
            lx_view_mode == LX_VIEW_PLAYERS   ? "players"
            : lx_view_mode == LX_VIEW_OBSERVE ? "observe"
                                              : "off",
            (long)InterlockedCompareExchange(&lx_view_active, 0, 0), lx_view_installed,
            (unsigned long long)(lx_view_tick == UINT64_MAX ? 0 : lx_view_tick),
            lx_view_latched_source == 1   ? "slots"
            : lx_view_latched_source == 2 ? "player"
            : lx_view_latched_source == 3 ? "ship"
                                          : "none",
            lx_view_count, lx_view_count ? ids : "-",
            (unsigned long long)(fresh ? lx_view_frame_calls : 0),
            (unsigned long long)(fresh ? lx_view_frame_evals : 0), levels,
            (unsigned long long)(fresh ? lx_view_frame_differ : 0), (unsigned long long)lx_view_calls,
            (unsigned long long)lx_view_evals, (unsigned long long)lx_view_differ,
            (unsigned long long)lx_view_first_differ, (unsigned long long)lx_view_refreshes,
            (unsigned long long)lx_view_latches, (unsigned long long)lx_view_unreadable,
            (long long)lx_view_foreign, lx_view_restored, lx_view_stage, (long long)lx_view_failures,
            lx_view_trigger_mode == LX_VIEW_TRIG_BLOCK     ? "block"
            : lx_view_trigger_mode == LX_VIEW_TRIG_OBSERVE ? "observe"
                                                           : "off",
            (unsigned long long)lx_view_trigger_counts[0], (unsigned long long)lx_view_trigger_counts[1],
            (unsigned long long)lx_view_trigger_counts[2], (unsigned long long)lx_view_trigger_counts[3],
            (unsigned long long)lx_view_trigger_counts[4], (unsigned long long)lx_view_trigger_blocked,
            lx_view_source_mode == LX_VIEW_SRC_SHIP ? "ship" : "player",
            (unsigned long long)lx_view_ship_misses, (unsigned long long)lx_view_trigger_counts[5],
            (unsigned long long)lx_view_trigger_counts[6], (unsigned long long)lx_view_trigger_counts[7],
            (unsigned long long)lx_view_trigger_counts[8],
            lx_view_ui_mode == LX_VIEW_UI_BLOCK     ? "block"
            : lx_view_ui_mode == LX_VIEW_UI_OBSERVE ? "observe"
                                                    : "off",
            (unsigned long long)lx_view_ui_counts[0], (unsigned long long)lx_view_ui_counts[1],
            (unsigned long long)lx_view_ui_counts[2], (unsigned long long)lx_view_ui_counts[3],
            (unsigned long long)lx_view_ui_counts[4], (unsigned long long)lx_view_ui_counts[5],
            (unsigned long long)lx_view_ui_blocked, (unsigned long long)lx_view_ui_local, lx_view_slot_mask,
            (unsigned long long)lx_view_masked, (unsigned long long)lx_view_point_floors, lx_view_connect_on,
            (long long)lx_view_connect_raises, (long long)lx_view_connect_calls, lx_view_suits,
            lx_view_present_mode, lx_view_nobody_mask, (unsigned long long)lx_view_nobody);
#ifdef X4_RUST_BRIDGE
    if (n > 0 && (size_t)n < cap && x4perf_satt_mode() != 0u) {
        int extra = snprintf(out + n, cap - (size_t)n, " satt_would_split=%llu",
                             (unsigned long long)__atomic_load_n(&lx_view_satt_would_split, __ATOMIC_RELAXED));
        if (extra > 0 && (size_t)(n + extra) < cap) {
            n += extra;
        }
    }
#endif
    return n > 0 && (size_t)n < cap ? n : 0;
}

/* ---- Lua methods ---- */

static int lua_view_points(lua_State *L) {
    size_t len = 0;
    const char *s = p_lua_tolstring(L, 1, &len);
    int m = (s && len == 7 && !memcmp(s, "players", 7))   ? LX_VIEW_PLAYERS
            : (s && len == 7 && !memcmp(s, "observe", 7)) ? LX_VIEW_OBSERVE
                                                          : LX_VIEW_OFF;
    p_lua_pushnumber(L, accept_ui() && m != LX_VIEW_OFF && lx_view_arm(m) ? 1 : 0);
    return 1;
}

static int lua_view_points_frame(lua_State *L) {
    double tick = p_lua_tonumber(L, 1);
    p_lua_pushnumber(L, accept_ui() && isfinite(tick) && tick >= 1.0 && floor(tick) == tick &&
                                lx_view_frame((uint64_t)tick)
                                ? 1
                                : 0);
    return 1;
}

static int lua_view_points_rows(lua_State *L) {
    int ok = accept_ui() && lx_view_installed;
    if (ok) {
        lx_view_rows_armed = 1;
    }
    p_lua_pushnumber(L, ok ? 1 : 0);
    return 1;
}

static int lua_view_points_row(lua_State *L) {
    double idx = p_lua_tonumber(L, 1);
    char out[256];
    int n = 0;
    if (accept_ui() && isfinite(idx) && idx >= 0.0 && floor(idx) == idx &&
        (uint64_t)idx < lx_view_rows_count) {
        uint64_t i = (uint64_t)idx;
        if (lx_view_rows_count > LX_VIEW_ROWS && i < lx_view_rows_count - LX_VIEW_ROWS) {
            n = snprintf(out, sizeof(out), "index=%llu evicted=1", (unsigned long long)i);
        } else {
            lx_view_row_t r = lx_view_rows_ring[i % LX_VIEW_ROWS];
            n = snprintf(out, sizeof(out), "index=%llu tick=%llu id=%llx eval=%d camera=%d cur=%d caller=%x",
                         (unsigned long long)i, (unsigned long long)r.tick, (unsigned long long)r.id,
                         r.evaluated, r.camera, r.current, r.caller);
        }
    }
    if (n > 0 && (size_t)n < sizeof(out)) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

static int lua_view_points_triggers(lua_State *L) {
    size_t len = 0;
    const char *s = p_lua_tolstring(L, 1, &len);
    int m = (s && len == 5 && !memcmp(s, "block", 5))     ? LX_VIEW_TRIG_BLOCK
            : (s && len == 7 && !memcmp(s, "observe", 7)) ? LX_VIEW_TRIG_OBSERVE
                                                          : LX_VIEW_TRIG_OFF;
    int ok = 0;
    if (accept_ui() && m != LX_VIEW_TRIG_OFF) {
        if (lx_view_trigger_mode) {
            ok = lx_view_trigger_mode == m;
        } else if (lx_view_installed && !stats.issued && lx_view_trigger_sites_ok()) {
            memset(lx_view_trigger_counts, 0, sizeof(lx_view_trigger_counts));
            lx_view_trigger_blocked = 0;
            lx_view_trigger_mode = m;
            ok = 1;
        }
    }
    p_lua_pushnumber(L, ok);
    return 1;
}

static int lua_view_points_ui(lua_State *L) {
    size_t len = 0;
    const char *s = p_lua_tolstring(L, 1, &len);
    int m = (s && len == 5 && !memcmp(s, "block", 5))     ? LX_VIEW_UI_BLOCK
            : (s && len == 7 && !memcmp(s, "observe", 7)) ? LX_VIEW_UI_OBSERVE
                                                          : LX_VIEW_UI_OFF;
    int ok = 0;
    if (accept_ui() && m != LX_VIEW_UI_OFF) {
        if (lx_view_ui_mode) {
            ok = lx_view_ui_mode == m;
        } else if (lx_view_installed && !stats.issued) {
            memset(lx_view_ui_counts, 0, sizeof(lx_view_ui_counts));
            lx_view_ui_blocked = lx_view_ui_local = 0;
            lx_view_ui_mode = m;
            ok = 1;
        }
    }
    p_lua_pushnumber(L, ok);
    return 1;
}

static int lua_view_points_source(lua_State *L) {
    size_t len = 0;
    const char *s = p_lua_tolstring(L, 1, &len);
    int m = (s && len == 6 && !memcmp(s, "player", 6)) ? LX_VIEW_SRC_PLAYER
            : (s && len == 4 && !memcmp(s, "ship", 4)) ? LX_VIEW_SRC_SHIP
                                                       : -1;
    int ok = 0;
    if (accept_ui() && m >= 0) {
        if (stats.issued) {
            ok = lx_view_source_armed && lx_view_source_mode == m;
        } else {
            lx_view_source_mode = m;
            lx_view_source_armed = 1;
            lx_view_ship_misses = 0;
            ok = 1;
        }
    }
    p_lua_pushnumber(L, ok);
    return 1;
}

static int lua_view_points_mask(lua_State *L) {
    double mask = p_lua_tonumber(L, 1);
    int ok = accept_ui() && lx_view_installed && lx_view_mode == LX_VIEW_PLAYERS && !stats.issued &&
             isfinite(mask) && mask >= 0.0 && mask <= (double)LX_VIEW_MASK_ALL && floor(mask) == mask;
    if (ok) {
        lx_view_slot_mask = (unsigned)mask;
        lx_view_masked = 0;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}

static int lua_view_present(lua_State *L) {
    double mode = p_lua_tonumber(L, 1);
    int ok = accept_ui() && lx_view_installed && lx_view_mode == LX_VIEW_PLAYERS && !stats.issued &&
             (mode == 0.0 || mode == 1.0 || mode == 2.0);
    if (ok) {
        lx_view_present_mode = (int)mode;
        lx_view_nobody = 0;
        lx_view_nobody_mask = 0;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}

static int lua_view_points_status(lua_State *L) {
    char out[2048];
    int n = accept_ui() ? lx_view_status(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

static int lua_view_points_max(lua_State *L) {
    p_lua_pushnumber(L, LX_VIEW_MAX);
    return 1;
}
