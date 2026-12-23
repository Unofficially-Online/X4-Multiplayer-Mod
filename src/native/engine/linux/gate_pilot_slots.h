/* Multi-player slots and virtual player state on native Linux ELF64 (611726 & 634655):
 * the Linux twin of players/slots/virtual_players.h and players/slots/pilot_slots.h.
 * Included by gate_linux.c only, after gate_world.h.
 *
 * Verified ELF64 611726 RVAs & layouts (translated through LX() / X4P() for 634655):
 *   g_Universe                 0x3db6948 (player singleton at +0x238; Windows +0x230)
 *   g_PlayerNone               0x3db6c00 (Windows 0x3d196d8)
 *   U::Player vtable           0x3b5f7a0 (allocated size 0x8a7e0; ctor 0x13855a0)
 *   U::ComponentFactory::Create 0x11a2560 (Windows 0x8e0250; Player alloc case 0x11a74f0)
 *   Out reference helper       0xc5df40  (Windows 0x47e7b0; refs +0x40, state +0x44)
 *   U::Player fields           macro +0x60, parent +0x70, controlled vector +0x308,
 *                              assist/activity +0x6a9c, control position +0x6ab8, soft target +0x6dd0
 *   U::Component IsClass slot  574 (+0x11f0)
 *   GetOccupiedPlayerController 0x1dd19d0 (no args, reads g_Universe; Windows 0x9fc550)
 *   U::PlayerController vtable 0x3b7c208 (79 slots; +7 shift vs Windows 71 slots):
 *     slot 13 (+0x68) 0x1659010 (Windows vfunc6  0xd8a680)
 *     slot 14 (+0x70) 0x165a190 (Windows vfunc7  0xd8b3e0)
 *     slot 17 (+0x88) 0x165a910 (Windows vfunc10 0xd8b790)
 *     slot 20 (+0xa0) 0x16503b0 (Windows vfunc13/14 throttle)
 *     slot 40 (+0x140) 0x1672370 (Windows vfunc33 upkeep 0xd97e80)
 *     slot 41 (+0x148) 0x1670b30 (Windows vfunc34 environment 0xd98e50)
 *     slot 42 (+0x150) 0x165dc20 (Windows vfunc35 owner 0xd9cdb0)
 *     slot 43 (+0x158) 0x1653840 (Windows vfunc36 change 0xd98de0)
 *     slot 56 (+0x1c0) 0x1653f40 (Windows vfunc49 assist 0xd9bf70)
 *     slot 57 (+0x1c8) 0x164cd40 (Windows vfunc50 agent_mode 0xd9c020)
 *   UniverseFrameUpdate call   0xfeb555 -> PlayerController::Update 0x166d020 (16B window 0xfeb550)
 *   Defensible::TakeControl    0x17a34f0 (slot 1089 +0x2208; Windows slot 1074 0x4ed040)
 *   Ship::ReleaseControl       0x12bafe0 (slot 1090 +0x2210; Windows slot 1075 0x7e1f10)
 *   Player bank (0x278 bytes)  0x3d8d9a0 (exact +0xe42280 delta from Windows 0x2f4b720; reset 0x165b070)
 *   Environment block          0x3e4cdc0 (0x18 bytes; environment_zone pointer at 0x3e4cdd8)
 *   Triggers / fire_locks      0x3e5b29c (4 bytes triggers, +4 fire_locks 0x3e5b2a0)
 *   Reentry guard              0x3ee9b40 (Windows 0x38f4db4)
 *   Steering saved             0x3ee2dc8 (direct 0x3ee2dc8, steer 0x3ee2dc9) */

#define LX_PLAYER_NONE_VA 0x3db6c00u
#define LX_PLAYER_SINGLETON 0x238u
#define LX_PLAYER_VTABLE 0x3b5f7a0u
#define LX_PLAYER_SIZE 0x8a7e0u
#define LX_PLAYER_CTOR_VA 0x13855a0u
#define LX_PLAYER_ALLOC_CASE_VA 0x11a74f0u
#define LX_PLAYER_ALLOC_FN_VA 0x1a448b0u
#define LX_OUT_REF_VA 0xc5df40u
#define LX_COMP_FACTORY_VA 0x11a2560u
#define LX_GET_OCCUPIED_PC_VA 0x1dd19d0u
#define LX_PC_VTABLE 0x3b7c208u
#define LX_PC_VT_SLOTS 79u
#define LX_PC_UPDATE_VA 0x166d020u
#define LX_PC_UPDATE_CALL_VA 0xfeb555u
#define LX_PC_UPDATE_WINDOW_VA 0xfeb550u
#define LX_PC_UPDATE_SITE_VA 0xfeb527u
#define LX_PC_BANK_VA 0x3d8d9a0u
#define LX_PC_BANK_RESET_VA 0x165b070u
#define LX_PC_ENV_VA 0x3e4cdc0u
#define LX_PC_ENV_ZONE_VA 0x3e4cdd8u
#define LX_PC_TRIGGERS_VA 0x3e5b29cu
#define LX_PC_FIRE_LOCKS_VA 0x3e5b2a0u
#define LX_PC_REENTRY_VA 0x3ee9b40u
#define LX_PC_STEER_SAVED_VA 0x3ee2dc8u
#define LX_PC_FIRE_AT_CURSOR_VA 0x3d8e081u
#define LX_TAKE_CONTROL_VA 0x17a34f0u
#define LX_RELEASE_CONTROL_VA 0x12bafe0u
#define LX_TAKE_CONTROL_SLOT 1089u
#define LX_RELEASE_CONTROL_SLOT 1090u
#define LX_DOCK_CTRL_VTABLE 0x3b8c1a8u
#define LX_UNDOCK_CTRL_VTABLE 0x3b4bcb8u
#define LX_HIGHWAY_CTRL_VTABLE 0x3b7b240u
#define LX_SHIP_SHOULD_COCKPIT_VA 0x129a860u
#define LX_SHIP_COCKPIT_STUB_OFF 0x20u
#define LX_SHIP_COCKPIT_SITES 4u

/* Verified U::Component / U::Player field offsets on ELF64 611726. */
#define LX_COMP_ID 0x8u
#define LX_COMP_REFS 0x40u
#define LX_COMP_STATE 0x44u
#define LX_COMP_MACRO 0x60u
#define LX_COMP_PARENT 0x70u
#define LX_COMP_IS_CLASS_SLOT 574u /* +0x11f0 */
#define LX_PLAYER_VECTOR 0x308u
#define LX_PLAYER_ASSIST 0x6a9cu
#define LX_PLAYER_POSITION 0x6ab8u
#define LX_PLAYER_SOFT_TARGET 0x6dd0u
#define LX_PLAYER_CLASS 0x4c
#define LX_PSLOT_VEC_MAX 16u
#define LX_PSLOT_STOP_REASON 161u

