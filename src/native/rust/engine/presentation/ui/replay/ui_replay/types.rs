//! The UI replay's wire format, limits and records (C's ui_replay/types.h, the parts this module holds).
use x4::CText;

/// The section's version byte.
pub const VERSION: u8 = 1;
/// A section's header: version, capture tick (two bytes), event count.
pub const HEAD: usize = 4;
/// The longest section (INPUT_MUX_MAX less the container and this section's header).
pub const SECTION_MAX: usize = 236;
/// The longest event staging takes.
pub const EVENT_MAX: usize = 200;
/// The longest event this client queues (a tick's blob first holds the stock record).
pub const EVENT_FIT: usize = 160;
/// Events in one section at most.
pub const EVENTS_MAX: usize = 32;
/// Pending input across ticks, including direct calls made while a large selection drains.
pub const QUEUE: usize = super::QUEUE_CAPACITY as usize;
/// Staged sections per slot (by apply tick).
pub const RING: usize = 64;
/// A component reference on the wire: runtime ID (8) and portable check (4).
pub const REF: usize = 12;
/// The target element's offset bytes on the wire.
pub const OFFSET: usize = 16;
/// The refusal ring.
pub const REFUSALS: usize = 32;
/// A refusal's detail text.
pub const DETAIL: usize = 120;
/// The last autopilot place text (UIREP_DETAIL + 48).
pub const AP_LAST: usize = DETAIL + 48;
/// The captured X4 functions (C's UIREP_HOOKS).
pub const HOOKS: u32 = 75;
/// The events family's Lua globals (numbered 1.. on the wire).
pub const LUA_GLOBALS: u8 = 2;
/// The last UI route's frames the status shows.
pub const ROUTE_SHOWN: usize = 6;
/// The activity diagnostics rows and frames per row (their text's buffer).
pub const ACT_ROWS: usize = 4;
/// Frames per activity diagnostics row.
pub const ACT_FRAMES: usize = 8;
/// Pilot slots (players/input's PILOT_SLOTS).
pub const PILOT_SLOTS: usize = 8;

/// The replay's own ops on the wire.
pub mod op {
    /// A travel activity starts.
    pub const ACTIVITY_START: u32 = 1;
    /// A travel activity stops.
    pub const ACTIVITY_STOP: u32 = 2;
    /// The soft target set.
    pub const TARGET_SET: u32 = 3;
    /// The soft target cleared.
    pub const TARGET_CLEAR: u32 = 4;
    /// A generic captured call.
    pub const CALL: u32 = 5;
    /// The orders cleared.
    pub const ORDERS_CLEAR: u32 = 0x41;
    /// The orders cleared, second form.
    pub const ORDERS_CLEAR2: u32 = 0x42;
    /// A Lua-run call of the orders family.
    pub const LUA_CALL: u32 = 0x43;
    /// A queue editor call.
    pub const QUEUE: u32 = 0x44;
    /// A queue editor parameter.
    pub const QUEUE_PARAM: u32 = 0x45;
    /// A queue editor list parameter.
    pub const QUEUE_LIST: u32 = 0x46;
    /// A Lua C global of the events family.
    pub const LUA_GLOBAL: u32 = 0x47;
    /// A mission action (players/missions/ui_missions).
    pub const MISSION: u32 = 0x48;
    /// A conversation action (players/missions/ui_missions).
    pub const CONVERSATION: u32 = 0x49;
    /// Construction map events dispatched by the native replay (UIPEV_OP).
    pub const PLAN_EVENT: u32 = 10;
    /// Component slot player actions (presentation/ui/menus/ui_compslot's UICS_OP).
    pub const COMPSLOT: u32 = 0x08;
    /// The trade family's Lua-run op (UITRADE_OP_LUA).
    pub const TRADE_LUA: u32 = 0x58;
    /// The trade family's FFI op (UITRADE_OP_FFI).
    pub const TRADE_FFI: u32 = 0x59;
    /// One inventory button click (UIINV_OP_CLICK).
    pub const INVENTORY_CLICK: u32 = 0x90;
    /// A part of a build or assets batch (UIBUILD_OP_PART).
    pub const BUILD_PART: u32 = 0x50;
    /// A part of a faction call's record (UIFAC_OP_PART).
    pub const FACTION_PART: u32 = 0x5a;
    /// A part of a selection's order batch (UIBULK_OP_PART).
    pub const BULK_PART: u32 = 0x4b;
    /// The first op Lua runs in the probe's frame (below it: the native apply).
    pub const LUA_FIRST: u32 = 0x40;
}

