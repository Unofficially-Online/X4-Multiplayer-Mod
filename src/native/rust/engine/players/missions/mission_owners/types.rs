//! Mission owners' sizes, frame codes and records (the C's types.h), and the neighbours' numbers it uses (compared
//! with C at each test program's start through c_api.rs `constants`).

/// Slots 1..N (pilot_inputs' PILOT_SLOTS).
pub const SLOTS: usize = 8;
/// Slots 1..N as the C's unsigned slot numbers compare it.
pub const SLOTS_U32: u32 = SLOTS as u32;

/// A research action remains eligible for the next unowned mission for this many steps.
pub const ACTOR_WINDOW: u64 = 900;
/// Mission removals kept for the status row.
pub const GONE_KEEP: usize = 2;

/// Last active mission removed by an unscoped script frame.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct GoneRec {
    /// Issued lockstep tick.
    pub tick: u64,
    /// Departing mission ID.
    pub id: u64,
    /// NUL-terminated frame name, or a dash.
    pub frame: [u8; 48],
}

/// Unused element of the removal history.
pub const EMPTY_GONE: GoneRec = GoneRec { tick: 0, id: 0, frame: [0; 48] };

// ---- The hold behind a load ----

/// The steps in which every cue waits (MPP_HOLD_FIRST).
pub const HOLD_FIRST: u64 = 1;
/// X4's own millisecond at a load, for the next step (MPP_HOLD_NEXT).
pub const HOLD_NEXT: f64 = 0.001;
/// The longest hold the probe may ask, in steps (MPP_HOLD_MAX).
pub const HOLD_MAX: f64 = 600.0;

// ---- A waiting step tied anew ----

/// X4's sorted maps: a node's {above, before, behind}; the node before (MPP_MAP_BEFORE).
pub const MAP_BEFORE: usize = 0x8;
/// ...the node behind (MPP_MAP_BEHIND).
pub const MAP_BEHIND: usize = 0x10;
/// A map's head {last, top, -, -, first} (MPP_MAP_FIRST).
pub const MAP_FIRST: usize = 0x20;
/// What a node holds, behind its name (MPP_MAP_HOLDS).
pub const MAP_HOLDS: usize = 0x40;
/// A script's cues by name; the scripts by name hang on the MD scheduler itself (MPP_SCRIPT_CUES).
pub const SCRIPT_CUES: usize = 0x60;
/// Its last byte: the cue has an event of its own; X4's tie does nothing without (MPP_CUE_HEARS).
pub const CUE_HEARS: usize = 0xfc;
/// The state of a cue that waits (MPP_CUE_WAITS).
pub const CUE_WAITS: u32 = 1;
/// Levels of a map, and of instances under instances: a bound of ours (MPP_TIE_LEVELS).
pub const TIE_LEVELS: usize = 64;
/// Cues of one pass: a bound of ours against a ring, far above any game (a new one has 700,000, 27 Dec) (MPP_TIE_CUES).
pub const TIE_CUES: u32 = 100_000_000;

// ---- The ownership table ----

/// Claims the table holds at most (MPP_OWNERS).
pub const OWNERS: usize = 2048;
/// From this many claims on, those of gone cues leave at every 64th place (MPP_OWNERS_SWEEP).
pub const OWNERS_SWEEP: usize = 512;
/// The table's last places: for missions taken, never for a script's made parts (MPP_OWNERS_KEPT).
pub const OWNERS_KEPT: usize = 64;
/// Parents from a frame's cue up to its owner (MPP_DEPTH).
pub const DEPTH: u32 = 24;
/// A claim's slot is its low bits (MPP_SLOT_MASK).
pub const SLOT_MASK: u32 = 0x0f;
/// A static cue claimed by the first player whose place event made it fire, until it waits again (MPP_SLOT_ONCE).
pub const SLOT_ONCE: u32 = 0x10;
/// The state X4 asks for when a cue is reset: it is disabled and waits again in the same call (MPP_STATE_DISABLED).
pub const STATE_DISABLED: u32 = 0;

/// One claim: the cue's runtime ID and the slot that owns it (C: mpp_owner_rec).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct OwnerRec {
    /// The cue's runtime ID.
    pub cue: u64,
    /// The owning slot in the low bits, SLOT_ONCE above them.
    pub slot: u32,
    /// C's tail padding.
    pub pad: u32,
}

