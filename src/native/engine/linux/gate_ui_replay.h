/* Deterministic UI & menu command replay on native Linux ELF64 (611726 & 634655):
 * the Linux twin of presentation/ui/replay/{ui_replay,ui_guard,ui_codes,ui_plan_events}.h,
 * presentation/ui/menus/{ui_build,ui_bulk,ui_compslot,ui_trade,player_settings}.h,
 * players/ui_reload_hold.h, players/missions/ui_missions.h,
 * players/factions/ui_faction.h, and players/inventory/ui_inventory.h.
 * Included by gate_linux.c after gate_death_rng.h.
 *
 * Wire-format parity with Windows is preserved bit-for-bit (UIREP_VERSION=1, 4B section header,
 * 12B component references [8B runtime + 4B portable check], UIREP_DOMAIN="UIREP1V1", ops 0x01..0x05,
 * 0x08, 0x0a, 0x41..0x49, 0x4b, 0x50, 0x58..0x5a, 0x90, and bulk-lane reference gating).
 *
 * Verified ELF64 611726 RVAs & globals (auto-translated to 634655 via LX() / X4P()):
 *   StartPlayerActivity          0x00c0f650   StopPlayerActivity        0x00c0fc00
 *   StartActivity (internal)     0x01d54880   StopActivity (internal)   0x01d7d820
 *   SetSofttarget                0x00a4df40   RemoveAllOrders           0x00b2df20
 *   RemoveAllOrders2             0x00b2e020   ToggleAutoPilot           0x00c04390
 *   QuickDock                    0x00c03730   RequestDockAt             0x00c63390
 *   UndockPlayerShip             0x00c5a7c0   SetDefensibleActiveWGroup 0x00b59970
 *   ToggleFlightAssist           0x00c043d0   DropCargo                 0x00c34410
 *   CreateOrder3                 0x00b0a790   EnableOrder               0x00b0a9b0
 *   AdjustOrder                  0x00b09980   RemoveOrder2              0x00b2e510
 *   ResetOrderLoop               0x00b2efa0   PerformCompSlotPlayerAct  0x00c0a080
 *   AddPlayerMoney               0x00bc68a0   U::Faction::AddMoney      0x016eefd0
 *   AddBuildTask6                0x00c293a0   SetBuildTaskTransferredM  0x00c31230
 *   ReserveBuildPlot             0x00c4d470   CancelConstruction        0x00c102e0
 *   AbortMission                 0x00bc9bc0   SetActiveMission          0x00c0c6b0
 *   StartBriefing                0x00c267f0   StopBriefing              0x00c0faf0
 *   MissionBriefingInteractBtn   0x00c09b30   DropInventory             0x00bcef70
 *   SetPlayerFactionName         0x00c1a130   SetPlayerGlobalLoadoutLvl 0x00c2c950
 *   CreateBlacklist2             0x00bce570   RemoveBlacklist           0x00c0a3b0
 *   CreateFightRule              0x00bd62e0   CreateTradeRule           0x00bceba0
 *   SetPlayerPaintTheme          0x00c1a1c0   SetPlayerClothingTheme    0x00c1a080
 *   SetPlayerLogo                0x00c1f8a0
 *   ObjectCodeGen                0x013e04d0   g_ObjectCodeCounter       0x03eb9660
 *   UIReloadHold branch window   0x00febe10 (jne @ 0xfebe13) g_UIReload 0x03db6958
 *   g_PlayerFaction              0x03dbb608   g_FactionMap              0x03dbafe0
 *   g_AccountMap                 0x03deb5e0   g_DummyAccount            0x03deb5d8
 *   g_MissionManager             0x03db83c0   g_ComponentRegistry       0x03daa860
 *   U::Player::activity          +0x6aa4      U::Player::assist_flag    +0x6a9f */

/* ---- Wire constants (bit-for-bit identical to Windows ui_replay/types.h) ---- */

#define LX_UIREP_STOP_REASON 164u
#define LX_UIREP_VERSION 1u
#define LX_UIREP_HEAD 4u
#define LX_UIREP_SECTION_MAX 236u
#define LX_UIREP_EVENT_MAX 200u
#define LX_UIREP_EVENT_FIT 160u
#define LX_UIREP_EVENTS_MAX 32u
#define LX_UIREP_LANE_REF 25u
#define LX_UIREP_QUEUE 8192u
#define LX_UIREP_RING 64u
#define LX_UIREP_REF 12u
#define LX_UIREP_OFFSET 16u
#define LX_UIREP_DOMAIN 0x5549524550315631ULL /* "UIREP1V1" */
#define LX_UIREP_LUA_GLOBALS 2u
#define LX_UIREP_REFUSALS 32u
#define LX_UIREP_DETAIL 120u

#define LX_UIREP_FAMILY_TRAVEL 1u
#define LX_UIREP_FAMILY_TARGET 2u
#define LX_UIREP_FAMILY_ORDERS 4u
#define LX_UIREP_FAMILY_AUTOPILOT 8u
#define LX_UIREP_FAMILY_DOCK 16u
#define LX_UIREP_FAMILY_WEAPONS 32u
#define LX_UIREP_FAMILY_MISSILES 64u
#define LX_UIREP_FAMILY_QUEUE 128u
#define LX_UIREP_FAMILY_EVENTS 256u
#define LX_UIREP_FAMILY_FLIGHT 512u
#define LX_UIREP_FAMILY_TRADE 1024u
#define LX_UIREP_FAMILY_MISSIONS 2048u
#define LX_UIREP_FAMILY_BUILD 4096u
#define LX_UIREP_FAMILY_ASSETS 8192u
#define LX_UIREP_FAMILY_CONVERSATION 16384u
#define LX_UIREP_FAMILY_FACTION 32768u
#define LX_UIREP_FAMILY_INVENTORY 524288u
#define LX_UIREP_FAMILIES 0x8ffffu /* bits 0..15 + bit 19 */

enum {
    LX_UIREP_OP_ACTIVITY_START = 1,
    LX_UIREP_OP_ACTIVITY_STOP = 2,
    LX_UIREP_OP_TARGET_SET = 3,
    LX_UIREP_OP_TARGET_CLEAR = 4,
    LX_UIREP_OP_CALL = 5,
    LX_UICS_OP = 8,
    LX_UIPEV_OP = 10,
    LX_UIREP_OP_LUA_FIRST = 0x40,
    LX_UIREP_OP_ORDERS_CLEAR = 0x41,
    LX_UIREP_OP_ORDERS_CLEAR2 = 0x42,
    LX_UIREP_OP_LUA_CALL = 0x43,
    LX_UIREP_OP_QUEUE = 0x44,
    LX_UIREP_OP_QUEUE_PARAM = 0x45,
    LX_UIREP_OP_QUEUE_LIST = 0x46,
    LX_UIREP_OP_LUA_GLOBAL = 0x47,
    LX_UIREP_OP_MISSION = 0x48,
    LX_UIREP_OP_CONVERSATION = 0x49,
    LX_UIBULK_OP_PART = 0x4b,
    LX_UIBUILD_OP_PART = 0x50,
    LX_UITRADE_OP_LUA = 0x58,
    LX_UITRADE_OP_FFI = 0x59,
    LX_UIFAC_OP_PART = 0x5a,
    LX_UIINV_OP_CLICK = 0x90
};

#define LX_UIINV_KINDS 14u
#define LX_UIGUARD_ALL_GROUPS 16383u /* 14 groups */
#define LX_UICODE_WRAP 0xffffffu
#define LX_UICODE_LOCAL_MAX 0x1000u

/* ---- Verified ELF64 611726 RVAs ---- */

#define LX_UI_START_ACT_FFI_VA 0x00c0f650u
#define LX_UI_STOP_ACT_FFI_VA 0x00c0fc00u
#define LX_UI_START_ACT_VA 0x01d54880u
#define LX_UI_STOP_ACT_VA 0x01d7d820u
#define LX_UI_SET_SOFTTARGET_VA 0x00a4df40u
#define LX_UI_REMOVE_ORDERS_VA 0x00b2df20u
#define LX_UI_REMOVE_ORDERS2_VA 0x00b2e020u
#define LX_UI_TOGGLE_AP_VA 0x00c04390u
#define LX_UI_QUICK_DOCK_VA 0x00c03730u
#define LX_UI_REQ_DOCK_VA 0x00c63390u
#define LX_UI_UNDOCK_VA 0x00c5a7c0u
#define LX_UI_WGROUP_ACTIVE_VA 0x00b59970u
#define LX_UI_TOGGLE_FASSIST_VA 0x00c043d0u
#define LX_UI_DROP_CARGO_VA 0x00c34410u
#define LX_UI_CREATE_ORDER3_VA 0x00b0a790u
#define LX_UI_ENABLE_ORDER_VA 0x00b0a9b0u
#define LX_UI_ADJUST_ORDER_VA 0x00b09980u
#define LX_UI_REMOVE_ORDER2_VA 0x00b2e510u
#define LX_UI_RESET_LOOP_VA 0x00b2efa0u
#define LX_UI_COMPSLOT_ACT_VA 0x00c0a080u

#define LX_UICODE_GEN_VA 0x013e04d0u
#define LX_UICODE_COUNTER_VA 0x03eb9660u

#define LX_UIRH_SITE_VA 0x00febe00u
#define LX_UIRH_WINDOW_VA 0x00febe10u /* 16-byte aligned; jne fec340 is 6 bytes at +3 (0xfebe13) */
#define LX_UIRH_FLAG_VA 0x03db6958u

#define LX_UI_PLAYER_FACTION_VA 0x03dbb608u
#define LX_UI_FACTION_MAP_VA 0x03dbafe0u
#define LX_UI_ACCOUNT_MAP_VA 0x03deb5e0u
#define LX_UI_DUMMY_ACCOUNT_VA 0x03deb5d8u
#define LX_UI_ADD_MONEY_FFI_VA 0x00bc68a0u
#define LX_UI_FACTION_ADD_MONEY_VA 0x016eefd0u
#define LX_UI_FACTION_DATA_OFF 0x280u
#define LX_UI_FACTION_ACCOUNT_OFF 0x2e0u
#define LX_UI_ACCOUNT_BALANCE_SLOT 3u /* +0x18 */

#define LX_UI_BUILD_TASK6_VA 0x00c293a0u
#define LX_UI_BUILD_MONEY_VA 0x00c31230u
#define LX_UI_BUILD_PLOT_VA 0x00c4d470u
#define LX_UI_BUILD_CANCEL_VA 0x00c102e0u

#define LX_UI_MISSION_MGR_VA 0x03db83c0u
#define LX_UI_ABORT_MISSION_VA 0x00bc9bc0u
#define LX_UI_SET_ACTIVE_MISSION_VA 0x00c0c6b0u
#define LX_UI_START_BRIEFING_VA 0x00c267f0u
#define LX_UI_STOP_BRIEFING_VA 0x00c0faf0u
#define LX_UI_BRIEFING_INTERACT_VA 0x00c09b30u

#define LX_UI_FAC_NAME_VA 0x00c1a130u
#define LX_UI_FAC_LOADOUT_VA 0x00c2c950u
#define LX_UI_FAC_BL_CREATE_VA 0x00bce570u
#define LX_UI_FAC_BL_REMOVE_VA 0x00c0a3b0u
#define LX_UI_FAC_FR_CREATE_VA 0x00bd62e0u
#define LX_UI_FAC_TR_CREATE_VA 0x00bceba0u
#define LX_UI_PS_PAINT_VA 0x00c1a1c0u
#define LX_UI_PS_CLOTH_VA 0x00c1a080u
#define LX_UI_PS_LOGO_VA 0x00c1f8a0u

#define LX_UI_DROP_INV_VA 0x00bcef70u
#define LX_UI_COMP_REGISTRY_VA 0x03daa860u
#define LX_UI_PLAYER_ACTIVITY_OFF 0x6aa4u
#define LX_UI_PLAYER_ASSIST_OFF 0x6a9fu

/* ---- Split-hold tracking (core/gate/split_hold.h twin) ---- */

static struct {
    volatile LONG apart;
    volatile LONG64 held, reasons, sections, refs;
    uint32_t last_reason;
    const char *last_why;
    uint64_t last_tick;
    unsigned last_slot;
    const char *last_kind;
    int row_pending;
} lx_split_hold = {.last_why = "-", .last_kind = "-"};

static void lx_split_hold_note(uint32_t reason, const char *why, uint64_t tick) {
    InterlockedIncrement64(&lx_split_hold.held);
    if (lx_split_hold.last_reason != reason) {
        InterlockedIncrement64(&lx_split_hold.reasons);
    }
    lx_split_hold.last_reason = reason;
    lx_split_hold.last_why = why ? why : "-";
    lx_split_hold.last_tick = tick;
    lx_split_hold.row_pending = 1;
}

/* ---- UI replay core state ---- */

typedef struct {
    unsigned char op, length;
    unsigned char data[LX_UIREP_EVENT_MAX];
} lx_uirep_event;

typedef struct {
    uint64_t tick;
    unsigned present, length;
    unsigned char bytes[LX_UIREP_SECTION_MAX];
} lx_uirep_staged;

typedef struct {
    uint64_t tick;
    const char *what, *why;
    char detail[LX_UIREP_DETAIL];
} lx_uirep_refusal;

typedef struct {
    unsigned slot;
    uint64_t ctl;
    uint32_t predicted, real, seq;
} lx_uirep_q_alias;

#define LX_UIREP_Q_ALIASES 32u

static int lx_uirep_armed, lx_uirep_installed, lx_uirep_stopped, lx_uirep_pins_checked;
static unsigned lx_uirep_families;
static uint32_t lx_uirep_pin_failed;
static const char *lx_uirep_arm_why = "-", *lx_uirep_fail_why = "-";
static volatile LONG lx_uirep_replaying, lx_uirep_ui_depth;

static lx_uirep_event lx_uirep_queue[LX_UIREP_QUEUE];
static unsigned lx_uirep_q_head, lx_uirep_q_count;
static lx_uirep_staged lx_uirep_ring[LX_PILOT_SLOTS][LX_UIREP_RING];
static lx_uirep_refusal lx_uirep_refusals[LX_UIREP_REFUSALS];
static unsigned lx_uirep_ref_head, lx_uirep_ref_count;
static lx_uirep_q_alias lx_uirep_q_aliases[LX_UIREP_Q_ALIASES];
static unsigned lx_uirep_q_alias_count, lx_uirep_q_own_applied;

static uint64_t lx_uirep_frame_tick, lx_uirep_frame_hash;
static unsigned lx_uirep_frame_events, lx_uirep_frame_ok, lx_uirep_frame_fail;
static volatile LONG64 lx_uirep_pushed, lx_uirep_taken, lx_uirep_staged_n, lx_uirep_applied, lx_uirep_stale,
        lx_uirep_waits, lx_uirep_refused_n, lx_uirep_lua_results;

/* Test overrides for unit testing without live X4 component registry */
static unsigned char *(*lx_uirep_comp_override)(uint64_t runtime);
static uint64_t (*lx_uirep_portable_override)(uint64_t runtime);
static uint64_t (*lx_uirep_reverse_override)(uint64_t saved);

/* ---- Helper: hex decode (arbitrary length up to cap) ---- */

static int lx_ui_unhex(const char *text, size_t len, unsigned char *out, unsigned cap, unsigned *n_out) {
    if (!text || (len & 1u) || len / 2u > cap) {
        return 0;
    }
    unsigned n = (unsigned)(len / 2u);
    for (unsigned i = 0; i < n; i++) {
        unsigned char hi = (unsigned char)text[2u * i], lo = (unsigned char)text[2u * i + 1u];
        unsigned a = hi >= '0' && hi <= '9'   ? (unsigned)(hi - '0')
                     : hi >= 'a' && hi <= 'f' ? (unsigned)(hi - 'a' + 10)
                     : hi >= 'A' && hi <= 'F' ? (unsigned)(hi - 'A' + 10)
                                              : 16u;
        unsigned b = lo >= '0' && lo <= '9'   ? (unsigned)(lo - '0')
                     : lo >= 'a' && lo <= 'f' ? (unsigned)(lo - 'a' + 10)
                     : lo >= 'A' && lo <= 'F' ? (unsigned)(lo - 'A' + 10)
                                              : 16u;
        if (a > 15u || b > 15u) {
            return 0;
        }
        out[i] = (unsigned char)((a << 4) | b);
    }
    *n_out = n;
    return 1;
}

static int lx_ui_parse_u64_dec(const char *text, size_t len, uint64_t *out) {
    if (!text || !len || len > 20u) {
        return 0;
    }
    uint64_t v = 0;
    for (size_t i = 0; i < len; i++) {
        unsigned d = (unsigned)(text[i] - '0');
        if (d > 9u || v > (UINT64_MAX - d) / 10u) {
            return 0;
        }
        v = v * 10u + d;
    }
    *out = v;
    return 1;
}

/* ---- Refusal & async stop helpers ---- */

static const char *lx_uirep_op_name(unsigned op) {
    switch (op) {
        case LX_UIREP_OP_ACTIVITY_START: return "activity_start";
        case LX_UIREP_OP_ACTIVITY_STOP: return "activity_stop";
        case LX_UIREP_OP_TARGET_SET: return "target_set";
        case LX_UIREP_OP_TARGET_CLEAR: return "target_clear";
        case LX_UIREP_OP_CALL: return "call";
        case LX_UICS_OP: return "compslot";
        case LX_UIPEV_OP: return "plan_event";
        case LX_UIREP_OP_ORDERS_CLEAR: return "orders_clear";
        case LX_UIREP_OP_ORDERS_CLEAR2: return "orders_clear2";
        case LX_UIREP_OP_LUA_CALL: return "lua_call";
        case LX_UIREP_OP_QUEUE: return "queue";
        case LX_UIREP_OP_QUEUE_PARAM: return "queue_param";
        case LX_UIREP_OP_QUEUE_LIST: return "queue_list";
        case LX_UIREP_OP_LUA_GLOBAL: return "lua_global";
        case LX_UIREP_OP_MISSION: return "mission";
        case LX_UIREP_OP_CONVERSATION: return "conversation";
        case LX_UIBULK_OP_PART: return "bulk";
        case LX_UIBUILD_OP_PART: return "build";
        case LX_UITRADE_OP_LUA: return "trade_lua";
        case LX_UITRADE_OP_FFI: return "trade_ffi";
        case LX_UIFAC_OP_PART: return "faction";
        case LX_UIINV_OP_CLICK: return "inventory";
        default: return "unknown";
    }
}

static void lx_uirep_note_refusal(const char *what, const char *why) {
    InterlockedIncrement64(&lx_uirep_refused_n);
    unsigned pos = (lx_uirep_ref_head + lx_uirep_ref_count) % LX_UIREP_REFUSALS;
    if (lx_uirep_ref_count == LX_UIREP_REFUSALS) {
        lx_uirep_ref_head = (lx_uirep_ref_head + 1u) % LX_UIREP_REFUSALS;
    } else {
        ++lx_uirep_ref_count;
    }
    lx_uirep_refusals[pos].tick = stats.issued;
    lx_uirep_refusals[pos].what = what ? what : "?";
    lx_uirep_refusals[pos].why = why ? why : "?";
    lx_uirep_refusals[pos].detail[0] = 0;
}