/// The hashes' domain ("UIREP1V1"; C's UIREP_DOMAIN).
pub const DOMAIN: u64 = 0x5549_5245_5031_5631;
/// The cinematic camera's hooks, counted per hook (C's uirep_cine_calls).
pub const CINE_HOOKS: usize = 5;
/// The rows of slot 1's soft target trace (C's uirep_target_trace).
pub const TARGET_TRACES: usize = 24;
/// A vector argument's bytes (x, y, z, w floats).
pub const VECTOR: usize = 16;
/// An MSVC std::string keeps its text inline below this capacity.
pub const SHORT_STRING: u64 = 16;
/// A macro name's bytes kept for a refusal's detail (C's char macro[40]).
pub const MACRO_TEXT: usize = 40;
/// A class name's bytes kept for a refusal's detail (C's char klass[32]).
pub const CLASS_TEXT: usize = 32;
/// The dock key's input ID: a walking slot's dock request goes to its airlock (pilot_death's pvehk_home_key).
pub const INPUT_DOCK: u32 = 0xaf;

/// The inventory family's click kinds (UIINV_KINDS).
pub const INVENTORY_KINDS: u8 = 15;

/// The families (players/input/pilot_inputs' UIREP_FAMILY_*), as bits of the armed set.
pub mod family {
    /// Travel activity starts and stops.
    pub const TRAVEL: u32 = 1;
    /// The soft target.
    pub const TARGET: u32 = 2;
    /// The orders' clear and Lua-run calls.
    pub const ORDERS: u32 = 4;
    /// The autopilot's start and stop.
    pub const AUTOPILOT: u32 = 8;
    /// The dock requests.
    pub const DOCK: u32 = 16;
    /// The weapon groups and modes.
    pub const WEAPONS: u32 = 32;
    /// The launchers' missiles (they fly at the slot's soft target).
    pub const MISSILES: u32 = 64;
    /// The queue editor.
    pub const QUEUE: u32 = 128;
    /// The events family's Lua globals.
    pub const EVENTS: u32 = 256;
    /// The flight assist and the drones.
    pub const FLIGHT: u32 = 512;
    /// Trade (presentation/ui/menus/ui_trade.h).
    pub const TRADE: u32 = 1024;
    /// Missions (players/missions/ui_missions.h).
    pub const MISSIONS: u32 = 2048;
    /// Building.
    pub const BUILD: u32 = 4096;
    /// Assets (presentation/ui/menus/ui_build.h).
    pub const ASSETS: u32 = 8192;
    /// Conversations (players/missions/ui_missions.h).
    pub const CONVERSATION: u32 = 16384;
    /// Factions (players/factions/ui_faction.h; the last bit the guard's 16-bit 'covered' holds).
    pub const FACTION: u32 = 32768;
    /// The inventory family's clicks (Lua-run, op UIINV_OP_CLICK; no 'covered' bit).
    pub const INVENTORY: u32 = 524_288;
    /// Every implemented family (C's UIREP_FAMILIES).
    pub const ALL: u32 = 1023 | 1024 | 2048 | 4096 | 8192 | 16384 | 32768 | 524_288;
}

/// A captured call's arguments at most (C's UIREP_ARGS).
pub const ARGS: usize = 8;
/// A text argument's bytes at most (C's UIREP_STRING_MAX).
pub const STRING_MAX: usize = 48;
/// The order index aliases kept (C's UIREP_Q_ALIASES).
pub const Q_ALIASES: usize = 32;
/// The creates in flight kept (C's UIREP_Q_PENDING).
pub const Q_PENDING: usize = 32;