impl OwnerRec {
    /// All zero (a static's initial value).
    pub const ZERO: Self = Self { cue: 0, slot: 0, pad: 0 };
}

// ---- Scripts owned by name ----

/// Named scripts at most (MPP_FIRST).
pub const FIRST: usize = 128;
/// The negative cache of scripts found not named (MPP_FIRST_SEEN).
pub const FIRST_SEEN: usize = 1024;

// ---- Notices ----

/// The notice scripts (MPP_NOTICE_SCRIPTS).
pub const NOTICE_SCRIPTS: usize = 4;
/// Their names (mpp_notice_names).
pub const NOTICE_NAMES: [&[u8]; NOTICE_SCRIPTS] =
    [b"Notifications", b"NPC_UseCases", b"Modes", b"CinematicCamera"];
/// notice_script's answer for md CinematicCamera, the live stream (MPP_NOTICE_CAMERA).
pub const NOTICE_CAMERA: u32 = 4;
/// The cue that starts a stream (MPP_CAMERA_START).
pub const CAMERA_START: &[u8] = b"CinematicCamera.CinematicCameraManager";
/// The negative cache of scripts found not a notice script (mpp_notice_not's 64).
pub const NOTICE_SEEN: usize = 64;
/// MPP_NOTICE rows kept between two reads (MPP_NOTICE_ROWS).
pub const NOTICE_ROWS: usize = 64;
/// A row's frame name, 0-ended (the rows' `cue[56]`).
pub const ROW_NAME_BYTES: usize = 56;
/// The room a row needs before it is written (`n + 160 < capacity`).
pub const ROW_ROOM: usize = 160;

/// One MPP_NOTICE row (C: mpp_notice_rec).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct NoticeRow {
    /// The tick of the frame.
    pub tick: u64,
    /// The slot whose notice it is.
    pub slot: u32,
    /// The scope open at the frame.
    pub scope: u32,
    /// The event's keyword (4 bytes at the cue's event record).
    pub keyword: u32,
    /// The frame's name, 0-ended (snprintf "%s").
    pub cue: [u8; ROW_NAME_BYTES],
    /// C's tail padding.
    pub pad: u32,
}

impl NoticeRow {
    /// All zero (a static's initial value).
    pub const ZERO: Self = Self { tick: 0, slot: 0, scope: 0, keyword: 0, cue: [0; ROW_NAME_BYTES], pad: 0 };
}

// ---- Place events and trees ----

/// The scripts of one player space or per-client state (MPP_PLACE_DENIED_SCRIPTS).
pub const PLACE_DENIED_SCRIPTS: usize = 4;
/// Their names (mpp_place_denied_script).
pub const PLACE_DENIED_NAMES: [&[u8]; PLACE_DENIED_SCRIPTS] =
    [b"GenericMissions", b"Guidance", b"NPC_Instantiation", b"Signal_Leaks"];