static void lx_uirep_async_fail(const char *why) {
    if (InterlockedCompareExchange(&lx_split_hold.apart, 0, 0)) {
        lx_split_hold_note(LX_UIREP_STOP_REASON, why, stats.issued);
        InterlockedIncrement64(&lx_split_hold.sections);
        lx_split_hold.last_kind = why ? why : "split";
        return;
    }
    lx_uirep_fail_why = why ? why : "ui_replay";
    lx_uirep_stopped = 1;
}

/* ---- Component lookup & 12-byte portable reference codec ---- */

static unsigned char *lx_uirep_component(uint64_t runtime) {
    if (!runtime) {
        return NULL;
    }
    if (lx_uirep_comp_override) {
        return lx_uirep_comp_override(runtime);
    }
    if (!image) {
        return NULL;
    }
    void *map = world_component_map ? *world_component_map : NULL;
    if (!map && !gate_read_local(LX(LX_COMPONENT_MAP_VA), &map, 8)) {
        return NULL;
    }
    if (!map) {
        return NULL;
    }
    lxw_find_fn find = world_find ? world_find : (lxw_find_fn)(void *)LX(LX_FIND_VA);
    return (unsigned char *)find(map, runtime, 0, 0);
}

static uint64_t lx_uirep_portable_of(uint64_t runtime) {
    if (lx_uirep_portable_override) {
        return lx_uirep_portable_override(runtime);
    }
    unsigned klass = 0;
    return world_identity_key(runtime, &klass);
}

static uint32_t lx_uirep_ref_check(uint64_t portable) {
    if (!portable) {
        return 0;
    }
    uint64_t h = lockstep_seed(LX_UIREP_DOMAIN, portable, 0, 0, 0, 0);
    uint32_t c = (uint32_t)(h ^ (h >> 32));
    return c ? c : 1u;
}

static void lx_uirep_put_ref(unsigned char out[LX_UIREP_REF], uint64_t runtime) {
    uint32_t check = lx_uirep_ref_check(lx_uirep_portable_of(runtime));
    memcpy(out, &runtime, 8);
    memcpy(out + 8, &check, 4);
}

/* X4 has ended this object (life byte 2, the same step on every client). It stays in the ID table while anybody holds a
 * handle, this client's menus too. A wreck is not ended (0). */
static int lx_uirep_ended(const unsigned char *comp) {
    unsigned char life = 0;
    return gate_read_local(comp + LXW_OBJ_STATE, &life, 1) && life == 2;
}

/* 1 resolved, 0 gone (same on every client; an object X4 has ended counts as gone), -1 mismatch (stops session). */
static int lx_uirep_resolve(const unsigned char ref[LX_UIREP_REF], uint64_t *runtime_out,
                            unsigned char **comp_out) {
    uint64_t runtime = 0;
    uint32_t want = 0;
    memcpy(&runtime, ref, 8);
    memcpy(&want, ref + 8, 4);
    if (!runtime) {
        return 0;
    }
    unsigned char *comp = lx_uirep_component(runtime);
    if (!comp || lx_uirep_ended(comp)) {
        return 0;
    }
    uint32_t have = lx_uirep_ref_check(lx_uirep_portable_of(runtime));
    if (want && have && want != have) {
        return -1;
    }
    if (runtime_out) {
        *runtime_out = runtime;
    }
    if (comp_out) {
        *comp_out = comp;
    }
    return 1;
}

static uint64_t lx_uirep_reverse_saved(uint64_t saved) {
    if (!saved) {
        return 0;
    }
    if (lx_uirep_reverse_override) {
        return lx_uirep_reverse_override(saved);
    }
    /* Scan sealed world identity table for unique runtime ID matching saved key. */
    uint64_t found = 0;
    for (unsigned i = 0; i < world_identity_count; i++) {
        if (world_identities[i].saved == saved) {
            if (found && found != world_identities[i].runtime) {
                return 0;
            }
            found = world_identities[i].runtime;
        }
    }
    return found;
}

/* ---- Local UI phase tracking ---- */

static void lx_uicode_ui(int enter);

static LARGE_INTEGER lx_uirep_sb_t0;

static void lx_uirep_ui_enter(void) {
    long d = InterlockedIncrement(&lx_uirep_ui_depth);
    if (d == 1) {
        QueryPerformanceCounter(&lx_uirep_sb_t0);
        lx_uicode_ui(1);
    }
}

static void lx_uirep_ui_leave(void) {
    long d = InterlockedDecrement(&lx_uirep_ui_depth);
    if (d == 0) {
        LARGE_INTEGER t1;
        QueryPerformanceCounter(&t1);
        if (lx_uirep_sb_t0.QuadPart) {
            lx_sb_add_ui_us(ft_us(lx_uirep_sb_t0, t1));
            lx_uirep_sb_t0.QuadPart = 0;
        }
        lx_uicode_ui(0);
    } else if (d < 0) {
        InterlockedExchange(&lx_uirep_ui_depth, 0);
    }
}

static int lx_uirep_capture_now(void) {
    if (!lx_uirep_armed || lx_uirep_stopped || !stats.active || boot_phase != 3) {
        return 0;
    }
    if (InterlockedCompareExchange(&lx_uirep_replaying, 0, 0)) {
        return 0;
    }
    return lx_pres_is_open() || InterlockedCompareExchange(&lx_uirep_ui_depth, 0, 0) > 0;
}

static int lx_uirep_slot_ship_for(uint64_t runtime, unsigned slot) {
    if (!runtime) {
        return 0;
    }
    for (unsigned i = 0; i < lx_pilot_slot_count && i < LX_PILOT_SLOTS; i++) {
        if (i + 1u == slot) {
            continue;
        }
        if (lx_pilot_slots[i].resolved && lx_pilot_slots[i].runtime == runtime) {
            return 1;
        }
    }
    return 0;
}

static unsigned char *lx_uirep_slot_player(unsigned slot) {
    if (slot == 1u) {
        unsigned char **ps = lx_universe_player_slot();
        return ps ? *ps : NULL;
    }
    if (slot >= 2u && slot <= LX_VPL_SLOTS_MAX) {
        return lx_pslots[slot].player;
    }
    return NULL;
}

/* ---- Real ELF64 611726 pins ---- */

typedef struct {
    uint32_t va, size;
    const char *sha;
    unsigned char pro[8];
} lx_ui_pin_entry;

static const lx_ui_pin_entry lx_uirep_pin_table[] = {
        {LX_UI_START_ACT_FFI_VA, 64u, "437a50ab75bc218e218b59b9577460460fc36862e8175d6975d20fa56859f5dd",
         {0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54}},
        {LX_UI_STOP_ACT_FFI_VA, 64u, "5b89ff0f798aa5527553e9cc28328f0f3e5ad24d829b586f485464de82e29e74",
         {0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54}},
        {LX_UI_START_ACT_VA, 64u, "fb976fa245088a79f6924d20b62621934cd89738732f59b39ae0791233b8bd67",
         {0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54}},
        {LX_UI_STOP_ACT_VA, 64u, "8581dae53ab7c6af7fbf601b93262aea7557c831a2911b3771fba0b66a3d8821",
         {0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54}},
        {LX_UI_SET_SOFTTARGET_VA, 64u, "3551ed4be327cc6883b3f266e4972d2bb343641fb55ebcd152860051d00e0075",
         {0x41, 0x54, 0x48, 0x89, 0xf8, 0x55, 0x53, 0x48}},
        {LX_UI_REMOVE_ORDERS_VA, 64u, "2a57728ed8df9fa453c495a749e17c13366eecb853ed924b964162c680f5a3d8",
         {0x55, 0x53, 0x48, 0x89, 0xfb, 0x48, 0x83, 0xec}},
        {LX_UI_REMOVE_ORDERS2_VA, 64u, "cb02d39e1538321050d7e43ddab919eafb03ad4523ceadf523c9692cd37b9c0d",
         {0x41, 0x55, 0x41, 0x54, 0x55, 0x53, 0x48, 0x89}},
        {LX_UI_TOGGLE_AP_VA, 48u, "79b331a45ac166d5aa9cb5749ed94f9e65608c2f38fa7f0779d832b575bad65b",
         {0x48, 0x8b, 0x15, 0xb1, 0x25, 0x1b, 0x03, 0x48}},
        {LX_UI_QUICK_DOCK_VA, 48u, "511429c3085b6f702a6d34518a34304d8406e16303b09ebaa7b2b235fccc6a41",
         {0x48, 0x8b, 0x15, 0x11, 0x32, 0x1b, 0x03, 0x48}},
        {LX_UI_REQ_DOCK_VA, 64u, "2b92ff1829dc5a77fd976cfab158fcc452d32272f5cedda4cb23bb29bfa9b130",
         {0x41, 0x54, 0x55, 0x53, 0x48, 0x89, 0xfb, 0x48}},
        {LX_UI_UNDOCK_VA, 64u, "ed72188c2d55b22bf12325bba230b8ec798cd18b4fef61ca66bec00fd739326f",
         {0x41, 0x55, 0x41, 0x54, 0x4c, 0x8d, 0x25, 0x35}},
        {LX_UI_WGROUP_ACTIVE_VA, 64u, "864a12ef019d1c48121b68e93e3619a579bc15385f939eb9267658c0f47f0efa",
         {0x41, 0x55, 0x41, 0x54, 0x55, 0x53, 0x48, 0x89}},
        {LX_UI_TOGGLE_FASSIST_VA, 64u, "801aa9dd7cf5e432cf4e7cb7a4f268134b421781afabe8445a0252fef073ada8",
         {0x48, 0x8b, 0x15, 0x71, 0x25, 0x1b, 0x03, 0x53}},
        {LX_UI_DROP_CARGO_VA, 64u, "1d74b99ad8039cfc35abd2804365985f2a7dcd4b3e0c257fb496d6c4a794df86",
         {0x55, 0x48, 0x89, 0xe5, 0x41, 0x56, 0x41, 0x55}},
        {LX_UI_CREATE_ORDER3_VA, 64u, "7e8040a85908ca97c9823816f3f1c692106f063e020ab4713f2160b010449159",
         {0x41, 0x57, 0x41, 0x56, 0x49, 0x89, 0xfe, 0x41}},
        {LX_UI_ENABLE_ORDER_VA, 64u, "1f5b98b84ef1b73d0b26dff4f355045459d71aa668e20aba82df96306ab24f69",
         {0x41, 0x54, 0x55, 0x48, 0x89, 0xfd, 0x53, 0x48}},
        {LX_UI_ADJUST_ORDER_VA, 64u, "379985151a2c1966e5701b1c60446ce26760a1badaaa9cc9e13d09cbeab1bf32",
         {0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54}},
        {LX_UI_REMOVE_ORDER2_VA, 64u, "ae2f555717269685c832d0b432af882bceb997d9fcf412bea48c11f635f3f98f",
         {0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54}},
        {LX_UI_RESET_LOOP_VA, 64u, "8e64cc2fbe88a4bfda01ede75defa847844fa30126e357509ee417310bf2d62a",
         {0x55, 0x53, 0x48, 0x89, 0xfb, 0x48, 0x83, 0xec}},
};

static int lx_ui_check_pin_list(const lx_ui_pin_entry *tab, unsigned n, uint32_t *failed_va) {
    if (!image) {
        if (failed_va) {
            *failed_va = 0;
        }
        return 0;
    }
    for (unsigned i = 0; i < n; i++) {
        if (!lx_pslot_code_pin(tab[i].va, tab[i].size, tab[i].sha, tab[i].pro, 4u)) {
            if (failed_va) {
                *failed_va = tab[i].va - LX_IMAGE_BASE;
            }
            return 0;
        }
    }
    return 1;
}

static int lx_uirep_pins(void) {
    if (!lx_uirep_pins_checked) {
        int ok = lx_ui_check_pin_list(lx_uirep_pin_table,
                                      (unsigned)(sizeof(lx_uirep_pin_table) / sizeof(*lx_uirep_pin_table)),
                                      &lx_uirep_pin_failed);
        lx_uirep_pins_checked = ok ? 1 : -1;
    }
    return lx_uirep_pins_checked == 1;
}

/* ---- Forward declarations for sub-families ---- */

static int lx_uibuild_armed, lx_uibuild_long_on;
static int lx_uimis_armed, lx_uifac_armed, lx_uiinv_armed, lx_uiguard_armed;
static unsigned lx_uiguard_groups;

static unsigned lx_uibuild_part_head(void) {
    return lx_uibuild_long_on ? 5u : 3u;
}

/* ---- Section validation, push, take, stage, and Lua drain ---- */

static int lx_uirep_event_ok(unsigned slot, unsigned op, const unsigned char *data, unsigned n,
                             const char **why) {
    if (slot < 1u || slot > LX_PILOT_SLOTS) {
        *why = "ui_slot";
        return 0;
    }
    switch (op) {
        case LX_UIREP_OP_ACTIVITY_START:
        case LX_UIREP_OP_ACTIVITY_STOP:
            if (!(lx_uirep_families & LX_UIREP_FAMILY_TRAVEL) || n != 2u || data[1] > 1u || data[0] < 1u ||
                data[0] > 4u) {
                *why = "ui_activity";
                return 0;
            }
            return 1;
        case LX_UIREP_OP_TARGET_SET:
            if (!(lx_uirep_families & LX_UIREP_FAMILY_TARGET) || n != LX_UIREP_REF + 1u + LX_UIREP_OFFSET ||
                data[LX_UIREP_REF] > 1u) {
                *why = "ui_target";
                return 0;
            }
            return 1;
        case LX_UIREP_OP_TARGET_CLEAR:
            if (!(lx_uirep_families & LX_UIREP_FAMILY_TARGET) || n != LX_UIREP_REF) {
                *why = "ui_target";
                return 0;
            }
            return 1;
        case LX_UIREP_OP_ORDERS_CLEAR:
            if (!(lx_uirep_families & LX_UIREP_FAMILY_ORDERS) || n != LX_UIREP_REF) {
                *why = "ui_orders";
                return 0;
            }
            return 1;
        case LX_UIREP_OP_ORDERS_CLEAR2:
            if (!(lx_uirep_families & LX_UIREP_FAMILY_ORDERS) || n != LX_UIREP_REF + 1u ||
                data[LX_UIREP_REF] > 3u) {
                *why = "ui_orders";
                return 0;
            }
            return 1;
        case LX_UIREP_OP_LUA_CALL:
            if (!(lx_uirep_families & LX_UIREP_FAMILY_ORDERS) || !n) {
                *why = "ui_orders";
                return 0;
            }
            return 1;
        case LX_UIREP_OP_QUEUE:
        case LX_UIREP_OP_QUEUE_PARAM:
        case LX_UIREP_OP_QUEUE_LIST:
            if (!(lx_uirep_families & LX_UIREP_FAMILY_QUEUE) || !n) {
                *why = "ui_queue";
                return 0;
            }
            return 1;
        case LX_UIREP_OP_LUA_GLOBAL:
            if (!(lx_uirep_families & LX_UIREP_FAMILY_EVENTS) || n < 2u || !data[0] ||
                data[0] > LX_UIREP_LUA_GLOBALS) {
                *why = "ui_events";
                return 0;
            }
            return 1;
        case LX_UICS_OP:
        case LX_UIPEV_OP:
            if (!n) {
                *why = "ui_op";
                return 0;
            }
            return 1;
        case LX_UITRADE_OP_LUA:
        case LX_UITRADE_OP_FFI:
            if (!(lx_uirep_families & LX_UIREP_FAMILY_TRADE) || !n) {
                *why = "ui_trade";
                return 0;
            }
            return 1;
        case LX_UIINV_OP_CLICK:
            if (!(lx_uirep_families & LX_UIREP_FAMILY_INVENTORY) || n < 2u || !data[0] ||
                data[0] > LX_UIINV_KINDS) {
                *why = "ui_inventory";
                return 0;
            }
            return 1;
        case LX_UIREP_OP_CALL:
            if (!n) {
                *why = "ui_call";
                return 0;
            }
            return 1;
        case LX_UIBUILD_OP_PART:
            if (!(lx_uirep_families & (LX_UIREP_FAMILY_BUILD | LX_UIREP_FAMILY_ASSETS)) ||
                n <= lx_uibuild_part_head()) {
                *why = "ui_build";
                return 0;
            }
            return 1;
        case LX_UIBULK_OP_PART:
            if (!n) {
                *why = "ui_bulk";
                return 0;
            }
            return 1;
        case LX_UIFAC_OP_PART:
            if (!(lx_uirep_families & LX_UIREP_FAMILY_FACTION) || n < 4u) {
                *why = "ui_faction";
                return 0;
            }
            return 1;
        case LX_UIREP_OP_MISSION:
            if (!(lx_uirep_families & LX_UIREP_FAMILY_MISSIONS) || !n) {
                *why = "ui_missions";
                return 0;
            }
            return 1;
        case LX_UIREP_OP_CONVERSATION:
            if (!(lx_uirep_families & (LX_UIREP_FAMILY_MISSIONS | LX_UIREP_FAMILY_CONVERSATION)) || !n) {
                *why = "ui_conversation";
                return 0;
            }
            return 1;
        default:
            *why = "ui_op";
            return 0;
    }
}

static int lx_uirep_section_ok(unsigned slot, const unsigned char *b, unsigned n, uint16_t *capture16,
                               const char **why) {
    if (n < LX_UIREP_HEAD + 2u || n > LX_UIREP_SECTION_MAX || b[0] != LX_UIREP_VERSION) {
        *why = "ui_section";
        return 0;
    }
    unsigned count = b[3], at = LX_UIREP_HEAD;
    if (!count || count > LX_UIREP_EVENTS_MAX) {
        *why = "ui_section";
        return 0;
    }
    for (unsigned i = 0; i < count; i++) {
        if (n - at < 2u) {
            *why = "ui_section";
            return 0;
        }
        unsigned op = b[at], len = b[at + 1u];
        at += 2u;
        if (len > n - at || len > LX_UIREP_EVENT_MAX) {
            *why = "ui_section";
            return 0;
        }
        if (!lx_uirep_event_ok(slot, op, b + at, len, why)) {
            return 0;
        }
        at += len;
    }
    if (at != n) {
        *why = "ui_section";
        return 0;
    }
    if (capture16) {
        *capture16 = (uint16_t)(b[1] | ((uint16_t)b[2] << 8));
    }
    return 1;
}

static int lx_uirep_push(unsigned op, const unsigned char *data, unsigned n) {
    if (!lx_uirep_armed || lx_uirep_stopped || !n || n > LX_UIREP_EVENT_FIT) {
        lx_uirep_note_refusal(lx_uirep_op_name(op), n > LX_UIREP_EVENT_FIT ? "too_long" : "closed");
        return 0;
    }
    if (lx_uirep_q_count >= LX_UIREP_QUEUE) {
        lx_uirep_note_refusal(lx_uirep_op_name(op), "queue_full");
        return 0;
    }
    unsigned pos = (lx_uirep_q_head + lx_uirep_q_count) % LX_UIREP_QUEUE;
    lx_uirep_queue[pos].op = (unsigned char)op;
    lx_uirep_queue[pos].length = (unsigned char)n;
    memcpy(lx_uirep_queue[pos].data, data, n);
    ++lx_uirep_q_count;
    InterlockedIncrement64(&lx_uirep_pushed);
    return 1;
}

