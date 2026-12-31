/* UI build, C-owned part (both builds): the claims (the stock UI exports these families take, with their
 * argument specs and answers), the claims that run in a slot's faction scope, the Lua records' families, the
 * two pinned plot functions and the functions of other modules this family calls. Tests and the kept C parts
 * index these tables. */

/* ---- The claims ---- */

/* Argument specs, one letter per C argument (the hidden struct pointer counts): h hidden struct pointer, I
 * component, i component or 0, B component or 0 = the plot of this batch's ReserveBuildPlot, t a build task
 * token of this batch, u 64 bits, U a fleet unit (a lost ship that waits to be built again), b a byte, s
 * string, z string or NULL, f float in a register, F float on the stack, P UIPosRot*, C Coord3D*, L
 * UILoadout2*, T CrewTransferInfo2*, X AddBuildTask6Container* or NULL, G GenericActor*, N NPCSeed* with
 * its count next (n), R CrewTransferContainer* with its count next (n), k the check-only flag (0 at the
 * apply), Q a holomap: its construction plan, carried whole (presentation/ui/menus/ui_construct.h; the
 * apply runs the commit there, not X4's entry), W a uint32_t array and w an int32_t array whose count is
 * the next n of the spec (the boarding's marines per tier: two arrays, one count after both). */