/// The cue name denied in every script (mpp_place_denied_cue: md.GenericMissions.OfferOnObject's).
pub const PLACE_DENIED_CUE: &[u8] = b"RemoveDueToDistance";
/// The step our patches add to a stock story nobody owns (MPP_STORY_STEP): fired in a slot's approach tree, the
/// whole story is that slot's.
pub const STORY_STEP: &[u8] = b"X4LAN_StoryTake";
/// ...and the step that also takes a story somebody holds: the whole script passes to that slot (MPP_STORY_PASS).
pub const STORY_PASS: &[u8] = b"X4LAN_StoryPass";
/// The scripts of the session's mods, gate.mpp_mod_script (MPP_MODS).
pub const MODS: usize = 2048;
/// ...and those asked for, by their address (MPP_MOD_SEEN).
pub const MOD_SEEN: usize = 4096;
/// The typed values an event's record holds behind its object: param, param2, param3 (MPP_EVENT_PARAMS).
pub const EVENT_PARAMS: usize = 3;
/// A typed value: its kind, then at +8 what it holds (MPP_VALUE_SIZE).
pub const VALUE_SIZE: usize = 0x10;
/// The kind of a list of typed values (MPP_VALUE_LIST).
pub const VALUE_LIST: u32 = 0x56;
/// ...of a group, bare pointers to objects (MPP_VALUE_GROUP).
pub const VALUE_GROUP: u32 = 0x57;
/// ...and of a table (MPP_VALUE_TABLE).
pub const VALUE_TABLE: u32 = 0x58;
/// A list's first value, then its end (MPP_LIST_VALUES).
pub const LIST_VALUES: usize = 0x18;
/// A table is a tree: its root (MPP_TABLE_ROOT).
pub const TABLE_ROOT: usize = 0x28;
/// In a node: the two below it (MPP_TABLE_BELOW).
pub const TABLE_BELOW: usize = 0x8;
/// ...and its value (MPP_TABLE_VALUE).
pub const TABLE_VALUE: usize = 0x30;
/// So many values of an event are looked at: a message names a few things, more is somebody's book (MPP_HELD_MAX).
pub const HELD_MAX: usize = 32;
/// The first so many frames of the mods' scripts have an MPP_NOTICE row (MPP_MOD_ROWS).
pub const MOD_ROWS: u32 = 256;
/// X4's one step that tells an offer that its leak was opened (MPP_LEAK_STEP): GenericMissions.Signal_Leak_Offer's,
/// copied into every generic mission's script.
pub const LEAK_STEP: &[u8] = b"Signal_Leak_Unlocked_Finished";
/// The cache of scripts found allowed (mpp_place_scripts_allowed's 64).
pub const PLACE_SEEN: usize = 64;
/// Watched static cues of the open tree at most (MPP_TREE_WATCH).
pub const TREE_WATCH: usize = 32;
/// Scripts shown to a slot at most (MPP_SHOWN).
pub const SHOWN: usize = 8;

/// A static cue a tree's frame watches (mpp_tree_watch's record).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TreeWatch {
    /// The static cue.
    pub cue: usize,
    /// Its runtime ID.
    pub id: u64,
    /// The tree's slot.
    pub slot: u32,
    /// 1: an approach tree (its claim marks the script shown).
    pub shown: u32,
}

impl TreeWatch {
    /// All zero (a static's initial value).
    pub const ZERO: Self = Self { cue: 0, id: 0, slot: 0, shown: 0 };
}

/// A script shown to a slot while a claim stands (C: mpp_shown_rec).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ShownRec {
    /// The script object.
    pub script: usize,
    /// The claimed cue's ID whose claim keeps it.
    pub id: u64,
    /// The slot it is shown to.
    pub slot: u32,
    /// C's tail padding.
    pub pad: u32,
}

impl ShownRec {
    /// All zero (a static's initial value).
    pub const ZERO: Self = Self { script: 0, id: 0, slot: 0, pad: 0 };
}

// ---- Hooks ----