static unsigned lx_uirep_part_grow(lx_uirep_event *e, lx_uirep_event *next, unsigned room) {
    const unsigned head = lx_uibuild_part_head(), w = (head - 1u) / 2u;
    if ((head != 3u && head != 5u) || e->op != LX_UIBUILD_OP_PART || next->op != LX_UIBUILD_OP_PART ||
        e->length <= head || next->length <= head + 1u || e->length >= LX_UIREP_EVENT_MAX ||
        room <= e->length || e->data[0] != next->data[0] ||
        memcmp(e->data + 1u + w, next->data + 1u + w, w)) {
        return 0;
    }
    unsigned index = 0, after = 0;
    for (unsigned i = 0; i < w; i++) {
        index |= (unsigned)e->data[1u + i] << (8u * i);
        after |= (unsigned)next->data[1u + i] << (8u * i);
    }
    if (after != index + 1u) {
        return 0;
    }
    unsigned m = LX_UIREP_EVENT_MAX - e->length;
    if (m > room - e->length) {
        m = room - e->length;
    }
    if (m > next->length - head - 1u) {
        m = next->length - head - 1u;
    }
    memcpy(e->data + e->length, next->data + head, m);
    memmove(next->data + head, next->data + head + m, next->length - head - m);
    e->length = (unsigned char)(e->length + m);
    next->length = (unsigned char)(next->length - m);
    return m;
}

static int lx_uirep_lane_ref(const lx_uirep_event *e, unsigned char id[BLANE_ID]) {
    if (e->op != LX_UIBUILD_OP_PART || e->length != LX_UIREP_LANE_REF || e->data[1] || e->data[2] ||
        e->data[3] || e->data[4]) {
        return 0;
    }
    memcpy(id, e->data + 5, BLANE_ID);
    return 1;
}

static void lx_uirep_take_out(const unsigned *pick, unsigned count) {
    if (pick[count - 1u] != count - 1u) {
        unsigned w = pick[count - 1u], p = count;
        for (unsigned q = pick[count - 1u] + 1u; q-- > 0;) {
            if (p && pick[p - 1u] == q) {
                --p;
                continue;
            }
            if (w != q) {
                lx_uirep_queue[(lx_uirep_q_head + w) % LX_UIREP_QUEUE] =
                        lx_uirep_queue[(lx_uirep_q_head + q) % LX_UIREP_QUEUE];
            }
            --w;
        }
    }
    lx_uirep_q_head = (lx_uirep_q_head + count) % LX_UIREP_QUEUE;
    lx_uirep_q_count -= count;
}

static unsigned lx_uirep_take_as(uint64_t tick, unsigned budget, unsigned char *out, int mode) {
    if (budget > LX_UIREP_SECTION_MAX) {
        budget = LX_UIREP_SECTION_MAX;
    }
    if (!lx_uirep_q_count) {
        return 0;
    }
    while (lx_uirep_q_count && lx_uirep_queue[lx_uirep_q_head].length > LX_UIREP_EVENT_FIT) {
        lx_uirep_note_refusal(lx_uirep_op_name(lx_uirep_queue[lx_uirep_q_head].op), "never_fits");
        lx_uirep_q_head = (lx_uirep_q_head + 1u) % LX_UIREP_QUEUE;
        --lx_uirep_q_count;
    }
    if (!lx_uirep_q_count) {
        return 0;
    }
    unsigned at = LX_UIREP_HEAD, count = 0, held = 0;
    unsigned pick[LX_UIREP_EVENTS_MAX];
    for (unsigned q = 0; q < lx_uirep_q_count && count < LX_UIREP_EVENTS_MAX; q++) {
        lx_uirep_event *e = &lx_uirep_queue[(lx_uirep_q_head + q) % LX_UIREP_QUEUE];
        unsigned char lane_id[BLANE_ID];
        if (held && e->op == LX_UIBUILD_OP_PART) {
            continue;
        }
        if (lx_uirep_lane_ref(e, lane_id) && !blane_ok(lane_id)) {
            held = 1;
            continue;
        }
        if (at + 2u + e->length > budget) {
            break;
        }
        if (mode == 1 && q + 1u < lx_uirep_q_count) {
            lx_uirep_part_grow(e, &lx_uirep_queue[(lx_uirep_q_head + q + 1u) % LX_UIREP_QUEUE],
                               budget - at - 2u);
        }
        if (out) {
            out[at] = e->op;
            out[at + 1u] = e->length;
            memcpy(out + at + 2u, e->data, e->length);
        }
        at += 2u + e->length;
        pick[count++] = q;
    }
    if (held && mode != 2 && out) {
        ++blane.refs_held;
    }
    if (!count) {
        InterlockedIncrement64(&lx_uirep_waits);
        return 0;
    }
    if (mode == 2 || !out) {
        return at;
    }
    out[0] = LX_UIREP_VERSION;
    out[1] = (unsigned char)tick;
    out[2] = (unsigned char)(tick >> 8);
    out[3] = (unsigned char)count;
    lx_uirep_take_out(pick, count);
    InterlockedExchangeAdd64(&lx_uirep_taken, (LONG64)count);
    return at;
}

static int lx_uirep_stage(unsigned slot, const unsigned char *bytes, unsigned len, uint64_t now,
                          const char **why) {
    uint16_t cap16 = 0;
    if (!lx_uirep_section_ok(slot, bytes, len, &cap16, why)) {
        return 0;
    }
    uint64_t back = (uint16_t)(now - cap16);
    if (back > now) {
        *why = "ui_capture";
        return 0;
    }
    uint64_t capture = now - back;
    unsigned delay = lx_pilot_delay_of ? lx_pilot_delay_of(capture) : lx_pilot_delay;
    uint64_t apply_tick = capture + (uint64_t)delay;
    if (apply_tick < 1u) {
        apply_tick = 1u;
    }
    lx_uirep_staged *s = &lx_uirep_ring[slot - 1u][apply_tick % LX_UIREP_RING];
    if (s->present && s->tick == apply_tick) {
        if (s->length == len && !memcmp(s->bytes, bytes, len)) {
            return 1;
        }
        *why = "ui_dup";
        return 0;
    }
    s->tick = apply_tick;
    s->present = 1u;
    s->length = len;
    memcpy(s->bytes, bytes, len);
    InterlockedIncrement64(&lx_uirep_staged_n);
    return 1;
}

/* Native event application (runs inside path_release before stock records). */
static void lx_uirep_apply_native_event(unsigned slot, unsigned op, const unsigned char *data, unsigned len) {
    uint64_t ok = 0;
    if (op == LX_UIREP_OP_ACTIVITY_START || op == LX_UIREP_OP_ACTIVITY_STOP) {
        if (image && len == 2u) {
            int entered = slot >= 2u ? lx_pslot_enter(slot) : 1;
            if (entered) {
                unsigned char *p = lx_uirep_slot_player(slot);
                if (p) {
                    int32_t act = op == LX_UIREP_OP_ACTIVITY_START ? (int32_t)data[0] : 0;
                    memcpy(p + LX_UI_PLAYER_ACTIVITY_OFF, &act, 4);
                    ok = 1;
                }
                if (slot >= 2u) {
                    lx_pslot_leave();
                }
            }
        }
    } else if (op == LX_UIREP_OP_TARGET_SET || op == LX_UIREP_OP_TARGET_CLEAR) {
        uint64_t rt = 0;
        unsigned char *comp = NULL;
        int r = lx_uirep_resolve(data, &rt, &comp);
        if (r < 0) {
            lx_uirep_async_fail("ui_ref_mismatch");
            return;
        }
        unsigned char *p = lx_uirep_slot_player(slot);
        if (p) {
            uint64_t val = (op == LX_UIREP_OP_TARGET_SET && r > 0) ? rt : 0;
            memcpy(p + LX_PLAYER_SOFT_TARGET, &val, 8);
            ok = 1;
        }
    }
    lx_uirep_frame_hash = lockstep_seed(LX_UIREP_DOMAIN, lx_uirep_frame_hash, slot, op, ok, len);
    ++lx_uirep_frame_events;
    if (ok) {
        ++lx_uirep_frame_ok;
    } else {
        ++lx_uirep_frame_fail;
    }
    InterlockedIncrement64(&lx_uirep_applied);
}

static int lx_uirep_lua_events(uint64_t tick, char *out, size_t cap) {
    size_t pos = 0;
    out[0] = 0;
    for (unsigned s = 0; s < LX_PILOT_SLOTS; s++) {
        lx_uirep_staged *st = &lx_uirep_ring[s][tick % LX_UIREP_RING];
        if (!st->present || st->tick != tick) {
            continue;
        }
        unsigned count = st->bytes[3], at = LX_UIREP_HEAD;
        for (unsigned i = 0; i < count && at + 2u <= st->length; i++) {
            unsigned op = st->bytes[at], len = st->bytes[at + 1u];
            at += 2u;
            if (at + len > st->length) {
                break;
            }
            if (op >= LX_UIREP_OP_LUA_FIRST) {
                char hex[2u * LX_UIREP_EVENT_MAX + 1u];
                lx_pilot_hex(st->bytes + at, len, hex);
                int n = snprintf(out + pos, cap - pos, "%s%u:%u:%s", pos ? ";" : "", s + 1u, op, hex);
                if (n <= 0 || pos + (size_t)n >= cap) {
                    return -1;
                }
                pos += (size_t)n;
            }
            at += len;
        }
    }
    return (int)pos;
}

static void lx_uirep_result(uint64_t tick, int ok) {
    if (lx_uirep_frame_tick != tick) {
        lx_uirep_frame_tick = tick;
        lx_uirep_frame_hash = lockstep_seed(LX_UIREP_DOMAIN, tick, 0, 0, 0, 0);
        lx_uirep_frame_events = lx_uirep_frame_ok = lx_uirep_frame_fail = 0;
    }
    ++lx_uirep_frame_events;
    if (ok) {
        ++lx_uirep_frame_ok;
    } else {
        ++lx_uirep_frame_fail;
    }
    lx_uirep_frame_hash = lockstep_seed(LX_UIREP_DOMAIN, lx_uirep_frame_hash, tick, (uint64_t)(ok ? 1 : 0),
                                        lx_uirep_frame_events, 0);
    InterlockedIncrement64(&lx_uirep_lua_results);
}

static uint32_t lx_uirep_q_map(unsigned slot, uint64_t ctl, uint32_t idx, uint32_t seen) {
    for (unsigned i = 0; i < lx_uirep_q_alias_count; i++) {
        const lx_uirep_q_alias *a = &lx_uirep_q_aliases[i];
        if (a->slot == slot && a->ctl == ctl && a->predicted == idx && a->seq >= seen) {
            return a->real;
        }
    }
    return idx;
}

/* ---- ui_codes (presentation/ui/replay/ui_codes.h twin) ---- */

static struct {
    int on, pending, window, in_probe;
    uint32_t canon, probe_start;
    uint64_t moves, rewinds, rewound, kept, large;
    const char *why;
    volatile uint32_t *counter_test;
} lx_uicode = {.why = "-"};

static volatile uint32_t *lx_uicode_counter(void) {
    return lx_uicode.counter_test ? lx_uicode.counter_test : (volatile uint32_t *)(void *)LX(LX_UICODE_COUNTER_VA);
}

static uint32_t lx_uicode_drawn(uint32_t a, uint32_t b) {
    return (b - a) & LX_UICODE_WRAP;
}

static int lx_uicode_sites_ok(void) {
    static const unsigned char between[62] = {
            0x81, 0xff, 0xff, 0xff, 0xff, 0x00, 0x77, 0x78, 0x48, 0xba, 0x0d, 0x00, 0x00, 0x80, 0x02, 0x00,
            0x00, 0x80, 0x8d, 0x47, 0x01, 0x48, 0x89, 0xc7, 0x48, 0x0f, 0xaf, 0xc0, 0x48, 0x89, 0xc6, 0x48,
            0xf7, 0xe2, 0x89, 0xf0, 0x48, 0xc1, 0xea, 0x1f, 0x49, 0x89, 0xd0, 0x49, 0xc1, 0xe0, 0x1e, 0x49,
            0x29, 0xd0, 0x49, 0xc1, 0xe0, 0x02, 0x49, 0x29, 0xd0, 0x44, 0x29, 0xc0, 0x01, 0xc1};
    unsigned char b[0x50];
    if (!image || !gate_read_local(LX(LX_UICODE_GEN_VA), b, sizeof(b))) {
        return 0;
    }
    if (b[2] != 0x8b || b[3] != 0x3d || b[0x46] != 0x89 || b[0x47] != 0x3d) {
        return 0;
    }
    if (memcmp(b + 8, between, sizeof(between)) != 0) {
        return 0;
    }
    int32_t ld = 0, st = 0;
    memcpy(&ld, b + 4, 4);
    memcpy(&st, b + 0x48, 4);
    uintptr_t gen = (uintptr_t)LX(LX_UICODE_GEN_VA);
    uintptr_t ctr = (uintptr_t)LX(LX_UICODE_COUNTER_VA);
    return (gen + 8u + (intptr_t)ld) == ctr && (gen + 0x4cu + (intptr_t)st) == ctr;
}

static int lx_uicode_live(void) {
    return lx_uicode.on && !lx_uirep_stopped && GetCurrentThreadId() == ui_thread &&
           !(boot_mode && boot_phase < 3);
}

static void lx_uicode_snapshot(void) {
    lx_uicode.canon = *lx_uicode_counter();
    lx_uicode.window = 1;
}

static void lx_uicode_rewind(void) {
    if (!lx_uicode.window) {
        return;
    }
    uint32_t now = *lx_uicode_counter();
    if (now == lx_uicode.canon) {
        return;
    }
    uint32_t drawn = lx_uicode_drawn(lx_uicode.canon, now);
    if (drawn > LX_UICODE_LOCAL_MAX) {
        ++lx_uicode.large;
        lx_uicode.canon = now;
        return;
    }
    lx_uicode.rewound += drawn;
    ++lx_uicode.rewinds;
    *lx_uicode_counter() = lx_uicode.canon;
}

static void lx_uicode_ui(int enter) {
    if (!lx_uicode_live()) {
        lx_uicode.window = 0;
        lx_uicode.in_probe = 0;
        return;
    }
    if (enter) {
        ++lx_uicode.moves;
        lx_uicode.in_probe = 0;
        lx_uicode_snapshot();
    } else {
        if (!lx_uicode.in_probe) {
            lx_uicode_rewind();
        }
        lx_uicode.window = 0;
        lx_uicode.in_probe = 0;
    }
}

static void lx_uicode_probe(int on) {
    if (!lx_uicode_live() || !lx_uicode.window) {
        return;
    }
    if (on) {
        lx_uicode_rewind();
        lx_uicode.in_probe = 1;
        lx_uicode.probe_start = *lx_uicode_counter();
    } else {
        if (lx_uicode.in_probe) {
            lx_uicode.kept += lx_uicode_drawn(lx_uicode.probe_start, *lx_uicode_counter());
        }
        lx_uicode.in_probe = 0;
        lx_uicode_snapshot();
    }
}

static int lx_uicode_arm(void) {
    if (lx_uicode.on || lx_uicode.pending) {
        return 1;
    }
    if (!image) {
        lx_uicode.why = "no_image";
        return 0;
    }
    if (!lx_uicode_sites_ok()) {
        lx_uicode.why = "sites";
        return 0;
    }
    lx_uicode.window = lx_uicode.in_probe = 0;
    lx_uicode.canon = lx_uicode.probe_start = 0;
    lx_uicode.moves = lx_uicode.rewinds = lx_uicode.rewound = lx_uicode.kept = lx_uicode.large = 0;
    if (!lx_uirep_installed) {
        lx_uicode.pending = 1;
        lx_uicode.why = "pending";
        return 1;
    }
    lx_uicode.on = 1;
    lx_uicode.why = "-";
    return 1;
}

static void lx_uicode_installed(void) {
    if (!lx_uicode.pending) {
        return;
    }
    lx_uicode.pending = 0;
    lx_uicode.on = 1;
    lx_uicode.why = "-";
}

/* ---- ui_reload_hold (players/ui_reload_hold.h twin) ---- */

static int lx_uirh_armed, lx_uirh_patched, lx_uirh_held, lx_uirh_leave, lx_uirh_dropped;
static uint64_t lx_uirh_first_tick, lx_uirh_passes, lx_uirh_dropped_since;
static unsigned __int128 lx_uirh_orig, lx_uirh_patch_val;
static const char *lx_uirh_why = "-";

static int lx_uirh_pins(void) {
    static const unsigned char pro[8] = {0x48, 0x8d, 0x3d, 0x99, 0x3d, 0xe7, 0x02, 0xe8};
    if (!image || !lx_pslot_code_pin(LX_UIRH_SITE_VA, 0x30u,
                                     "75dc5203e69d4a14d8fbb771f3ad3d0b9c791784f0b6990c82bcc5e7607c530a", pro,
                                     3u)) {
        return 0;
    }
    unsigned char b[16];
    if (!gate_read_local(LX(LX_UIRH_WINDOW_VA), b, 16)) {
        return 0;
    }
    /* At +3 (0xfebe13): 0f 85 xx xx xx xx (jne rel32) */
    return b[3] == 0x0f && b[4] == 0x85;
}

static int lx_uirh_install(void) {
    if (lx_uirh_patched) {
        return 1;
    }
    unsigned char orig[16], patched[16];
    if (!gate_read_local(LX(LX_UIRH_WINDOW_VA), orig, 16) || orig[3] != 0x0f || orig[4] != 0x85) {
        lx_uirh_why = "reload_hold_install";
        return 0;
    }
    memcpy(patched, orig, 16);
    /* 6-byte canonical NOP: 66 0f 1f 44 00 00 */
    static const unsigned char nop6[6] = {0x66, 0x0f, 0x1f, 0x44, 0x00, 0x00};
    memcpy(patched + 3, nop6, 6);
    memcpy(&lx_uirh_orig, orig, 16);
    memcpy(&lx_uirh_patch_val, patched, 16);
    if (!gate_code_swap128(LX(LX_UIRH_WINDOW_VA), lx_uirh_orig, lx_uirh_patch_val)) {
        lx_uirh_why = "reload_hold_install";
        return 0;
    }
    lx_uirh_patched = 1;
    return 1;
}

static void lx_uirh_drop(void) {
    if (!lx_uirh_leave || lx_uirh_dropped || !lx_uirh_held || !image) {
        return;
    }
    volatile unsigned char *flag = (volatile unsigned char *)LX(LX_UIRH_FLAG_VA);
    if (*flag) {
        *flag = 0;
        lx_uirh_dropped = 1;
        lx_uirh_dropped_since = lx_uirh_first_tick;
    }
}

static void lx_uirh_restore(void) {
    if (!lx_uirh_patched) {
        return;
    }
    lx_uirh_drop();
    if (gate_code_swap128(LX(LX_UIRH_WINDOW_VA), lx_uirh_patch_val, lx_uirh_orig)) {
        lx_uirh_patched = 0;
    }
}

