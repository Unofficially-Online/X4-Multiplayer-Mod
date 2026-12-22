/* Gate sweep on Native Linux ELF64 (611726 & 634655): the Linux twin of
 * determinism/navigation/gate_sweep.h (native_gate_gate_sweep).
 * Sweeps latched player ships across jumpgate & accelerator trigger discs between 30 Hz physics steps
 * and hands missed crossings to U::Gate::OnTrigger 3 ticks later in (gate_id, ship_id) order.
 *
 * Verified ELF64 611726 sites (all mapped in build_table_linux.h for 634655):
 *   U::Gate vtable = 0x3cd0d88 (delta 0):
 *     - update slot  +0x1558 (0x3cd22e0) -> 0x15f8300 (delta +256)
 *     - trigger slot +0x21f0 (0x3cd2f78) -> 0x1615ea0 (delta +256)
 *   Macro name on Linux: gate+0x60 -> macro, libstdc++ std::string at macro+0x20 (+0x20 ptr, +0x28 len).
 *
 * Stop reason 229 on slot tampering. Included by gate_linux.c after gate_ship_bodies.h. */

#define LX_GSW_STOP_REASON 229u
#define LX_GSW_VTABLE_VA 0x3cd0d88u
#define LX_GSW_UPDATE_SLOT_VA (LX_GSW_VTABLE_VA + 0x1558u)
#define LX_GSW_TRIGGER_SLOT_VA (LX_GSW_VTABLE_VA + 0x21f0u)
#define LX_GSW_UPDATE_VA 0x15f8300u
#define LX_GSW_TRIGGER_VA 0x1615ea0u
#define LX_GSW_ENTRIES 128u
#define LX_GSW_DELAY 3u
#define LX_GSW_GAP 5u
#define LX_GSW_NEAR 4000.0f

typedef void (*lx_gsw_update_fn)(void *);
typedef void (*lx_gsw_trigger_fn)(void *, void *);

typedef struct {
    int used, pending, taken, touched;
    signed char side;
    uint64_t gate_id, ship_id, tick, noted;
    void *gate, *ship;
    float x, y, z;
} lx_gsw_entry;

static const struct {
    const char *macro;
    float radius, half;
} lx_gsw_discs[] = {
        {"props_gates_orb_accelerator_01_macro", 1577.0f, 25.0f},
        {"props_gates_orb_accelerator_02_macro", 1577.0f, 25.0f},
        {"props_ter_accelerator_01_macro", 1577.0f, 25.0f},
        {"props_gates_anc_gate_macro", 1761.0f, 26.28f},
        {"props_gates_anc_gate_anim_macro", 1761.0f, 26.28f},
        {"props_ter_gate_01_macro", 1761.0f, 26.28f},
};
#define LX_GSW_DISCS (sizeof(lx_gsw_discs) / sizeof(*lx_gsw_discs))

static pthread_mutex_t lx_gsw_lock = PTHREAD_MUTEX_INITIALIZER;
static lx_gsw_entry lx_gsw_entries[LX_GSW_ENTRIES];
static int lx_gsw_armed, lx_gsw_installed;
static const char *lx_gsw_why = "-", *lx_gsw_check_why = "-";
static volatile LONG64 lx_gsw_updates, lx_gsw_crossings, lx_gsw_taken, lx_gsw_fired, lx_gsw_left;
static lx_gsw_update_fn lx_gsw_update_native;
static lx_gsw_trigger_fn lx_gsw_trigger_native;

/* Test overrides */
static lxmc_gtr_fn lx_gsw_gtr_override;
static int (*lx_gsw_disc_override)(void *, float *, float *);
static int (*lx_gsw_is_class_override)(void *, int);
static void *(*lx_gsw_sector_override)(void *);

static int lx_gsw_is_class(void *comp, int cls) {
    if (lx_gsw_is_class_override) {
        return lx_gsw_is_class_override(comp, cls);
    }
    void **vtable = NULL;
    lxmc_is_class_fn fn = NULL;
    if (!comp || !gate_read_local(comp, &vtable, 8) || !vtable ||
        !gate_read_local((unsigned char *)vtable + 0x11e8u, &fn, 8) || !fn) {
        return 0;
    }
    return fn(comp, cls) != 0;
}

static void *lx_gsw_sector_of(void *comp) {
    if (lx_gsw_sector_override) {
        return lx_gsw_sector_override(comp);
    }
    unsigned char *a = (unsigned char *)comp;
    for (unsigned d = 0; a && d < 24u; d++) {
        if (lx_gsw_is_class(a, 0x58)) {
            return a;
        }
        if (!gate_read_local(a + 0x70u, &a, 8)) {
            return NULL;
        }
    }
    return NULL;
}