/// X4's two calls that make root instances (MPP_CREATE_SITES).
pub const CREATE_SITES: usize = 2;
/// The scheduler's three calls (MPP_SCHED_SITES).
pub const SCHED_SITES: usize = 3;
/// The bytes of a rewritten call or jump.
pub const SITE_BYTES: usize = 5;
/// Where the scheduler's stubs start on the hooks' page, after the constructor's (MPP_SCHED_STUBS).
pub const SCHED_STUBS: u32 = 64;
/// Kind 2's stub's bytes on the page; the two calls' stubs follow, 32 bytes each.
pub const SCHED_BRANCH_STUB_ROOM: u32 = 64;
/// Each call's stub (an absolute jump in 32 bytes).
pub const SCHED_CALL_STUB_ROOM: u32 = 32;
/// The bytes kind 2's stub writes (two absolute jumps and its own instructions).
pub const SCHED_BRANCH_STUB_BYTES: usize = 49;
/// The constructor's stub at the page's start (an absolute jump in 64 bytes of int3).
pub const CREATE_STUB_ROOM: u32 = 64;
/// The page's size (pilot_stock_view's PVIEW_PAGE).
pub const PAGE_BYTES: usize = 0x1000;
/// X4's branch to kind 2's call, then the next kind's test: `je +0x42; sub ecx, 1` (mpp_sched_branch).
pub const SCHED_BRANCH: [u8; SITE_BYTES] = [0x74, 0x42, 0x83, 0xe9, 0x01];
/// The argument of each scheduler call as X4 has it: `mov rcx, rsi`.
pub const SCHED_CUE_ARGUMENT: [u8; 3] = [0x48, 0x8b, 0xce];
/// The argument "no parent" 9 bytes before each constructor call: `xor r8d, r8d`.
pub const CREATE_NO_PARENT: [u8; 3] = [0x45, 0x33, 0xc0];
/// `call rel32`'s first byte.
pub const CALL_OPCODE: u8 = 0xe8;
/// `MissionManager::RemoveMission`'s call of `U::Mission::NotifyRemoved` (9.00 RVA, mapped on later builds).
pub const REMOVE_NOTIFY_SITE: u32 = 0x113c4a9;
/// `U::Mission::NotifyRemoved(mission, kind, text, is_active)` (9.00 RVA, mapped on later builds).
pub const REMOVE_NOTIFY_TARGET: u32 = 0x1141700;
/// Stub offset on `mpp_page`, after the scheduler's stubs (`64 + 64 + 32 * 2`).
pub const REMOVE_NOTIFY_STUB: u32 = 192;
/// The 3 bytes before `REMOVE_NOTIFY_SITE`: `mov rcx, rdi`.
pub const REMOVE_NOTIFY_ARGUMENT: [u8; 3] = [0x48, 0x8b, 0xcf];
/// `Scripts::ScriptValue` tag for `datatype.faction` (`0x49`).
pub const FACTION_VALUE_TAG: u32 = 0x49;
/// `Scripts::Expression_Evaluate` literal push (`mov eax,[rdi]; mov [r14],eax; mov rcx,[rdi+8]; mov [r14+8],rcx`,
/// 9.00 RVA, mapped via `x4b1_forward` on later builds).
pub const FACTION_EXPR_SITE: u32 = 0xc97e26;
/// Instruction right after `FACTION_EXPR_SITE` (`add eax, -0x54`).
pub const FACTION_EXPR_BACK: u32 = 0xc97e33;
/// Exact length of the four literal-push instructions at `FACTION_EXPR_SITE`.
pub const FACTION_EXPR_BYTES: usize = 13;
/// Expected original bytes at `FACTION_EXPR_SITE`.
pub const FACTION_EXPR_ORIGINAL: [u8; FACTION_EXPR_BYTES] =
    [0x8b, 0x07, 0x41, 0x89, 0x06, 0x48, 0x8b, 0x4f, 0x08, 0x49, 0x89, 0x4e, 0x08];
/// Stub offset on `mpp_page` for `FACTION_EXPR_SITE`, after `REMOVE_NOTIFY_STUB` (`192 + 32`).
pub const FACTION_EXPR_STUB: u32 = 224;
/// Bytes reserved on `mpp_page` for `FACTION_EXPR_STUB`.
pub const FACTION_EXPR_STUB_ROOM: u32 = 96;
/// Exact encoded length of `FACTION_EXPR_STUB`.
pub const FACTION_EXPR_STUB_BYTES: usize = 67;
/// `Scripts::Value_Evaluate` constant-attribute copy (`call Value::Copy` at `0xcc5fcf`, 9.00 RVA).
pub const FACTION_CONST_SITE: u32 = 0xcc5fcf;
/// `Scripts::Value::Copy(out, src)` (`0xccd540`, 9.00 RVA).
pub const FACTION_CONST_TARGET: u32 = 0xccd540;
/// The 3 bytes before `FACTION_CONST_SITE`: `mov rcx, r8`.
pub const FACTION_CONST_ARGUMENT: [u8; 3] = [0x49, 0x8b, 0xc8];
/// Stub offset on `mpp_page` for `FACTION_CONST_SITE`, after `FACTION_EXPR_STUB` (`224 + 96`).
pub const FACTION_CONST_STUB: u32 = 320;
/// `Scripts::TransferMoneyAction`: Execute's place in the action's table (9.00 RVA)...
pub const PAY_ENTRY: u32 = 0x02c0_bd58;
/// ...and X4's own Execute(action, state, frame).
pub const PAY_EXECUTE: u32 = 0x00c0_24d0;
/// The action's bytes: the payer, the receiver, the sum (16 bytes each) and the result (32) end here.
pub const PAY_ACTION_BYTES: usize = 0x78;
/// The payer: a value, its tag and at +8 what it holds.
pub const PAY_PAYER: usize = 0x28;
/// The receiver, the same.
pub const PAY_RECEIVER: usize = 0x38;
/// Execute's code that reads them: `lea r13, [rcx+28h]`, `lea r15, [r14+38h]`, and both results taken as a company
/// when their tag is `FACTION_VALUE_TAG`.
pub const PAY_LAYOUT: [(u32, &[u8]); 3] = [
    (0x00c0_250c, &[0x4c, 0x8d, 0x69, 0x28]),
    (0x00c0_258c, &[0x4d, 0x8d, 0x7e, 0x38]),
    (
        0x00c0_2607,
        &[
            0x83, 0x7d, 0xd0, 0x49, 0x4c, 0x0f, 0x44, 0x65, 0xd8, 0x4c, 0x8b, 0xf3, 0x83, 0x7d, 0xc0, 0x49,
            0x4c, 0x0f, 0x44, 0x75, 0xc8,
        ],
    ),
];
/// The page's distance to the constructor stays this far inside a rel32 (the C's 0x1000000 margin).
pub const REACH_MARGIN: i64 = 0x0100_0000;

