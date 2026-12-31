/* UI compslot, part: X4's code it needs, the action classes, and the module's types (C and Rust share them;
 * tests and neighbours read them). A class is the RVA of the action's vtable. */

/* ---- X4 code this module needs ---- */

/* The containers' perform functions: one action at +0x10, or a vector of them. */
#define UICS_SINGLE_PERFORM 0x3508e0u
#define UICS_MULTI_PERFORM 0x350d60u
/* Ours: the longest connection name an event carries. */
#define UICS_NAME_MAX 60u
/* The UI message of an id, a leaf: PerformAction's and GetMessageDetails3's lookup. */
#define UICS_MESSAGE 0xad6ec0u
#define UICS_MESSAGE_SIZE 0xa8u
#define UICS_MESSAGE_SHA "702af72b68385c061cd08d4123bc8738bf5fc8e6cf2a962b8fb9c194dc125be2"
#define UICS_MESSAGE_CONTAINER 0x90u      /* the message's action container */
/* The export GetMessageDetails3(out, id): poi, component, type, connection, flags. */
#define UICS_DETAILS 0xb03b70u
#define UICS_DETAILS_SIZE 0x58u
#define UICS_DETAILS_SHA "05ab4aa71add2181c1018dce0f59aa5190f636ce859a347561a5edc8a79af98c"
#define UICS_CONTAINER_PERFORM 0x90u      /* a container's vtable: perform(index) */
#define UICS_CONTROL_POSSIBLE 0x35b400u /* U::ControlPositionAction: possible (vtable +8), execute (+0x10) */
#define UICS_CONTROL_POSSIBLE_SIZE 0x49au
#define UICS_CONTROL_POSSIBLE_SHA "b4e25d68763e96d1be629507cacde97cd1765ea9e4d5a021f4c2325a1e38f0d1"
#define UICS_CONTROL_EXECUTE 0x35b8a0u
#define UICS_CONTROL_EXECUTE_SIZE 0x534u
#define UICS_CONTROL_EXECUTE_SHA "21cf3cb1237650c26747101f4d94f94b8a13205850af9ec3d0bcae9da596d357"
#define UICS_SHADOW_SLOTS 19u /* every slot of the class: one missing is read from behind the copy */
/* A peeked ControlPositionAction's control position. */
#define UICS_ACTION_POSITION 0x1cu
/* GetMessageDetails3's answer. */
typedef struct {
    uint64_t poi, component;
    const char *type, *connection;
    unsigned char flags[8];
} uics_message_details;
/* What the perform hooks do in a call of ours: pass, peek or apply. */
enum {
    UICS_PASS = 0,
    UICS_PEEK = 1,
    UICS_APPLY = 2
};
/* A verdict row: the class, the slots that may use it, its name. */
enum {
    UICS_SLOT_ONE = 1u,
    UICS_SLOT_OTHERS = 2u
};
typedef struct {
    uint32_t klass;
    unsigned slots;
    const char *name;
} uics_verdict_row;
/* The classes a slot may use; a row is added with the handling its class needs.
 *   CycleAirlockAction     slot 1: X4's own eject into a spacesuit; the walking pass adopts the suit as the
 *                          slot's ship and takes the seat X4 gives after it (players/slots/pilot_death.h).
 *                          Slots 2..N: their own ship's, while they walk (uics_slot_airlock).
 *   ControlPositionAction  slot 1: X4 seats its own player; its own ship's seat was adopted before, another
 *                          ship's is now. */