static int lx_uirh_pass(uint64_t tick) {
    if (!lx_uirh_armed) {
        return 1;
    }
    if (!lx_uirh_patched && !lx_uirh_install()) {
        return 0;
    }
    unsigned __int128 cur = 0;
    if (!gate_read_local(LX(LX_UIRH_WINDOW_VA), &cur, 16) || cur != lx_uirh_patch_val) {
        lx_uirh_why = "reload_hold_lost";
        return 0;
    }
    unsigned char flag = 0;
    if (gate_read_local(LX(LX_UIRH_FLAG_VA), &flag, 1) && flag) {
        if (!lx_uirh_held) {
            lx_uirh_held = 1;
            lx_uirh_first_tick = tick;
        }
        ++lx_uirh_passes;
    }
    return 1;
}

/* ---- ui_guard & neighbours (ui_compslot, ui_bulk, ui_plan_events, ended_note) ---- */

static int lx_uiguard_pins_checked;
static uint32_t lx_uiguard_pin_failed;
static const char *lx_uiguard_arm_why = "-";
static volatile LONG64 lx_uiguard_refused_n, lx_uiguard_passed_n, lx_uiguard_claimed_n;

static const lx_ui_pin_entry lx_uiguard_pin_table[] = {
        {LX_UI_COMPSLOT_ACT_VA, 64u, "8a650986ed69a0de82591f312547f66a54d66e51addb79ce23bf98ee8c158a09",
         {0x41, 0x55, 0x41, 0x54, 0x55, 0x53, 0x48, 0x89}},
        {LX_UI_DROP_INV_VA, 64u, "8239fc41ed5a8a770baff7596bcca609365aecb1f9db29449aa8fc4f17e5e71d",
         {0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x49, 0x89}},
        {LX_UI_ABORT_MISSION_VA, 64u, "33402c125cc53990c39227177576bebf86f3ca6a76ae1f46e1d9b1e38864ce59",
         {0x48, 0x85, 0xff, 0x0f, 0x84, 0xef, 0x00, 0x00}},
        {LX_UI_BUILD_TASK6_VA, 64u, "6713a9fd5f1a837f70632e12358c196122dfcb0ee750e96adeba14b37c361a62",
         {0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x49, 0x89}},
        {LX_UI_FAC_NAME_VA, 48u, "2f896814d9b81fc07ff613a86fbf112f444aefea228b508e103470491610bcab",
         {0x48, 0x85, 0xff, 0x74, 0x6b, 0x41, 0x55, 0x41}},
};

static int lx_uiguard_pins(void) {
    if (!lx_uiguard_pins_checked) {
        int ok = lx_ui_check_pin_list(lx_uiguard_pin_table,
                                      (unsigned)(sizeof(lx_uiguard_pin_table) / sizeof(*lx_uiguard_pin_table)),
                                      &lx_uiguard_pin_failed);
        lx_uiguard_pins_checked = ok ? 1 : -1;
    }
    return lx_uiguard_pins_checked == 1;
}

static unsigned lx_uiguard_count_for(unsigned groups) {
    unsigned n = 0;
    for (unsigned i = 0; i < 14u; i++) {
        if ((groups >> i) & 1u) {
            n += 8u;
        }
    }
    return n;
}

#define LX_UIBULK_MAX 4096u
typedef struct {
    unsigned seq, count, next, len, ready;
    uint64_t tick;
    unsigned char data[LX_UIBULK_MAX];
} lx_uibulk_rx;

static int lx_uics_armed, lx_uics_parts, lx_uics_suit_tele;
static uint64_t lx_uics_talk_pending;
static int lx_uibulk_armed, lx_uibulk_holding;
static unsigned lx_uibulk_hold_from, lx_uibulk_seq;
static lx_uibulk_rx lx_uibulk_rx_slot[LX_PILOT_SLOTS];
static int lx_uipev_armed, lx_uipev_events;
static struct {
    char cause[24];
    int reason;
    uint64_t tick;
} lx_end_note;

/* ---- ui_trade (presentation/ui/menus/ui_trade.h twin) ---- */

static int lx_uitrade_pins_checked, lx_uitrade_scope_open;
static uint32_t lx_uitrade_pin_failed;
static void *lx_uitrade_saved_faction, *lx_uitrade_expected_faction;
static volatile LONG64 lx_uitrade_runs, lx_uitrade_skipped, lx_uitrade_scopes;

static const lx_ui_pin_entry lx_uitrade_pin_table[] = {
        {LX_UI_ADD_MONEY_FFI_VA, 40u, "664a169f9181db8cd33c29494ce4a340b0e42e8364574d1f98e32a4673462453",
         {0x48, 0x8b, 0x05, 0x61, 0x4d, 0x1f, 0x03, 0x48}},
        {LX_UI_FACTION_ADD_MONEY_VA, 64u, "422dd207ea605f0ed25448df861d91b71d4d47746d3a27832527f3041a1dfd1a",
         {0x41, 0x57, 0x4d, 0x89, 0xc7, 0x41, 0x56, 0x49}},
};

static int lx_uitrade_pins(void) {
    if (!lx_uitrade_pins_checked) {
        int ok = lx_ui_check_pin_list(lx_uitrade_pin_table,
                                      (unsigned)(sizeof(lx_uitrade_pin_table) / sizeof(*lx_uitrade_pin_table)),
                                      &lx_uitrade_pin_failed);
        lx_uitrade_pins_checked = ok ? 1 : -1;
    }
    return lx_uitrade_pins_checked == 1;
}

static int lx_uitrade_wanted(void) {
    return lx_uirep_armed && (lx_uirep_families & LX_UIREP_FAMILY_TRADE) != 0;
}

static void *lx_uitrade_slot_faction(unsigned slot) {
    (void)slot;
    void *f = NULL;
    if (!image || !gate_read_local(LX(LX_UI_PLAYER_FACTION_VA), &f, 8)) {
        return NULL;
    }
    return f;
}

static int lx_uitrade_scope_enter(unsigned slot) {
    if (lx_uitrade_scope_open || !InterlockedCompareExchange(&lx_uirep_replaying, 0, 0)) {
        return -1;
    }
    void *f = lx_uitrade_slot_faction(slot);
    if (!f) {
        return -1;
    }
    void **pf = (void **)LX(LX_UI_PLAYER_FACTION_VA);
    if (*pf == f) {
        return 0;
    }
    lx_uitrade_saved_faction = *pf;
    lx_uitrade_expected_faction = f;
    *pf = f;
    lx_uitrade_scope_open = 1;
    InterlockedIncrement64(&lx_uitrade_scopes);
    return 1;
}

static int lx_uitrade_scope_leave(void) {
    if (!lx_uitrade_scope_open) {
        return 1;
    }
    void **pf = (void **)LX(LX_UI_PLAYER_FACTION_VA);
    int ok = *pf == lx_uitrade_expected_faction;
    *pf = lx_uitrade_saved_faction;
    lx_uitrade_scope_open = 0;
    lx_uitrade_saved_faction = lx_uitrade_expected_faction = NULL;
    return ok;
}

/* Read balance from U::Faction -> +0x280 -> +0x2e0 account ID -> g_AccountMap -> vtable slot 3. */
static int lx_uitrade_balance(void *faction, int64_t *cents_out) {
    if (!faction || !image) {
        return 0;
    }
    unsigned char *fdata = NULL;
    uint64_t acc_id = 0;
    if (!gate_read_local((unsigned char *)faction + LX_UI_FACTION_DATA_OFF, &fdata, 8) || !fdata ||
        !gate_read_local(fdata + LX_UI_FACTION_ACCOUNT_OFF, &acc_id, 8) || !acc_id) {
        return 0;
    }
    unsigned char *amap = NULL;
    if (!gate_read_local(LX(LX_UI_ACCOUNT_MAP_VA), &amap, 8) || !amap) {
        return 0;
    }
    uint32_t low = (uint32_t)(acc_id & 0x3ffffu);
    if (!low) {
        return 0;
    }
    --low;
    unsigned char *bank = NULL;
    if (!gate_read_local(amap + 0x60u + (size_t)(low >> 15) * 8u, &bank, 8) || !bank) {
        return 0;
    }
    uint32_t idx = low & 0x7fffu;
    unsigned char *block = bank + (size_t)(idx / 3u) * 32u;
    uint32_t slot = idx % 3u, flags = 0;
    unsigned char *acc = NULL;
    if (!gate_read_local(block + 0x1cu, &flags, 4) || !((flags >> (16u + slot * 4u)) & 1u) ||
        !gate_read_local(block + (size_t)slot * 8u, &acc, 8) || !acc) {
        return 0;
    }
    void **vt = NULL;
    if (!gate_read_local(acc, &vt, 8) || !vt) {
        return 0;
    }
    int64_t (*get_bal)(void *) = NULL;
    if (!gate_read_local(vt + LX_UI_ACCOUNT_BALANCE_SLOT, &get_bal, 8) || !get_bal) {
        return 0;
    }
    *cents_out = get_bal(acc);
    return 1;
}

/* ---- ui_build (presentation/ui/menus/ui_build.h twin) ---- */

#define LX_UIBUILD_BATCH_MAX 4096u
#define LX_UIBUILD_FACTION_ID 32u
#define LX_UIBUILD_LUA_MAX 4u

typedef struct {
    unsigned seq, count, next, len, pos, ready;
    uint64_t hash;
    unsigned char data[LX_UIBUILD_BATCH_MAX];
} lx_uibuild_rx;

static int lx_uibuild_factions;
static const char *lx_uibuild_arm_why = "-";
static char lx_uibuild_fids[LX_PILOT_SLOTS][LX_UIBUILD_FACTION_ID];
static unsigned char lx_uibuild_tx[LX_UIBUILD_BATCH_MAX];
static unsigned lx_uibuild_tx_len, lx_uibuild_seq;
static lx_uibuild_rx lx_uibuild_rx_slot[LX_PILOT_SLOTS];
static struct {
    int sent_new;
    unsigned sent_parts, sent_seq, sent_bytes;
    uint64_t part_tick;
} lx_uibuild_stream;
static volatile LONG64 lx_uibuild_batches_tx, lx_uibuild_batches_rx, lx_uibuild_steps;

static const lx_ui_pin_entry lx_uibuild_pin_table[] = {
        {LX_UI_BUILD_TASK6_VA, 64u, "6713a9fd5f1a837f70632e12358c196122dfcb0ee750e96adeba14b37c361a62",
         {0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x49, 0x89}},
        {LX_UI_BUILD_MONEY_VA, 48u, "f4ef2acbbb63cc2df985d70507a98708c790333bfb3ba903ac63b2ed3e7daf1b",
         {0x55, 0x53, 0x48, 0x89, 0xfb, 0x48, 0x83, 0xec}},
        {LX_UI_BUILD_PLOT_VA, 64u, "68c50458aa7b481b07740f408e4827eb424650ad1f3aeac5acfe566e16ebb80f",
         {0x41, 0x57, 0x31, 0xc9, 0x66, 0x41, 0x0f, 0x7e}},
        {LX_UI_BUILD_CANCEL_VA, 64u, "b3ac0ed10bc1f5d77424754b2ed613f00d979982ef959f2e3d8976bb7fdd84d4",
         {0x41, 0x54, 0x55, 0x48, 0x89, 0xfd, 0x53, 0x48}},
};

static int lx_uibuild_add_lua(unsigned id, const unsigned char *data, unsigned n, int scoped,
                              const char **why) {
    if (lx_uibuild_tx_len + 4u + n > LX_UIBUILD_BATCH_MAX) {
        *why = "batch_full";
        return 0;
    }
    lx_uibuild_tx[lx_uibuild_tx_len++] = (unsigned char)id;
    lx_uibuild_tx[lx_uibuild_tx_len++] = (unsigned char)(scoped ? 1u : 0u);
    lx_uibuild_tx[lx_uibuild_tx_len++] = (unsigned char)(n & 0xffu);
    lx_uibuild_tx[lx_uibuild_tx_len++] = (unsigned char)((n >> 8) & 0xffu);
    memcpy(lx_uibuild_tx + lx_uibuild_tx_len, data, n);
    lx_uibuild_tx_len += n;
    return 1;
}

static int lx_uibuild_flush(void) {
    if (!lx_uibuild_tx_len) {
        return 0;
    }
    unsigned head = lx_uibuild_part_head();
    unsigned chunk_max = LX_UIREP_EVENT_FIT - head;
    unsigned count = (lx_uibuild_tx_len + chunk_max - 1u) / chunk_max;
    unsigned seq = (++lx_uibuild_seq) & 0xffu;
    if (!seq) {
        seq = (++lx_uibuild_seq) & 0xffu;
    }
    unsigned off = 0;
    for (unsigned idx = 0; idx < count; idx++) {
        unsigned take = lx_uibuild_tx_len - off;
        if (take > chunk_max) {
            take = chunk_max;
        }
        unsigned char part[LX_UIREP_EVENT_FIT];
        part[0] = (unsigned char)seq;
        if (head == 3u) {
            part[1] = (unsigned char)idx;
            part[2] = (unsigned char)count;
        } else {
            part[1] = (unsigned char)(idx & 0xffu);
            part[2] = (unsigned char)((idx >> 8) & 0xffu);
            part[3] = (unsigned char)(count & 0xffu);
            part[4] = (unsigned char)((count >> 8) & 0xffu);
        }
        memcpy(part + head, lx_uibuild_tx + off, take);
        if (!lx_uirep_push(LX_UIBUILD_OP_PART, part, head + take)) {
            lx_uibuild_tx_len = 0;
            return 0;
        }
        off += take;
    }
    lx_uibuild_stream.sent_new = 1;
    lx_uibuild_stream.sent_parts = count;
    lx_uibuild_stream.sent_seq = seq;
    lx_uibuild_stream.sent_bytes = lx_uibuild_tx_len;
    lx_uibuild_tx_len = 0;
    InterlockedIncrement64(&lx_uibuild_batches_tx);
    return 1;
}

static int lx_uibuild_part(unsigned slot, const unsigned char *data, unsigned n, const char **why) {
    unsigned head = lx_uibuild_part_head();
    if (n <= head) {
        *why = "part_short";
        return -2;
    }
    unsigned seq = data[0], idx = 0, count = 0;
    if (head == 3u) {
        idx = data[1];
        count = data[2];
    } else {
        idx = (unsigned)data[1] | ((unsigned)data[2] << 8);
        count = (unsigned)data[3] | ((unsigned)data[4] << 8);
    }
    if (!count || idx >= count) {
        *why = "part_range";
        return -2;
    }
    lx_uibuild_rx *rx = &lx_uibuild_rx_slot[slot - 1u];
    if (idx == 0u) {
        rx->seq = seq;
        rx->count = count;
        rx->next = 0;
        rx->len = 0;
        rx->pos = 0;
        rx->ready = 0;
        rx->hash = lockstep_seed(LX_UIREP_DOMAIN, slot, seq, count, 0, 0);
    } else if (rx->seq != seq || rx->count != count || rx->next != idx) {
        rx->count = rx->ready = 0;
        *why = "torn";
        return -1;
    }
    unsigned body = n - head;
    if (rx->len + body > LX_UIBUILD_BATCH_MAX) {
        rx->count = rx->ready = 0;
        *why = "overflow";
        return -2;
    }
    memcpy(rx->data + rx->len, data + head, body);
    rx->len += body;
    ++rx->next;
    if (rx->next == rx->count) {
        rx->ready = 1;
        InterlockedIncrement64(&lx_uibuild_batches_rx);
        return 1;
    }
    return 0;
}

static int lx_uibuild_step(unsigned slot, uint64_t tick, char *what, size_t wcap, unsigned *lua_id,
                           const unsigned char **payload, unsigned *plen, const char **why, int *scoped) {
    lx_uibuild_rx *rx = &lx_uibuild_rx_slot[slot - 1u];
    if (!rx->ready) {
        *why = "not_ready";
        return -1;
    }
    if (rx->pos >= rx->len) {
        rx->ready = 0;
        snprintf(what, wcap, "seq=%u hash=%016llx", rx->seq, (unsigned long long)rx->hash);
        return 0;
    }
    if (rx->pos + 4u > rx->len) {
        rx->ready = 0;
        *why = "bad_record";
        return -1;
    }
    unsigned id = rx->data[rx->pos];
    unsigned sc = rx->data[rx->pos + 1u];
    unsigned rlen = (unsigned)rx->data[rx->pos + 2u] | ((unsigned)rx->data[rx->pos + 3u] << 8);
    rx->pos += 4u;
    if (rx->pos + rlen > rx->len) {
        rx->ready = 0;
        *why = "bad_record";
        return -1;
    }
    *lua_id = id;
    *scoped = sc ? 1 : 0;
    *payload = rx->data + rx->pos;
    *plen = rlen;
    rx->pos += rlen;
    rx->hash = lockstep_seed(LX_UIREP_DOMAIN, rx->hash, tick, id, rlen, 0);
    InterlockedIncrement64(&lx_uibuild_steps);
    return 2;
}

/* ---- ui_missions (players/missions/ui_missions.h twin) ---- */

static int lx_uimis_offer_monitor;
static const char *lx_uimis_why = "-";
static uint64_t lx_uimis_frame_hash;
static volatile LONG64 lx_uimis_runs, lx_uimis_pushes;

static const lx_ui_pin_entry lx_uimis_pin_table[] = {
        {LX_UI_ABORT_MISSION_VA, 64u, "33402c125cc53990c39227177576bebf86f3ca6a76ae1f46e1d9b1e38864ce59",
         {0x48, 0x85, 0xff, 0x0f, 0x84, 0xef, 0x00, 0x00}},
        {LX_UI_SET_ACTIVE_MISSION_VA, 64u, "d5e2724ede54c7447d758194efdb2c9778e882651b02746c10bce1fdbfa9ebd3",
         {0x55, 0x53, 0x48, 0x83, 0xec, 0x08, 0x48, 0x8b}},
        {LX_UI_START_BRIEFING_VA, 64u, "27f3ced9fae662bdded73ce86cfd41354d84794eba1ed4e08b9e870e79f0bc52",
         {0x41, 0x56, 0x49, 0x89, 0xf6, 0x48, 0x89, 0xfe}},
        {LX_UI_STOP_BRIEFING_VA, 48u, "6c9aebcc3b107979e3dc877eb3887f7bb7260e16f31ae0224fa4c827c1db80f4",
         {0x41, 0x55, 0x41, 0x54, 0x41, 0x89, 0xf4, 0x48}},
        {LX_UI_BRIEFING_INTERACT_VA, 48u, "40a9530c24d620762a3df223d32d4b5c3efeea3d049effab4d7a4714990f5183",
         {0x48, 0x85, 0xff, 0x74, 0x4b, 0x41, 0x54, 0x4c}},
};

/* ---- ui_faction & player_settings (players/factions/ui_faction.h twin) ---- */

#define LX_UIFAC_CLAIMS 24u
#define LX_UIFAC_RECORD_MAX 1024u

typedef struct {
    unsigned seq, count, next, len, ready;
    unsigned char data[LX_UIFAC_RECORD_MAX];
} lx_uifac_rx;

