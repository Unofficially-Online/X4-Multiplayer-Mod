/* UI faction, part: the claimed entries and X4's struct layouts. */

/* ---- Claims ---- */

/* What X4's function returns, and what the menu is answered at the capture. */
static const uifac_claim uifac_claims[] = {
        /* blacklists (menu_playerinfo.lua buttonBlacklistConfirm / Remove; menu_map.lua the behaviour panel) */
        {"CreateBlacklist2", "B", UIFAC_RET_ID, UIFAC_PRED_TOKEN, UIFAC_K_BLACKLIST, 0, -1},
        {"UpdateBlacklist2", "B", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_BLACKLIST, 0, -1},
        {"RemoveBlacklist", "r", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_BLACKLIST, 0, -1},
        {"SetPlayerBlacklistDefault", "rssb", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_BLACKLIST, 0, -1},
        {"SetControllableBlacklist", "Irsb", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_BLACKLIST, 0, 0},
        /* fight rules */
        {"CreateFightRule", "G", UIFAC_RET_ID, UIFAC_PRED_TOKEN, UIFAC_K_FIGHT, 0, -1},
        {"UpdateFightRule", "G", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_FIGHT, 0, -1},
        {"RemoveFightRule", "r", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_FIGHT, 0, -1},
        {"SetPlayerFightRuleDefault", "rsb", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_FIGHT, 0, -1},
        {"SetControllableFightRule", "Irsb", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_FIGHT, 0, 0},
        /* trade rules (the trade family applies existing ones to stations: SetContainerTradeRule) */
        {"CreateTradeRule", "T", UIFAC_RET_ID, UIFAC_PRED_TOKEN, UIFAC_K_TRADE, 0, -1},
        {"UpdateTradeRule", "T", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_TRADE, 0, -1},
        {"RemoveTradeRule", "r", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_TRADE, 0, -1},
        {"SetPlayerTradeRuleDefault", "rsb", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_TRADE, 0, -1},
        /* default responses to signals: the faction's (faction ID, purpose) and a controllable's override */
        {"SetDefaultResponseToSignalForFaction2", "sbsFs", UIFAC_RET_BOOL, UIFAC_PRED_TRUE, UIFAC_K_NONE, 0,
         -1},
        {"ResetDefaultResponseToSignalForFaction", "sFs", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 0,
         -1},
        {"SetDefaultResponseToSignalForControllable", "sbsI", UIFAC_RET_BOOL, UIFAC_PRED_TRUE, UIFAC_K_NONE,
         0, 3},
        {"ResetResponseToSignalForControllable", "sI", UIFAC_RET_BOOL, UIFAC_PRED_TRUE, UIFAC_K_NONE, 0, 1},
        /* faction-wide settings of the player information menu: by faction ID, or g_PlayerFaction's */
        {"SetFactionBuildMethod", "Fs", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 0, -1},
        {"SetFactionDefaultWeaponMode", "Fs", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 0, -1},
        {"SetPlayerFactionName", "s", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 0, -1},
        /* the player entity's settings (coop every slot; factions mode the player faction's slot only) */
        {"SetPlayerShipsWaitForPlayer", "b", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 1, -1},
        {"SetPlayerTaxiWaitsForPlayer", "b", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 1, -1},
        {"SetPlayerGlobalLoadoutLevel", "f", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 1, -1},
        {"SetPlayerTradeLoopCargoReservationSetting", "b", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 1,
         -1},
        {"SetPlayerIllegalWare", "sb", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 1, -1},
        {"SetPlayerLogo", "L", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 1, -1},
        {"SetPlayerPaintTheme", "s", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 1, -1},
        {"SetPlayerClothingTheme", "s", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 1, -1},
        /* station settings the trade family left refused (menu_station_overview.lua) and the behaviour panel's resupply level */
        {"UpdateSupplyOverrides", "IOn", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 0, 0},
        {"PauseProcessingModule", "Ib", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 0, 0},
        {"PauseProductionModule", "Ib", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 0, 0},
        {"SetDefensibleLoadoutLevel", "If", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 0, 0},
        /* a ship leaves its commander ("Remove Assignment" of the interact menu and of the map's subordinate list; the
         * default Wait order that follows is the queue family's). New claims go below: the claim's index goes over the wire. */
        {"RemoveCommander2", "I", UIFAC_RET_BOOL, UIFAC_PRED_TRUE, UIFAC_K_NONE, 0, 0},
        /* a wing's groups (the commander, the group 1..10): the role of the map's subordinate list and of the interact
         * menu's "Change assignment", the five switches of the behaviour page's subordinate rows; a fleet's name (the
         * map's rename of a fleet). The commander is the subject: the slot faction's own. */
        {"SetSubordinateGroupAssignment", "Iis", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 0, 0},
        {"SetSubordinateGroupAttackOnSight", "Iib", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 0, 0},
        {"SetSubordinateGroupDockAtCommander", "Iib", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 0, 0},
        {"SetSubordinateGroupReinforceFleet", "Iib", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 0, 0},
        {"SetSubordinateGroupRespondToDistressCalls", "Iib", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 0,
         0},
        {"SetSubordinateGroupResupplyAtFleet", "Iib", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 0, 0},
        {"SetFleetName", "Is", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 0, 0},
        /* "Mark as hostile" (the interact menu and the map, behind the user question menu): a relation boost of another
         * faction's object towards the slot's faction. The component is not the slot faction's: the Lua half's authority
         * check lets this claim's subject be anybody's (F.FOREIGN). */
        {"SetRelationBoostToFaction", "IFsffd", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 0, 0},
        /* The scripts consult these shared flags when a ship requests orders. */
        {"SetNotificationTypeEnabled", "sb", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 0, -1},
        /* "Enable / Disable Lost Ship Replacement" of a fleet's leader, and the calls about a ship that waits to be
         * built again (a fleet unit): taken off the list, given another commander, group or role. */
        {"SetFleetManagement", "Ib", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 0, 0},
        {"RemoveFleetUnit", "U", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 0, -1},
        {"SetFleetUnitCommander", "UCui", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 0, 1},
        {"AddFleetUnitSubordinate", "UCui", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 0, 1},
        {"SetFleetUnitSubordinateGroupAssignment", "Uis", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 0, -1},
        {"ReassignControllableToFleetUnit", "IUi", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 0, 0},
        /* "Position Defence" of a wing's group: the place it holds, in any sector (0: none), also dragged on the
         * map; and its ships back to the commander. */
        {"SetSubordinateGroupProtectedLocation", "IiCP", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 0, 0},
        {"ReleaseDetachedSubordinateGroup", "Ii", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 0, 0},
        /* A fleet's logo: every logo clicked in the menu, and the one before it when the menu is left without a choice. */
        {"SetFleetLogo", "IL", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 0, 0},
        /* The faction page's "Declare war", that one step alone: whether it is due yet and the call itself are the Lua half's. */
        {"SetFactionRelationToPlayerFaction", "Xwv", UIFAC_RET_LUA, UIFAC_PRED_VOID, UIFAC_K_NONE, 0, -1},
        /* The weapons a ship or a station may use, for one of its orders or by default: the whole list as the menu has it. */
        {"SetAllowedWeaponSystems", "IqbWn", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 0, 0},
        /* The pad a ship is asked out of a dock's store onto: X4's page asks for it every 4 s, one word holds it longer; and the
         * pad given back, before the ship is asked for. */
        {"SetDockingBayReservation", "Ih", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 0, 0},
        {"RemoveDockingBayReservation", "I", UIFAC_RET_VOID, UIFAC_PRED_VOID, UIFAC_K_NONE, 0, 0},
        /* The formation of a wing: X4 answers with the shape's numbers, which the page then gives every ship of the wing: the
         * Lua half does both. The page itself is answered with no shape. */
        {"SetFormationShape", "HIs", UIFAC_RET_LUA, UIFAC_PRED_VOID, UIFAC_K_NONE, 0, 1},
};