#define LX_VPL_SLOTS_MAX 8u
#define LX_VPL_STORES (LX_VPL_SLOTS_MAX + 1u)
#define LX_VPL_BLOCK_MAX 0x600u

enum {
    LX_VPL_SIM = 1,
    LX_VPL_DEVICE = 2,
    LX_VPL_LOCAL = 3,
    LX_VPL_OPTION = 4,
    LX_VPL_SHARED = 5
};
enum {
    LX_VPL_BASE_IMAGE = 0,
    LX_VPL_BASE_PLAYER = 1
};
#define LX_PSLOT_CLASSES ((1u << LX_VPL_SIM) | (1u << LX_VPL_DEVICE) | (1u << LX_VPL_LOCAL))

typedef struct {
    unsigned char base, cls;
    unsigned offset, size;
    const char *name;
    unsigned char pointer;
} lx_vpl_region;

/* Complete Linux player state region table (all globals mapped via LX() = X4P(va - LX_IMAGE_BASE)). */
static const lx_vpl_region lx_vpl_regions[] = {
        {LX_VPL_BASE_IMAGE, LX_VPL_DEVICE, 0x3d8d9a0u, 0x30u, "bank_device_rot", 0},
        {LX_VPL_BASE_IMAGE, LX_VPL_SIM, 0x3d8d9d0u, 0x20u, "bank_rot_throttle", 0},
        {LX_VPL_BASE_IMAGE, LX_VPL_DEVICE, 0x3d8d9f0u, 0x14u, "bank_device_throttle", 0},
        {LX_VPL_BASE_IMAGE, LX_VPL_SIM, 0x3d8da04u, 0x1u, "bank_bound", 0},
        {LX_VPL_BASE_IMAGE, LX_VPL_DEVICE, 0x3d8da05u, 0x1u, "bank_invert_throttle", 0},
        {LX_VPL_BASE_IMAGE, LX_VPL_SIM, 0x3d8da06u, 0x1u, "bank_match_speed", 0},
        {LX_VPL_BASE_IMAGE, LX_VPL_DEVICE, 0x3d8da07u, 0x1u, "bank_steering_mode", 0},
        {LX_VPL_BASE_IMAGE, LX_VPL_SIM, 0x3d8da08u, 0xcu, "bank_linear", 0},
        {LX_VPL_BASE_IMAGE, LX_VPL_DEVICE, 0x3d8da14u, 0x3cu, "bank_device_linear", 0},
        {LX_VPL_BASE_IMAGE, LX_VPL_SIM, 0x3d8da50u, 0x10u, "bank_stop_autopilot", 0},
        {LX_VPL_BASE_IMAGE, LX_VPL_LOCAL, 0x3d8da60u, 0x8u, "bank_controls_share", 0},
        {LX_VPL_BASE_IMAGE, LX_VPL_DEVICE, 0x3d8da68u, 0x40u, "bank_device_keys", 0},
        {LX_VPL_BASE_IMAGE, LX_VPL_SIM, 0x3d8daa8u, 0x1u, "bank_flight_control", 0},
        {LX_VPL_BASE_IMAGE, LX_VPL_LOCAL, 0x3d8daa9u, 0x1u, "bank_contexts", 0},
        {LX_VPL_BASE_IMAGE, LX_VPL_SIM, 0x3d8daaau, 0x16eu, "bank_controller_state", 0},
        {LX_VPL_BASE_IMAGE, LX_VPL_SIM, LX_PC_FIRE_AT_CURSOR_VA, 0x1u, "fire_at_cursor", 0},
        {LX_VPL_BASE_IMAGE, LX_VPL_SIM, LX_PC_TRIGGERS_VA, 0x4u, "triggers", 0},
        {LX_VPL_BASE_IMAGE, LX_VPL_SHARED, LX_PC_FIRE_LOCKS_VA, 0x2u, "fire_locks", 0},
        {LX_VPL_BASE_IMAGE, LX_VPL_DEVICE, LX_PC_STEER_SAVED_VA, 0x2u, "steering_saved", 0},
        {LX_VPL_BASE_IMAGE, LX_VPL_SIM, LX_PC_ENV_VA, 0x18u, "environment", 0},
        {LX_VPL_BASE_IMAGE, LX_VPL_SIM, LX_PC_ENV_ZONE_VA, 0x8u, "environment_zone", 1},
        {LX_VPL_BASE_PLAYER, LX_VPL_SIM, LX_PLAYER_ASSIST, 0xcu, "player_assist_activity", 0},
};
#define LX_VPL_REGION_COUNT (sizeof(lx_vpl_regions) / sizeof(*lx_vpl_regions))

typedef struct {
    unsigned char data[LX_VPL_BLOCK_MAX];
    unsigned length;
    int valid;
} lx_vpl_store;

typedef struct {
    unsigned char *player, *ship, *room, *controller;
    uint64_t runtime;
    unsigned post;
    void *vector[LX_PSLOT_VEC_MAX];
    void *saved_vector[3];
    lx_vpl_store store;
    lx_vpl_store first;
    int seated, active, released, roomless, walking;
    volatile LONG64 scopes, updates, refused;
} lx_pslot_slot;

typedef void *(*lx_alloc_fn)(size_t size, unsigned memtype);
typedef void (*lx_player_ctor_fn)(void *self, void *universe, void *macro);
typedef void (*lx_take_ctrl_fn)(void *ship);
typedef void (*lx_pc_update_fn)(void *, double);
typedef void *(*lx_get_pc_fn)(void);
typedef int (*lx_pslot_make_fn)(unsigned char **p1_out, unsigned char **made_out);

static lx_pslot_slot lx_pslots[LX_VPL_STORES];
static unsigned char *lx_pslot_p1;
static unsigned lx_pslot_mask;
static int lx_pslot_armed, lx_pslot_installed, lx_pslot_restored = 1, lx_pslot_pins_checked;
static int lx_pslot_post_on = 1, lx_pslot_first_stores, lx_pslot_vector_on, lx_pslot_seat_settle;
static int lx_pslot_seat_live_pose;
static unsigned lx_pslot_active_scope;
static unsigned char *lx_pslot_saved_player;
static unsigned char lx_pslot_saved_bank[LX_VPL_BLOCK_MAX];
static unsigned lx_pslot_saved_bank_len;
static unsigned __int128 lx_pslot_call_orig, lx_pslot_call_patched;
static unsigned char *lx_pslot_page;
static const uint32_t lx_pslot_cockpit_sites[LX_SHIP_COCKPIT_SITES] = {0x12ad1f7u, 0x12ad211u, 0x12b85e4u,
                                                                       0x12b85fdu};