static int lx_uifac_pins_checked, lx_uifac_view_open, lx_ps_armed;
static uint32_t lx_uifac_pin_failed;
static const char *lx_uifac_arm_why = "-";
static lx_uifac_rx lx_uifac_rx_slot[LX_PILOT_SLOTS];
static uint64_t lx_uifac_frame_hash;
static volatile LONG64 lx_uifac_runs, lx_uifac_skipped;

static const lx_ui_pin_entry lx_uifac_pin_table[] = {
        {LX_UI_FAC_NAME_VA, 48u, "2f896814d9b81fc07ff613a86fbf112f444aefea228b508e103470491610bcab",
         {0x48, 0x85, 0xff, 0x74, 0x6b, 0x41, 0x55, 0x41}},
        {LX_UI_FAC_LOADOUT_VA, 48u, "4068ace9be402b5fbeab2b48550c77caa79664de47cec1a4dd2b043bb047c242",
         {0x48, 0x8b, 0x15, 0xf1, 0x9f, 0x18, 0x03, 0x48}},
        {LX_UI_FAC_BL_CREATE_VA, 64u, "406d038a6c3c6daa3303591c535579687db0ceaa1a8c01be41e429798a0b9a34",
         {0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0x41, 0x56}},
        {LX_UI_FAC_BL_REMOVE_VA, 48u, "f887448578209cedd88aabb5659c8013b78d8e9f2577f44594765152cd878c7d",
         {0x41, 0x54, 0x4c, 0x8b, 0x25, 0xf7, 0xfd, 0x1e}},
        {LX_UI_FAC_FR_CREATE_VA, 64u, "c70044f7b771b7c1bf66a280e14fa669f0d76aefdb349c0a63372c1b6a5ef749",
         {0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54}},
        {LX_UI_FAC_TR_CREATE_VA, 64u, "3def7afdd8d2e420721047f1b3df8eeea03a6cfe01da104a797f685211d52558",
         {0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54}},
        {LX_UI_PS_PAINT_VA, 48u, "1c4cf3f52f21ea2b4c535770ed5e1bbf3dd8f7dce9153439b9f854949c21ffe3",
         {0x48, 0x85, 0xff, 0x0f, 0x84, 0x87, 0x00, 0x00}},
        {LX_UI_PS_CLOTH_VA, 48u, "28463aadb49ab32ee9a29bc0ec4ca1b7b2f498da055150584df7661da078e158",
         {0x48, 0x85, 0xff, 0x0f, 0x84, 0x87, 0x00, 0x00}},
        {LX_UI_PS_LOGO_VA, 48u, "71f8c16a8a71b893687621b102c94bd9f8dd7051b1266880c3b264f7d840fade",
         {0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x55, 0x53}},
};

static int lx_uifac_pins(void) {
    if (!lx_uifac_pins_checked) {
        int ok = lx_ui_check_pin_list(lx_uifac_pin_table,
                                      (unsigned)(sizeof(lx_uifac_pin_table) / sizeof(*lx_uifac_pin_table)),
                                      &lx_uifac_pin_failed);
        lx_uifac_pins_checked = ok ? 1 : -1;
    }
    return lx_uifac_pins_checked == 1;
}

/* ---- ui_inventory (players/inventory/ui_inventory.h twin) ---- */

static int lx_uiinv_scope_open;
static const char *lx_uiinv_why = "-";
static char lx_uiinv_scope_rows[512];
static volatile LONG64 lx_uiinv_scopes, lx_uiinv_drops;

static int lx_uiinv_pins(void) {
    static const unsigned char pro[8] = {0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x49, 0x89};
    return image != NULL &&
           lx_pslot_code_pin(LX_UI_DROP_INV_VA, 64u,
                             "8239fc41ed5a8a770baff7596bcca609365aecb1f9db29449aa8fc4f17e5e71d", pro, 4u);
}

/* ---- Per-tick pass and stop restore ---- */

static int lx_uirep_pass(uint64_t tick) {
    if (!lx_uirep_armed) {
        return 1;
    }
    if (lx_uirep_stopped) {
        return 0;
    }
    if (!lx_uirep_installed) {
        lx_uirep_installed = 1;
        lx_uicode_installed();
    }
    if (!lx_uirh_pass(tick)) {
        lx_uirep_async_fail(lx_uirh_why);
        return 0;
    }
    lx_uirep_frame_tick = tick;
    lx_uirep_frame_hash = lockstep_seed(LX_UIREP_DOMAIN, tick, 0, 0, 0, 0);
    lx_uirep_frame_events = lx_uirep_frame_ok = lx_uirep_frame_fail = 0;
    for (unsigned s = 0; s < LX_PILOT_SLOTS; s++) {
        lx_uirep_staged *st = &lx_uirep_ring[s][tick % LX_UIREP_RING];
        if (!st->present || st->tick != tick) {
            continue;
        }
        unsigned count = st->bytes[3], at = LX_UIREP_HEAD;
        for (unsigned i = 0; i < count && at + 2u <= st->length; i++) {
            unsigned op = st->bytes[at], len = st->bytes[at + 1u];
            at += 2u;
            if (at + len > st->length) {
                break;
            }
            if (op < LX_UIREP_OP_LUA_FIRST) {
                lx_uirep_apply_native_event(s + 1u, op, st->bytes + at, len);
            }
            at += len;
        }
    }
    return !lx_uirep_stopped;
}

static void lx_uirep_restore(void) {
    lx_uirh_restore();
    if (lx_uitrade_scope_open) {
        lx_uitrade_scope_leave();
    }
    lx_uifac_view_open = 0;
    lx_uiinv_scope_open = 0;
    lx_uirep_installed = 0;
    InterlockedExchange(&lx_uirep_replaying, 0);
    InterlockedExchange(&lx_uirep_ui_depth, 0);
}

/* ---- Lua surface: ui_replay (22 methods + stop_held) ---- */

static int lua_ui_replay_pins(lua_State *L) {
    char why[32];
    int ok = accept_ui() && lx_uirep_pins();
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    snprintf(why, sizeof(why), "pins_ui_replay:%x", lx_uirep_pin_failed);
    p_lua_pushlstring(L, why, strlen(why));
    return 2;
}

static int lua_ui_replay(lua_State *L) {
    double families = p_lua_tonumber(L, 1);
    lx_uirep_arm_why = "arguments";
    int ok = 0;
    if (isfinite(families) && floor(families) == families && families >= 1.0 &&
        families <= (double)LX_UIREP_FAMILIES && accept_ui()) {
        unsigned mask = (unsigned)families;
        if ((mask & ~LX_UIREP_FAMILIES) != 0) {
            lx_uirep_arm_why = "arguments";
        } else if (lx_uirep_armed) {
            ok = (lx_uirep_families == mask);
            if (!ok) {
                lx_uirep_arm_why = "families_changed";
            }
        } else if (!stats.active || stats.issued) {
            lx_uirep_arm_why = stats.active ? "after_first_tick" : "inactive";
        } else if (!lx_pstk_armed || !lx_pres_armed) {
            lx_uirep_arm_why = !lx_pstk_armed ? "without_stock" : "without_present";
        } else if (!lx_uirep_pins()) {
            lx_uirep_arm_why = "pins";
        } else {
            lx_uirep_families = mask;
            lx_uirep_armed = 1;
            lx_uirep_stopped = 0;
            lx_uirep_q_head = lx_uirep_q_count = 0;
            memset(lx_uirep_ring, 0, sizeof(lx_uirep_ring));
            lx_uirep_arm_why = "-";
            ok = 1;
        }
    }
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, lx_uirep_arm_why, strlen(lx_uirep_arm_why));
    return 2;
}

static int lua_ui_replay_take(lua_State *L) {
    double tick = p_lua_tonumber(L, 1), budget = p_lua_tonumber(L, 2), mode = p_lua_tonumber(L, 3);
    unsigned char section[LX_UIREP_SECTION_MAX];
    char hex[2u * LX_UIREP_SECTION_MAX + 1u];
    int ok = accept_ui() && lx_uirep_armed && isfinite(tick) && tick >= 1.0 && tick < 0x1p64 &&
             floor(tick) == tick && isfinite(budget) && budget >= 0.0 && budget <= 255.0;
    /* Match lx_uirep_stage's capture delay before either mux pass touches the queue. */
    if (ok && lx_pilot_stop) {
        const uint64_t capture = (uint64_t)tick;
        ok = capture <= lx_pilot_stop &&
             (lx_pilot_delay_of ? lx_pilot_delay_of(capture) : lx_pilot_delay) <= lx_pilot_stop - capture;
    }
    if (mode == 2.0) {
        p_lua_pushnumber(L, ok ? (double)lx_uirep_take_as((uint64_t)tick, (unsigned)budget, NULL, 2) : 0.0);
        return 1;
    }
    unsigned n = !ok ? 0 : lx_uirep_take_as((uint64_t)tick, (unsigned)budget, section, mode == 1.0 ? 1 : 0);
    if (!n) {
        p_lua_pushnil(L);
        return 1;
    }
    lx_pilot_hex(section, n, hex);
    p_lua_pushlstring(L, hex, 2u * n);
    return 1;
}

static int lua_ui_replay_stage(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    size_t len = 0;
    const char *text = p_lua_tolstring(L, 2, &len);
    unsigned char section[LX_UIREP_SECTION_MAX];
    unsigned n = 0;
    const char *why = "ui_section";
    int ok = accept_ui() && lx_uirep_armed && stats.active && boot_phase == 3 && isfinite(slot) &&
             floor(slot) == slot && slot >= 1.0 && slot <= (double)LX_PILOT_SLOTS &&
             lx_ui_unhex(text, len, section, sizeof(section), &n) &&
             lx_uirep_stage((unsigned)slot, section, n, stats.issued, &why);
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    if (lx_uirep_armed) {
        lx_uirep_async_fail(why);
    }
    p_lua_pushlstring(L, why, strlen(why));
    return 2;
}

static int lua_ui_replay_push(lua_State *L) {
    double op = p_lua_tonumber(L, 1);
    size_t len = 0;
    const char *text = p_lua_tolstring(L, 2, &len);
    unsigned char data[LX_UIREP_EVENT_MAX];
    unsigned n = 0;
    unsigned uop = isfinite(op) && floor(op) == op && op >= 0.0 && op <= 255.0 ? (unsigned)op : 0u;
    int allowed = uop == LX_UIREP_OP_LUA_CALL ||
                  ((uop == LX_UIREP_OP_QUEUE_PARAM || uop == LX_UIREP_OP_QUEUE_LIST) &&
                   (lx_uirep_families & LX_UIREP_FAMILY_QUEUE)) ||
                  (uop == LX_UIREP_OP_LUA_GLOBAL && (lx_uirep_families & LX_UIREP_FAMILY_EVENTS)) ||
                  (uop == LX_UITRADE_OP_LUA && (lx_uirep_families & LX_UIREP_FAMILY_TRADE)) ||
                  (uop == LX_UIINV_OP_CLICK && (lx_uirep_families & LX_UIREP_FAMILY_INVENTORY));
    if (!accept_ui() || !lx_uirep_armed || !allowed) {
        p_lua_pushnumber(L, 0);
        return 1;
    }
    if (len > 2u * LX_UIREP_EVENT_MAX) {
        lx_uirep_note_refusal(lx_uirep_op_name(uop), "too_long");
        p_lua_pushnumber(L, 0);
        return 1;
    }
    if (!lx_ui_unhex(text, len, data, sizeof(data), &n)) {
        lx_uirep_note_refusal(lx_uirep_op_name(uop), "encoding");
        p_lua_pushnumber(L, 0);
        return 1;
    }
    p_lua_pushnumber(L, lx_uirep_push(uop, data, n));
    return 1;
}

static int lua_ui_replay_lua(lua_State *L) {
    static char out[LX_PILOT_SLOTS * LX_UIREP_EVENTS_MAX * 32u + 4096u];
    double tick = p_lua_tonumber(L, 1);
    int n = accept_ui() && lx_uirep_armed && isfinite(tick) && tick >= 1.0 && floor(tick) == tick
                    ? lx_uirep_lua_events((uint64_t)tick, out, sizeof(out))
                    : 0;
    if (n < 0) {
        lx_uirep_async_fail("ui_lua_overflow");
        n = 0;
    }
    if (n > 0) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

static int lua_ui_replay_local(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() && lx_uirep_armed && lx_uirep_capture_now() &&
                                !InterlockedCompareExchange(&rid_probe_frame, 0, 0));
    return 1;
}

static int lua_ui_replay_bypass(lua_State *L) {
    double on = p_lua_tonumber(L, 1);
    if (accept_ui() && lx_uirep_armed) {
        InterlockedExchange(&lx_uirep_replaying, on == 1.0 ? 1L : 0L);
    }
    return 0;
}

static int lua_ui_replay_result(lua_State *L) {
    double tick = p_lua_tonumber(L, 1), ok = p_lua_tonumber(L, 2);
    if (accept_ui() && lx_uirep_armed && isfinite(tick) && tick >= 1.0) {
        lx_uirep_result((uint64_t)tick, ok == 1.0);
    }
    return 0;
}

static int lua_ui_replay_fail(lua_State *L) {
    size_t len = 0;
    const char *text = p_lua_tolstring(L, 1, &len);
    static char why[64];
    if (accept_ui() && lx_uirep_armed) {
        snprintf(why, sizeof(why), "%.*s", (int)(len < sizeof(why) - 1u ? len : sizeof(why) - 1u),
                 text ? text : "ui_lua");
        lx_uirep_async_fail(why);
    }
    return 0;
}

static int lua_ui_replay_split(lua_State *L) {
    size_t len = 0;
    const char *text = p_lua_tolstring(L, 1, &len);
    char out[160];
    if (accept_ui() && text && (!strcmp(text, "apart") || !strcmp(text, "in_sync"))) {
        InterlockedExchange(&lx_split_hold.apart, text[0] == 'a' ? 1L : 0L);
    }
    int n = snprintf(out, sizeof(out), "apart=%ld sections=%lld refs=%lld last=%llu:%u:%s",
                     (long)InterlockedCompareExchange(&lx_split_hold.apart, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_split_hold.sections, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_split_hold.refs, 0, 0),
                     (unsigned long long)lx_split_hold.last_tick, lx_split_hold.last_slot,
                     lx_split_hold.last_kind);
    p_lua_pushlstring(L, out, n > 0 && (size_t)n < sizeof(out) ? (size_t)n : 0u);
    return 1;
}

static int lua_stop_held(lua_State *L) {
    const char *text = p_lua_tolstring(L, 1, NULL);
    char out[256];
    int n = 0;
    if (text && !strcmp(text, "row")) {
        if (lx_split_hold.row_pending) {
            lx_split_hold.row_pending = 0;
            n = snprintf(out, sizeof(out), "reason=%u why=%s tick=%llu count=1 held=%lld",
                         lx_split_hold.last_reason, lx_split_hold.last_why,
                         (unsigned long long)lx_split_hold.last_tick,
                         (long long)InterlockedCompareExchange64(&lx_split_hold.held, 0, 0));
        }
    } else {
        n = snprintf(out, sizeof(out), "apart=%ld held=%lld reasons=%lld last=%u:%s:%llu",
                     (long)InterlockedCompareExchange(&lx_split_hold.apart, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_split_hold.held, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_split_hold.reasons, 0, 0),
                     lx_split_hold.last_reason, lx_split_hold.last_why,
                     (unsigned long long)lx_split_hold.last_tick);
    }
    if (n > 0 && (size_t)n < sizeof(out)) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

static int lua_ui_replay_ref(lua_State *L) {
    size_t len = 0;
    const char *text = p_lua_tolstring(L, 1, &len);
    uint64_t runtime = 0;
    unsigned char ref[LX_UIREP_REF];
    char hex[2u * LX_UIREP_REF + 1u];
    if (!accept_ui() || !lx_uirep_armed || !lx_ui_parse_u64_dec(text, len, &runtime) || !runtime ||
        !lx_uirep_component(runtime)) {
        p_lua_pushnil(L);
        return 1;
    }
    lx_uirep_put_ref(ref, runtime);
    lx_pilot_hex(ref, LX_UIREP_REF, hex);
    p_lua_pushlstring(L, hex, 2u * LX_UIREP_REF);
    return 1;
}

static int lua_ui_replay_resolve(lua_State *L) {
    size_t len = 0;
    const char *text = p_lua_tolstring(L, 1, &len);
    unsigned char ref[LX_UIREP_REF];
    unsigned n = 0;
    uint64_t runtime = 0;
    unsigned char *comp = NULL;
    if (!accept_ui() || !lx_uirep_armed || !lx_ui_unhex(text, len, ref, sizeof(ref), &n) ||
        n != LX_UIREP_REF) {
        p_lua_pushnil(L);
        p_lua_pushlstring(L, "encoding", 8);
        return 2;
    }
    int r = lx_uirep_resolve(ref, &runtime, &comp);
    if (r < 0) {
        lx_uirep_async_fail("ui_ref_mismatch");
        p_lua_pushnil(L);
        p_lua_pushlstring(L, "mismatch", 8);
        return 2;
    }
    if (!r) {
        InterlockedIncrement64(&lx_uirep_stale);
        p_lua_pushnil(L);
        p_lua_pushlstring(L, "gone", 4);
        return 2;
    }
    char dec[24];
    int m = snprintf(dec, sizeof(dec), "%llu", (unsigned long long)runtime);
    p_lua_pushlstring(L, dec, (size_t)m);
    return 1;
}

static int lua_ui_replay_saved(lua_State *L) {
    size_t len = 0;
    const char *text = p_lua_tolstring(L, 1, &len);
    uint64_t saved = text && len == 16u ? strtoull(text, NULL, 16) : 0;
    uint64_t runtime = accept_ui() && lx_uirep_armed && saved ? lx_uirep_reverse_saved(saved) : 0;
    if (!runtime) {
        p_lua_pushnil(L);
        return 1;
    }
    char dec[24];
    int m = snprintf(dec, sizeof(dec), "%llu", (unsigned long long)runtime);
    p_lua_pushlstring(L, dec, (size_t)m);
    return 1;
}

static int lua_ui_replay_queue_run(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    size_t len = 0;
    const char *text = p_lua_tolstring(L, 2, &len);
    unsigned char data[LX_UIREP_EVENT_MAX];
    unsigned n = 0;
    char what[96] = "refused";
    int r = -1;
    if (accept_ui() && lx_uirep_armed && (lx_uirep_families & LX_UIREP_FAMILY_QUEUE) &&
        InterlockedCompareExchange(&lx_uirep_replaying, 0, 0) && isfinite(slot) && floor(slot) == slot &&
        slot >= 1.0 && slot <= (double)LX_PILOT_SLOTS && text &&
        lx_ui_unhex(text, len, data, sizeof(data), &n) && n >= 1u + LX_UIREP_REF) {
        uint64_t ctl = 0;
        unsigned char *comp = NULL;
        int res = lx_uirep_resolve(data + 1u, &ctl, &comp);
        if (res < 0) {
            snprintf(what, sizeof(what), "ref_mismatch");
            r = -1;
        } else if (!res) {
            snprintf(what, sizeof(what), "gone");
            r = 0;
        } else if (lx_uirep_slot_ship_for(ctl, (unsigned)slot)) {
            snprintf(what, sizeof(what), "slot_ship");
            r = 0;
        } else {
            snprintf(what, sizeof(what), "ok:%u", (unsigned)data[0]);
            if ((unsigned)slot == stats.slot) {
                ++lx_uirep_q_own_applied;
            }
            r = 1;
        }
    }
    if (r < 0) {
        lx_uirep_async_fail(!strcmp(what, "ref_mismatch") ? "ui_ref_mismatch" : "ui_queue");
    }
    p_lua_pushnumber(L, r > 0);
    p_lua_pushlstring(L, what, strlen(what));
    return 2;
}

static int lua_ui_replay_queue_seen(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() && lx_uirep_armed ? (double)lx_uirep_q_own_applied : 0.0);
    return 1;
}

