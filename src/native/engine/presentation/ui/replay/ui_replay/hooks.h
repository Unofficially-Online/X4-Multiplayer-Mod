/* UI replay, part: the hooks' wrappers (made by UIREP_CALL and UIREP_GUARD) and the hook table. */

/* ---- X4 code: the hooks' wrappers and the hook table (9.00) ---- */

#ifndef X4MP_RUST_UI_REPLAY /* in Rust: rust.h declares them */
static void uirep_ui_move(void *self);
static void uirep_activity_start(void *a, int activity, unsigned char flag);
static void uirep_activity_stop(void *a, int activity, unsigned char flag);
static uint64_t uirep_orders_clear(uint64_t id, uint64_t a, uint64_t b, uint64_t c, uint64_t d, uint64_t e,
                                   uint64_t f, uint64_t g);
static uint64_t uirep_orders_clear2(uint64_t id, uint64_t a, uint64_t b, uint64_t c, uint64_t d, uint64_t e,
                                    uint64_t f, uint64_t g);
static uint64_t uirep_call(unsigned hook, uint64_t a[UIREP_ARGS]);
#endif
#define UIREP_CALL(n, hook)                                                                                \
    static uint64_t uirep_call_##n(uint64_t a, uint64_t b, uint64_t c, uint64_t d, uint64_t e, uint64_t f, \
                                   uint64_t g, uint64_t h) {                                               \
        uint64_t args[UIREP_ARGS] = {a, b, c, d, e, f, g, h};                                              \
        return uirep_call(hook, args);                                                                     \
    }
/* The autopilot family: where ToggleAutoPilot, its key and Lua StartAutoPilot / StopAutoPilot end, and the scripts'
 * own start and stop: the autopilot's word is read by a pathing pass that runs beside the scripts. */
#define UIREP_CALL_WORDS(n, hook)                                                                          \
    static uint64_t uirep_call_##n(uint64_t a, uint64_t b, uint64_t c, uint64_t d, uint64_t e, uint64_t f, \
                                   uint64_t g, uint64_t h) {                                               \
        uint64_t args[UIREP_ARGS] = {a, b, c, d, e, f, g, h};                                              \
        x4ppath_scope_begins();                                                                            \
        return uirep_call(hook, args);                                                                     \
    }
UIREP_CALL_WORDS(ap_start, UIREP_H_AP_START)
UIREP_CALL_WORDS(ap_stop, UIREP_H_AP_STOP)
UIREP_CALL(quickdock, UIREP_H_QUICKDOCK)
UIREP_CALL(dockat, UIREP_H_DOCKAT)
UIREP_CALL(dockreason, UIREP_H_DOCKREASON)
UIREP_CALL(undock, UIREP_H_UNDOCK)
UIREP_CALL(wgroup_active, UIREP_H_WGROUP_ACTIVE)
UIREP_CALL(wgroup_set, UIREP_H_WGROUP_SET)
UIREP_CALL(wmode, UIREP_H_WMODE)
UIREP_CALL(fassist, UIREP_H_FASSIST)
UIREP_CALL(turret_mode, UIREP_H_TURRET_MODE)
UIREP_CALL(turret_missile, UIREP_H_TURRET_MISSILE)
UIREP_CALL(drones, UIREP_H_DRONES)
UIREP_CALL(drone_mode, UIREP_H_DRONE_MODE)
UIREP_CALL(launch_lasertower, UIREP_H_LAUNCH_LASERTOWER)
UIREP_CALL(launch_mine, UIREP_H_LAUNCH_MINE)
UIREP_CALL(launch_navbeacon, UIREP_H_LAUNCH_NAVBEACON)
UIREP_CALL(launch_probe, UIREP_H_LAUNCH_PROBE)
UIREP_CALL(launch_satellite, UIREP_H_LAUNCH_SATELLITE)
UIREP_CALL(weapon_armed, UIREP_H_WEAPON_ARMED)
UIREP_CALL(weapon_ammo, UIREP_H_WEAPON_AMMO)
UIREP_CALL(tgroup_mode, UIREP_H_TGROUP_MODE)
UIREP_CALL(tgroup_armed, UIREP_H_TGROUP_ARMED)
UIREP_CALL(turrets_mode, UIREP_H_TURRETS_MODE)
UIREP_CALL(turrets_armed, UIREP_H_TURRETS_ARMED)
UIREP_CALL(mturrets_mode, UIREP_H_MTURRETS_MODE)
UIREP_CALL(mturrets_armed, UIREP_H_MTURRETS_ARMED)
UIREP_CALL(nturrets_mode, UIREP_H_NTURRETS_MODE)
UIREP_CALL(nturrets_armed, UIREP_H_NTURRETS_ARMED)
UIREP_CALL(drone_set_mode, UIREP_H_DRONE_SET_MODE)
UIREP_CALL(drone_type_armed, UIREP_H_DRONE_TYPE_ARMED)
UIREP_CALL(drones_armed, UIREP_H_DRONES_ARMED)
UIREP_CALL(activate, UIREP_H_ACTIVATE)
UIREP_CALL(self_destruct, UIREP_H_SELF_DESTRUCT)
UIREP_CALL(drop_cargo, UIREP_H_DROP_CARGO)
UIREP_CALL(scan_start, UIREP_H_SCAN_START)
UIREP_CALL(cover_faction, UIREP_H_COVER_FACTION)
UIREP_CALL(cover_last, UIREP_H_COVER_LAST)
UIREP_CALL(stance, UIREP_H_STANCE)
UIREP_CALL(console_light, UIREP_H_CONSOLE_LIGHT)
UIREP_CALL(cine_activate, UIREP_H_CINE_ACTIVATE)
UIREP_CALL(cine_livestream, UIREP_H_CINE_LIVESTREAM)
UIREP_CALL(cine_target, UIREP_H_CINE_TARGET)
UIREP_CALL(cine_location, UIREP_H_CINE_LOCATION)
/* The four view switches (cockpit, external, target, floating) call 0x9fbd40 right after their view event,
 * which determinism/attention/view_events drops: these are its return addresses (9.00). Outside this client's
 * UI such a switch is X4 moving this client's own camera (a teleport into the spacesuit, a get-up): no other
 * client makes it, so its 'deactivate_cinematic_camera' signal would run MD on this client alone (17 Dec: a suit
 * exit split the runtime IDs by 5). It is not raised then. A view key's call is still captured, and its replay
 * calls 0x9fbd40 from our own code, on every client alike.
 * Inside a replay it is not raised either: the replayed event runs on every client, but X4 switches the view only
 * where the camera looks at what it changes. MEASURED (30 Dec, loss64-both, two players near each other): the end
 * of player 1's ship is such an event (players/slots/ship_lost), and in its step, 2055, 37 scripts heard the
 * signal on player 1's client alone. `cine_view=` in UI_REPLAY_STATUS, each client's own: the signals not raised,
 * and those of them inside a replay; the second above 0 says that this case has come. */