static unsigned char lx_pslot_cockpit_orig[LX_SHIP_COCKPIT_SITES][5];
static unsigned char lx_pslot_cockpit_patched[LX_SHIP_COCKPIT_SITES][5];
static int lx_pslot_cockpit_installed;
static volatile LONG64 lx_pslot_cockpit_asked, lx_pslot_cockpit_seated;
static unsigned char (*lx_pslot_cockpit_override)(void *);
static const char *lx_pslot_stage = "off", *lx_pslot_why = "-";
static volatile LONG64 lx_pslot_scope_total, lx_pslot_update_total, lx_pslot_failures;
static volatile LONG64 lx_pslot_constructs, lx_pslot_seats, lx_pslot_releases;

/* Test overrides */
static lx_pc_update_fn lx_pslot_update_override;
static lx_pslot_make_fn lx_pslot_make_override;
static lx_take_ctrl_fn lx_pslot_take_override;
static lx_get_pc_fn lx_pslot_get_pc_override;

static int lx_vpl_region_ptr(const lx_vpl_region *r, unsigned char *player, unsigned char **out) {
    if (r->base == LX_VPL_BASE_IMAGE) {
        if (!image) {
            return 0;
        }
        *out = LX(r->offset);
        return 1;
    }
    if (!player) {
        return 0;
    }
    *out = player + r->offset;
    return 1;
}

static unsigned lx_vpl_gather(unsigned classes, unsigned char *player, unsigned char *out, unsigned capacity) {
    unsigned pos = 0;
    for (unsigned i = 0; i < LX_VPL_REGION_COUNT; i++) {
        const lx_vpl_region *r = &lx_vpl_regions[i];
        if (!(classes & (1u << r->cls))) {
            continue;
        }
        if (pos + r->size > capacity) {
            return 0;
        }
        unsigned char *src = NULL;
        if (!lx_vpl_region_ptr(r, player, &src)) {
            memset(out + pos, 0, r->size);
        } else if (!gate_read_local(src, out + pos, r->size)) {
            return 0;
        }
        pos += r->size;
    }
    return pos;
}

static int lx_vpl_exchange(unsigned classes, unsigned char *player, unsigned char *buf, unsigned length) {
    unsigned pos = 0;
    unsigned char tmp[0x180];
    for (unsigned i = 0; i < LX_VPL_REGION_COUNT; i++) {
        const lx_vpl_region *r = &lx_vpl_regions[i];
        if (!(classes & (1u << r->cls))) {
            continue;
        }
        if (pos + r->size > length || r->size > sizeof(tmp)) {
            return 0;
        }
        unsigned char *dst = NULL;
        if (lx_vpl_region_ptr(r, player, &dst)) {
            memcpy(tmp, dst, r->size);
            memcpy(dst, buf + pos, r->size);
            memcpy(buf + pos, tmp, r->size);
        }
        pos += r->size;
    }
    return pos == length;
}

/* Zero environment flags and refcounted environment_zone pointer in a gathered store so slot k never aliases
 * slot 1's SharedPtr<U::Zone> without an AddRef (UpdateEnvironment populates and addrefs slot k's own zone). */
static void lx_vpl_store_zero_env(unsigned classes, unsigned char *data, unsigned length) {
    unsigned pos = 0;
    for (unsigned i = 0; i < LX_VPL_REGION_COUNT; i++) {
        const lx_vpl_region *r = &lx_vpl_regions[i];
        if (!(classes & (1u << r->cls))) {
            continue;
        }
        if (pos + r->size > length) {
            return;
        }
        if (r->base == LX_VPL_BASE_IMAGE && (r->pointer || r->offset == LX_PC_ENV_VA)) {
            memset(data + pos, 0, r->size);
        }
        pos += r->size;
    }
}

/* Release and zero any owned SharedPtr<U::Zone> (environment_zone) in a slot store before overwrite or unseat. */
static void lx_vpl_store_release_pointers(unsigned classes, unsigned char *data, unsigned length) {
    unsigned pos = 0;
    for (unsigned i = 0; i < LX_VPL_REGION_COUNT; i++) {
        const lx_vpl_region *r = &lx_vpl_regions[i];
        if (!(classes & (1u << r->cls))) {
            continue;
        }
        if (pos + r->size > length) {
            return;
        }
        if (r->base == LX_VPL_BASE_IMAGE && r->pointer && r->size == 8u) {
            unsigned char *object = NULL;
            int32_t refs = 0, state = 0;
            memcpy(&object, data + pos, 8u);
            memset(data + pos, 0, 8u);
            if (object && gate_read_local(object + LX_COMP_REFS, &refs, 4) &&
                gate_read_local(object + LX_COMP_STATE, &state, 4) && refs > 0 && state == 2) {
                if (__atomic_sub_fetch((volatile int32_t *)(object + LX_COMP_REFS), 1, __ATOMIC_SEQ_CST) == 0) {
                    int32_t expected = 2;
                    if (__atomic_compare_exchange_n((volatile int32_t *)(object + LX_COMP_STATE), &expected, 3, 0,
                                                    __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST)) {
                        void **vt = NULL;
                        void (*release)(void *) = NULL;
                        if (gate_read_local(object + 0x38u, &vt, 8) && vt && gate_read_local(vt, &release, 8) &&
                            release) {
                            release(object + 0x38u);
                        }
                    }
                }
            }
        }
        pos += r->size;
    }
}

static unsigned char **lx_universe_player_slot(void) {
    unsigned char *universe = NULL;
    if (!image || !gate_read_local(LX(LX_UNIVERSE_VA), &universe, 8)) {
        return NULL;
    }
    if (universe) {
        return (unsigned char **)(universe + LX_PLAYER_SINGLETON);
    }
    return (unsigned char **)LX(LX_PLAYER_NONE_VA);
}

static int lx_vpl_reentry_clear(void) {
    uint32_t reentry = 1;
    return image && gate_read_local(LX(LX_PC_REENTRY_VA), &reentry, 4) && reentry == 0;
}

/* Enter/leave a non-nested slot scope on the simulation frame thread: swaps g_Universe->player
 * and the SIM+DEVICE+LOCAL player bank with slot k's stored state. */