static const uibuild_claim uibuild_claims[] = {
        /* ship building, upgrade, repair at shipyards, wharfs and equipment docks
         * (menu_ship_configuration.lua buttonConfirm); arg 8 (AddBuildTask6Container*) carries an optional
         * paintmod ware ID that reads the player's default paint theme and removes from the player's inventory */
        {"AddBuildTask6", UIREP_FAMILY_BUILD, "IizLuTbzX", UIBUILD_RET_U64, UIBUILD_PRED_TOKEN,
         UIBUILD_SLOTS_TASK6_PAINT, 8, NULL},
        {"SetBuildTaskTransferredMoney", UIREP_FAMILY_BUILD, "tu", UIBUILD_RET_VOID, UIBUILD_PRED_VOID,
         UIBUILD_SLOTS_ANY, 0, NULL},
        /* plots and the construction's settings (menu_map.lua, menu_station_configuration.lua) */
        {"ReserveBuildPlot", UIREP_FAMILY_BUILD, "IzzPFFF", UIBUILD_RET_U64, UIBUILD_PRED_BIND,
         UIBUILD_SLOTS_ANY, 0, NULL},
        {"PayBuildPlotSize", UIREP_FAMILY_BUILD, "BCC", UIBUILD_RET_VOID, UIBUILD_PRED_VOID,
         UIBUILD_SLOTS_ANY, 0, "ExtendBuildPlot"},
        {"ExtendBuildPlot", UIREP_FAMILY_BUILD, "ICCb", UIBUILD_RET_BOOL, UIBUILD_PRED_TRUE,
         UIBUILD_SLOTS_ANY, 0, NULL},
        {"RemoveBuildPlot2", UIREP_FAMILY_BUILD, "Ib", UIBUILD_RET_BOOL, UIBUILD_PRED_TRUE, UIBUILD_SLOTS_ANY,
         0, NULL},
        {"RemoveBuildStorage", UIREP_FAMILY_BUILD, "I", UIBUILD_RET_BOOL, UIBUILD_PRED_TRUE,
         UIBUILD_SLOTS_ANY, 0, NULL},
        {"SetStationModuleLoadoutLevel", UIREP_FAMILY_BUILD, "If", UIBUILD_RET_VOID, UIBUILD_PRED_VOID,
         UIBUILD_SLOTS_ANY, 0, NULL},
        /* crew and pilots (menu_map.lua crew transfer, hiring, the info submenu) */
        {"PerformCrewExchange2", UIREP_FAMILY_ASSETS, "hIINnNnuubk", UIBUILD_RET_STRUCT_REASON,
         UIBUILD_PRED_CHECK, UIBUILD_SLOTS_ANY, 0, NULL},
        {"AssignHiredActor", UIREP_FAMILY_ASSETS, "GIzzk", UIBUILD_RET_REASON, UIBUILD_PRED_CHECK,
         UIBUILD_SLOTS_ANY, 0, NULL},
        {"ReassignPeople", UIREP_FAMILY_ASSETS, "IRn", UIBUILD_RET_VOID, UIBUILD_PRED_VOID, UIBUILD_SLOTS_ANY,
         0, NULL},
        {"RemovePerson", UIREP_FAMILY_ASSETS, "Iu", UIBUILD_RET_VOID, UIBUILD_PRED_VOID, UIBUILD_SLOTS_ANY, 0,
         NULL},
        {"ReleasePersonFromCrewTransfer", UIREP_FAMILY_ASSETS, "Iu", UIBUILD_RET_VOID, UIBUILD_PRED_VOID,
         UIBUILD_SLOTS_ANY, 0, NULL},
        /* ships: claim, sell, storage (menu_interactmenu.lua, menu_map.lua, menu_platformundock.lua) */
        {"ClaimShip", UIREP_FAMILY_ASSETS, "II", UIBUILD_RET_BOOL, UIBUILD_PRED_TRUE, UIBUILD_SLOTS_ANY, 0,
         NULL},
        {"SellPlayerShip", UIREP_FAMILY_ASSETS, "II", UIBUILD_RET_VOID, UIBUILD_PRED_VOID, UIBUILD_SLOTS_ANY,
         0, NULL},
        {"PutShipIntoStorage", UIREP_FAMILY_ASSETS, "II", UIBUILD_RET_VOID, UIBUILD_PRED_VOID,
         UIBUILD_SLOTS_ANY, 0, NULL},
        {"TakeShipFromInternalStorage", UIREP_FAMILY_ASSETS, "Ibk", UIBUILD_RET_BOOL, UIBUILD_PRED_CHECK,
         UIBUILD_SLOTS_ANY, 0, NULL},
        {"RequestShipFromInternalStorage2", UIREP_FAMILY_ASSETS, "Ibi", UIBUILD_RET_BOOL, UIBUILD_PRED_TRUE,
         UIBUILD_SLOTS_ANY, 0, NULL},
        /* equipment mods (menu_ship_configuration.lua): the mod comes from (or goes back to) the player's
         * inventory */
        {"InstallWeaponMod", UIREP_FAMILY_ASSETS, "Is", UIBUILD_RET_BOOL, UIBUILD_PRED_TRUE,
         UIBUILD_SLOTS_INVENTORY, 0, NULL},
        {"InstallEngineMod", UIREP_FAMILY_ASSETS, "Is", UIBUILD_RET_BOOL, UIBUILD_PRED_TRUE,
         UIBUILD_SLOTS_INVENTORY, 0, NULL},
        {"InstallShieldMod", UIREP_FAMILY_ASSETS, "Iizs", UIBUILD_RET_BOOL, UIBUILD_PRED_TRUE,
         UIBUILD_SLOTS_INVENTORY, 0, NULL},
        {"InstallGroupedWeaponMod", UIREP_FAMILY_ASSETS, "Iizs", UIBUILD_RET_BOOL, UIBUILD_PRED_TRUE,
         UIBUILD_SLOTS_INVENTORY, 0, NULL},
        {"InstallShipMod", UIREP_FAMILY_ASSETS, "Is", UIBUILD_RET_BOOL, UIBUILD_PRED_TRUE,
         UIBUILD_SLOTS_INVENTORY, 0, NULL},
        {"InstallPaintMod", UIREP_FAMILY_ASSETS, "Isb", UIBUILD_RET_BOOL, UIBUILD_PRED_TRUE,
         UIBUILD_SLOTS_INVENTORY_ARG, 2, NULL},
        {"DismantleWeaponMod", UIREP_FAMILY_ASSETS, "I", UIBUILD_RET_VOID, UIBUILD_PRED_VOID,
         UIBUILD_SLOTS_INVENTORY, 0, NULL},
        {"DismantleEngineMod", UIREP_FAMILY_ASSETS, "I", UIBUILD_RET_VOID, UIBUILD_PRED_VOID,
         UIBUILD_SLOTS_INVENTORY, 0, NULL},
        {"DismantleShieldMod", UIREP_FAMILY_ASSETS, "Iiz", UIBUILD_RET_VOID, UIBUILD_PRED_VOID,
         UIBUILD_SLOTS_INVENTORY, 0, NULL},
        {"DismantleGroupedWeaponMod", UIREP_FAMILY_ASSETS, "Iiz", UIBUILD_RET_VOID, UIBUILD_PRED_VOID,
         UIBUILD_SLOTS_INVENTORY, 0, NULL},
        {"DismantleShipMod", UIREP_FAMILY_ASSETS, "I", UIBUILD_RET_VOID, UIBUILD_PRED_VOID,
         UIBUILD_SLOTS_INVENTORY, 0, NULL},
        /* station construction (presentation/ui/menus/ui_construct.h): the station configuration's plan
         * commit (Q: the holomap's construction plan, carried whole), cancelling a construction (interact
         * menu, user question) */
        {"SetConstructionSequenceFromConstructionMap", UIREP_FAMILY_BUILD, "IQ", UIBUILD_RET_VOID,
         UIBUILD_PRED_VOID, UIBUILD_SLOTS_ANY, 0, NULL},
        {"CancelConstruction", UIREP_FAMILY_BUILD, "IK", UIBUILD_RET_BOOL, UIBUILD_PRED_TRUE,
         UIBUILD_SLOTS_ANY, 0, NULL},
        /* boarding (menu_map.lua's boarding context: buttonUpdateBoardingOperation,
         * addShipToBoardingOperation, the abort): the operation on a target for a boarder faction, its
         * attackers (a ship and its marines per tier), its start. The faction is the call's: "player" in
         * coop; in factions mode the calls run in the slot's faction scope, where X4's player faction is the
         * slot's own. A boarding ship that is another player's is refused (uibuild_other_ship), as any claim
         * on another player's ship. */
        {"CreateBoardingOperation", UIREP_FAMILY_ASSETS, "Isuu", UIBUILD_RET_BOOL, UIBUILD_PRED_TRUE,
         UIBUILD_SLOTS_ANY, 0, NULL},
        {"UpdateBoardingOperation", UIREP_FAMILY_ASSETS, "Isuu", UIBUILD_RET_BOOL, UIBUILD_PRED_TRUE,
         UIBUILD_SLOTS_ANY, 0, NULL},
        {"AddAttackerToBoardingOperation", UIREP_FAMILY_ASSETS, "IIssWwn", UIBUILD_RET_BOOL,
         UIBUILD_PRED_TRUE, UIBUILD_SLOTS_ANY, 0, NULL},
        {"UpdateAttackerOfBoardingOperation", UIREP_FAMILY_ASSETS, "IIssWwn", UIBUILD_RET_BOOL,
         UIBUILD_PRED_TRUE, UIBUILD_SLOTS_ANY, 0, NULL},
        {"RemoveAttackerFromBoardingOperation", UIREP_FAMILY_ASSETS, "I", UIBUILD_RET_BOOL, UIBUILD_PRED_TRUE,
         UIBUILD_SLOTS_ANY, 0, NULL},
        {"StartBoardingOperation", UIREP_FAMILY_ASSETS, "Is", UIBUILD_RET_BOOL, UIBUILD_PRED_TRUE,
         UIBUILD_SLOTS_ANY, 0, NULL},
        {"AbortBoardingOperation", UIREP_FAMILY_ASSETS, "Is", UIBUILD_RET_BOOL, UIBUILD_PRED_TRUE,
         UIBUILD_SLOTS_ANY, 0, NULL},
        /* ship paint lock checkbox (menu_ship_configuration.lua): toggles object +0x3a8 default-paint flag */
        {"SetPaintModLocked", UIREP_FAMILY_ASSETS, "Ib", UIBUILD_RET_VOID, UIBUILD_PRED_VOID,
         UIBUILD_SLOTS_ANY, 0, NULL},
        /* what a lost ship that waits to be built again is to carry (menu_ship_configuration.lua, mode
         * upgradefleetunit) */
        {"SetFleetUnitLoadout", UIREP_FAMILY_BUILD, "UsL", UIBUILD_RET_VOID, UIBUILD_PRED_VOID,
         UIBUILD_SLOTS_ANY, 0, NULL},
};
/* Factions mode, slots 2+: station construction, ship purchase/upgrade/repair/sale, ship claiming and
 * internal storage, ship equipment/paint mods (also entering the slot's own inventory scope), crew claims,
 * and boarding all run in the slot's faction scope (the trade family's) so ownership, storage, money, and
 * people belong to that slot's company. */