/// The hooks the replay names by itself (C's UIREP_H_*: their index in the hook table).
pub mod hook {
    /// The UI's per-frame move (UIMove).
    pub const UI: u32 = 0;
    /// StartActivity.
    pub const START: u32 = 1;
    /// StopActivity.
    pub const STOP: u32 = 2;
    /// The action containers' single perform (ui_compslot's, installed while it is armed).
    pub const CS_SINGLE: u32 = 50;
    /// The action containers' multi perform.
    pub const CS_MULTI: u32 = 51;
    /// The orders' clear (ClearOrders).
    pub const CLEAR: u32 = 3;
    /// The orders' clear with its two flags.
    pub const CLEAR2: u32 = 4;
    /// CreateOrder3: its third argument asks for the planned default order.
    pub const CREATE3: u32 = 5;
    /// AutopilotStart: its target may be sent as its sector and place.
    pub const AP_START: u32 = 13;
    /// AutopilotStop.
    pub const AP_STOP: u32 = 14;
    /// The quick dock request.
    pub const QUICKDOCK: u32 = 15;
    /// The dock request at a container (its container is not the caller's own object).
    pub const DOCKAT: u32 = 16;
    /// The dock request with a reason (as DOCKAT).
    pub const DOCKREASON: u32 = 17;
    /// UndockPlayerShip's core (UIREP_H_UNDOCK).
    pub const UNDOCK: u32 = 18;
    /// The cinematic camera's activate: the first of the five camera hooks.
    pub const CINE_ACTIVATE: u32 = 57;
    /// The cinematic camera's live stream.
    pub const CINE_LIVESTREAM: u32 = 58;
    /// The cinematic camera's target.
    pub const CINE_TARGET: u32 = 59;
    /// The cinematic camera's location.
    pub const CINE_LOCATION: u32 = 60;
    /// The cinematic camera's deactivate: the last of the five.
    pub const CINE_DEACTIVATE: u32 = 61;
}

/// What a captured call answers at once (C's UIREP_RET_*).
pub mod answer {
    /// 1.
    pub const ONE: u32 = 0;
    /// X4's own answer to the call with its check-only argument set.
    pub const PREDICT: u32 = 1;
    /// The predicted index of the order it creates.
    pub const ORDER: u32 = 2;
    /// Nothing (a void call).
    pub const VOID: u32 = 3;
}

/// An order index a create was predicted at and the one X4 gave it, per slot and controllable (C's
/// uirep_q_alias).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct QueueAlias {
    /// The slot (1..N) whose create it was.
    pub slot: u32,
    /// C's padding before `ctl`, zeroed explicitly.
    pub pad: u32,
    /// The controllable (its runtime ID).
    pub ctl: u64,
    /// The index the create answered at once.
    pub predicted: u32,
    /// The index X4 gave it (0: it did not run).
    pub real: u32,
    /// The slot's applied creates when it was numbered.
    pub seq: u32,
    /// C's padding before `name`, zeroed explicitly.
    pub tail: u32,
    /// The name of the order X4 made, where sectors have owners (C's x4sown_order_name); this twin has none yet: 0.
    pub name: u64,
}

impl QueueAlias {
    /// A cleared alias.
    pub const EMPTY: QueueAlias =
        QueueAlias { slot: 0, pad: 0, ctl: 0, predicted: 0, real: 0, seq: 0, tail: 0, name: 0 };
}

/// One captured event of this client's queue (C's uirep_event).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Event {
    /// Its op.
    pub op: u8,
    /// Its bytes in `data`.
    pub length: u8,
    /// Its data.
    pub data: [u8; EVENT_MAX],
}

/// One staged section of a slot at an apply tick (C's uirep_staged).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Staged {
    /// The apply tick.
    pub tick: u64,
    /// 1 when staged.
    pub present: u32,
    /// Its bytes in `bytes`.
    pub length: u32,
    /// The section as the wire carried it.
    pub bytes: [u8; SECTION_MAX],
    /// C's tail padding, zeroed explicitly.
    pub pad: [u8; 4],
}

impl Staged {
    /// A cleared entry (C's memset to 0).
    pub const EMPTY: Staged = Staged { tick: 0, present: 0, length: 0, bytes: [0; SECTION_MAX], pad: [0; 4] };
}

/// One refusal row for the probe's log (C's uirep_refusal).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Refusal {
    /// The tick it was noted at (stats.issued).
    pub tick: u64,
    /// What was refused.
    pub what: CText,
    /// Why.
    pub why: CText,
    /// A detail text, 0-terminated.
    pub detail: [u8; DETAIL],
}

impl Refusal {
    /// A cleared row.
    pub const EMPTY: Refusal = Refusal { tick: 0, what: CText::NULL, why: CText::NULL, detail: [0; DETAIL] };
}

impl Event {
    /// A cleared event.
    pub const EMPTY: Event = Event { op: 0, length: 0, data: [0; EVENT_MAX] };
}