// ---- The frame rule's codes ----

/// One of the open scope's slot's own frames (MPP_FRAME_OWNED).
pub const FRAME_OWNED: u32 = 0x100;
/// This frame opened its slot's faction (MPP_FRAME_FACTION).
pub const FRAME_FACTION: u32 = 0x200;
/// A frame of a cue slot 1 owns, no scope (MPP_FRAME_OWNED1).
pub const FRAME_OWNED1: u32 = 0x400;
/// ...that is a notice about this slot's ship (MPP_FRAME_NOTICE).
pub const FRAME_NOTICE: u32 = 0x800;
/// ...that is the generic missions manager's own generation (MPP_FRAME_GEN1).
pub const FRAME_GEN1: u32 = 0x1000;
/// An outermost frame outside every scope on slot 1's simulation active mission (MPP_FRAME_A1).
pub const FRAME_A1: u32 = 0x2000;
/// ...that is a place tree's root (MPP_FRAME_TREE).
pub const FRAME_TREE: u32 = 0x4000;
/// ...in which a static cue nobody owns is watched (MPP_FRAME_WATCH).
pub const FRAME_WATCH: u32 = 0x8000;
/// An AI frame of a player's own entities: its slot shows what it shows (MPP_FRAME_AI_SHOW).
pub const FRAME_AI_SHOW: u32 = 0x10000;
/// ...that left another slot's scope (MPP_FRAME_SWITCH).
pub const FRAME_SWITCH: u32 = 0x20000;
/// ...and, for slot 1, entered slot 1's simulation active mission (MPP_FRAME_SWITCH_A1).
pub const FRAME_SWITCH_A1: u32 = 0x40000;
/// A Guidance frame: the order of the active missions goes back (MPP_FRAME_ORDER).
pub const FRAME_ORDER: u32 = 1 << 31;
/// A nobody's frame of a script shown to a slot (MPP_FRAME_SHOWN).
pub const FRAME_SHOWN: u32 = 0x80000;
/// Where FRAME_AI_SHOW's slot sits (MPP_FRAME_AI_SHOW_SHIFT).
pub const FRAME_AI_SHOW_SHIFT: u32 = 20;
/// Where the left scope's slot sits (MPP_FRAME_OUTER_SHIFT).
pub const FRAME_OUTER_SHIFT: u32 = 24;
/// A mission frame that must resume local presentation on leave (MPP_FRAME_PRES).
pub const FRAME_PRES: u32 = 1 << 29;
/// A cross-slot switch that suspended the outer slot's split-company faction (MPP_FRAME_SWITCH_FACTION).
pub const FRAME_SWITCH_FACTION: u32 = 1 << 30;
/// A slot number in a code's bits.
pub const FRAME_SLOT_BITS: u32 = 0xf;
/// The slot whose scope this frame entered, in a code's low byte.
pub const FRAME_ENTERED: u32 = 0xff;
/// The prefix of the generic missions manager's frames (MPP_GEN1_PREFIX).
pub const GEN1_PREFIX: &[u8] = b"GenericMissions.Manager.";
/// The prefix of the Guidance script's frames.
pub const GUIDANCE_PREFIX: &[u8] = b"Guidance.";