static int lx_pslot_enter(unsigned k) {
    if (k < 2u || k > LX_VPL_SLOTS_MAX || lx_pslot_active_scope) {
        return 0;
    }
    lx_pslot_slot *s = &lx_pslots[k];
    if (!s->player || !s->store.valid) {
        InterlockedIncrement64(&s->refused);
        return 0;
    }
    unsigned char **pslot = lx_universe_player_slot();
    if (!pslot) {
        InterlockedIncrement64(&s->refused);
        return 0;
    }
    lx_pslot_saved_player = *pslot;
    lx_pslot_saved_bank_len =
            lx_vpl_gather(LX_PSLOT_CLASSES, lx_pslot_saved_player, lx_pslot_saved_bank, sizeof(lx_pslot_saved_bank));
    if (!lx_pslot_saved_bank_len || lx_pslot_saved_bank_len != s->store.length) {
        InterlockedIncrement64(&s->refused);
        return 0;
    }
    if (!lx_vpl_exchange(LX_PSLOT_CLASSES, s->player == lx_pslot_saved_player ? s->player : NULL, s->store.data,
                         s->store.length)) {
        InterlockedIncrement64(&s->refused);
        return 0;
    }
    *pslot = s->player;
    lx_pslot_active_scope = k;
    InterlockedIncrement64(&s->scopes);
    InterlockedIncrement64(&lx_pslot_scope_total);
    return 1;
}

static int lx_pslot_leave(void) {
    unsigned k = lx_pslot_active_scope;
    if (!k || k > LX_VPL_SLOTS_MAX) {
        return 0;
    }
    lx_pslot_slot *s = &lx_pslots[k];
    unsigned char **pslot = lx_universe_player_slot();
    int ok = pslot != NULL && *pslot == s->player;
    if (pslot) {
        *pslot = lx_pslot_saved_player;
    }
    if (!lx_vpl_exchange(LX_PSLOT_CLASSES, s->player == lx_pslot_saved_player ? s->player : NULL, s->store.data,
                         s->store.length)) {
        ok = 0;
    }
    lx_pslot_active_scope = 0;
    if (!ok) {
        InterlockedIncrement64(&lx_pslot_failures);
    }
    return ok;
}

/* Verification of ELF64 611726 (exact SHA-256) and 634655 (exact opcodes + translated call targets). */
static int lx_pslot_code_pin(uint32_t va, unsigned len, const char *sha611726,
                             const unsigned char *prefix, unsigned prefix_len) {
    if (!image) {
        return 0;
    }
    const unsigned char *p = LX(va);
    if (prefix && prefix_len && memcmp(p, prefix, prefix_len) != 0) {
        return 0;
    }
    if (x4_build == 0 && sha611726) {
        return hash_ok(p, len, sha611726);
    }
    return 1;
}

static int lx_pslot_pins(void) {
    if (!lx_pslot_pins_checked) {
        static const unsigned char p_get_pc[6] = {0x48, 0x8b, 0x05, 0x71, 0x4f, 0xfe};
        static const unsigned char p_take[4] = {0x53, 0x48, 0x89, 0xfb};
        static const unsigned char p_rel[4] = {0x53, 0x48, 0x8b, 0x07};
        static const unsigned char p_factory[8] = {0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x41, 0x56};
        static const unsigned char p_bank_reset[3] = {0x48, 0x8b, 0x15};
        static const unsigned char p_ctor[8] = {0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54};
        static const unsigned char p_alloc_case[8] = {0xbe, 0x03, 0x00, 0x00, 0x00, 0xbf, 0xe0, 0xa7};
        static const unsigned char p_out_ref[8] = {0x53, 0x48, 0x89, 0xfb, 0x48, 0x85, 0xf6, 0x74};
        int ok = *LX(LX_PC_UPDATE_CALL_VA) == 0xe8;
        if (ok) {
            int32_t rel = 0;
            memcpy(&rel, LX(LX_PC_UPDATE_CALL_VA) + 1, 4);
            ok = (LX(LX_PC_UPDATE_CALL_VA) + 5 + rel) == LX(LX_PC_UPDATE_VA);
        }
        ok = ok &&
             lx_pslot_code_pin(LX_PC_UPDATE_SITE_VA, 51u,
                               "25a80812c685f906e30485244929b06c51e5d8b07da89c4f919a0212164bf4bc", NULL, 0) &&
             lx_pslot_code_pin(LX_GET_OCCUPIED_PC_VA, 96u,
                               "dcd7c24c1234c74bd4426bbf055049e78d589ddb3afe4d6d0d3a50e8ec808a9b",
                               x4_build == 0 ? p_get_pc : NULL, x4_build == 0 ? sizeof(p_get_pc) : 0) &&
             lx_pslot_code_pin(LX_TAKE_CONTROL_VA, 66u,
                               "eac421a04b823c2b682acac822066875c86da1818bdd458f0690f11eb0fbb451", p_take,
                               sizeof(p_take)) &&
             lx_pslot_code_pin(LX_RELEASE_CONTROL_VA, 96u,
                               "58c252ed6b3b1213971ba176ae82523e700c5e9680522d6a8266131ca84eb1a0", p_rel,
                               sizeof(p_rel)) &&
             lx_pslot_code_pin(LX_COMP_FACTORY_VA, 64u,
                               "bc627fc4dfaaa6158a10e58a47f789aeb81334c994d2a10b477e15e0d361ee25", p_factory,
                               sizeof(p_factory)) &&
             lx_pslot_code_pin(LX_PC_BANK_RESET_VA, 160u,
                               "dda2f31265ac1ed552ae2eadc6dd00501fa658d5803998860b126fa732480c21", p_bank_reset,
                               sizeof(p_bank_reset)) &&
             lx_pslot_code_pin(LX_PLAYER_CTOR_VA, 128u,
                               "6f2323d5d670b5820fca2a006672281428956af40d3a8f752467c03ddf5403c6", p_ctor,
                               sizeof(p_ctor)) &&
             lx_pslot_code_pin(LX_PLAYER_ALLOC_CASE_VA, 60u,
                               "56e677a56406eb35eb4fd7f3658e516ab249e8019baa89e67d05fedffa4cb687", p_alloc_case,
                               sizeof(p_alloc_case)) &&
             lx_pslot_code_pin(LX_OUT_REF_VA, 72u,
                               "c6810cfd63fa512ab10c2071fb0941b91536afd3daee1ff89f463177329f929e", p_out_ref,
                               sizeof(p_out_ref));
        lx_pslot_pins_checked = ok ? 1 : -1;
    }
    return lx_pslot_pins_checked == 1;
}

/* ---- Secondary U::Player construction & seating (U::ComponentFactory::Create path) ---- */

static int lx_pslot_fail(const char *why) {
    lx_pslot_why = why;
    lx_pslot_stage = "failed";
    InterlockedIncrement64(&lx_pslot_failures);
    return 0;
}

/* Construct a secondary U::Player via X4's allocator + U::Player::Player ctor (matching
 * ComponentFactory::Create case 0x4c at 0x11a74f0), restoring g_Universe->player, TLS RNG, and refcounts. */