/* libstdc++ std::string at macro + 0x20: char* at +0x20, size_t len at +0x28. */
static int lx_gsw_disc(void *gate, float *radius, float *half) {
    if (lx_gsw_disc_override) {
        return lx_gsw_disc_override(gate, radius, half);
    }
    unsigned char *macro = NULL;
    const char *ptr = NULL;
    uint64_t len = 0;
    char name[64];
    if (!gate || !gate_read_local((unsigned char *)gate + 0x60u, &macro, 8) || !macro ||
        !gate_read_local(macro + 0x20u, &ptr, 8) || !gate_read_local(macro + 0x28u, &len, 8) || !ptr ||
        !len || len >= sizeof(name) || !gate_read_local(ptr, name, (size_t)len)) {
        return 0;
    }
    name[len] = 0;
    for (unsigned i = 0; i < LX_GSW_DISCS; i++) {
        if (!strcmp(name, lx_gsw_discs[i].macro)) {
            *radius = lx_gsw_discs[i].radius;
            *half = lx_gsw_discs[i].half;
            return 1;
        }
    }
    return 0;
}

static lx_gsw_entry *lx_gsw_find(uint64_t gate_id, uint64_t ship_id, uint64_t tick, int make) {
    lx_gsw_entry *free_one = NULL, *oldest = NULL;
    for (unsigned i = 0; i < LX_GSW_ENTRIES; i++) {
        lx_gsw_entry *e = &lx_gsw_entries[i];
        if (e->used && e->gate_id == gate_id && e->ship_id == ship_id) {
            return e;
        }
        if (!e->used) {
            if (!free_one) {
                free_one = e;
            }
        } else if (!e->pending && (!oldest || e->tick < oldest->tick)) {
            oldest = e;
        }
    }
    if (!make) {
        return NULL;
    }
    lx_gsw_entry *e = free_one ? free_one : oldest;
    if (!e) {
        return NULL;
    }
    memset(e, 0, sizeof(*e));
    e->used = 1;
    e->gate_id = gate_id;
    e->ship_id = ship_id;
    e->tick = tick;
    return e;
}