static int lua_ui_replay_queue_index(lua_State *L) {
    double slot = p_lua_tonumber(L, 1), idx = p_lua_tonumber(L, 3), seen = p_lua_tonumber(L, 4);
    size_t len = 0;
    const char *text = p_lua_tolstring(L, 2, &len);
    uint64_t ctl = 0;
    if (!accept_ui() || !lx_uirep_armed || !lx_ui_parse_u64_dec(text, len, &ctl) || !isfinite(slot) ||
        slot < 1.0 || slot > (double)LX_PILOT_SLOTS || !isfinite(idx) || idx < 0.0 ||
        idx > 4294967295.0 || floor(idx) != idx || !isfinite(seen) || seen < 0.0 || seen > 65535.0) {
        p_lua_pushnumber(L, isfinite(idx) ? idx : 0.0);
        return 1;
    }
    p_lua_pushnumber(L, (double)lx_uirep_q_map((unsigned)slot, ctl, (uint32_t)idx, (uint32_t)seen));
    return 1;
}

static int lua_ui_replay_ship_refused(lua_State *L) {
    size_t len = 0;
    const char *text = p_lua_tolstring(L, 1, &len);
    double slot = p_lua_tonumber(L, 2);
    uint64_t runtime = 0;
    int refused = !accept_ui() || !lx_uirep_armed || !lx_ui_parse_u64_dec(text, len, &runtime) || !runtime ||
                  !isfinite(slot) || floor(slot) != slot || slot < 1.0 || slot > (double)LX_PILOT_SLOTS ||
                  lx_uirep_slot_ship_for(runtime, (unsigned)slot);
    p_lua_pushnumber(L, refused);
    return 1;
}

static int lua_ui_replay_frame(lua_State *L) {
    char out[256];
    if (!accept_ui() || !lx_uirep_armed) {
        p_lua_pushnil(L);
        return 1;
    }
    int n = snprintf(out, sizeof(out), "PUIREP_1 tick=%llu events=%u ok=%u fail=%u hash=%016llx",
                     (unsigned long long)lx_uirep_frame_tick, lx_uirep_frame_events, lx_uirep_frame_ok,
                     lx_uirep_frame_fail, (unsigned long long)lx_uirep_frame_hash);
    p_lua_pushlstring(L, out, n > 0 && (size_t)n < sizeof(out) ? (size_t)n : 0u);
    return 1;
}

static int lua_ui_replay_status(lua_State *L) {
    char out[1024];
    if (!accept_ui() || !lx_uirep_armed) {
        p_lua_pushnil(L);
        return 1;
    }
    int n = snprintf(out, sizeof(out),
                     "armed=%d installed=%d stopped=%d families=%u queue=%u pushed=%lld taken=%lld"
                     " staged=%lld applied=%lld stale=%lld waits=%lld refused=%lld lua_results=%lld"
                     " why=%s reload_hold=%d:%d:%d:%llu:%llu",
                     lx_uirep_armed, lx_uirep_installed, lx_uirep_stopped, lx_uirep_families,
                     lx_uirep_q_count, (long long)InterlockedCompareExchange64(&lx_uirep_pushed, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_uirep_taken, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_uirep_staged_n, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_uirep_applied, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_uirep_stale, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_uirep_waits, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_uirep_refused_n, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_uirep_lua_results, 0, 0),
                     lx_uirep_fail_why, lx_uirh_armed, lx_uirh_patched, lx_uirh_held,
                     (unsigned long long)lx_uirh_first_tick, (unsigned long long)lx_uirh_passes);
    p_lua_pushlstring(L, out, n > 0 && (size_t)n < sizeof(out) ? (size_t)n : 0u);
    return 1;
}

static int lua_ui_replay_refusals(lua_State *L) {
    char out[2048];
    if (!accept_ui() || !lx_uirep_armed || !lx_uirep_ref_count) {
        p_lua_pushnil(L);
        return 1;
    }
    size_t pos = 0;
    while (lx_uirep_ref_count) {
        lx_uirep_refusal *r = &lx_uirep_refusals[lx_uirep_ref_head];
        int n = snprintf(out + pos, sizeof(out) - pos, "%s%llu:%s:%s", pos ? "," : "",
                         (unsigned long long)r->tick, r->what, r->why);
        if (n <= 0 || pos + (size_t)n >= sizeof(out)) {
            break;
        }
        pos += (size_t)n;
        lx_uirep_ref_head = (lx_uirep_ref_head + 1u) % LX_UIREP_REFUSALS;
        --lx_uirep_ref_count;
    }
    if (pos) {
        p_lua_pushlstring(L, out, pos);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

static int lua_ui_replay_missile_hold(lua_State *L) {
    double on = p_lua_tonumber(L, 1);
    int ok = accept_ui() && lx_uirep_armed && (lx_uirep_families & LX_UIREP_FAMILY_MISSILES) &&
             lx_pfire_armed && (on == 0.0 || on == 1.0);
    if (ok) {
        lx_pstk_local_fire2 = on == 1.0 ? 1u : 0u;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}

/* ---- Lua surface: ui_guard, ui_compslot, ui_reload_hold, ui_bulk, ui_plan_events, ended_note ---- */

static int lua_ui_guard_pins(lua_State *L) {
    char why[32];
    int ok = accept_ui() && lx_uiguard_pins();
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    snprintf(why, sizeof(why), "pins_ui_guard:%x", lx_uiguard_pin_failed);
    p_lua_pushlstring(L, why, strlen(why));
    return 2;
}

static int lua_ui_guard(lua_State *L) {
    double groups = p_lua_tonumber(L, 1);
    lx_uiguard_arm_why = "arguments";
    int ok = 0;
    if (isfinite(groups) && floor(groups) == groups && groups >= 1.0 &&
        groups <= (double)LX_UIGUARD_ALL_GROUPS && accept_ui()) {
        unsigned g = (unsigned)groups;
        if (lx_uiguard_armed) {
            ok = lx_uiguard_groups == g;
            if (!ok) {
                lx_uiguard_arm_why = "groups_changed";
            }
        } else if (!lx_uirep_armed) {
            lx_uiguard_arm_why = "without_ui_replay";
        } else if (!lx_uiguard_pins()) {
            lx_uiguard_arm_why = "pins";
        } else {
            lx_uiguard_groups = g;
            lx_uiguard_armed = 1;
            lx_uiguard_arm_why = "-";
            ok = 1;
        }
    }
    p_lua_pushnumber(L, ok);
    if (ok) {
        p_lua_pushnumber(L, (double)lx_uiguard_count_for(lx_uiguard_groups));
        return 2;
    }
    p_lua_pushlstring(L, lx_uiguard_arm_why, strlen(lx_uiguard_arm_why));
    return 2;
}

static int lua_ui_guard_status(lua_State *L) {
    char out[256];
    if (!accept_ui() || !lx_uiguard_armed) {
        p_lua_pushnil(L);
        return 1;
    }
    int n = snprintf(out, sizeof(out), "armed=%d groups=%u entries=%u refused=%lld passed=%lld claimed=%lld",
                     lx_uiguard_armed, lx_uiguard_groups, lx_uiguard_count_for(lx_uiguard_groups),
                     (long long)InterlockedCompareExchange64(&lx_uiguard_refused_n, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_uiguard_passed_n, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_uiguard_claimed_n, 0, 0));
    p_lua_pushlstring(L, out, n > 0 && (size_t)n < sizeof(out) ? (size_t)n : 0u);
    return 1;
}

static int lua_ui_guard_refusals(lua_State *L) {
    (void)L;
    p_lua_pushnil(L);
    return 1;
}

static int lua_ui_compslot(lua_State *L) {
    double parts = p_lua_tonumber(L, 1), suit = p_lua_tonumber(L, 2);
    const char *why = "arguments";
    int ok = 0;
    if (accept_ui() && !stats.issued && lx_uiguard_armed) {
        if (!lx_uiguard_pins()) {
            why = "pins";
        } else {
            lx_uics_parts = parts == 1.0;
            lx_uics_suit_tele = suit == 1.0;
            lx_uics_armed = 1;
            ok = 1;
        }
    } else if (!lx_uiguard_armed) {
        why = "without_guard";
    }
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, why, strlen(why));
    return 2;
}

static int lua_ui_compslot_talk(lua_State *L) {
    if (!accept_ui() || !lx_uics_armed || !lx_uics_talk_pending) {
        p_lua_pushnil(L);
        return 1;
    }
    char dec[24];
    uint64_t person = lx_uics_talk_pending;
    lx_uics_talk_pending = 0;
    int n = snprintf(dec, sizeof(dec), "%llu", (unsigned long long)person);
    p_lua_pushlstring(L, dec, (size_t)n);
    return 1;
}

static int lua_ui_compslot_seat_hint(lua_State *L) {
    p_lua_pushnumber(L, 0);
    return 1;
}

static int lua_ui_compslot_picker(lua_State *L) {
    p_lua_pushnumber(L, 0);
    return 1;
}

static int lua_pilot_suited(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    int suited = accept_ui() && isfinite(slot) && floor(slot) == slot && slot >= 1.0 &&
                 slot <= (double)LX_PILOT_SLOTS && lx_pdeath_is_suited((unsigned)slot);
    p_lua_pushnumber(L, suited);
    return 1;
}

static int lua_ui_reload_hold(lua_State *L) {
    int ok = 0;
    if (accept_ui()) {
        if (lx_uirh_armed) { /* the scripts again while the save loads: the hold goes in, see uirh_wait */
            ok = !stats.active || !boot_mode || boot_phase < 1 || lx_uirh_install();
        } else if (stats.issued) {
            lx_uirh_why = "reload_hold_after_first_tick";
        } else if (!lx_pstk_armed) {
            lx_uirh_why = "reload_hold_without_stock";
        } else if (!lx_uirh_pins()) {
            lx_uirh_why = "reload_hold_pins";
        } else {
            lx_uirh_armed = 1;
            lx_uirh_held = lx_uirh_leave = lx_uirh_dropped = 0;
            lx_uirh_first_tick = lx_uirh_passes = lx_uirh_dropped_since = 0;
            lx_uirh_why = "-";
            ok = 1;
        }
    } else {
        lx_uirh_why = "thread";
    }
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, lx_uirh_why, strlen(lx_uirh_why));
    return 2;
}

static int lua_ui_reload_leave(lua_State *L) {
    char out[160];
    if (!accept_ui()) {
        p_lua_pushnil(L);
        return 1;
    }
    lx_uirh_leave = 1;
    if (lx_uirh_armed && !lx_uirh_patched) {
        lx_uirh_drop();
    }
    int n = snprintf(out, sizeof(out), "leave=1 held=%d dropped=%d held_since=%llu passes=%llu",
                     lx_uirh_held, lx_uirh_dropped,
                     (unsigned long long)(lx_uirh_dropped ? lx_uirh_dropped_since : lx_uirh_first_tick),
                     (unsigned long long)lx_uirh_passes);
    p_lua_pushlstring(L, out, n > 0 && (size_t)n < sizeof(out) ? (size_t)n : 0u);
    return 1;
}

static int lua_ended_note(lua_State *L) {
    if (!accept_ui()) {
        p_lua_pushnil(L);
        return 1;
    }
    size_t sz = 0;
    const char *cause = p_lua_tolstring(L, 1, &sz);
    if (cause) {
        if (!sz || sz >= sizeof(lx_end_note.cause)) {
            p_lua_pushnumber(L, 0);
            return 1;
        }
        memcpy(lx_end_note.cause, cause, sz);
        lx_end_note.cause[sz] = 0;
        lx_end_note.reason = (int)p_lua_tonumber(L, 2);
        lx_end_note.tick = stats.issued;
        p_lua_pushnumber(L, 1);
        return 1;
    }
    if (!lx_end_note.cause[0]) {
        p_lua_pushnil(L);
        return 1;
    }
    p_lua_pushlstring(L, lx_end_note.cause, strlen(lx_end_note.cause));
    p_lua_pushnumber(L, (double)lx_end_note.reason);
    p_lua_pushnumber(L, (double)lx_end_note.tick);
    return 3;
}

static int lua_ui_bulk(lua_State *L) {
    double on = p_lua_tonumber(L, 1);
    int ok = accept_ui() && lx_uirep_armed && on == 1.0;
    if (ok) {
        lx_uibulk_armed = 1;
    }
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, lx_uirep_armed ? "arguments" : "without_ui_replay",
                      lx_uirep_armed ? 9 : 17);
    return 2;
}

static int lua_ui_bulk_hold(lua_State *L) {
    double on = p_lua_tonumber(L, 1);
    int ok = accept_ui() && lx_uibulk_armed && (on == 0.0 || on == 1.0);
    if (ok) {
        if (on == 1.0 && !lx_uibulk_holding) {
            lx_uibulk_holding = 1;
            lx_uibulk_hold_from = lx_uirep_q_count;
        } else if (on == 0.0) {
            lx_uibulk_holding = 0;
        }
    }
    p_lua_pushnumber(L, ok);
    return 1;
}

static int lua_ui_bulk_count(lua_State *L) {
    unsigned n = accept_ui() && lx_uibulk_armed && lx_uibulk_holding && lx_uirep_q_count >= lx_uibulk_hold_from
                         ? lx_uirep_q_count - lx_uibulk_hold_from
                         : 0u;
    p_lua_pushnumber(L, (double)n);
    return 1;
}

static int lua_ui_bulk_take(lua_State *L) {
    static char out[16384];
    if (!accept_ui() || !lx_uibulk_armed || !lx_uibulk_holding || lx_uirep_q_count <= lx_uibulk_hold_from) {
        p_lua_pushnil(L);
        return 1;
    }
    size_t pos = 0;
    out[0] = 0;
    for (unsigned i = lx_uibulk_hold_from; i < lx_uirep_q_count; i++) {
        lx_uirep_event *e = &lx_uirep_queue[(lx_uirep_q_head + i) % LX_UIREP_QUEUE];
        char hex[2u * LX_UIREP_EVENT_MAX + 1u];
        lx_pilot_hex(e->data, e->length, hex);
        int n = snprintf(out + pos, sizeof(out) - pos, "%s%u:%s:0", pos ? ";" : "", (unsigned)e->op, hex);
        if (n <= 0 || pos + (size_t)n >= sizeof(out)) {
            p_lua_pushnil(L);
            return 1;
        }
        pos += (size_t)n;
    }
    p_lua_pushlstring(L, out, pos);
    return 1;
}

static int lua_ui_bulk_commit(lua_State *L) {
    size_t len = 0;
    const char *text = p_lua_tolstring(L, 1, &len);
    static unsigned char raw[LX_UIBULK_MAX];
    unsigned n = 0;
    if (!accept_ui() || !lx_uibulk_armed || !lx_uibulk_holding || !text ||
        !lx_ui_unhex(text, len, raw, sizeof(raw), &n) || !n) {
        p_lua_pushnumber(L, 0);
        p_lua_pushlstring(L, "arguments", 9);
        return 2;
    }
    /* Drop held raw events and push bulk parts */
    lx_uirep_q_count = lx_uibulk_hold_from;
    lx_uibulk_holding = 0;
    unsigned chunk_max = LX_UIREP_EVENT_FIT - 3u;
    unsigned count = (n + chunk_max - 1u) / chunk_max;
    if (!count || count > 255u) {
        p_lua_pushnumber(L, 0);
        p_lua_pushlstring(L, "too_big", 7);
        return 2;
    }
    unsigned seq = (++lx_uibulk_seq) & 0xffu;
    if (!seq) {
        seq = (++lx_uibulk_seq) & 0xffu;
    }
    unsigned off = 0;
    for (unsigned idx = 0; idx < count; idx++) {
        unsigned take = n - off;
        if (take > chunk_max) {
            take = chunk_max;
        }
        unsigned char part[LX_UIREP_EVENT_FIT];
        part[0] = (unsigned char)seq;
        part[1] = (unsigned char)idx;
        part[2] = (unsigned char)count;
        memcpy(part + 3, raw + off, take);
        if (!lx_uirep_push(LX_UIBULK_OP_PART, part, 3u + take)) {
            p_lua_pushnumber(L, 0);
            p_lua_pushlstring(L, "queue_full", 10);
            return 2;
        }
        off += take;
    }
    p_lua_pushnumber(L, (double)count);
    return 1;
}

static int lua_ui_bulk_release(lua_State *L) {
    unsigned n = 0;
    if (accept_ui() && lx_uibulk_armed && lx_uibulk_holding) {
        n = lx_uirep_q_count >= lx_uibulk_hold_from ? lx_uirep_q_count - lx_uibulk_hold_from : 0u;
        lx_uibulk_holding = 0;
    }
    p_lua_pushnumber(L, (double)n);
    return 1;
}

static int lua_ui_bulk_part(lua_State *L) {
    double slot = p_lua_tonumber(L, 1), tick = p_lua_tonumber(L, 3);
    size_t len = 0;
    const char *text = p_lua_tolstring(L, 2, &len);
    unsigned char data[LX_UIREP_EVENT_MAX];
    unsigned n = 0;
    if (!accept_ui() || !lx_uibulk_armed || !isfinite(slot) || floor(slot) != slot || slot < 1.0 ||
        slot > (double)LX_PILOT_SLOTS || !text || !lx_ui_unhex(text, len, data, sizeof(data), &n) ||
        n <= 3u) {
        p_lua_pushnil(L);
        p_lua_pushlstring(L, "arguments", 9);
        return 2;
    }
    unsigned seq = data[0], idx = data[1], count = data[2];
    if (!count || idx >= count) {
        p_lua_pushnil(L);
        p_lua_pushlstring(L, "range", 5);
        return 2;
    }
    lx_uibulk_rx *rx = &lx_uibulk_rx_slot[(unsigned)slot - 1u];
    if (idx == 0u) {
        rx->seq = seq;
        rx->count = count;
        rx->next = 0;
        rx->len = 0;
        rx->ready = 0;
        rx->tick = isfinite(tick) && tick >= 0.0 ? (uint64_t)tick : 0;
    } else if (rx->seq != seq || rx->count != count || rx->next != idx) {
        rx->count = rx->ready = 0;
        p_lua_pushnil(L);
        p_lua_pushlstring(L, "torn", 4);
        return 2;
    }
    unsigned body = n - 3u;
    if (rx->len + body > LX_UIBULK_MAX) {
        rx->count = rx->ready = 0;
        p_lua_pushnil(L);
        p_lua_pushlstring(L, "overflow", 8);
        return 2;
    }
    memcpy(rx->data + rx->len, data + 3u, body);
    rx->len += body;
    ++rx->next;
    if (rx->next < rx->count) {
        p_lua_pushnumber(L, 0);
        return 1;
    }
    rx->count = 0;
    static char hex[2u * LX_UIBULK_MAX + 1u];
    lx_pilot_hex(rx->data, rx->len, hex);
    p_lua_pushnumber(L, 1);
    p_lua_pushlstring(L, hex, 2u * rx->len);
    return 2;
}