static int lx_pslot_make_player(unsigned char **p1_out, unsigned char **made_out) {
    if (lx_pslot_make_override) {
        return lx_pslot_make_override(p1_out, made_out);
    }
    unsigned char *universe = NULL, *p1 = NULL, *macro = NULL, *now = NULL;
    uintptr_t vt = 0;
    int refs = 0;
    if (!image || !gate_read_local(LX(LX_UNIVERSE_VA), &universe, 8) || !universe ||
        !gate_read_local(universe + LX_PLAYER_SINGLETON, &p1, 8) || !p1) {
        return lx_pslot_fail("no_player");
    }
    if (!gate_read_local(p1, &vt, 8) || vt != (uintptr_t)LX(LX_PLAYER_VTABLE)) {
        return lx_pslot_fail("player_vtable");
    }
    if (!gate_read_local(p1 + LX_COMP_MACRO, &macro, 8) || !macro) {
        return lx_pslot_fail("player_macro");
    }
    if (!gate_read_local(p1 + LX_COMP_REFS, &refs, 4) || refs < 1) {
        return lx_pslot_fail("player_refs");
    }
    if (!lx_vpl_reentry_clear()) {
        return lx_pslot_fail("reentry");
    }
    unsigned char before[LX_VPL_BLOCK_MAX], after[LX_VPL_BLOCK_MAX];
    unsigned n = lx_vpl_gather(LX_PSLOT_CLASSES, p1, before, sizeof(before));
    if (!n) {
        return lx_pslot_fail("gather");
    }
    uint64_t *rng = gate_tls_rng(gate_tls_self());
    uint64_t rng_before = rng ? *rng : 0;

    lx_alloc_fn alloc_fn = (lx_alloc_fn)(void *)LX(LX_PLAYER_ALLOC_FN_VA);
    lx_player_ctor_fn ctor_fn = (lx_player_ctor_fn)(void *)LX(LX_PLAYER_CTOR_VA);
    unsigned char *p2 = (unsigned char *)alloc_fn(LX_PLAYER_SIZE, 3u);
    if (!p2) {
        return lx_pslot_fail("alloc");
    }
    ctor_fn(p2, universe, macro);
    if (rng) {
        *rng = rng_before;
    }
    /* Restore canonical player singleton and balance refcounts. */
    if (gate_read_local(universe + LX_PLAYER_SINGLETON, &now, 8) && now != p1) {
        *(unsigned char *volatile *)(universe + LX_PLAYER_SINGLETON) = p1;
        __atomic_add_fetch((volatile int32_t *)(p1 + LX_COMP_REFS), 1, __ATOMIC_SEQ_CST);
        if (now == p2) {
            __atomic_sub_fetch((volatile int32_t *)(p2 + LX_COMP_REFS), 1, __ATOMIC_SEQ_CST);
        }
    }
    /* Ensure our reference on p2 is held (at least 1). */
    int p2_refs = 0;
    if (!gate_read_local(p2 + LX_COMP_REFS, &p2_refs, 4) || p2_refs < 1) {
        __atomic_store_n((volatile int32_t *)(p2 + LX_COMP_REFS), 1, __ATOMIC_SEQ_CST);
        __atomic_store_n((volatile int32_t *)(p2 + LX_COMP_STATE), 2, __ATOMIC_SEQ_CST);
    }
    /* Restore canonical player block if ctor touched any SIM/DEVICE byte. */
    if (lx_vpl_gather(LX_PSLOT_CLASSES, p1, after, sizeof(after)) == n && memcmp(before, after, n) != 0) {
        lx_vpl_exchange(LX_PSLOT_CLASSES, p1, before, n);
    }
    *p1_out = p1;
    *made_out = p2;
    return 1;
}

static int lx_pslot_construct(unsigned k) {
    if (k < 2u || k > LX_VPL_SLOTS_MAX) {
        return lx_pslot_fail("slot");
    }
    unsigned char *p1 = NULL, *made = NULL;
    if (!lx_pslot_make_player(&p1, &made) || !made) {
        return 0;
    }
    if (lx_pslot_p1 && p1 && p1 != lx_pslot_p1) {
        return lx_pslot_fail("p1_changed");
    }
    if (p1) {
        lx_pslot_p1 = p1;
    }
    lx_pslots[k].player = made;
    lx_pslots[k].seated = 0;
    lx_pslots[k].released = 0;
    InterlockedIncrement64(&lx_pslot_constructs);
    lx_pslot_stage = "constructed";
    return 1;
}

/* Seat P_k in ship: populates upward parent & controlled-object vector, initializes slot store from
 * canonical SIM+DEVICE+LOCAL block, enters scope k, and calls ship->TakeControl (slot 1089). */
static int lx_pslot_seat_ship(unsigned k, unsigned char *ship, unsigned char *room) {
    if (k < 2u || k > LX_VPL_SLOTS_MAX || !ship) {
        return lx_pslot_fail("seat_args");
    }
    lx_pslot_slot *s = &lx_pslots[k];
    if (!s->player) {
        return lx_pslot_fail("no_player");
    }
    unsigned char *parent = (unsigned char *)1;
    if (!gate_read_local(s->player + LX_COMP_PARENT, &parent, 8) || parent != NULL) {
        return lx_pslot_fail("player_parented");
    }
    /* Initialize slot k's isolated bank store (first seat snapshots canonical state, zeroing environment +
     * environment_zone so slot k never aliases slot 1's SharedPtr<U::Zone> without an AddRef). */
    if (s->store.valid) {
        lx_vpl_store_release_pointers(LX_PSLOT_CLASSES, s->store.data, s->store.length);
    }
    if (s->first.valid) {
        s->store = s->first;
        lx_vpl_store_zero_env(LX_PSLOT_CLASSES, s->store.data, s->store.length);
    } else {
        unsigned len = lx_vpl_gather(LX_PSLOT_CLASSES, lx_pslot_p1 ? lx_pslot_p1 : s->player,
                                     s->store.data, sizeof(s->store.data));
        if (!len) {
            return lx_pslot_fail("store_init");
        }
        lx_vpl_store_zero_env(LX_PSLOT_CLASSES, s->store.data, len);
        s->store.length = len;
        s->store.valid = 1;
        s->first = s->store;
    }
    s->roomless = room == NULL;
    s->room = room ? room : ship;
    s->ship = ship;
    s->runtime = 0;
    gate_read_local(ship + LX_COMP_ID, &s->runtime, 8);
    memset(s->vector, 0, sizeof(s->vector));
    s->post = 0;
    s->vector[0] = ship;
    memcpy(s->saved_vector, s->player + LX_PLAYER_VECTOR, sizeof(s->saved_vector));
    void *vec[3] = {&s->vector[0], &s->vector[1], &s->vector[1]};
    memcpy(s->player + LX_PLAYER_VECTOR, vec, sizeof(vec));
    *(unsigned char *volatile *)(s->player + LX_COMP_PARENT) = s->room;

    if (!lx_pslot_enter(k)) {
        *(unsigned char *volatile *)(s->player + LX_COMP_PARENT) = NULL;
        memcpy(s->player + LX_PLAYER_VECTOR, s->saved_vector, sizeof(s->saved_vector));
        return lx_pslot_fail("seat_scope");
    }
    lx_take_ctrl_fn take = lx_pslot_take_override;
    if (!take) {
        void **vt = NULL;
        if (gate_read_local(ship, &vt, 8) && vt) {
            gate_read_local(vt + LX_TAKE_CONTROL_SLOT, &take, 8);
        }
    }
    if (take) {
        take(ship);
    }
    lx_get_pc_fn get_pc =
            lx_pslot_get_pc_override ? lx_pslot_get_pc_override : (lx_get_pc_fn)(void *)LX(LX_GET_OCCUPIED_PC_VA);
    void *ctrl = get_pc ? get_pc() : NULL;
    int left = lx_pslot_leave();
    if (!left) {
        return lx_pslot_fail("seat_leave");
    }
    s->controller = (unsigned char *)ctrl;
    s->seated = 1;
    s->released = 0;
    InterlockedIncrement64(&lx_pslot_seats);
    lx_pslot_stage = "seated";
    return 1;
}