#define UICS_CLASS_AIRLOCK X4_RVA_CYCLE_AIRLOCK_ACTION_VTABLE
#define UICS_CLASS_CONTROL X4_RVA_CONTROL_POSITION_ACTION_VTABLE
/* U::ActivateTransporterRoomAction: its execute opens the transporter menu */
#define UICS_CLASS_TRANSPORTER X4_RVA_ACTIVATE_TRANSPORTER_ROOM_ACTION_VTABLE
/* U::TransportPlayerToTargetAction: the menu's command (slot 1's event) */
/* U::ActivateInventoryWorkbenchAction: its execute opens the crafting menu (header, bench) */
#define UICS_CLASS_WORKBENCH 0x2b45ba8u
/* U::ActivateWorkbenchAction: ShipConfigurationMenu (header, consoles) */
#define UICS_CLASS_MOD_BENCH 0x2b45af0u
#define UICS_CLASS_INVENTORY_CONSOLE 0x2b45320u /* U::ActivateInventoryConsoleAction: InventoryTraderMenu */
#define UICS_CLASS_MAP_CONSOLE 0x2b45490u /* U::ActivateMapConsoleAction: MapMenu */
#define UICS_CLASS_SHIP_CONSOLE 0x2b45c60u /* U::ActivateShipConsoleAction: InteractMenu */
#define UICS_CLASS_VENTURE_CONSOLE 0x2b45d18u /* U::ActivateVentureConsoleAction: MapMenu (ventures) */
#define UICS_CLASS_EDITOR_CONSOLE 0x2b453d8u /* U::ActivateStationEditorConsoleAction: MapMenu (plots) */
#define UICS_CLASS_INFO 0x2abd508u /* U::InfoAction: MapMenu */
#define UICS_CLASS_CONTAINER_TRADE 0x2ab9d58u /* U::ContainerTradeAction: MapMenu (trade) */
#define UICS_CLASS_CRATE 0x2b5b9d8u /* U::OpenCrateAction (header, crate) */
#define UICS_CLASS_LOCKBOX 0x2ab9b30u /* U::OpenLockboxAction (header, lockbox) */
/* What the ring menu switches (header, switches): a device's on and off, one execute for all five, and match speed. */
#define UICS_CLASS_LASER_TOWER 0x2ab9908u /* U::ToggleLaserTowerAction */
#define UICS_CLASS_NAV_BEACON 0x2ab9ca0u /* U::ToggleNavBeaconAction */
#define UICS_CLASS_RESOURCE_PROBE 0x2ab9a48u /* U::ToggleResourceProbeAction */
#define UICS_CLASS_SATELLITE 0x2ab9c00u /* U::ToggleSatelliteAction */
#define UICS_CLASS_SWITCHABLE 0x2ab99a8u /* U::ToggleSwitchableAction */
#define UICS_CLASS_MATCH_SPEED 0x2b848f8u /* U::ToggleMatchSpeedAction */
#define UICS_CRATE_OPEN 0x84b190u /* U::Crate::vfunc905: the crate opened for a player */
#define UICS_CRATE_OPEN_SLOT 905u
#define UICS_CRATE_WARES 0x288u /* the crate's contents, as its possible reads them */
#define UICS_CRATE_MONEY 0x290u
#define UICS_CRATE_DATA 0x298u /* begin, end */
#define UICS_CLASS_TRANSPORT X4_RVA_TRANSPORT_PLAYER_TO_TARGET_ACTION_VTABLE
/* the event's class for TeleportPlayerTo (header, go to): U::TeleportEvent's vtable,
 * the event X4's TeleportTo posts; no action has it, so no peek can name it */
#define UICS_CLASS_TELEPORT X4_RVA_TELEPORT_EVENT_VTABLE
#define UICS_TELEPORT_NAME "ship" /* the event's connection name for it */
/* A station's control panel (header, hack): U::HackPanelAction, its execute, and GetControlPanelInfo, which
 * answers whether a panel's type is a hack: the flag the execute tests before it opens the question. */
#define UICS_CLASS_HACK X4_RVA_HACK_PANEL_ACTION_VTABLE
#define UICS_HACK_EXECUTE 0x362b40u
#define UICS_HACK_EXECUTE_SIZE 908u
#define UICS_HACK_EXECUTE_SHA "0f684100f9070c874b9342329212bf8daf925461049e51de23ebf98ec354132e"
#define UICS_PANEL_INFO 0x18ad60u
#define UICS_PANEL_INFO_SIZE 1234u
#define UICS_PANEL_INFO_SHA "2035fd6ce6020e139b433ebc2e4e9f03473f19fc7286da9c5d8cfff43510ab63"
/* ControlPanelInfo, the Lua FFI's: type, name, desc, hackeddesc, price, numrequiredwares, ishack, hacked,
 * and more. */
#define UICS_PANEL_ISHACK 0x2cu
#define UICS_PANEL_INFO_BYTES 0x40u
#define UICS_TYPE_MAX 40u /* a control panel type's id ("hack_shieldgenerators") */
#define UICS_CLASS_SCAN \
    X4_RVA_BASIC_SCAN_ACTION_VTABLE /* U::BasicScanAction: the deep scan's start (header, scan) */
#define UICS_CLASS_PERSON \
    X4_RVA_FIRST_PERSON_ACTION_VTABLE /* U::FirstPersonAction: a person's one action on foot (header, talk) */