/// MPP_SWITCH rows kept between two reads (MPP_SWITCH_ROWS).
pub const SWITCH_ROWS: usize = 32;

/// One MPP_SWITCH row (mpp_switch_rows' record).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SwitchRow {
    /// The tick of the frame.
    pub tick: u64,
    /// The owner's slot.
    pub slot: u32,
    /// The scope the frame was heard in.
    pub scope: u32,
    /// The result: "switched" or why not.
    pub why: x4::CText,
    /// The frame's name, 0-ended (snprintf "%s").
    pub cue: [u8; ROW_NAME_BYTES],
}

impl SwitchRow {
    /// All zero (a static's initial value).
    pub const ZERO: Self =
        Self { tick: 0, slot: 0, scope: 0, why: x4::CText::NULL, cue: [0; ROW_NAME_BYTES] };
}

// ---- AI frames ----

/// Parents from an AI frame's entity up to the ship it is aboard (MPP_AI_ABOARD_DEPTH).
pub const AI_ABOARD_DEPTH: u32 = 4;

// ---- The active mission per slot ----

/// A missions vector longer than this is read as empty (MPP_MISSIONS_MAX).
pub const MISSIONS_MAX: usize = 4096;
/// A list of offers longer than this is read as none (MPP_OFFERS_MAX).
pub const OFFERS_MAX: usize = 4096;
/// More missions than this: their numbers are left alone (MPP_ORDER_MAX).
pub const ORDER_MAX: usize = 512;
/// A vector's end pointer follows its begin.
pub const VECTOR_END: usize = 8;

// ---- Join and continue ----

/// FNV-1a's offset basis (the claims' hash, the text hash).
pub const FNV_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
/// FNV-1a's prime.
pub const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
/// What separates an active mission's key from a claim's in the hash.
pub const ACTIVE_HASH_SALT: u64 = 0x100;
/// gate.mpp_state's text at most (lua_mpp_state's `out[MPP_OWNERS * 24 + 256]`).
pub const STATE_TEXT_BYTES: usize = OWNERS * 24 + 256;
/// gate.mpp_active_repair's list (`list[PILOT_SLOTS * 24 + 2]`).
pub const REPAIR_LIST_BYTES: usize = SLOTS * 24 + 2;
/// gate.mpp_active_repair's answer (`out[PILOT_SLOTS * 24 + 8]`).
pub const REPAIR_TEXT_BYTES: usize = SLOTS * 24 + 8;

// ---- Lua ----

/// gate.mpp_status's answer (`out[2048]`).
pub const STATUS_TEXT_BYTES: usize = 2048;
/// gate.mpp_first()'s answer (`out[64]`).
pub const FIRST_TEXT_BYTES: usize = 64;
/// gate.mpp_active_of's answer (`out[24]`).
pub const ACTIVE_TEXT_BYTES: usize = 24;
/// The notice rows' part of gate.mpp_notice_rows's buffer.
pub const NOTICE_TEXT_BYTES: usize = NOTICE_ROWS * ROW_ROOM + 16;
/// The switch rows' part.
pub const SWITCH_TEXT_BYTES: usize = SWITCH_ROWS * ROW_ROOM + 1;
/// view_scenes' VIEW_SCENE_ASK rows at most (VSC_ASK_ROWS).
pub const ASK_ROWS: usize = 24;
/// Each ask row's room.
pub const ASK_ROW_ROOM: usize = 400;
/// gate.mpp_notice_rows's whole buffer (lua_mpp_notice_rows' static out).
pub const ROWS_TEXT_BYTES: usize = NOTICE_TEXT_BYTES + SWITCH_TEXT_BYTES + ASK_ROWS * ASK_ROW_ROOM;
/// A decimal ID's digits at most (gate.mpp_owner).
pub const OWNER_DIGITS_MAX: usize = 20;
/// A decimal mission ID's digits at most (gate.mpp_active_set).
pub const ACTIVE_DIGITS_MAX: usize = 19;