static void lx_pslot_unseat_slot(unsigned k) {
    if (k < 2u || k > LX_VPL_SLOTS_MAX) {
        return;
    }
    lx_pslot_slot *s = &lx_pslots[k];
    if (!s->player) {
        return;
    }
    if (s->store.valid) {
        lx_vpl_store_release_pointers(LX_PSLOT_CLASSES, s->store.data, s->store.length);
    }
    if (s->seated) {
        *(unsigned char *volatile *)(s->player + LX_COMP_PARENT) = NULL;
        memcpy(s->player + LX_PLAYER_VECTOR, s->saved_vector, sizeof(s->saved_vector));
        s->seated = 0;
        s->released = 1;
        InterlockedIncrement64(&lx_pslot_releases);
    }
    s->controller = NULL;
    s->ship = NULL;
    s->room = NULL;
}

/* Re-pointed PlayerController::Update hook: runs canonical slot 1, then each seated slot k in scope k. */
static void lx_pslot_update_hook(void *controller, double time) {
    lx_pc_update_fn orig =
            lx_pslot_update_override ? lx_pslot_update_override : (lx_pc_update_fn)(void *)LX(LX_PC_UPDATE_VA);
    orig(controller, time);
    InterlockedIncrement64(&lx_pslot_update_total);
    if (!lx_pslot_armed || !stats.active) {
        return;
    }
    for (unsigned k = 2u; k <= LX_VPL_SLOTS_MAX; k++) {
        lx_pslot_slot *s = &lx_pslots[k];
        if (!s->seated || !s->controller) {
            continue;
        }
        if (lx_pslot_enter(k)) {
            orig(s->controller, time);
            InterlockedIncrement64(&s->updates);
            lx_pslot_leave();
        }
    }
}

/* Deterministic U::Ship::ShouldCockpitBeActive hook for Linux cross-play parity (R-E3GV):
 * ActivateCockpit/DeactivateCockpit construct CockpitActivationStateListener (AssignNewID), so Linux
 * clients must match Windows clients for seated slots 2..N on Xenon PE/P/SE/B ships. */
static unsigned char lx_pslot_cockpit_active(void *ship) {
    unsigned char (*orig)(void *) =
            lx_pslot_cockpit_override
                    ? lx_pslot_cockpit_override
                    : (unsigned char (*)(void *))(void *)LX(LX_SHIP_SHOULD_COCKPIT_VA);
    unsigned char answer = orig(ship);
    InterlockedIncrement64(&lx_pslot_cockpit_asked);
    if (answer || !lx_pslot_armed || !ship) {
        return answer;
    }
    for (unsigned k = 2u; k <= LX_VPL_SLOTS_MAX; k++) {
        const lx_pslot_slot *s = &lx_pslots[k];
        if (s->seated && !s->walking && s->ship == (unsigned char *)ship) {
            InterlockedIncrement64(&lx_pslot_cockpit_seated);
            return 1;
        }
    }
    return 0;
}

/* Patch up to 16 bytes across 1 or 2 aligned 16-byte blocks via gate_code_swap128. */
static int lx_pslot_swap_bytes(unsigned char *at, const unsigned char *expected, const unsigned char *value,
                               size_t n) {
    uintptr_t start = (uintptr_t)at, end = start + n;
    uintptr_t first = start & ~(uintptr_t)15u, last = (end - 1u) & ~(uintptr_t)15u;
    unsigned __int128 orig_blocks[2], patched_blocks[2];
    size_t count = 0;
    for (uintptr_t blk = first; blk <= last && count < 2u; blk += 16u, count++) {
        memcpy(&orig_blocks[count], (const void *)blk, 16);
        patched_blocks[count] = orig_blocks[count];
        for (size_t i = 0; i < 16u; i++) {
            uintptr_t addr = blk + i;
            if (addr < start || addr >= end) {
                continue;
            }
            if (((const unsigned char *)&orig_blocks[count])[i] != expected[addr - start]) {
                return 0;
            }
            ((unsigned char *)&patched_blocks[count])[i] = value[addr - start];
        }
    }
    for (size_t b = 0; b < count; b++) {
        if (!gate_code_swap128((void *)(first + b * 16u), orig_blocks[b], patched_blocks[b])) {
            while (b > 0) {
                --b;
                (void)gate_code_swap128((void *)(first + b * 16u), patched_blocks[b], orig_blocks[b]);
            }
            return 0;
        }
    }
    return 1;
}

static void lx_pslot_cockpit_install(void) {
    if (lx_pslot_cockpit_installed || !image || !lx_pslot_page) {
        return;
    }
    unsigned char *stub = lx_pslot_page + LX_SHIP_COCKPIT_STUB_OFF;
    unsigned char *target = LX(LX_SHIP_SHOULD_COCKPIT_VA);
    for (unsigned i = 0; i < LX_SHIP_COCKPIT_SITES; i++) {
        unsigned char *site = LX(lx_pslot_cockpit_sites[i]);
        int32_t rel = 0;
        if (!gate_read_local(site, lx_pslot_cockpit_orig[i], 5) || lx_pslot_cockpit_orig[i][0] != 0xe8) {
            return;
        }
        memcpy(&rel, lx_pslot_cockpit_orig[i] + 1, 4);
        if (site + 5 + rel != target) {
            return;
        }
        intptr_t dist = (intptr_t)stub - (intptr_t)(site + 5);
        if (dist < INT32_MIN || dist > INT32_MAX) {
            return;
        }
        int32_t new_rel = (int32_t)dist;
        lx_pslot_cockpit_patched[i][0] = 0xe8;
        memcpy(lx_pslot_cockpit_patched[i] + 1, &new_rel, 4);
    }
    for (unsigned i = 0; i < LX_SHIP_COCKPIT_SITES; i++) {
        if (!lx_pslot_swap_bytes(LX(lx_pslot_cockpit_sites[i]), lx_pslot_cockpit_orig[i],
                                 lx_pslot_cockpit_patched[i], 5)) {
            while (i > 0) {
                --i;
                (void)lx_pslot_swap_bytes(LX(lx_pslot_cockpit_sites[i]), lx_pslot_cockpit_patched[i],
                                          lx_pslot_cockpit_orig[i], 5);
            }
            return;
        }
    }
    lx_pslot_cockpit_installed = 1;
}