#define UIREP_CINE_VIEW_SITES 4u
static const uint32_t uirep_cine_view_returns[UIREP_CINE_VIEW_SITES] = {0x9fa36du, 0x9fa8e4u, 0x9fafcdu,
                                                                        0x9fb642u};
static volatile LONG64 uirep_cine_view_dropped, uirep_cine_view_replayed;
#ifndef X4MP_RUST_UI_REPLAY /* in Rust: rust.h declares it */
static int uirep_capture_now(void);
#endif
static int uirep_cine_view_return(size_t rva) {
    for (unsigned i = 0; i < UIREP_CINE_VIEW_SITES; i++) {
        if (rva == uirep_cine_view_returns[i]) {
            return 1;
        }
    }
    return 0;
}
/* Whether a deactivate from return address rva is a view switch of this client's own camera alone. */
static int uirep_cine_view_local(size_t rva) {
    return uirep_cine_view_return(rva) && !uirep_capture_now();
}
static uint64_t uirep_call_cine_deactivate(uint64_t a, uint64_t b, uint64_t c, uint64_t d, uint64_t e,
                                           uint64_t f, uint64_t g, uint64_t h) {
    if (uirep_cine_view_local(X4RB(pnat_base, __builtin_return_address(0)))) {
        InterlockedIncrement64(&uirep_cine_view_dropped);
        if (InterlockedCompareExchange(&uirep_replaying, 0, 0)) {
            InterlockedIncrement64(&uirep_cine_view_replayed);
        }
        return 0;
    }
    uint64_t args[UIREP_ARGS] = {a, b, c, d, e, f, g, h};
    return uirep_call(UIREP_H_CINE_DEACTIVATE, args);
}
#ifndef X4MP_RUST_UI_REPLAY /* in Rust: rust.h declares them */
static int uirep_local_phase(void);
static void uirep_guard_refuse(unsigned slot);
static uint64_t uirep_queue_call(unsigned hook, uint64_t a[UIREP_ARGS]);
#endif
/* The build and assets families (presentation/ui/menus/ui_build.h, included at the end): their parts (op
 * 0x50) on the wire, and their open batch, which an event of another family closes first. */
static int uibuild_event_ok(unsigned slot, unsigned op, const unsigned char *data, unsigned n,
                            const char **why);
static void uibuild_before_push(unsigned op);
/* The head of their parts (seq, index, count: 3 bytes, 5 when long), for a part's growth at a take. */
static unsigned uibuild_part_head(void);
/* Orders for a selection as one batch (presentation/ui/menus/ui_bulk.h, included at the end): its parts'
 * section rule, the hold a click's events wait in and the check of a hold nobody closed. */
static int uibulk_event_ok(unsigned slot, const unsigned char *data, unsigned n, const char **why);
static int uibulk_hold_push(unsigned op, const unsigned char *data, unsigned length);
static void uibulk_take_check(uint64_t tick);
/* The faction family (players/factions/ui_faction.h, included at the end): a part of one claimed call's
 * record (op 0x5a, Lua-run), its section rule, its prerequisite at the first pass and its part of every
 * pass. */
static int uifac_event_ok(unsigned slot, unsigned op, const unsigned char *data, unsigned n,
                          const char **why);
static int uifac_ready(void);
static int uifac_pass(uint64_t tick);
#ifndef X4MP_RUST_UI_FACTION
static const char *uifac_why;
#else /* the Rust state as players/factions/ui_faction/rust.h declares it, needed before it */
const char **x4uifac_state_uifac_why(void);
#define uifac_why (*x4uifac_state_uifac_why())
#endif
/* presentation/ui/menus/ui_construct.h: the construction ID counter at this client's UI move */
static void uicons_cid_ui(int enter);
static void uicons_cid_probe(int on);
static void uicode_ui(int enter);
static void ul_need_ui(int enter);
static void uicode_installed(void);
/* The queue editor's FFI mutators: with the queue family they are captured (uirep_queue_call); with the
 * orders family alone a call from the UI gets the failure value, the others pass, and so does a call with its
 * check-only flag (the menus ask that to enable a button; it changes nothing). */
#define UIREP_GUARD(n, slot, checkonly)                                                                     \
    static uint64_t uirep_guard_##n(uint64_t a, uint64_t b, uint64_t c, uint64_t d, uint64_t e, uint64_t f, \
                                    uint64_t g, uint64_t h) {                                               \
        if (uirep_families & UIREP_FAMILY_QUEUE) {                                                          \
            uint64_t args[UIREP_ARGS] = {a, b, c, d, e, f, g, h};                                           \
            return uirep_queue_call(slot, args);                                                            \
        }                                                                                                   \
        if ((checkonly) || InterlockedCompareExchange(&uirep_replaying, 0, 0) || uirep_stopped ||           \
            !uirep_local_phase())                                                                           \
            return uirep_fn.forward[slot](a, b, c, d, e, f, g, h);                                          \
        uirep_guard_refuse(slot);                                                                           \
        return 0;                                                                                           \
    }