#define UICS_CLASS_COMM X4_RVA_COMM_ACTION_VTABLE /* U::CommAction: what it holds at +8 */
#define UICS_ZONE_CLASS 0x6d /* a zone: the transporter menu's spacesuit target (IsClass, vtable +0x11e8) */
/* the event's connection name for a spacesuit asked through the menu */
#define UICS_TRANSPORT_NAME "transporter"
/* A placed bomb's interact menu: detonate it, every bomb of the player, defuse it, detach it. Each acts as
 * X4's player: slot 1's canonically, slot k's in its scope, on every client at the same tick (uics_run). */
#define UICS_CLASS_BOMB_TRIGGER X4_RVA_TRIGGER_BOMB_ACTION_VTABLE
#define UICS_CLASS_BOMB_TRIGGER_ALL X4_RVA_TRIGGER_ALL_BOMBS_ACTION_VTABLE
#define UICS_CLASS_BOMB_DEFUSE X4_RVA_DEFUSE_BOMB_ACTION_VTABLE
#define UICS_CLASS_BOMB_DETACH X4_RVA_DETACH_BOMB_ACTION_VTABLE
/* The export's argument, a UIComponentSlot, and the functions this module calls through trampolines. */
typedef struct {
    uint64_t component;
    const char *connection;
} uics_slot_arg;
typedef unsigned char (*uics_export_fn)(const uics_slot_arg *, uint32_t);
typedef unsigned char (*uics_perform_fn)(void *, unsigned);
/* TeleportPlayerTo(ship, allowcontrolling, instant, force). */
typedef unsigned char (*uics_teleport_fn)(uint64_t ship, unsigned char allowcontrolling,
                                          unsigned char instant, unsigned char force);

/* Lift, locker and door action classes, verified functions and connection record layout. */
#define UICS_CLASS_TRIGGER 0x2b458c8u
#define UICS_CLASS_DOOR 0x2b45980u
#define UICS_TRIGGER_EXECUTE 0x35c9a0u
#define UICS_TRIGGER_EXECUTE_SIZE 99u
#define UICS_TRIGGER_EXECUTE_SHA "c84a67f8a6cd1509697b6883875ccb347df19e6282143f7a20ffe83786b6dcd1"
#define UICS_TRIGGER_RECORD 24u
#define UICS_PART_TOGGLE 0x73c440u
#define UICS_PART_TOGGLE_SIZE 710u
#define UICS_PART_TOGGLE_SHA "59f50a350f9d6b8a1043dde3c4006814a5f634887d838b400df9bec50a6657b5"
#define UICS_PART_ENTRY 0x73ad30u
#define UICS_PART_ENTRY_SIZE 381u
#define UICS_PART_ENTRY_SHA "d18e78d3cf1c1ac5098864dc41103c2fdf974a5cd746f20486b2b99ebc86b52f"
#define UICS_PART_ENTRY_ABOVE 0x73b060u
#define UICS_PART_ENTRY_ABOVE_SIZE 382u
#define UICS_PART_ENTRY_ABOVE_SHA "fa5631f96b5699005ebe22e866e044f036e67955ff2809c5b9c5dd69aed1acb1"
#define UICS_RECORD_FLAGS 240u
#define UICS_RECORD_ABOVE (1ull << 35)
#define UICS_RECORD_NEARBY (1ull << 34) /* trigger_nearby, as in players/on_foot/pilot_foot_doors.h */
#define UICS_ENTRY_STATE 16u
#define UICS_ENTRY_QUEUED 20u
#define UICS_ENTRY_COUNT 24u
#define UICS_ENTRY_LOCKED 28u
#define UICS_RECORD_GROUP X4_OFF_CONNECTION_GROUP
#define UICS_GROUP_NONE X4_RVA_PLAYER_CONTROL_POSITION_NONE
#define UICS_MEMORY X4_OFF_PLAYER_INTERACTABLES
#define UICS_MEMORY_LISTS 24u
#define UICS_MEMORY_STRIDE 104u
#define UICS_MEMORY_BOUND 4096u
#define UICS_ENTRY_TIMES 88u
#define UICS_REQUIRE_DOCKED_TAG 0x395cdf4u
#define UICS_DOCK_CLASS 0x28
#define UICS_TEMPLATE 88u
#define UICS_TEMPLATE_RECORDS 368u
#define UICS_RECORD_SIZE 352u
#define UICS_RECORD_HASH 8u