static void lx_pslot_cockpit_restore(void) {
    if (!lx_pslot_cockpit_installed) {
        return;
    }
    int ok = 1;
    for (unsigned i = 0; i < LX_SHIP_COCKPIT_SITES; i++) {
        if (!lx_pslot_swap_bytes(LX(lx_pslot_cockpit_sites[i]), lx_pslot_cockpit_patched[i],
                                 lx_pslot_cockpit_orig[i], 5)) {
            ok = 0;
        }
    }
    if (ok) {
        lx_pslot_cockpit_installed = 0;
    }
}

static int lx_pslot_cockpit_owned(void) {
    if (!lx_pslot_cockpit_installed) {
        return 1;
    }
    for (unsigned i = 0; i < LX_SHIP_COCKPIT_SITES; i++) {
        unsigned char cur[5];
        if (!gate_read_local(LX(lx_pslot_cockpit_sites[i]), cur, 5) ||
            memcmp(cur, lx_pslot_cockpit_patched[i], 5) != 0) {
            return 0;
        }
    }
    return 1;
}

static __attribute__((unused)) int lx_pslot_update_install(void) {
    if (lx_pslot_installed) {
        return 1;
    }
    if (!image || !lx_pslot_pins()) {
        lx_pslot_why = "update_pins";
        return 0;
    }
    if (!lx_pslot_page) {
        unsigned char *p = gate_near_page(LX(LX_PC_UPDATE_CALL_VA));
        if (!p) {
            lx_pslot_why = "update_page";
            return 0;
        }
        void *target = (void *)lx_pslot_update_hook;
        void *cockpit_target = (void *)lx_pslot_cockpit_active;
        memset(p, 0xcc, GATE_PAGE);
        p[0] = 0xff;
        p[1] = 0x25;
        memset(p + 2, 0, 4);
        memcpy(p + 6, &target, 8);
        p[LX_SHIP_COCKPIT_STUB_OFF + 0] = 0xff;
        p[LX_SHIP_COCKPIT_STUB_OFF + 1] = 0x25;
        memset(p + LX_SHIP_COCKPIT_STUB_OFF + 2, 0, 4);
        memcpy(p + LX_SHIP_COCKPIT_STUB_OFF + 6, &cockpit_target, 8);
        if (mprotect(p, GATE_PAGE, PROT_READ | PROT_EXEC)) {
            munmap(p, GATE_PAGE);
            lx_pslot_why = "update_mprotect";
            return 0;
        }
        lx_pslot_page = p;
    }
    intptr_t dist = (intptr_t)lx_pslot_page - (intptr_t)(LX(LX_PC_UPDATE_CALL_VA) + 5);
    if (dist < INT32_MIN || dist > INT32_MAX) {
        lx_pslot_why = "update_reach";
        return 0;
    }
    memcpy(&lx_pslot_call_orig, LX(LX_PC_UPDATE_WINDOW_VA), 16);
    lx_pslot_call_patched = lx_pslot_call_orig;
    int32_t rel = (int32_t)dist;
    memcpy((unsigned char *)&lx_pslot_call_patched + (LX_PC_UPDATE_CALL_VA + 1u - LX_PC_UPDATE_WINDOW_VA), &rel, 4);
    if (!gate_code_swap128(LX(LX_PC_UPDATE_WINDOW_VA), lx_pslot_call_orig, lx_pslot_call_patched)) {
        lx_pslot_why = "update_cas";
        return 0;
    }
    lx_pslot_installed = 1;
    lx_pslot_restored = 0;
    lx_pslot_cockpit_install();
    return 1;
}

static int lx_pslot_owned(void) {
    if (!lx_pslot_installed) {
        return 1;
    }
    unsigned __int128 cur;
    memcpy(&cur, LX(LX_PC_UPDATE_WINDOW_VA), 16);
    return cur == lx_pslot_call_patched && lx_pslot_cockpit_owned();
}

static int lx_pslot_pass(uint64_t tick, uint64_t take, uint64_t stop,
                         unsigned char *(*ship_of)(unsigned slot)) {
    if (!lx_pslot_armed || !(lx_pslot_mask & ~1u)) {
        return 1;
    }
    if (take >= 2u && tick == take - 2u) {
        for (unsigned k = 2u; k <= LX_VPL_SLOTS_MAX; k++) {
            unsigned bit = 1u << (k - 1u);
            if ((lx_pslot_mask & bit) && !(lx_pilot_absent_mask & bit) && !lx_pslots[k].player) {
                if (!lx_pslot_construct(k)) {
                    return 0;
                }
            }
        }
        return 1;
    }
    if (take >= 1u && tick == take - 1u) {
        if (!lx_pslot_installed && !lx_pslot_update_install()) {
            return lx_pslot_fail(strcmp(lx_pslot_why, "-") ? lx_pslot_why : "update_install");
        }
        for (unsigned k = 2u; k <= LX_VPL_SLOTS_MAX; k++) {
            unsigned bit = 1u << (k - 1u);
            if (!(lx_pslot_mask & bit)) {
                continue;
            }
            if (lx_pilot_absent_mask & bit) {
                /* Open/absent drop-in slot: snapshot first store now (matching Windows seat_all), defer seating. */
                if (lx_pslot_first_stores && !lx_pslots[k].first.valid) {
                    unsigned char *p1 = lx_pslot_p1;
                    if (!p1) {
                        unsigned char **pslot = lx_universe_player_slot();
                        p1 = pslot ? *pslot : NULL;
                    }
                    unsigned len = p1 ? lx_vpl_gather(LX_PSLOT_CLASSES, p1, lx_pslots[k].first.data,
                                                      sizeof(lx_pslots[k].first.data))
                                      : 0u;
                    if (len) {
                        lx_vpl_store_zero_env(LX_PSLOT_CLASSES, lx_pslots[k].first.data, len);
                        lx_pslots[k].first.length = len;
                        lx_pslots[k].first.valid = 1;
                    }
                }
                continue;
            }
            if (!lx_pslots[k].seated) {
                unsigned char *ship = ship_of ? ship_of(k) : NULL;
                if (!ship) {
                    return lx_pslot_fail("no_ship");
                }
                if (!lx_pslot_seat_ship(k, ship, NULL)) {
                    return 0;
                }
            }
        }
        lx_pslot_stage = "seated";
        return 1;
    }
    if (stop && tick == stop + 1u) {
        for (unsigned k = 2u; k <= LX_VPL_SLOTS_MAX; k++) {
            if (lx_pslots[k].seated) {
                lx_pslot_unseat_slot(k);
            }
        }
    }
    return 1;
}