UIREP_GUARD(create3, UIREP_H_CREATE3, 0)
UIREP_GUARD(enable, UIREP_H_ENABLE, 0)
UIREP_GUARD(adjust, UIREP_H_ADJUST,
            f & 0xff) /* (controllable, idx, newidx, enabled, forcestates, checkonly) */
UIREP_GUARD(remove2, UIREP_H_REMOVE2,
            d & 0xff) /* (controllable, idx, playercancelled, checkonly, onlyimmediate) */
UIREP_GUARD(reset, UIREP_H_RESET, 0)
UIREP_GUARD(planned_enable, UIREP_H_PLANNED_ENABLE, b & 0xff) /* (controllable, checkonly) */
UIREP_GUARD(planned_remove, UIREP_H_PLANNED_REMOVE, 0)
UIREP_GUARD(deploy, UIREP_H_DEPLOY, 0)
UIREP_GUARD(loop, UIREP_H_LOOP, c & 0xff) /* (controllable, idx, checkonly) */
UIREP_GUARD(loop_current, UIREP_H_LOOP_CURRENT,
            e & 0xff) /* (controllable, idx, enabled, forcestates, checkonly) */
UIREP_GUARD(reset_loop, UIREP_H_RESET_LOOP, 0) /* (controllable) */
UIREP_GUARD(failure_remove, UIREP_H_FAILURE_REMOVE, 0) /* (controllable, the failure's ID) */
UIREP_GUARD(failure_default, UIREP_H_FAILURE_DEFAULT, 0) /* (controllable) */
UIREP_GUARD(point_set, UIREP_H_POINT_SET, d & 0xff) /* (controllable, idx, the point, checkonly) */
UIREP_GUARD(point_remove, UIREP_H_POINT_REMOVE, 0) /* (controllable, idx) */
UIREP_GUARD(point_release, UIREP_H_POINT_RELEASE, 0) /* (the point) */
UIREP_GUARD(point_release_order, UIREP_H_POINT_RELEASE_ORDER, 0) /* (controllable, idx) */
UIREP_GUARD(point_auto, UIREP_H_POINT_AUTO, 0) /* (the point, all, any) */
UIREP_GUARD(point_auto_order, UIREP_H_POINT_AUTO_ORDER, 0) /* (controllable, idx, all, any) */
/* What the menus ask about coordination points: they count 1 to 10, X4 has them in the band of the asking player's company
 * (uirep_point_number). A point of another company is none on this map. */
#define UIREP_POINT_BAND 1000u
static uint32_t uirep_point_number(unsigned slot, uint32_t point);
static void *uitrade_owner(void *object); /* included later: ui_trade/factions.h, as the next two */
static void *uitrade_slot_faction(unsigned slot);
static int uitrade_companies_differ(void);
static unsigned char *uirep_component(uint64_t runtime); /* calls.h */
/* The ship is of the asking player's company. */
static int uirep_point_own_ship(uint64_t ship) {
    void *const company = uitrade_slot_faction(pstk_capture_slot);
    return company ? uitrade_owner(uirep_component(ship)) == company : !uitrade_companies_differ();
}
#define UIREP_POINT_READ(n, slot)                                                                                 \
    static uint64_t uirep_point_##n(uint64_t a, uint64_t b, uint64_t c, uint64_t d, uint64_t e, uint64_t f,       \
                                    uint64_t g, uint64_t h) {                                                     \
        return uirep_fn.forward[slot](uirep_point_number(pstk_capture_slot, (uint32_t)a), b, c, d, e, f, g, h);   \
    }
UIREP_POINT_READ(count, UIREP_H_POINT_COUNT)         /* (the point, only the ships that wait there) */
UIREP_POINT_READ(auto_read, UIREP_H_POINT_AUTO_READ) /* (the point, all or any) */
/* (controllable, idx, the answer: the point's number first). A friend's ship is at no point: the menu would count, tick and
 * release the asking player's own point of that number beside it. An own ship shows its point whatever band it is in (a
 * save made with other companies), so that it can be taken off. */