/// The travel activity (C's UIREP_ACTIVITY_TRAVEL).
pub const ACTIVITY_TRAVEL: i32 = 1;
/// SETA as an activity (C's UIREP_ACTIVITY_SETA).
pub const ACTIVITY_SETA: i32 = 4;
/// The highest activity X4 knows (C's UIREP_ACTIVITY_MAX).
pub const ACTIVITY_MAX: i32 = 4;
/// The long-range scan as an activity (scan_long's).
pub const ACTIVITY_SCAN_LONG: i32 = 2;
/// The scan mode as an activity (scan_mode's).
pub const ACTIVITY_SCAN_MODE: i32 = 3;
/// The activities the setter's event goes out for (0..4; C's `activity >= 5` test).
pub const ACTIVITY_EVENTS: i32 = 5;
/// The bytes of X4's ChangedPlayerActivityEvent the setter sends (C's `event[0x20]`).
pub const ACTIVITY_EVENT_SIZE: usize = 0x20;
/// The event's new activity (an int).
pub const ACTIVITY_EVENT_NOW: usize = 0x18;
/// The event's activity before (an int).
pub const ACTIVITY_EVENT_BEFORE: usize = 0x1c;
/// Image frames the route walk looks at above the soft target's function (C's UIREP_ROUTE_DEPTH).
pub const ROUTE_DEPTH: usize = 12;
/// Our own frames between the walk and the stride at most (C's UIREP_ROUTE_OWN).
pub const ROUTE_OWN: u32 = 8;
/// The replay's code page (C's UIREP_PAGE): two pages since 19 Dec (75 hooks and 3 sites: 78 strides).
pub const PAGE: u64 = 0x2000;
/// The code page's bytes, as the page type takes them.
pub const PAGE_BYTES: usize = PAGE as usize;
/// A hook's or a site's room on the page (C's UIREP_STRIDE).
pub const STRIDE: u32 = 0x40;
/// The longest copy of a hook's first bytes (C's UIREP_HOOK_COPY).
pub const HOOK_COPY: usize = 13;
/// In a hook's stride: the jump the entry patch targets (C's UIREP_STUB).
pub const STUB: u32 = 0x20;
/// The patched places inside X4's functions (C's UIREP_SITES).
pub const SITES: u32 = 3;

/// The soft target's two sites and the coordination point's name on the map (C's UIREP_S_*): their index in the site table.
pub mod site {
    /// The block that clears the soft target.
    pub const TARGET_CLEAR: u32 = 0;
    /// The block that sets the soft target.
    pub const TARGET_SET: u32 = 1;
    /// Whether the map names a coordination point or numbers it.
    pub const POINT_LABEL: u32 = 2;
}

/// What a soft target block's call becomes (C's UIREP_ROUTE_*).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// X4's own function at once.
    Stock,
    /// An event of this client's slot.
    Capture,
    /// Nothing runs anywhere.
    Refuse,
}

/// One activity diagnostics row: a start or stop and its callers (C's uirep_act_row).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ActRow {
    /// The tick it happened at.
    pub tick: u64,
    /// op * 16 + activity.
    pub what: u32,
    /// The scope slot then.
    pub scope: u32,
    /// The frames listed.
    pub count: u32,
    /// 'c' captured, 's' let run, 'a' the autopilot's.
    pub kind: core::ffi::c_char,
    /// C's padding before `frames`, zeroed explicitly.
    pub pad: [u8; 3],
    /// The image return addresses above the hook (9.00 RVAs).
    pub frames: [u32; ACT_FRAMES],
}

impl ActRow {
    /// A cleared row.
    pub const EMPTY: ActRow =
        ActRow { tick: 0, what: 0, scope: 0, count: 0, kind: 0, pad: [0; 3], frames: [0; ACT_FRAMES] };
}

/// One row of slot 1's soft target trace (C's uirep_target_trace_t): the raw field, found, in the world.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct TargetTrace {
    /// The receipt's tick.
    pub tick: u64,
    /// The player's soft target field as read.
    pub raw: u64,
    /// 1 when the ID resolved.
    pub found: u8,
    /// The component's in-the-world byte.
    pub alive: u8,
}

impl TargetTrace {
    /// A zeroed row.
    pub const EMPTY: TargetTrace = TargetTrace { tick: 0, raw: 0, found: 0, alive: 0 };
}

/// A vector argument kept 16-aligned while X4 runs the call (C's aligned static buffer).
#[repr(C, align(16))]
#[derive(Clone, Copy)]
pub struct Vector {
    /// The bytes as sent.
    pub bytes: [u8; VECTOR],
}

impl Vector {
    /// A zeroed vector.
    pub const EMPTY: Vector = Vector { bytes: [0; VECTOR] };
}