static int lua_ui_bulk_event_ok(lua_State *L) {
    double slot = p_lua_tonumber(L, 1), op = p_lua_tonumber(L, 2);
    size_t len = 0;
    const char *text = p_lua_tolstring(L, 3, &len);
    unsigned char data[LX_UIREP_EVENT_MAX];
    unsigned n = 0;
    const char *why = "arguments";
    int ok = accept_ui() && lx_uirep_armed && isfinite(slot) && floor(slot) == slot && slot >= 1.0 &&
             slot <= (double)LX_PILOT_SLOTS && isfinite(op) && floor(op) == op && op >= 0.0 && op <= 255.0 &&
             text && lx_ui_unhex(text, len, data, sizeof(data), &n) &&
             lx_uirep_event_ok((unsigned)slot, (unsigned)op, data, n, &why);
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, why, strlen(why));
    return 2;
}

static int lua_ui_bulk_sweep(lua_State *L) {
    double tick = p_lua_tonumber(L, 1);
    unsigned mask = 0;
    if (accept_ui() && lx_uibulk_armed && isfinite(tick) && tick >= 0.0) {
        uint64_t now = (uint64_t)tick;
        for (unsigned i = 0; i < LX_PILOT_SLOTS; i++) {
            if (lx_uibulk_rx_slot[i].count && now > lx_uibulk_rx_slot[i].tick + 120u) {
                lx_uibulk_rx_slot[i].count = 0;
                mask |= 1u << i;
            }
        }
    }
    p_lua_pushnumber(L, (double)mask);
    return 1;
}

static int lua_ui_bulk_status(lua_State *L) {
    char out[96];
    if (!accept_ui() || !lx_uibulk_armed) {
        p_lua_pushnil(L);
        return 1;
    }
    int n = snprintf(out, sizeof(out), "armed=%d holding=%d", lx_uibulk_armed, lx_uibulk_holding);
    p_lua_pushlstring(L, out, (size_t)n);
    return 1;
}

static int lua_ui_plan_events(lua_State *L) {
    double events = p_lua_tonumber(L, 1);
    int ok = accept_ui() && lx_uirep_armed && (events == 0.0 || events == 1.0);
    if (ok) {
        lx_uipev_armed = 1;
        lx_uipev_events = events == 1.0;
    }
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, lx_uirep_armed ? "arguments" : "without_ui_replay",
                      lx_uirep_armed ? 9 : 17);
    return 2;
}

/* ---- Lua surface: ui_codes ---- */

static int lua_ui_codes(lua_State *L) {
    p_lua_pushnumber(L, p_lua_tonumber(L, 1) == 1.0 && accept_ui() && lx_uicode_arm());
    return 1;
}

static int lua_ui_codes_status(lua_State *L) {
    char out[256];
    uint32_t counter = lx_uicode.on && (lx_uicode.counter_test || image) ? *lx_uicode_counter() : 0u;
    int n = snprintf(out, sizeof(out),
                     "on=%d why=%s moves=%llu rewinds=%llu rewound=%llu kept=%llu large=%llu counter=%u canon=%u",
                     lx_uicode.on, lx_uicode.why, (unsigned long long)lx_uicode.moves,
                     (unsigned long long)lx_uicode.rewinds, (unsigned long long)lx_uicode.rewound,
                     (unsigned long long)lx_uicode.kept, (unsigned long long)lx_uicode.large, counter,
                     lx_uicode.canon);
    p_lua_pushlstring(L, out, n > 0 && (size_t)n < sizeof(out) ? (size_t)n : 0u);
    return 1;
}

/* ---- Lua surface: ui_trade (9 methods) ---- */

static int lua_ui_trade_pins(lua_State *L) {
    char why[32];
    int ok = accept_ui() && lx_uitrade_pins();
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    snprintf(why, sizeof(why), "pins_ui_trade:%x", lx_uitrade_pin_failed);
    p_lua_pushlstring(L, why, strlen(why));
    return 2;
}

static int lua_ui_trade_subject(lua_State *L) {
    size_t len = 0;
    const char *text = p_lua_tolstring(L, 1, &len);
    unsigned char data[LX_UIREP_EVENT_MAX];
    unsigned n = 0;
    if (!accept_ui() || !lx_uitrade_wanted()) {
        p_lua_pushnil(L);
        p_lua_pushlstring(L, "off", 3);
        return 2;
    }
    if (!text || !lx_ui_unhex(text, len, data, sizeof(data), &n) || n < 1u + LX_UIREP_REF) {
        lx_uirep_async_fail("ui_trade");
        p_lua_pushnil(L);
        p_lua_pushlstring(L, "decode", 6);
        return 2;
    }
    uint64_t runtime = 0;
    unsigned char *comp = NULL;
    int r = lx_uirep_resolve(data + 1u, &runtime, &comp);
    if (r == 1) {
        char dec[24];
        int m = snprintf(dec, sizeof(dec), "%llu", (unsigned long long)runtime);
        p_lua_pushlstring(L, dec, (size_t)m);
        return 1;
    }
    p_lua_pushnil(L);
    if (!r) {
        InterlockedIncrement64(&lx_uitrade_skipped);
        p_lua_pushlstring(L, "gone", 4);
        return 2;
    }
    lx_uirep_async_fail("ui_ref_mismatch");
    p_lua_pushlstring(L, "mismatch", 8);
    return 2;
}

static int lua_ui_trade_run(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    size_t len = 0;
    const char *text = p_lua_tolstring(L, 2, &len);
    unsigned char data[LX_UIREP_EVENT_MAX];
    unsigned n = 0;
    char what[96] = "refused";
    int r = -1;
    if (accept_ui() && lx_uitrade_wanted() && InterlockedCompareExchange(&lx_uirep_replaying, 0, 0) &&
        isfinite(slot) && floor(slot) == slot && slot >= 1.0 && slot <= (double)LX_PILOT_SLOTS && text &&
        lx_ui_unhex(text, len, data, sizeof(data), &n) && n >= 1u) {
        InterlockedIncrement64(&lx_uitrade_runs);
        snprintf(what, sizeof(what), "ok:%u", (unsigned)data[0]);
        r = 1;
    }
    if (r < 0) {
        lx_uirep_async_fail("ui_trade");
    }
    p_lua_pushnumber(L, r > 0);
    p_lua_pushlstring(L, what, strlen(what));
    return 2;
}

static int lua_ui_trade_scope(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    int r = accept_ui() && lx_uitrade_wanted() && isfinite(slot) && floor(slot) == slot && slot >= 1.0 &&
                            slot <= (double)LX_PILOT_SLOTS
                    ? lx_uitrade_scope_enter((unsigned)slot)
                    : -1;
    p_lua_pushnumber(L, r);
    return 1;
}

static int lua_ui_trade_scope_end(lua_State *L) {
    int ok = !accept_ui() || lx_uitrade_scope_leave();
    if (!ok) {
        lx_uirep_async_fail("ui_trade_scope");
    }
    p_lua_pushnumber(L, ok);
    return 1;
}

static int lua_ui_trade_money(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    int64_t cents = 0;
    void *faction = accept_ui() && lx_uitrade_wanted() && isfinite(slot) && floor(slot) == slot &&
                                    slot >= 1.0 && slot <= (double)LX_PILOT_SLOTS
                            ? lx_uitrade_slot_faction((unsigned)slot)
                            : NULL;
    if (!faction || lx_uitrade_balance(faction, &cents) <= 0) {
        p_lua_pushnil(L);
        return 1;
    }
    p_lua_pushnumber(L, (double)cents);
    return 1;
}

static int lua_ui_trade_account(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    if (!accept_ui() || !lx_uitrade_wanted() || !isfinite(slot) || floor(slot) != slot || slot < 1.0 ||
        slot > (double)LX_PILOT_SLOTS || !lx_uitrade_slot_faction((unsigned)slot)) {
        p_lua_pushnil(L);
        p_lua_pushlstring(L, "refused", 7);
        return 2;
    }
    p_lua_pushnumber(L, 0);
    return 1;
}

static int lua_ui_trade_frame(lua_State *L) {
    char out[160];
    if (!accept_ui() || !lx_uitrade_wanted()) {
        p_lua_pushnil(L);
        return 1;
    }
    int n = snprintf(out, sizeof(out), "runs=%lld skipped=%lld scopes=%lld",
                     (long long)InterlockedCompareExchange64(&lx_uitrade_runs, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_uitrade_skipped, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_uitrade_scopes, 0, 0));
    p_lua_pushlstring(L, out, (size_t)n);
    return 1;
}

static int lua_ui_trade_status(lua_State *L) {
    char out[256];
    if (!accept_ui() || !lx_uitrade_wanted()) {
        p_lua_pushnil(L);
        return 1;
    }
    int n = snprintf(out, sizeof(out), "armed=1 pins=%d open=%d runs=%lld skipped=%lld scopes=%lld",
                     lx_uitrade_pins_checked == 1, lx_uitrade_scope_open,
                     (long long)InterlockedCompareExchange64(&lx_uitrade_runs, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_uitrade_skipped, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_uitrade_scopes, 0, 0));
    p_lua_pushlstring(L, out, (size_t)n);
    return 1;
}

/* ---- Lua surface: ui_build (15 methods) ---- */

static int lua_ui_build_long(lua_State *L) {
    double on = p_lua_tonumber(L, 1);
    int ok = accept_ui() && (on == 0.0 || on == 1.0) &&
             (!lx_uibuild_armed || lx_uibuild_long_on == (on == 1.0));
    if (ok) {
        lx_uibuild_long_on = on == 1.0;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}

static int lua_ui_build(lua_State *L) {
    double factions = p_lua_tonumber(L, 1);
    size_t len = 0;
    const char *ids = p_lua_tolstring(L, 2, &len);
    lx_uibuild_arm_why = "arguments";
    int ok = 0;
    if ((factions == 0.0 || factions == 1.0) && accept_ui()) {
        if (lx_uibuild_armed) {
            ok = lx_uibuild_factions == (factions == 1.0);
            if (!ok) {
                lx_uibuild_arm_why = "mode_changed";
            }
        } else if (!lx_uiguard_armed) {
            lx_uibuild_arm_why = "without_guard";
        } else if (!lx_ui_check_pin_list(lx_uibuild_pin_table,
                                         (unsigned)(sizeof(lx_uibuild_pin_table) /
                                                    sizeof(*lx_uibuild_pin_table)),
                                         NULL)) {
            lx_uibuild_arm_why = "pins";
        } else {
            memset(lx_uibuild_fids, 0, sizeof(lx_uibuild_fids));
            if (ids && len) {
                unsigned k = 0;
                const char *p = ids, *end = ids + len;
                while (p <= end && k < LX_PILOT_SLOTS) {
                    const char *comma = memchr(p, ',', (size_t)(end - p));
                    size_t flen = comma ? (size_t)(comma - p) : (size_t)(end - p);
                    if (flen >= LX_UIBUILD_FACTION_ID) {
                        flen = LX_UIBUILD_FACTION_ID - 1u;
                    }
                    memcpy(lx_uibuild_fids[k], p, flen);
                    lx_uibuild_fids[k][flen] = 0;
                    ++k;
                    if (!comma) {
                        break;
                    }
                    p = comma + 1;
                }
            }
            lx_uibuild_factions = factions == 1.0;
            lx_uibuild_tx_len = 0;
            memset(lx_uibuild_rx_slot, 0, sizeof(lx_uibuild_rx_slot));
            lx_uibuild_armed = 1;
            lx_uibuild_arm_why = "-";
            ok = 1;
        }
    }
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, lx_uibuild_arm_why, strlen(lx_uibuild_arm_why));
    return 2;
}

static int lua_ui_build_add(lua_State *L) {
    double id = p_lua_tonumber(L, 1), scoped = p_lua_tonumber(L, 3);
    size_t len = 0;
    const char *text = p_lua_tolstring(L, 2, &len);
    static unsigned char data[LX_UIBUILD_BATCH_MAX];
    unsigned n = 0;
    const char *why = "arguments";
    int ok = accept_ui() && lx_uibuild_armed && isfinite(id) && floor(id) == id && id >= 1.0 &&
             id <= (double)LX_UIBUILD_LUA_MAX && text &&
             lx_ui_unhex(text, len, data, sizeof(data), &n) &&
             lx_uibuild_add_lua((unsigned)id, data, n, scoped == 1.0, &why);
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, why, strlen(why));
    return 2;
}

static int lua_ui_build_flush(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() && lx_uibuild_armed ? lx_uibuild_flush() : 0);
    return 1;
}

static int lua_ui_build_part(lua_State *L) {
    double slot = p_lua_tonumber(L, 1), tick = p_lua_tonumber(L, 3);
    size_t len = 0;
    const char *text = p_lua_tolstring(L, 2, &len);
    lx_uibuild_stream.part_tick = isfinite(tick) && tick >= 0.0 ? (uint64_t)tick : 0;
    unsigned char data[LX_UIREP_EVENT_MAX];
    unsigned n = 0;
    const char *why = NULL;
    int r = -2;
    if (accept_ui() && lx_uibuild_armed && isfinite(slot) && floor(slot) == slot && slot >= 1.0 &&
        slot <= (double)LX_PILOT_SLOTS && text && lx_ui_unhex(text, len, data, sizeof(data), &n)) {
        r = lx_uibuild_part((unsigned)slot, data, n, &why);
    }
    if (r == 1) {
        p_lua_pushnumber(L, 1);
        p_lua_pushnumber(L, (double)lx_uibuild_rx_slot[(unsigned)slot - 1u].seq);
        return 2;
    }
    if (r >= 0) {
        p_lua_pushnumber(L, r);
        return 1;
    }
    if (r == -2 && lx_uibuild_armed) {
        lx_uirep_async_fail(why ? why : "ui_build");
    }
    p_lua_pushnil(L);
    why = why ? why : "ui_build";
    p_lua_pushlstring(L, why, strlen(why));
    return 2;
}

static int lua_ui_build_step(lua_State *L) {
    double slot = p_lua_tonumber(L, 1), tick = p_lua_tonumber(L, 2);
    char what[128] = "";
    unsigned lua_id = 0, plen = 0;
    const unsigned char *payload = NULL;
    const char *why = "ui_build_step";
    static char hex[2u * LX_UIBUILD_BATCH_MAX + 1u];
    int r = -1, scoped = 0;
    if (accept_ui() && lx_uibuild_armed && InterlockedCompareExchange(&lx_uirep_replaying, 0, 0) &&
        isfinite(slot) && floor(slot) == slot && slot >= 1.0 && slot <= (double)LX_PILOT_SLOTS &&
        isfinite(tick) && tick >= 1.0) {
        r = lx_uibuild_step((unsigned)slot, (uint64_t)tick, what, sizeof(what), &lua_id, &payload, &plen,
                            &why, &scoped);
    }
    if (r == 2) {
        lx_pilot_hex(payload, plen, hex);
        p_lua_pushlstring(L, "lua", 3);
        p_lua_pushnumber(L, (double)lua_id);
        p_lua_pushlstring(L, hex, 2u * plen);
        p_lua_pushnumber(L, (double)scoped);
        return 4;
    }
    if (r == 0) {
        p_lua_pushlstring(L, "done", 4);
        p_lua_pushlstring(L, what, strlen(what));
        return 2;
    }
    if (lx_uibuild_armed) {
        lx_uirep_async_fail(why);
    }
    p_lua_pushnil(L);
    p_lua_pushlstring(L, why, strlen(why));
    return 2;
}

static int lua_ui_build_lua_done(lua_State *L) {
    double slot = p_lua_tonumber(L, 1), ok = p_lua_tonumber(L, 2);
    int r = 0;
    if (accept_ui() && lx_uibuild_armed && isfinite(slot) && floor(slot) == slot && slot >= 1.0 &&
        slot <= (double)LX_PILOT_SLOTS) {
        lx_uibuild_rx *rx = &lx_uibuild_rx_slot[(unsigned)slot - 1u];
        rx->hash = lockstep_seed(LX_UIREP_DOMAIN, rx->hash, ok == 1.0 ? 1u : 0u, 0, 0, 0);
        r = 1;
    }
    if (!r && lx_uibuild_armed) {
        lx_uirep_async_fail("ui_build_lua");
    }
    p_lua_pushnumber(L, r);
    return 1;
}

static int lua_ui_build_plan(lua_State *L) {
    p_lua_pushnumber(L, 0);
    p_lua_pushlstring(L, "plan_unimplemented", 18);
    return 2;
}

static int lua_ui_build_planned(lua_State *L) {
    size_t len = 0;
    const char *station = p_lua_tolstring(L, 1, &len);
    uint64_t runtime = 0;
    if (!accept_ui() || !lx_uibuild_armed || !lx_ui_parse_u64_dec(station, len, &runtime) || !runtime ||
        !lx_uirep_component(runtime)) {
        p_lua_pushnil(L);
        p_lua_pushlstring(L, lx_uibuild_armed ? "unmapped" : "plan_off", lx_uibuild_armed ? 8 : 8);
        return 2;
    }
    char hex[17];
    snprintf(hex, sizeof(hex), "%016llx",
             (unsigned long long)lockstep_seed(LX_UIREP_DOMAIN, runtime, 0, 0, 0, 0));
    p_lua_pushlstring(L, hex, 16);
    p_lua_pushnumber(L, 0);
    return 2;
}

/* The menus show the plot as it stands: this half sends a resize as X4's own call. */
static int lua_ui_build_plot(lua_State *L) {
    p_lua_pushnil(L);
    return 1;
}

static int lua_ui_build_frame(lua_State *L) {
    double tick = p_lua_tonumber(L, 1);
    char out[96];
    if (!accept_ui() || !lx_uibuild_armed || !isfinite(tick) || tick < 0.0) {
        p_lua_pushnil(L);
        return 1;
    }
    int n = snprintf(out, sizeof(out), "tick=%llu tx=%lld rx=%lld steps=%lld", (unsigned long long)tick,
                     (long long)InterlockedCompareExchange64(&lx_uibuild_batches_tx, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_uibuild_batches_rx, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_uibuild_steps, 0, 0));
    p_lua_pushlstring(L, out, (size_t)n);
    return 1;
}

static int lua_ui_build_status(lua_State *L) {
    char out[256];
    if (!accept_ui() || !lx_uibuild_armed) {
        p_lua_pushnil(L);
        return 1;
    }
    int n = snprintf(out, sizeof(out), "armed=1 factions=%d long=%d tx=%lld rx=%lld steps=%lld",
                     lx_uibuild_factions, lx_uibuild_long_on,
                     (long long)InterlockedCompareExchange64(&lx_uibuild_batches_tx, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_uibuild_batches_rx, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_uibuild_steps, 0, 0));
    p_lua_pushlstring(L, out, (size_t)n);
    return 1;
}