static const char *const uibuild_scoped_names[] = {UIBUILD_PLAN_CLAIM,
                                                   "CancelConstruction",
                                                   "SetStationModuleLoadoutLevel",
                                                   "ReserveBuildPlot",
                                                   "ExtendBuildPlot",
                                                   "PayBuildPlotSize",
                                                   "RemoveBuildPlot2",
                                                   "RemoveBuildStorage",
                                                   "AddBuildTask6",
                                                   "SetBuildTaskTransferredMoney",
                                                   "ClaimShip",
                                                   "SellPlayerShip",
                                                   "PutShipIntoStorage",
                                                   "TakeShipFromInternalStorage",
                                                   "RequestShipFromInternalStorage2",
                                                   "InstallWeaponMod",
                                                   "InstallEngineMod",
                                                   "InstallShieldMod",
                                                   "InstallGroupedWeaponMod",
                                                   "InstallShipMod",
                                                   "InstallPaintMod",
                                                   "SetPaintModLocked",
                                                   "DismantleWeaponMod",
                                                   "DismantleEngineMod",
                                                   "DismantleShieldMod",
                                                   "DismantleGroupedWeaponMod",
                                                   "DismantleShipMod",
                                                   "PerformCrewExchange2",
                                                   "AssignHiredActor",
                                                   "ReassignPeople",
                                                   "RemovePerson",
                                                   "ReleasePersonFromCrewTransfer",
                                                   "CreateBoardingOperation",
                                                   "UpdateBoardingOperation",
                                                   "AddAttackerToBoardingOperation",
                                                   "UpdateAttackerOfBoardingOperation",
                                                   "RemoveAttackerFromBoardingOperation",
                                                   "StartBoardingOperation",
                                                   "AbortBoardingOperation",
                                                   "SetFleetUnitLoadout"};