/* ---- X4's readers of a rule ---- */

/* Asked for a number one of our creates answered, they are asked for X4's own once it is known (tokens.h).
 * id_at: which argument the number is; a table without them (Linux) leaves them X4's. */
static const struct {
    const char *name;
    unsigned char kind, id_at;
} uifac_reads[] = {
        {"GetBlacklistInfo2", UIFAC_K_BLACKLIST, 1}, {"GetBlacklistInfoCounts", UIFAC_K_BLACKLIST, 0},
        {"GetFightRuleInfo", UIFAC_K_FIGHT, 1},      {"GetFightRuleInfoCounts", UIFAC_K_FIGHT, 0},
        {"GetTradeRuleInfo", UIFAC_K_TRADE, 1},      {"GetTradeRuleInfoCounts", UIFAC_K_TRADE, 0},
};
#define UIFAC_READS (sizeof(uifac_reads) / sizeof(*uifac_reads))
static struct {
    unsigned short read_of[UIFAC_READS]; /* each one's guard entry, UIGUARD_MAX none */
    volatile LONG64 reads; /* answered by X4's own number of a rule */
    volatile LONG64 friends; /* records that named another player's company's rule: a mod's, kept for all */
    volatile LONG64 owners; /* calls about this player's things in a word that is nobody's, sent from here */
} uifac_rules;

/* ---- The stock struct layouts ---- */

/* As menu_playerinfo.lua, helper.lua and menu_station_overview.lua declare them; the Lua half compares them
 * with ffi.offsetof at the arming. */
_Static_assert(sizeof(uifac_blacklist) == 72 && __builtin_offsetof(uifac_blacklist, nummacros) == 28 &&
                       __builtin_offsetof(uifac_blacklist, factions) == 48 &&
                       __builtin_offsetof(uifac_blacklist, hazardous) == 64,
               "BlacklistInfo2");
_Static_assert(sizeof(uifac_fsetting) == 24 && sizeof(uifac_fightrule) == 32 &&
                       __builtin_offsetof(uifac_fightrule, factions) == 24,
               "FightRuleInfo");
_Static_assert(sizeof(uifac_traderule) == 40 && __builtin_offsetof(uifac_traderule, iswhitelist) == 32,
               "TradeRuleInfo");
_Static_assert(sizeof(uifac_logo) == 24 && sizeof(uifac_supply) == 16, "UILogo, SupplyOverride");
_Static_assert(sizeof(uifac_weapon) == 24 && __builtin_offsetof(uifac_weapon, active) == 16, "WeaponSystemInfo");