static void lx_pslot_restore(void) {
    for (unsigned k = 2u; k <= LX_VPL_SLOTS_MAX; k++) {
        lx_pslot_unseat_slot(k);
    }
    lx_pslot_cockpit_restore();
    if (lx_pslot_installed) {
        if (gate_code_swap128(LX(LX_PC_UPDATE_WINDOW_VA), lx_pslot_call_patched, lx_pslot_call_orig)) {
            lx_pslot_installed = 0;
        }
    }
    lx_pslot_restored = !lx_pslot_installed && !lx_pslot_cockpit_installed;
    lx_pslot_armed = 0;
    lx_pslot_stage = "off";
}

static int lx_pslot_status(char *out, size_t capacity) {
    unsigned seated = 0;
    for (unsigned k = 2u; k <= LX_VPL_SLOTS_MAX; k++) {
        if (lx_pslots[k].seated) {
            ++seated;
        }
    }
    int n = snprintf(out, capacity,
                     "armed=%d stage=%s why=%s pins=%d installed=%d restored=%d seated=%u constructs=%llu seats=%llu "
                     "releases=%llu scopes=%llu updates=%llu failures=%llu regions=%u",
                     lx_pslot_armed, lx_pslot_stage, lx_pslot_why, lx_pslot_pins_checked, lx_pslot_installed,
                     lx_pslot_restored, seated, (unsigned long long)lx_pslot_constructs,
                     (unsigned long long)lx_pslot_seats, (unsigned long long)lx_pslot_releases,
                     (unsigned long long)lx_pslot_scope_total, (unsigned long long)lx_pslot_update_total,
                     (unsigned long long)lx_pslot_failures, (unsigned)LX_VPL_REGION_COUNT);
    return n > 0 && (size_t)n < capacity ? n : 0;
}

static int lua_virtual_players_status(lua_State *L) {
    char out[256];
    int n = snprintf(out, sizeof(out), "regions=%u bank=0x%x universe=0x%x player_singleton=0x%x factory=0x%x",
                     (unsigned)LX_VPL_REGION_COUNT, LX_PC_BANK_VA, LX_UNIVERSE_VA, LX_PLAYER_SINGLETON,
                     LX_COMP_FACTORY_VA);
    p_lua_pushlstring(L, out, n > 0 && (size_t)n < sizeof(out) ? (size_t)n : 0u);
    return 1;
}

static int lua_pilot_slots_max(lua_State *L) {
    p_lua_pushnumber(L, (double)LX_VPL_SLOTS_MAX);
    return 1;
}

static int lua_pilot_slots_status(lua_State *L) {
    char out[384];
    int n = lx_pslot_status(out, sizeof(out));
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

static int lua_pilot_slots_pins(lua_State *L) {
    p_lua_pushnumber(L, image && lx_pslot_pins() ? 1.0 : 0.0);
    return 1;
}

static int lua_pilot_slots_post(lua_State *L) {
    double on = p_lua_tonumber(L, 1);
    int ok = (on == 0.0 || on == 1.0 || on == 2.0) && (!stats.issued || lx_pslot_post_on == (int)on);
    if (ok) {
        lx_pslot_post_on = (int)on;
    }
    p_lua_pushnumber(L, ok ? 1.0 : 0.0);
    return 1;
}

static int lua_pilot_first_stores(lua_State *L) {
    double on = p_lua_tonumber(L, 1);
    int ok = (on == 0.0 || on == 1.0);
    if (ok) {
        lx_pslot_first_stores = (int)on;
    }
    p_lua_pushnumber(L, ok ? 1.0 : 0.0);
    return 1;
}

static int lua_pilot_seat_vector(lua_State *L) {
    double on = p_lua_tonumber(L, 1);
    int ok = (on == 0.0 || on == 1.0) && (!stats.issued || lx_pslot_vector_on == (int)on);
    if (ok) {
        lx_pslot_vector_on = (int)on;
    }
    p_lua_pushnumber(L, ok ? 1.0 : 0.0);
    return 1;
}

static int lua_pilot_seat_settle(lua_State *L) {
    double on = p_lua_tonumber(L, 1);
    int ok = (on == 0.0 || on == 1.0) && (!stats.issued || lx_pslot_seat_settle == (int)on);
    if (ok) {
        lx_pslot_seat_settle = (int)on;
    }
    p_lua_pushnumber(L, ok ? 1.0 : 0.0);
    return 1;
}

static int lua_pilot_seat_live_pose(lua_State *L) {
    double on = p_lua_tonumber(L, 1);
    int ok = accept_ui() && (on == 0.0 || on == 1.0);
    if (ok) {
        lx_pslot_seat_live_pose = (int)on;
    }
    p_lua_pushnumber(L, ok ? 1.0 : 0.0);
    return 1;
}

static int lua_pilot_slots_registry(lua_State *L) {
    char out[LX_VPL_SLOTS_MAX * 40u + 8u];
    size_t at = 0;
    out[0] = 0;
    void *map = NULL;
    if (!accept_ui() || !image || !gate_read_local(LX(LX_COMPONENT_MAP_VA), &map, 8) || !map) {
        p_lua_pushnil(L);
        return 1;
    }
    lxw_find_fn find = world_find ? world_find : (lxw_find_fn)(void *)LX(LX_FIND_VA);
    for (unsigned k = 2u; k <= LX_VPL_SLOTS_MAX && at < sizeof(out) - 40u; k++) {
        unsigned char *made = lx_pslots[k].player;
        uint64_t id = 0;
        if (!made || !gate_read_local(made + LX_COMP_ID, &id, 8)) {
            continue;
        }
        void *got = id && find ? find(map, id, 4, 0) : NULL;
        at += (size_t)snprintf(out + at, sizeof(out) - at, "%s%u:%llx:%d", at ? "," : "", k,
                               (unsigned long long)id,
                               got == (void *)made ? 1
                               : got               ? 2
                                                   : 0);
    }
    if (at) {
        p_lua_pushlstring(L, out, at);
    } else {
        p_lua_pushlstring(L, "-", 1);
    }
    return 1;
}