static uint64_t uirep_point_info(uint64_t a, uint64_t b, uint64_t c, uint64_t d, uint64_t e, uint64_t f, uint64_t g,
                                 uint64_t h) {
    const uint64_t known = uirep_fn.forward[UIREP_H_POINT_INFO](a, b, c, d, e, f, g, h);
    if (!(known & 0xffu) || !c) {
        return known;
    }
    uint32_t *const point = (uint32_t *)(uintptr_t)c;
    const int own = uirep_point_own_ship(a);
    *point = own ? *point % UIREP_POINT_BAND : 0;
    return own ? known : 0;
}
static uint64_t uirep_point_picked(uint64_t a, uint64_t b, uint64_t c, uint64_t d, uint64_t e, uint64_t f, uint64_t g,
                                   uint64_t h) {
    const uint32_t there = (uint32_t)uirep_fn.forward[UIREP_H_POINT_PICKED](a, b, c, d, e, f, g, h),
                   point = there % UIREP_POINT_BAND;
    return uirep_point_number(pstk_capture_slot, point) == there ? point : 0;
}
/* A queue editor wrapper as the hook table holds it. */
#define UIREP_GUARD_FN(n) ((void *)uirep_guard_##n)
#define UIREP_QUEUE_HOOK (UIREP_FAMILY_ORDERS | UIREP_FAMILY_QUEUE)
#define UIREP_NUM_ORDERS 0x1f7370u /* GetNumOrders (the queue editor family) */
#define UIREP_ENTRY5 {0x48, 0x89, 0x5c, 0x24, 0x08} /* mov [rsp+8],rbx */
#define UIREP_ENTRY7 {0x48, 0x8b, 0xc4, 0x48, 0x89, 0x58, 0x10} /* mov rax,rsp; mov [rax+0x10],rbx */
#define UIREP_ENTRY_RCX {0x48, 0x89, 0x4c, 0x24, 0x08} /* mov [rsp+8],rcx */
static const struct {
    const char *name;
    unsigned rva, prefix, family;
    unsigned char bytes[9];
    void *wrapper;
    unsigned pin;
    const char *sha;
} uirep_hooks[UIREP_HOOKS] = {
        {"UIMove",
         0xb3bad0u,
         5,
         0,
         {0x48, 0x89, 0x5c, 0x24, 0x10},
         (void *)uirep_ui_move,
         206,
         "87a23ed23ef4be0fdf493a983342282860054eb3eb14f2388e134abc88762261"},
        {"StartActivity", 0x9fd120u, 7, UIREP_FAMILY_TRAVEL, UIREP_ENTRY7, (void *)uirep_activity_start, 521,
         "3a686a762638a9d022d99bd44ab484ea5b225701adddf72b6cf40bf0d938df76"},
        {"StopActivity", 0x9fd330u, 7, UIREP_FAMILY_TRAVEL, UIREP_ENTRY7, (void *)uirep_activity_stop, 501,
         "0b1d88c092f89e0479b3375abbd2a3c91fd96e4436b08decf71f7f6a441361b3"},
        {"RemoveAllOrders", 0x1fe640u, 5, UIREP_FAMILY_ORDERS, UIREP_ENTRY5, (void *)uirep_orders_clear, 130,
         "5b18900b96d3f47edef7c8fd2fd6e547f5f94eeeb20c7992332d64b4a0ecfc2e"},
        {"RemoveAllOrders2", 0x1fe6d0u, 5, UIREP_FAMILY_ORDERS, UIREP_ENTRY5, (void *)uirep_orders_clear2,
         152, "27222818e2b7d5f90e2fc31f3e5b58f2f5014415de540580b4720f5e96bff171"},
        {"CreateOrder3", 0x1f3b30u, 5, UIREP_QUEUE_HOOK, UIREP_ENTRY5, UIREP_GUARD_FN(create3), 459,
         "5a806d32b71aa8658b46c2611794995ce5d02d1246906b42189043ac9df52f75"},
        {"EnableOrder", 0x1f3d40u, 5, UIREP_QUEUE_HOOK, UIREP_ENTRY5, UIREP_GUARD_FN(enable), 204,
         "b85f431536a8c264ad38455f0bb2fa5a95f5164764e8e30d4871ab59e8510a19"},
        {"AdjustOrder", 0x1f2da0u, 5, UIREP_QUEUE_HOOK, UIREP_ENTRY5, UIREP_GUARD_FN(adjust), 195,
         "204f34e28d4a7abea9e0577b4f76ff7ff270a6144c56099b0ef64eaf6d94f5f6"},
        {"RemoveOrder2", 0x1fe9d0u, 5, UIREP_QUEUE_HOOK, UIREP_ENTRY5, UIREP_GUARD_FN(remove2), 214,
         "a03780a483599329386676186590d88cf4c440e5154f81579a082447a46e40b6"},
        {"ResetOrder", 0x1fef70u, 5, UIREP_QUEUE_HOOK, UIREP_ENTRY5, UIREP_GUARD_FN(reset), 279,
         "bb81c2c0928e55754bb709555a6bbe6ac21669b9ae895f12cec327e2fd5c272a"},
        {"EnablePlannedDefaultOrder", 0x1f3e10u, 5, UIREP_QUEUE_HOOK, UIREP_ENTRY5,
         UIREP_GUARD_FN(planned_enable), 229,
         "1d5004fd5e115c97cc150dc2873d9c6904a8aa8c80e066c166ae7e927856e93b"},
        {"RemovePlannedDefaultOrder", 0x1feed0u, 5, UIREP_QUEUE_HOOK, UIREP_ENTRY5,
         UIREP_GUARD_FN(planned_remove), 150,
         "313a8f3739710504ac59d2723414bf80fa94d7db010664b730b58443219aa31e"},
        {"CreateDeployToStationOrder", 0x1f37b0u, 5, UIREP_QUEUE_HOOK, UIREP_ENTRY5, UIREP_GUARD_FN(deploy),
         256, "2bdd9fdcb3a132a402b87fe3d4fbd66f8d5f6f33d891b511735a6016b951d0ea"},
        {"AutopilotStart", 0x72bf20u, 7, UIREP_FAMILY_AUTOPILOT, UIREP_ENTRY7, (void *)uirep_call_ap_start,
         0x7ff, "a8d10c65bdbeef5d4aac9e565c4562e33eeea441daa605da14a20acfe2ceff0b"},
        {"AutopilotStop", 0x72bb10u, 5, UIREP_FAMILY_AUTOPILOT, UIREP_ENTRY5, (void *)uirep_call_ap_stop,
         0x2aa, "6880a359c6abb1e6ee0559b302a767be9dff61a265f4fafd263de018fad587a7"},
        {"QuickDock",
         0x730ff0u,
         5,
         UIREP_FAMILY_DOCK,
         {0x48, 0x89, 0x5c, 0x24, 0x20},
         (void *)uirep_call_quickdock,
         0x570,
         "a46ad31c65cc70596298af1066c9b6c0aeafe1efa1dc13125eae4c6439d20f85"},
        {"RequestDockAt", 0x1ef750u, 5, UIREP_FAMILY_DOCK, UIREP_ENTRY5, (void *)uirep_call_dockat, 0xba,
         "72d522f3f44a40eaf4a36fd6af8a33b432f6e4a990fe132123f19b862e9cc98c"},
        {"RequestDockAtReason", 0x1ef810u, 5, UIREP_FAMILY_DOCK, UIREP_ENTRY5, (void *)uirep_call_dockreason,
         0x14a, "2187f9f074819ec9deebdfe877e0d070b132a7602c4cda00d3184d5ee5cd9205"},
        {"Undock",
         0x72fe40u,
         5,
         UIREP_FAMILY_DOCK,
         {0x48, 0x89, 0x5c, 0x24, 0x10},
         (void *)uirep_call_undock,
         0x66d,
         "78799231170be696549e7b046455c4bd617894d7ea26171de23fb22edf92f6b5"},
        {"SetDefensibleActiveWeaponGroup", 0x224430u, 5, UIREP_FAMILY_WEAPONS, UIREP_ENTRY5,
         (void *)uirep_call_wgroup_active, 0x8d,
         "58e10c804156e1cfb1d49ef497c7ec6f3637a291fec33f31781b94d3813032da"},
        {"SetWeaponGroup", 0x224ba0u, 5, UIREP_FAMILY_WEAPONS, UIREP_ENTRY5, (void *)uirep_call_wgroup_set,
         0xc8, "cfc9c8abc9ffaf9f378e7d23a0239bc64260afa0f8f2c484161dd35b7c72aae6"},
        {"SetWeaponMode", 0x1ba7b0u, 5, UIREP_FAMILY_WEAPONS, UIREP_ENTRY5, (void *)uirep_call_wmode, 0xd9,
         "e1decc7cc69776b44f33e8f234c78bfab909d42181f23f26bc10c987865482b2"},
        {"SetOrderLoop", 0x200640u, 5, UIREP_FAMILY_QUEUE, UIREP_ENTRY5, UIREP_GUARD_FN(loop), 0x94,
         "ad863e7eba6a6ad800b06c78353561a5ac742c7c5f6ee5b8b13b683c33d2f241"},
        {"SetCurrentLoopOrder", 0x1ff850u, 5, UIREP_FAMILY_QUEUE, UIREP_ENTRY5, UIREP_GUARD_FN(loop_current),
         0xb7, "a1bf2c2658233879bb4cffe0403b0de1fe38b145cc4b908db008498228bb57b0"},
        /* The flight family: the flight assist toggle below ToggleFlightAssist (whose export starts
         * RIP-relative), and the HUD's own-ship buttons at their exports (this family covers them). */
        // clang-format off: tools/dev/x4_build_table.py reads the numbers near these bytes by line
    {"FlightAssistToggle",0x710d50u,6,UIREP_FAMILY_FLIGHT,{0x40,0x53,0x48,0x83,0xec,0x20},(void*)uirep_call_fassist,0xb0,"b10eb334b7e2a05d9526df15f161003812990101f23fd7b9b27dc9fd1394885f"},
    {"CycleTurretMode",0xb01ff0u,7,UIREP_FAMILY_FLIGHT,{0x40,0x53,0x55,0x48,0x83,0xec,0x28},(void*)uirep_call_turret_mode,0xc4,"352dbd161746b89f47b1dd0ae830ecfdc230b785fb6b0ebafcfa71f51b180d46"},
    {"CycleTurretMissile",0xb01ed0u,5,UIREP_FAMILY_FLIGHT,{0x48,0x89,0x5c,0x24,0x18},(void*)uirep_call_turret_missile,0x113,"d4ad4e38bd44aa947dce004b02c8a047fb42f130f77e8d910aa036550d70711d"},
    {"ToggleDrones",0xb0b390u,6,UIREP_FAMILY_FLIGHT,{0x40,0x53,0x48,0x83,0xec,0x20},(void*)uirep_call_drones,0xaa,"9e369e342f929eb58a3debf44020b4c8fddf4d145419551a55a2848c7daa72b4"},
    {"CycleNextDroneMode",0xb01e70u,6,UIREP_FAMILY_FLIGHT,{0x40,0x53,0x48,0x83,0xec,0x20},(void*)uirep_call_drone_mode,0x54,"8f31760ccdabee6ec964695a4ddbcc372d6a376faa94c3dbd6d47623dcab4e69"},
    {"LaunchLaserTower",0x222db0u,5,UIREP_FAMILY_FLIGHT,UIREP_ENTRY5,(void*)uirep_call_launch_lasertower,0x200,"5537e42fee6292be96ec013b94bf9c5476caac3772e14688190350ca9c9c007f"},
        // clang-format on
        {"LaunchMine", 0x223030u, 5, UIREP_FAMILY_FLIGHT, UIREP_ENTRY5, (void *)uirep_call_launch_mine, 0x200,
         "5809aedde75280a91535ff5669bee519d0eb25b0cd13d4989a64d9c27296b734"},
        {"LaunchNavBeacon", 0x2232a0u, 5, UIREP_FAMILY_FLIGHT, UIREP_ENTRY5,
         (void *)uirep_call_launch_navbeacon, 0x200,
         "ba9edd4e7c1548e3b6e0dc8d37e493421e183ae122e04a27d5e75df5ebc0426f"},
        {"LaunchResourceProbe", 0x223520u, 5, UIREP_FAMILY_FLIGHT, UIREP_ENTRY5,
         (void *)uirep_call_launch_probe, 0x200,
         "acb1af23d2328fa51b15175d02d4d388f7494e81717df1fbb5d39656e8354de3"},
        {"LaunchSatellite", 0x2237a0u, 5, UIREP_FAMILY_FLIGHT, UIREP_ENTRY5,
         (void *)uirep_call_launch_satellite, 0x200,
         "c12ab8196115e5e44b4d9c81696e77388581f33678725e3d2c6d7cb31afb1200"},
        {"SetWeaponArmed", 0x1ba6d0u, 5, UIREP_FAMILY_FLIGHT, UIREP_ENTRY5, (void *)uirep_call_weapon_armed,
         0xd4, "49bd983a3a2d34c1ca43801b5009d70d2e9c77165f863747b707dcbbd95e9884"},
        {"SetAmmoOfWeapon",
         0x1b70c0u,
         5,
         UIREP_FAMILY_FLIGHT,
         {0x40, 0x56, 0x57, 0x41, 0x56},
         (void *)uirep_call_weapon_ammo,
         0x7d,
         "ac15bb767a356cbfa325467b0a62ce32e7470406ac89ea880e9d9eecfb2ded7c"},
        {"SetTurretGroupMode2", 0x224920u, 5, UIREP_FAMILY_FLIGHT, UIREP_ENTRY5,
         (void *)uirep_call_tgroup_mode, 0x200,
         "8268e8d3b3f68a3a8f2b11a0c68153d9059d8fa9a7e3cb7a3565632053cd50b9"},
        {"SetTurretGroupArmed", 0x2246b0u, 5, UIREP_FAMILY_FLIGHT, UIREP_ENTRY5,
         (void *)uirep_call_tgroup_armed, 0x200,
         "e663df64aaa77d8b0883c9b190dd95b4f3fd2679f11e775035612575a80ebbc4"},
        {"SetAllTurretModes", 0x224220u, 5, UIREP_FAMILY_FLIGHT, UIREP_ENTRY5,
         (void *)uirep_call_turrets_mode, 0x172,
         "80b9582595304ab2bb5976ed282e631f607fdfbb3bddf495af49be64a590048b"},
        {"SetAllTurretsArmed", 0x2243a0u, 5, UIREP_FAMILY_FLIGHT, UIREP_ENTRY5,
         (void *)uirep_call_turrets_armed, 0x89,
         "633ebb8350e6be190fd1f507ab8382297ccb7a7ef57111658670fb96741a9538"},
        {"SetAllMissileTurretModes", 0x223b60u, 5, UIREP_FAMILY_FLIGHT, UIREP_ENTRY5,
         (void *)uirep_call_mturrets_mode, 0xe0,
         "4e8b1c54a1c02de409ae162f961da604ecdfecc28ad575c3acbb24a33906189a"},
        {"SetAllMissileTurretsArmed", 0x223c40u, 5, UIREP_FAMILY_FLIGHT, UIREP_ENTRY5,
         (void *)uirep_call_mturrets_armed, 0x90,
         "0aa0fd8d110a4ab89a83df134d000d966d374ba379fe08c7794a68d686ad31c0"},
        {"SetAllNonMissileTurretModes", 0x223cd0u, 5, UIREP_FAMILY_FLIGHT, UIREP_ENTRY5,
         (void *)uirep_call_nturrets_mode, 0x1b6,
         "2899ac5ec902308057c8d6cd87a931dbe3b67d718e0e8613749b79c7f0484529"},
        {"SetAllNonMissileTurretsArmed", 0x223e90u, 5, UIREP_FAMILY_FLIGHT, UIREP_ENTRY5,
         (void *)uirep_call_nturrets_armed, 0x16e,
         "c1ebcf9dcc63156ee7a8bb252c2349aa4f6aceaae1d4f50fb2363c53dd894cc9"},
        {"SetDroneMode", 0x2244c0u, 5, UIREP_FAMILY_FLIGHT, UIREP_ENTRY5, (void *)uirep_call_drone_set_mode,
         0x119, "009aca5566ce52b816442f8d7cd3c1378a0b1c0113d5d91a639e4fca2ba9a0fd"},
        {"SetDroneTypeArmed", 0x2245e0u, 5, UIREP_FAMILY_FLIGHT, UIREP_ENTRY5,
         (void *)uirep_call_drone_type_armed, 0xce,
         "fc089c82ba04e5658471b105e7c5d8af34959d6944c2b22e91ab4b1e1f878771"},
        {"SetAllDronesArmed", 0x223aa0u, 5, UIREP_FAMILY_FLIGHT, UIREP_ENTRY5,
         (void *)uirep_call_drones_armed, 0xbd,
         "bee6f6863e2136534fbd8fbfa8e94e2439aa03ddb5ef4aee8ffa90a2176cf248"},
        {"ActivateObject", 0x175930u, 5, UIREP_FAMILY_FLIGHT, UIREP_ENTRY5, (void *)uirep_call_activate, 0xc4,
         "03b9261b41e88429f25fcaccf557322733c3f91f0be54cf880ab02f4aee06dd7"},
        {"SelfDestructComponent",
         0x1b6f70u,
         5,
         UIREP_FAMILY_FLIGHT,
         {0x48, 0x89, 0x5c, 0x24, 0x10},
         (void *)uirep_call_self_destruct,
         0x97,
         "b0efb2eca9222111ea7f02503ea2e297b1f97e9f0ce9d41819882de0c8c69b29"},
        {"DropCargo", 0x1df990u, 5, UIREP_FAMILY_FLIGHT, UIREP_ENTRY5, (void *)uirep_call_drop_cargo, 0x200,
         "7815910f72151e103062f91fddbf11393bde25af84f66b10911ec6d0e63e43c7"},
        /* the action containers' perform (presentation/ui/menus/ui_compslot.h): installed while that module
         * is armed (uirep_hook_used); they pass outside its calls */
        {"SingleActionPerform", 0x3508e0u, 5, 0, UIREP_ENTRY5, (void *)uics_perform_single, 0x5d,
         "3a48fd72ded5585551dcaa1396bc9c0400b3e5083bb99ce7b370a70b75c104fc"},
        {"MultiActionPerform", 0x350d60u, 5, 0, UIREP_ENTRY5, (void *)uics_perform_multi, 0x63,
         "1cec820bfc25fb70dd61961933c29c1bd980e08778606aae86042857f04fb741"},
        /* the player's scan of a target (presentation/ui/scan_mode.h): U::Player's start (player, target, the
         * action's data, force), called by the scan action of the UI (ScanAction::Perform 0x3581f0) */
        {"StartScan",
         0x735000u,
         8,
         UIREP_FAMILY_FLIGHT,
         {0x40, 0x53, 0x56, 0x57, 0x48, 0x83, 0xec, 0x60},
         (void *)uirep_call_scan_start,
         0x323,
         "77d7e5ae354ab8fb3d1bc5eaa87ab1d43ee81a1686ed3e1801f4341887c9069a"},
        /* the queue editor again: ResetOrderLoop, which the behaviour page's confirm calls first */
        {"ResetOrderLoop", 0x1ff090u, 5, UIREP_FAMILY_QUEUE, UIREP_ENTRY5, UIREP_GUARD_FN(reset_loop), 0x7e,
         "8800e327a812255a5709edd66da0ecfb4120fcbf9114fbd2f26bccc11efd363e"},
        /* The docked menu's cover and stance (players/slots/cover_slots.h): the cover, the player's last
         * chosen cover (U::Player +0x8a780 of the singleton), the stance. */
        {"SetObjectCoverFaction", 0x1b88f0u, 5, UIREP_FAMILY_FLIGHT, UIREP_ENTRY5,
         (void *)uirep_call_cover_faction, 0x16b,
         "2040d7dcc9da2b3c9400dea00a723c038323decffe3b0d9b51a0627135798eca"},
        {"SetPlayerLastCoverFaction",
         0x1b8a60u,
         6,
         UIREP_FAMILY_FLIGHT,
         {0x4c, 0x8b, 0xc9, 0x48, 0x85, 0xc9},
         (void *)uirep_call_cover_last,
         0x1b,
         "549ed03ccc4c9d8d6a1af8877e0669e448545857c52e3e017fd415ac44e82562"},
        {"SetShipStance", 0x1f0ea0u, 5, UIREP_FAMILY_FLIGHT, UIREP_ENTRY5, (void *)uirep_call_stance, 0x1d0,
         "2ae3c41897107f51b6db496552f1fab4540dde59b091a087a0aeacc3b9eb6ef9"},
        /* The cinematic camera: five helpers signal the Universe's player for md/cinematiccamera.xml, whose
         * cues hold MD state. Captured in a local phase like a click; each takes rcx unread (passed as 0). */
        {"CinematicActivate", 0x9fb6e0u, 5, UIREP_FAMILY_FLIGHT, UIREP_ENTRY_RCX,
         (void *)uirep_call_cine_activate, 398,
         "9f9104e004c5c1ee9594a78882e8ecb492bb698d8cd2a62cc63791922a101d26"},
        {"CinematicLiveStream", 0x9fb870u, 5, UIREP_FAMILY_FLIGHT, UIREP_ENTRY_RCX,
         (void *)uirep_call_cine_livestream, 486,
         "20acb07a69521d4a217ed9e602d2a1efed4c95bca474ff508eebcaab1c6b699c"},
        {"CinematicTarget", 0x9fba60u, 5, UIREP_FAMILY_FLIGHT, UIREP_ENTRY_RCX,
         (void *)uirep_call_cine_target, 368,
         "eddf65422064d5e782b58ec8806a1af5a7662c673fac86de50fd07c39c8f30a4"},
        {"CinematicLocation", 0x9fbbd0u, 5, UIREP_FAMILY_FLIGHT, UIREP_ENTRY_RCX,
         (void *)uirep_call_cine_location, 368,
         "6a6008931d5ca53958dd82333e646111364973007717dd89e84c9fbfbe5ae9da"},
        {"CinematicDeactivate", 0x9fbd40u, 5, UIREP_FAMILY_FLIGHT, UIREP_ENTRY_RCX,
         (void *)uirep_call_cine_deactivate, 420,
         "59f3459e916876907bd805fd542f9ac8b1fa2affe29df4156b5b35d783d846f7"},
        /* The queue editor's failure rows: the X of a failed order (its failure's ID) and of the failed
         * behaviour. Refused until 19 Dec (no family), so no player could clear a failure. */
        {"RemoveOrderFailure", X4_RVA_UI_EXPORT_FFI_REMOVE_ORDER_FAILURE, 5, UIREP_QUEUE_HOOK, UIREP_ENTRY5,
         UIREP_GUARD_FN(failure_remove), 395,
         "18c2afdc07c0b373b8b755426abbcb5e25f71ce270b5b8137d65948ee199ebb2"},
        {"RemoveDefaultOrderFailure", X4_RVA_UI_EXPORT_FFI_REMOVE_DEFAULT_ORDER_FAILURE, 5, UIREP_QUEUE_HOOK,
         UIREP_ENTRY5, UIREP_GUARD_FN(failure_default), 125,
         "a57193a8e4a012466065ee62b6bdab657f7dfe704a7eb26a7501a4bfe467ee42"},
        /* A trader's console on foot lights up while its page is open: an animation event of the room, which is
         * in the world's event queue and in a joiner's save. So no picture of one PC: every client posts it. */
        {"TriggerCompSlotAnimation",
         0x1bcd20u,
         6,
         UIREP_FAMILY_FLIGHT,
         {0x40, 0x53, 0x56, 0x57, 0x41, 0x56},
         (void *)uirep_call_console_light,
         0x6f,
         "df637a3e64f1212fe5b0bf8ddeac5392bd50705418adcb48208654842b2d1733"},
        /* Coordination points (row 317): set and taken off an order, released, released by themselves. */
        {"SetOrderSyncPointID", X4_RVA_UI_EXPORT_FFI_SET_ORDER_SYNC_POINT_ID, 5, UIREP_QUEUE_HOOK, UIREP_ENTRY5,
         UIREP_GUARD_FN(point_set), 273, "b8e21061f6a4e8dbb98533b1aee1fd49048b530145582a38c26479e5f4f79dac"},
        {"RemoveOrderSyncPointID", X4_RVA_UI_EXPORT_FFI_REMOVE_ORDER_SYNC_POINT_ID, 5, UIREP_QUEUE_HOOK,
         UIREP_ENTRY5, UIREP_GUARD_FN(point_remove), 275,
         "c82c30d505db4214c93ecb08cdc1803d413e504002b946f89389f07f4bea9dfc"},
        {"ReleaseOrderSyncPoint",
         X4_RVA_UI_EXPORT_FFI_RELEASE_ORDER_SYNC_POINT,
         7,
         UIREP_QUEUE_HOOK,
         {0x48, 0x8b, 0x15, 0x19, 0xb5, 0xb3, 0x06}, /* mov rdx,[rip+..]: uirep_hook_copy */
         UIREP_GUARD_FN(point_release),
         37,
         "dfdf6d8c95dded0c4a3070e702e8e7ea67d9f773e18f044b4e319d5748cfdc85"},
        {"ReleaseOrderSyncPointFromOrder", X4_RVA_UI_EXPORT_FFI_RELEASE_ORDER_SYNC_POINT_FROM_ORDER, 5,
         UIREP_QUEUE_HOOK, UIREP_ENTRY5, UIREP_GUARD_FN(point_release_order), 320,
         "613c2aa0188ccae619a9dd24bad5fd96c879d1e89b6bb6ed29323aa764644f33"},
        {"SetSyncPointAutoRelease",
         X4_RVA_UI_EXPORT_FFI_SET_SYNC_POINT_AUTO_RELEASE,
         8,
         UIREP_QUEUE_HOOK,
         {0x48, 0x83, 0xec, 0x48, 0x45, 0x0f, 0xb6, 0xc8}, /* sub rsp,0x48; movzx r9d,r8b */
         UIREP_GUARD_FN(point_auto),
         52,
         "a65d437e261ca81fe8e8b2ed75dd305680d23a2a5889ac135ab1291e15691693"},
        {"SetSyncPointAutoReleaseFromOrder", X4_RVA_UI_EXPORT_FFI_SET_SYNC_POINT_AUTO_RELEASE_FROM_ORDER, 5,
         UIREP_QUEUE_HOOK, UIREP_ENTRY5, UIREP_GUARD_FN(point_auto_order), 268,
         "f5d41d2e416e90eada2a3026de9ce361ca1d6c671111d364553dca6bdaf273d9"},
        {"GetNumObjectsWithSyncPoint",
         0x19de90u,
         6,
         UIREP_FAMILY_QUEUE,
         {0x40, 0x53, 0x48, 0x83, 0xec, 0x60}, /* push rbx; sub rsp,0x60 */
         (void *)uirep_point_count,
         142,
         "3f470e8e29068195180719aafb1ef0e6ec4d959120a6587c552dc25ef29aa876"},
        {"GetSyncPointAutoRelease",
         0x1a7bd0u,
         5,
         UIREP_FAMILY_QUEUE,
         {0x44, 0x8b, 0xc1, 0x84, 0xd2}, /* mov r8d,ecx; test dl,dl (the jump back changes no flag) */
         (void *)uirep_point_auto_read,
         160,
         "0fe713937ce03373d1d34851d88e68b05ab7e4402dc83e811390605d785071a7"},
        {"GetSyncPointInfo2", 0x1fc830u, 5, UIREP_FAMILY_QUEUE, UIREP_ENTRY5, (void *)uirep_point_info, 434,
         "d4a5adce54e12f6ac204764e810d4e4ceab59f8a6219ac8daa564b87c8240402"},
        {"GetPickedMapSyncPoint", 0x230470u, 5, UIREP_FAMILY_QUEUE, UIREP_ENTRY5, (void *)uirep_point_picked, 136,
         "638b90181b0af667c77fb4d031761a2b6259f4b2c223d2eb9b32442e21c2dc26"},
};
/* Hook i's first bytes as the running X4 has them (x4/builds.h: a RIP-relative load in them moved). */
#define UIREP_HOOK_BYTES(i) \
    ((const unsigned char *)X4EXPECT(uirep_hooks[i].rva, uirep_hooks[i].bytes, uirep_hooks[i].prefix))
#define UIREP_HOOK_COPY 13u /* the longest copy of a hook's first bytes */
/* The same bytes for the hook's stride; the answer is their length. mov rdx,[rip+d] reads from where it stands, so the
 * copy loads the place itself: mov rdx,place; mov rdx,[rdx]. */
static unsigned uirep_hook_copy(unsigned i, unsigned char *p) {
    static const unsigned char load[3] = {0x48, 0x8b, 0x15}, place[2] = {0x48, 0xba}, from[3] = {0x48, 0x8b, 0x12};
    const unsigned char *const bytes = UIREP_HOOK_BYTES(i);
    const unsigned prefix = uirep_hooks[i].prefix;
    int32_t distance;
    if (prefix != 7 || memcmp(bytes, load, sizeof(load))) {
        memcpy(p, bytes, prefix);
        return prefix;
    }
    memcpy(&distance, bytes + sizeof(load), 4);
    const uint64_t at = (uint64_t)(uintptr_t)(X4B(pnat_base, uirep_hooks[i].rva) + prefix) + (uint64_t)(int64_t)distance;
    memcpy(p, place, sizeof(place));
    memcpy(p + 2, &at, 8);
    memcpy(p + 10, from, sizeof(from));
    return UIREP_HOOK_COPY;
}