/* The claim runs in the slot's faction scope in factions mode. */
static int uibuild_claim_scoped(const uibuild_claim *c) {
    for (unsigned i = 0; i < sizeof(uibuild_scoped_names) / sizeof(*uibuild_scoped_names); i++) {
        if (!strcmp(c->name, uibuild_scoped_names[i])) {
            return 1;
        }
    }
    return 0;
}
/* The crew claims (hire, "Work somewhere else", promote to captain, crew transfer, role changes, fire). Coop:
 * the players share one company, so such a claim is refused on a ship only while another player holds a post
 * on it (uirep_ship_held_other), not for every ship a player once flew. Own companies: another player's ship
 * stays refused as before (uirep_other_slot_ship), the rest is X4's own owner checks in the slot's scope. */
static const char *const uibuild_crew_names[] = {"PerformCrewExchange2", "AssignHiredActor", "ReassignPeople",
                                                 "RemovePerson", "ReleasePersonFromCrewTransfer"};
/* The claim moves people between ships or posts. */
static int uibuild_claim_crew(const uibuild_claim *c) {
    for (unsigned i = 0; i < sizeof(uibuild_crew_names) / sizeof(*uibuild_crew_names); i++) {
        if (!strcmp(c->name, uibuild_crew_names[i])) {
            return 1;
        }
    }
    return 0;
}
/* The Lua records' families (K.LUA order): TransferPlayerMoneyTo, TransferMoneyToPlayer (inside a build
 * commit scope), SetComponentName (assets), SignalObject 'repairs_initiate' (inside the ship configuration's
 * scope). */
static const unsigned uibuild_lua_family[UIBUILD_LUA_MAX + 1] = {0, UIREP_FAMILY_BUILD, UIREP_FAMILY_BUILD,
                                                                 UIREP_FAMILY_ASSETS, UIREP_FAMILY_BUILD};

/* ---- The pins ---- */

/* GetBuildPlotSize and GetBuildPlotCenterOffset, pinned. */
static const struct {
    unsigned rva, size;
    const char *sha;
} uibuild_pin_table[] = {
        {UIBUILD_PLOT_SIZE, 0xa4,
         "6128e55da7880a565acf5cdcf118040db98e9064462b36a03f32c0fdab4cdfdb"}, /* GetBuildPlotSize: hidden pointer, station */
        {UIBUILD_PLOT_CENTER, 0x9d,
         "532c9825a60c284002e7dfa97e90b1cdfb790f3044bfb2efe1255ca7a7dfcc60"}, /* GetBuildPlotCenterOffset */
};

/* ---- Functions of other modules, defined further down the unit ---- */

/* presentation/ui/menus/ui_trade.h: the trade family's faction scope and owners. */
static int uitrade_wanted(void);
static int uitrade_scope_enter(unsigned slot);
static int uitrade_scope_leave(void);
static void *uitrade_slot_faction(unsigned slot);
static void *uitrade_owner(void *object);
static void *volatile *uitrade_player_faction(void);
/* players/factions/ui_faction.h: the company whose fleet holds a lost ship, NULL none. */
static void *uifac_unit_company(uint64_t number);
/* players/missions/mission_owners.h: slot k's own call scope. */
static int mpp_call_enter(unsigned k);
static uint64_t mpp_expect_push(unsigned k, const char *call);
static void mpp_expect_cancel(uint64_t token);
static int mpp_call_leave(unsigned k);
/* presentation/ui/menus/player_settings.h: slot k's default paint theme pointer in factions mode. */
static int pss_slot_paint_theme(unsigned slot, void **out);
/* presentation/ui/menus/ui_construct.h: the station plans, included at the end. */
static uint64_t uicons_rx_base(void);
static uint64_t uicons_apply(unsigned slot, uint64_t container, const char **skip, int *ran);
static volatile uint64_t *uicons_cid_counter(void);
static void uicons_reset(void);
static int uicons_pins(void);
static void uicons_bind_image(void);
/* presentation/ui/menus/ui_build/c_kept_plot.h: native HoloMap build-plot move hook, included at the end. */
static int uibuild_plot_pins(void);
static int uibuild_plot_install(void);
static int uibuild_plot_intact(void);
static void uibuild_plot_restore(void);
static void uibuild_plot_run(uint64_t station_id, uint64_t sector_id,
                             const unsigned char *plot_box, const unsigned char *transform);