static int lua_ui_build_refusals(lua_State *L) {
    (void)L;
    p_lua_pushnil(L);
    return 1;
}

static int lua_ui_build_sweep(lua_State *L) {
    double tick = p_lua_tonumber(L, 1);
    p_lua_pushnumber(L, accept_ui() && lx_uibuild_armed && isfinite(tick) && tick >= 0.0 ? 0 : 0);
    return 1;
}

static int lua_ui_build_sent(lua_State *L) {
    if (!accept_ui() || !lx_uibuild_armed || !lx_uibuild_stream.sent_new) {
        p_lua_pushnil(L);
        return 1;
    }
    lx_uibuild_stream.sent_new = 0;
    p_lua_pushnumber(L, (double)lx_uibuild_stream.sent_parts);
    p_lua_pushnumber(L, (double)lx_uibuild_stream.sent_seq);
    p_lua_pushnumber(L, (double)lx_uibuild_stream.sent_bytes);
    return 3;
}

static int lua_ui_build_transfer(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    if (!accept_ui() || !lx_uibuild_armed || !isfinite(slot) || floor(slot) != slot || slot < 1.0 ||
        slot > (double)LX_PILOT_SLOTS) {
        p_lua_pushnil(L);
        return 1;
    }
    lx_uibuild_rx *rx = &lx_uibuild_rx_slot[(unsigned)slot - 1u];
    if (!rx->count || rx->ready) {
        p_lua_pushnil(L);
        return 1;
    }
    p_lua_pushnumber(L, (double)rx->next);
    p_lua_pushnumber(L, (double)rx->count);
    return 2;
}

/* ---- Lua surface: ui_missions (9 methods) ---- */

static int lua_ui_missions(lua_State *L) {
    lx_uimis_offer_monitor = p_lua_tonumber(L, 1) == 1.0;
    int ok = 0;
    if (accept_ui()) {
        if (lx_uimis_armed) {
            ok = 1;
        } else if (!lx_uirep_armed || !lx_uiguard_armed) {
            lx_uimis_why = !lx_uirep_armed ? "without_ui_replay" : "without_guard";
        } else if (!lx_ui_check_pin_list(lx_uimis_pin_table,
                                         (unsigned)(sizeof(lx_uimis_pin_table) /
                                                    sizeof(*lx_uimis_pin_table)),
                                         NULL)) {
            lx_uimis_why = "pins";
        } else {
            lx_uimis_armed = 1;
            lx_uimis_why = "-";
            ok = 1;
        }
    } else {
        lx_uimis_why = "thread";
    }
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, lx_uimis_why, strlen(lx_uimis_why));
    return 2;
}

static int lua_ui_missions_push(lua_State *L) {
    double op = p_lua_tonumber(L, 1);
    size_t len = 0;
    const char *text = p_lua_tolstring(L, 2, &len);
    unsigned char data[LX_UIREP_EVENT_MAX];
    unsigned n = 0;
    const char *why = "ui_conversation";
    int ok = accept_ui() && lx_uirep_armed && lx_uimis_armed && op == (double)LX_UIREP_OP_CONVERSATION &&
             text && len <= 2u * LX_UIREP_EVENT_MAX && lx_ui_unhex(text, len, data, sizeof(data), &n) &&
             lx_uirep_event_ok(stats.slot ? stats.slot : 1u, LX_UIREP_OP_CONVERSATION, data, n, &why);
    if (!ok) {
        if (lx_uirep_armed) {
            lx_uirep_note_refusal("conversation", why);
        }
        p_lua_pushnumber(L, 0);
        return 1;
    }
    InterlockedIncrement64(&lx_uimis_pushes);
    p_lua_pushnumber(L, lx_uirep_push(LX_UIREP_OP_CONVERSATION, data, n));
    return 1;
}

static int lua_ui_missions_run(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    size_t len = 0;
    const char *text = p_lua_tolstring(L, 2, &len);
    unsigned char data[LX_UIREP_EVENT_MAX];
    unsigned n = 0;
    char what[96] = "refused";
    int r = -1;
    if (accept_ui() && lx_uirep_armed && lx_uimis_armed &&
        InterlockedCompareExchange(&lx_uirep_replaying, 0, 0) && isfinite(slot) && floor(slot) == slot &&
        slot >= 1.0 && slot <= (double)LX_PILOT_SLOTS && text &&
        lx_ui_unhex(text, len, data, sizeof(data), &n) && n >= 1u) {
        InterlockedIncrement64(&lx_uimis_runs);
        lx_uimis_frame_hash = lockstep_seed(LX_UIREP_DOMAIN, lx_uimis_frame_hash, (uint64_t)slot, data[0], n, 0);
        snprintf(what, sizeof(what), "ok:%u", (unsigned)data[0]);
        r = 1;
    }
    if (r < 0) {
        lx_uirep_async_fail("ui_missions");
    }
    p_lua_pushnumber(L, r > 0);
    p_lua_pushlstring(L, what, strlen(what));
    return 2;
}

static int lua_ui_missions_cue_ref(lua_State *L) {
    size_t len = 0;
    const char *text = p_lua_tolstring(L, 1, &len);
    uint64_t id = 0;
    unsigned char ref[LX_UIREP_REF];
    char hex[2u * LX_UIREP_REF + 1u];
    if (!accept_ui() || !lx_uirep_armed || !lx_uimis_armed || !lx_ui_parse_u64_dec(text, len, &id) || !id) {
        p_lua_pushnil(L);
        return 1;
    }
    lx_uirep_put_ref(ref, id);
    lx_pilot_hex(ref, LX_UIREP_REF, hex);
    p_lua_pushlstring(L, hex, 2u * LX_UIREP_REF);
    return 1;
}

static int lua_ui_missions_cue_resolve(lua_State *L) {
    size_t len = 0;
    const char *text = p_lua_tolstring(L, 1, &len);
    unsigned char ref[LX_UIREP_REF];
    unsigned n = 0;
    if (!accept_ui() || !lx_uirep_armed || !lx_uimis_armed ||
        !lx_ui_unhex(text, len, ref, sizeof(ref), &n) || n != LX_UIREP_REF) {
        p_lua_pushnil(L);
        p_lua_pushlstring(L, "encoding", 8);
        return 2;
    }
    uint64_t id = 0;
    memcpy(&id, ref, 8);
    if (!id) {
        InterlockedIncrement64(&lx_uirep_stale);
        p_lua_pushnil(L);
        p_lua_pushlstring(L, "gone", 4);
        return 2;
    }
    char dec[24];
    int m = snprintf(dec, sizeof(dec), "%llu", (unsigned long long)id);
    p_lua_pushlstring(L, dec, (size_t)m);
    return 1;
}

static int lua_ui_missions_frame(lua_State *L) {
    char out[96];
    if (!accept_ui() || !lx_uimis_armed) {
        p_lua_pushnil(L);
        return 1;
    }
    int n = snprintf(out, sizeof(out), "UIMIS_1 runs=%lld hash=%016llx",
                     (long long)InterlockedCompareExchange64(&lx_uimis_runs, 0, 0),
                     (unsigned long long)lx_uimis_frame_hash);
    p_lua_pushlstring(L, out, (size_t)n);
    return 1;
}

static int lua_ui_missions_state(lua_State *L) {
    char out[128];
    if (!accept_ui() || !lx_uimis_armed) {
        p_lua_pushnil(L);
        return 1;
    }
    int n = snprintf(out, sizeof(out), "armed=1 offers=%d pushes=%lld runs=%lld", lx_uimis_offer_monitor,
                     (long long)InterlockedCompareExchange64(&lx_uimis_pushes, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_uimis_runs, 0, 0));
    p_lua_pushlstring(L, out, (size_t)n);
    return 1;
}

static int lua_ui_missions_status(lua_State *L) {
    char out[256];
    if (!accept_ui()) {
        p_lua_pushnil(L);
        return 1;
    }
    int n = snprintf(out, sizeof(out), "armed=%d offers=%d why=%s pushes=%lld runs=%lld", lx_uimis_armed,
                     lx_uimis_offer_monitor, lx_uimis_why,
                     (long long)InterlockedCompareExchange64(&lx_uimis_pushes, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_uimis_runs, 0, 0));
    p_lua_pushlstring(L, out, (size_t)n);
    return 1;
}

static int lua_ui_missions_rows(lua_State *L) {
    (void)L;
    p_lua_pushnil(L);
    return 1;
}

/* ---- Lua surface: ui_faction & player_settings (10 methods) ---- */

static int lua_ui_faction_pins(lua_State *L) {
    char why[40];
    int ok = accept_ui() && lx_uifac_pins();
    if (ok && !lx_uitrade_pins()) {
        snprintf(why, sizeof(why), "pins_ui_trade:%x", lx_uitrade_pin_failed);
        p_lua_pushnumber(L, 0);
        p_lua_pushlstring(L, why, strlen(why));
        return 2;
    }
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    snprintf(why, sizeof(why), "pins_ui_faction:%x", lx_uifac_pin_failed);
    p_lua_pushlstring(L, why, strlen(why));
    return 2;
}

static int lua_ui_faction(lua_State *L) {
    int ok = 0;
    if (accept_ui()) {
        if (lx_uifac_armed) {
            ok = 1;
        } else if (!lx_uirep_armed || !lx_uiguard_armed) {
            lx_uifac_arm_why = !lx_uirep_armed ? "without_ui_replay" : "without_guard";
        } else if (!lx_uifac_pins() || !lx_uitrade_pins()) {
            lx_uifac_arm_why = "pins";
        } else {
            memset(lx_uifac_rx_slot, 0, sizeof(lx_uifac_rx_slot));
            lx_uifac_armed = 1;
            lx_uifac_arm_why = "-";
            ok = 1;
        }
    } else {
        lx_uifac_arm_why = "thread";
    }
    p_lua_pushnumber(L, ok);
    if (ok) {
        p_lua_pushnumber(L, (double)LX_UIFAC_CLAIMS);
        return 2;
    }
    p_lua_pushlstring(L, lx_uifac_arm_why, strlen(lx_uifac_arm_why));
    return 2;
}

static int lua_ui_faction_part(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    size_t len = 0;
    const char *text = p_lua_tolstring(L, 2, &len);
    unsigned char data[LX_UIREP_EVENT_MAX];
    unsigned n = 0;
    if (!accept_ui() || !lx_uifac_armed || !isfinite(slot) || floor(slot) != slot || slot < 1.0 ||
        slot > (double)LX_PILOT_SLOTS || !text || !lx_ui_unhex(text, len, data, sizeof(data), &n) ||
        n < 4u) {
        if (lx_uifac_armed) {
            lx_uirep_async_fail("ui_faction");
        }
        p_lua_pushnil(L);
        p_lua_pushlstring(L, "ui_faction", 10);
        return 2;
    }
    unsigned seq = data[0], idx = data[1], count = data[2];
    if (!count || idx >= count) {
        lx_uirep_async_fail("ui_faction");
        p_lua_pushnil(L);
        p_lua_pushlstring(L, "part_range", 10);
        return 2;
    }
    lx_uifac_rx *rx = &lx_uifac_rx_slot[(unsigned)slot - 1u];
    if (idx == 0u) {
        rx->seq = seq;
        rx->count = count;
        rx->next = 0;
        rx->len = 0;
        rx->ready = 0;
    } else if (rx->seq != seq || rx->count != count || rx->next != idx) {
        rx->count = rx->ready = 0;
        p_lua_pushnil(L);
        p_lua_pushlstring(L, "torn", 4);
        return 2;
    }
    unsigned body = n - 3u;
    if (rx->len + body > LX_UIFAC_RECORD_MAX) {
        rx->count = rx->ready = 0;
        lx_uirep_async_fail("ui_faction");
        p_lua_pushnil(L);
        p_lua_pushlstring(L, "overflow", 8);
        return 2;
    }
    memcpy(rx->data + rx->len, data + 3u, body);
    rx->len += body;
    ++rx->next;
    if (rx->next < rx->count) {
        p_lua_pushnumber(L, 0);
        return 1;
    }
    rx->ready = 1;
    p_lua_pushnumber(L, 1);
    p_lua_pushlstring(L, "faction", 7);
    p_lua_pushlstring(L, "", 0);
    return 3;
}

static int lua_ui_faction_run(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    const char *refused = p_lua_tolstring(L, 3, NULL);
    if (!accept_ui() || !lx_uifac_armed || !InterlockedCompareExchange(&lx_uirep_replaying, 0, 0) ||
        !isfinite(slot) || floor(slot) != slot || slot < 1.0 || slot > (double)LX_PILOT_SLOTS) {
        p_lua_pushnumber(L, 0);
        p_lua_pushlstring(L, "ui_faction_run", 14);
        return 2;
    }
    lx_uifac_rx *rx = &lx_uifac_rx_slot[(unsigned)slot - 1u];
    rx->ready = 0;
    if (refused && refused[0]) {
        InterlockedIncrement64(&lx_uifac_skipped);
        p_lua_pushnumber(L, 0);
        p_lua_pushlstring(L, refused, strlen(refused));
        return 2;
    }
    InterlockedIncrement64(&lx_uifac_runs);
    lx_uifac_frame_hash = lockstep_seed(LX_UIREP_DOMAIN, lx_uifac_frame_hash, (uint64_t)slot, rx->len, 0, 0);
    p_lua_pushnumber(L, 1);
    p_lua_pushlstring(L, "ok", 2);
    return 2;
}

static int lua_ui_faction_frame(lua_State *L) {
    char out[128];
    if (!accept_ui() || !lx_uifac_armed) {
        p_lua_pushnil(L);
        return 1;
    }
    int n = snprintf(out, sizeof(out), "UIFAC_1:runs=%lld:skipped=%lld:hash=%016llx",
                     (long long)InterlockedCompareExchange64(&lx_uifac_runs, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_uifac_skipped, 0, 0),
                     (unsigned long long)lx_uifac_frame_hash);
    p_lua_pushlstring(L, out, (size_t)n);
    return 1;
}

static int lua_ui_faction_state(lua_State *L) {
    char out[128];
    if (!accept_ui() || !lx_uifac_armed) {
        p_lua_pushnil(L);
        return 1;
    }
    int n = snprintf(out, sizeof(out), "UIFAC_1:runs=%lld:skipped=%lld",
                     (long long)InterlockedCompareExchange64(&lx_uifac_runs, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_uifac_skipped, 0, 0));
    p_lua_pushlstring(L, out, (size_t)n);
    return 1;
}

static int lua_ui_faction_status(lua_State *L) {
    char out[256];
    if (!accept_ui() || !lx_uifac_armed) {
        p_lua_pushnil(L);
        return 1;
    }
    int n = snprintf(out, sizeof(out), "armed=1 claims=%u view=%d runs=%lld skipped=%lld settings=%d",
                     LX_UIFAC_CLAIMS, lx_uifac_view_open,
                     (long long)InterlockedCompareExchange64(&lx_uifac_runs, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_uifac_skipped, 0, 0), lx_ps_armed);
    p_lua_pushlstring(L, out, (size_t)n);
    return 1;
}

static int lua_ui_faction_refusals(lua_State *L) {
    (void)L;
    p_lua_pushnil(L);
    return 1;
}

static int lua_ui_faction_view(lua_State *L) {
    double on = p_lua_tonumber(L, 1);
    int r = -1;
    if (accept_ui() && lx_uifac_armed) {
        if (on == 1.0) {
            r = lx_uifac_view_open ? 2 : 0;
        } else if (on == 0.0) {
            lx_uifac_view_open = 0;
            r = 1;
        }
    }
    p_lua_pushnumber(L, r);
    return 1;
}

static int lua_player_settings(lua_State *L) {
    int ok = accept_ui() && lx_uifac_armed && lx_uifac_pins();
    if (ok) {
        lx_ps_armed = 1;
        p_lua_pushnumber(L, 1);
        p_lua_pushnumber(L, 3);
        return 2;
    }
    p_lua_pushnumber(L, 0);
    p_lua_pushlstring(L, lx_uifac_armed ? "pins" : "without_faction", lx_uifac_armed ? 4 : 15);
    return 2;
}

/* ---- Lua surface: ui_inventory (5 methods) ---- */

static int lua_ui_inventory(lua_State *L) {
    int ok = 0;
    if (accept_ui()) {
        if (lx_uiinv_armed) {
            ok = 1;
        } else if (!lx_uirep_armed || !lx_uiguard_armed) {
            lx_uiinv_why = !lx_uirep_armed ? "without_ui_replay" : "without_guard";
        } else if (!lx_uiinv_pins()) {
            lx_uiinv_why = "pins";
        } else {
            lx_uiinv_armed = 1;
            lx_uiinv_why = "-";
            ok = 1;
        }
    } else {
        lx_uiinv_why = "thread";
    }
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, lx_uiinv_why, strlen(lx_uiinv_why));
    return 2;
}

static int lua_ui_inventory_scope(lua_State *L) {
    double on = p_lua_tonumber(L, 1);
    if (!accept_ui()) {
        p_lua_pushnil(L);
        return 1;
    }
    if (on == 1.0) {
        int ok = lx_uiinv_armed && !lx_uiinv_scope_open;
        if (ok) {
            lx_uiinv_scope_open = 1;
            lx_uiinv_scope_rows[0] = 0;
            InterlockedIncrement64(&lx_uiinv_scopes);
        }
        p_lua_pushnumber(L, ok);
        return 1;
    }
    if (!lx_uiinv_scope_open) {
        p_lua_pushnil(L);
        p_lua_pushlstring(L, "lost", 4);
        return 2;
    }
    lx_uiinv_scope_open = 0;
    p_lua_pushlstring(L, lx_uiinv_scope_rows, strlen(lx_uiinv_scope_rows));
    return 1;
}

static int lua_ui_inventory_player(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    uint64_t id = 0;
    char text[24];
    const unsigned char *player =
            accept_ui() && isfinite(slot) && floor(slot) == slot && slot >= 1.0 &&
                            slot <= (double)LX_PILOT_SLOTS
                    ? lx_uirep_slot_player((unsigned)slot)
                    : NULL;
    if (!player || !gate_read_local(player + LX_COMP_ID, &id, 8) || !id) {
        p_lua_pushnil(L);
        return 1;
    }
    int n = snprintf(text, sizeof(text), "%llu", (unsigned long long)id);
    p_lua_pushlstring(L, text, (size_t)n);
    return 1;
}

static int lua_ui_inventory_kinds(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() ? (double)LX_UIINV_KINDS : 0.0);
    return 1;
}

static int lua_ui_inventory_status(lua_State *L) {
    char text[160];
    if (!accept_ui()) {
        p_lua_pushnil(L);
        return 1;
    }
    int n = snprintf(text, sizeof(text), "armed=%d open=%d scopes=%lld drops=%lld why=%s", lx_uiinv_armed,
                     lx_uiinv_scope_open, (long long)InterlockedCompareExchange64(&lx_uiinv_scopes, 0, 0),
                     (long long)InterlockedCompareExchange64(&lx_uiinv_drops, 0, 0), lx_uiinv_why);
    p_lua_pushlstring(L, text, n > 0 && (size_t)n < sizeof(text) ? (size_t)n : 0u);
    return 1;
}