static void lx_gsw_sweep(void *gate) {
    float radius = 0, half = 0;
    uint64_t gate_id = 0;
    if (!gate || !lx_gsw_disc(gate, &radius, &half) ||
        !gate_read_local((unsigned char *)gate + 8, &gate_id, 8)) {
        return;
    }
    if (lx_view_mode != LX_VIEW_PLAYERS || !InterlockedCompareExchange(&lx_view_active, 0, 0) ||
        !lx_view_latched) {
        return;
    }
    unsigned char *tls = gate_tls_self();
    double *now = tls ? gate_tls_time(tls) : NULL;
    if (!now) {
        return;
    }
    const uint64_t tick = stats.issued;
    const unsigned count = lx_view_count < LX_VIEW_MAX ? lx_view_count : LX_VIEW_MAX;
    InterlockedIncrement64(&lx_gsw_updates);
    for (unsigned i = 0; i < count; i++) {
        unsigned char *ship = (unsigned char *)lx_view_points[i];
        uint64_t id = 0;
        if (!ship || !gate_read_local(ship + 8, &id, 8) || id != lx_view_ids[i] ||
            !lx_gsw_is_class(ship, 0x49)) {
            continue;
        }
        float m[16] __attribute__((aligned(16))) = {0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
        (lx_gsw_gtr_override ? lx_gsw_gtr_override : (lxmc_gtr_fn)(void *)LX(LX_WR_GTRT_VA))(ship, m, *now,
                                                                                             gate, 0);
        const float x = m[0], y = m[1], z = m[2];
        if (!(fabsf(x) < LX_GSW_NEAR && fabsf(y) < LX_GSW_NEAR && fabsf(z) < LX_GSW_NEAR)) {
            continue;
        }
        const int cur = z > half ? 1 : z < -half ? -1 : 0;
        pthread_mutex_lock(&lx_gsw_lock);
        lx_gsw_entry *e = lx_gsw_find(gate_id, id, tick, 1);
        if (e) {
            if (!e->tick || tick <= e->tick || tick - e->tick > LX_GSW_GAP) {
                e->side = 0;
                e->touched = 0;
            }
            if (cur) {
                if (e->side && cur != e->side && !e->pending) {
                    const float t = e->z / (e->z - z), cx = e->x + t * (x - e->x),
                                cy = e->y + t * (y - e->y);
                    if (cx * cx + cy * cy <= radius * radius) {
                        e->pending = 1;
                        e->taken = e->touched;
                        e->noted = tick;
                        e->gate = gate;
                        e->ship = ship;
                        InterlockedIncrement64(&lx_gsw_crossings);
                        if (e->taken) {
                            InterlockedIncrement64(&lx_gsw_taken);
                        }
                    }
                }
                e->side = (signed char)cur;
                e->x = x;
                e->y = y;
                e->z = z;
                e->touched = 0;
            }
            e->tick = tick;
        }
        pthread_mutex_unlock(&lx_gsw_lock);
    }
}

static void lx_gsw_update(void *gate) {
    lx_gsw_update_native(gate);
    if (lx_gsw_installed) {
        lx_gsw_sweep(gate);
    }
}

static void lx_gsw_trigger(void *gate, void *object) {
    lx_gsw_trigger_native(gate, object);
    uint64_t gate_id = 0;
    if (!lx_gsw_installed || !gate || !object || !gate_read_local((unsigned char *)gate + 8, &gate_id, 8)) {
        return;
    }
    pthread_mutex_lock(&lx_gsw_lock);
    for (unsigned i = 0; i < LX_GSW_ENTRIES; i++) {
        lx_gsw_entry *e = &lx_gsw_entries[i];
        if (!e->used || e->gate_id != gate_id) {
            continue;
        }
        unsigned char *a = (unsigned char *)object;
        for (unsigned d = 0; a && d < 8u; d++) {
            uint64_t id = 0;
            if (gate_read_local(a + 8, &id, 8) && id == e->ship_id) {
                if (e->pending && !e->taken) {
                    InterlockedIncrement64(&lx_gsw_taken);
                    e->taken = 1;
                }
                e->touched = 1;
                break;
            }
            if (!gate_read_local(a + 0x70u, &a, 8)) {
                break;
            }
        }
    }
    pthread_mutex_unlock(&lx_gsw_lock);
}

static void lx_gsw_tick(void) {
    if (!lx_gsw_installed) {
        return;
    }
    const uint64_t tick = stats.issued;
    for (;;) {
        lx_gsw_entry *next = NULL;
        pthread_mutex_lock(&lx_gsw_lock);
        for (unsigned i = 0; i < LX_GSW_ENTRIES; i++) {
            lx_gsw_entry *e = &lx_gsw_entries[i];
            if (!e->used || !e->pending || tick < e->noted + LX_GSW_DELAY) {
                continue;
            }
            if (!next || e->gate_id < next->gate_id ||
                (e->gate_id == next->gate_id && e->ship_id < next->ship_id)) {
                next = e;
            }
        }
        void *gate = NULL, *ship = NULL;
        uint64_t ship_id = 0, gate_id = 0;
        int taken = 0, stale = 0;
        if (next) {
            gate = next->gate;
            ship = next->ship;
            ship_id = next->ship_id;
            gate_id = next->gate_id;
            taken = next->taken;
            stale = tick > next->noted + LX_GSW_DELAY + LX_GSW_GAP;
            next->pending = 0;
            next->taken = 0;
        }
        pthread_mutex_unlock(&lx_gsw_lock);
        if (!next) {
            break;
        }
        if (taken) {
            continue;
        }
        uint64_t now_ship = 0, now_gate = 0;
        if (stale || !gate_read_local((unsigned char *)ship + 8, &now_ship, 8) || now_ship != ship_id ||
            !gate_read_local((unsigned char *)gate + 8, &now_gate, 8) || now_gate != gate_id ||
            lx_gsw_sector_of(ship) != lx_gsw_sector_of(gate)) {
            InterlockedIncrement64(&lx_gsw_left);
            continue;
        }
        InterlockedIncrement64(&lx_gsw_fired);
        lx_gsw_trigger_native(gate, ship);
    }
}

static int lx_gsw_slot_swap(uint32_t slot_va, void *expected, void *value) {
    unsigned char *slot = LX(slot_va);
    uintptr_t page_base = (uintptr_t)slot & ~(uintptr_t)(GATE_PAGE - 1u);
    if (mprotect((void *)page_base, GATE_PAGE, PROT_READ | PROT_WRITE)) {
        return 0;
    }
    void *cur = expected;
    int ok = __atomic_compare_exchange_n((void **)slot, &cur, value, 0, __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST);
    mprotect((void *)page_base, GATE_PAGE, PROT_READ);
    return ok;
}

static int lx_gsw_pins(void) {
    void *u = NULL, *t = NULL;
    unsigned char uh[12], th[12];
    static const unsigned char u0[4] = {0x55, 0x48, 0x8d, 0x15}, u8[4] = {0x53, 0x48, 0x89, 0xfb};
    static const unsigned char t0[4] = {0x55, 0x4c, 0x8d, 0x05}, t8[4] = {0x48, 0x89, 0xfd, 0xba};
    return gate_read_local(LX(LX_GSW_UPDATE_SLOT_VA), &u, 8) && u == LX(LX_GSW_UPDATE_VA) &&
           gate_read_local(LX(LX_GSW_TRIGGER_SLOT_VA), &t, 8) && t == LX(LX_GSW_TRIGGER_VA) &&
           gate_read_local(LX(LX_GSW_UPDATE_VA), uh, 12) && !memcmp(uh, u0, 4) && !memcmp(uh + 8, u8, 4) &&
           gate_read_local(LX(LX_GSW_TRIGGER_VA), th, 12) && !memcmp(th, t0, 4) && !memcmp(th + 8, t8, 4);
}

static void lx_gsw_restore(void) {
    if (!lx_gsw_installed) {
        return;
    }
    lx_gsw_installed = 0;
    if (!lx_gsw_slot_swap(LX_GSW_TRIGGER_SLOT_VA, (void *)lx_gsw_trigger, (void *)lx_gsw_trigger_native)) {
        lx_gsw_why = "restore";
    }
    if (!lx_gsw_slot_swap(LX_GSW_UPDATE_SLOT_VA, (void *)lx_gsw_update, (void *)lx_gsw_update_native)) {
        lx_gsw_why = "restore";
    }
}

static int lx_gsw_arm(void) {
    if (lx_gsw_installed) {
        return stats.active != 0;
    }
    if (!stats.active || (boot_mode && boot_phase) || stats.issued || GetCurrentThreadId() != ui_thread) {
        lx_gsw_why = "late";
        return 0;
    }
    if (!lx_gsw_pins()) {
        lx_gsw_why = "pins";
        return 0;
    }
    memset(lx_gsw_entries, 0, sizeof(lx_gsw_entries));
    lx_gsw_updates = lx_gsw_crossings = lx_gsw_taken = lx_gsw_fired = lx_gsw_left = 0;
    lx_gsw_update_native = (lx_gsw_update_fn)(void *)LX(LX_GSW_UPDATE_VA);
    lx_gsw_trigger_native = (lx_gsw_trigger_fn)(void *)LX(LX_GSW_TRIGGER_VA);
    lx_gsw_installed = 1;
    if (!lx_gsw_slot_swap(LX_GSW_UPDATE_SLOT_VA, (void *)lx_gsw_update_native, (void *)lx_gsw_update)) {
        lx_gsw_installed = 0;
        lx_gsw_why = "entry";
        return 0;
    }
    if (!lx_gsw_slot_swap(LX_GSW_TRIGGER_SLOT_VA, (void *)lx_gsw_trigger_native, (void *)lx_gsw_trigger)) {
        lx_gsw_slot_swap(LX_GSW_UPDATE_SLOT_VA, (void *)lx_gsw_update, (void *)lx_gsw_update_native);
        lx_gsw_installed = 0;
        lx_gsw_why = "entry";
        return 0;
    }
    lx_gsw_armed = 1;
    lx_gsw_why = "-";
    lx_gsw_check_why = "-";
    return 1;
}

static int lx_gsw_check(void) {
    if (!lx_gsw_installed) {
        return 1;
    }
    void *u = NULL, *t = NULL;
    if (gate_read_local(LX(LX_GSW_UPDATE_SLOT_VA), &u, 8) && u == (void *)lx_gsw_update &&
        gate_read_local(LX(LX_GSW_TRIGGER_SLOT_VA), &t, 8) && t == (void *)lx_gsw_trigger) {
        return 1;
    }
    lx_gsw_check_why = "entry_lost";
    return 0;
}

static int lx_gsw_status(char *out, size_t cap) {
    int n = snprintf(out, cap, "installed=%d updates=%lld crossings=%lld taken=%lld fired=%lld left=%lld why=%s check=%s",
                     lx_gsw_installed, (long long)lx_gsw_updates, (long long)lx_gsw_crossings,
                     (long long)lx_gsw_taken, (long long)lx_gsw_fired, (long long)lx_gsw_left,
                     lx_gsw_why, lx_gsw_check_why);
    return n > 0 && (size_t)n < cap ? n : 0;
}

static int lua_gate_sweep(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() && lx_gsw_arm() ? 1 : 0);
    return 1;
}

static int lua_gate_sweep_status(lua_State *L) {
    char out[256];
    int n = accept_ui() ? lx_gsw_status(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
