//! The guard's own numbers: the entry kinds, the groups, the answer kinds, the array and ring sizes, the
//! argument kinds of the rows, and the record a refusal waits in for the probe's log.

/// An FFI export of X4's UI (UIGUARD_FFI).
pub const KIND_FFI: u8 = 0;
/// A Lua C function of X4's UI (UIGUARD_LUA).
pub const KIND_LUA: u8 = 1;

/// How many groups there are (UIGUARD_GROUPS).
pub const GROUPS: u32 = 16;
/// Every group's bit (UIGUARD_ALL_GROUPS).
pub const ALL_GROUPS: u32 = (1 << GROUPS) - 1;
/// The groups' names in their bit order, as the rows print them (C's uiguard_group_names).
pub const GROUP_NAMES: [&str; GROUPS as usize] = [
    "flight",
    "orders",
    "fleet",
    "trade",
    "faction",
    "assets",
    "build",
    "conflict",
    "missions",
    "events",
    "conversation",
    "session",
    "cheat",
    "editor",
    "mods",
    "reads",
];
/// The group of the deeds no road of ours shares and no page of X4's calls: refused by who calls (UIGUARD_G_MODS).
pub const GROUP_MODS: u32 = 14;
/// The group of X4's readers a family claims: they change nothing and are never refused (UIGUARD_G_READS).
pub const GROUP_READS: u32 = 15;

/// A refused call answers 0 (UIGUARD_RET_ZERO).
pub const RET_ZERO: u8 = 0;
/// A refused call answers the empty text (UIGUARD_RET_STRING).
pub const RET_STRING: u8 = 1;
/// A refused call clears its out record and answers it (UIGUARD_RET_STRUCT).
pub const RET_STRUCT: u8 = 2;

/// The generated table's length, the initial uiguard_count (UIGUARD_ENTRIES, ui_guard_table.h).
pub const ENTRIES: u32 = super::super::ui_guard_table::ENTRIES.len() as u32;
/// The length of our jump in an entry's first bytes (C's 5).
pub const JUMP_BYTES: usize = 5;
/// The byte our region is filled with before it is written (int3).
pub const FILL_INT3: u8 = 0xcc;
/// The first byte of our jump into an entry (jmp rel32).
pub const JUMP_OPCODE: u8 = 0xe9;
/// Where an entry's stub starts in its stride: mov r10d,index; jmp shared (UIGUARD_STUB).
pub const STUB: usize = 0x30;
/// The longest table the per-entry arrays hold (UIGUARD_MAX).
pub const MAX: usize = 320;
/// No wait before the first step (UIGUARD_WAIT_OFF).
pub const WAIT_OFF: i32 = 0;
/// The wait armed by Lua, the load not asked for yet (UIGUARD_WAIT_ARMED).
pub const WAIT_ARMED: i32 = 1;
/// In the wait: from the load's request to the replay's first pass (UIGUARD_WAIT_ON).
pub const WAIT_ON: i32 = 2;
/// The first pass was made (UIGUARD_WAIT_OVER).
pub const WAIT_OVER: i32 = 3;
/// The refusals waiting for the probe's log (UIGUARD_RING).
pub const RING: u32 = 64;

/// A row names no argument (UIGUARD_ARGS_NONE).
pub const ARGS_NONE: u8 = 0;
/// A row names AddUITriggeredEvent's screen and control (UIGUARD_ARGS_UI_EVENT).
pub const ARGS_UI_EVENT: u8 = 1;
/// A row names SignalObject's signal (UIGUARD_ARGS_SIGNAL).
pub const ARGS_SIGNAL: u8 = 2;
/// The longest argument a row shows (UIGUARD_ARG_TEXT).
pub const ARG_TEXT: usize = 20;
/// A row's argument text: two arguments, or a claim's refusal (UIGUARD_ARGS_TEXT).
pub const ARGS_TEXT: usize = 96;

/// The pin refusal's text buffer (C's `static char pin_why[32]` in uiguard_arm).
pub const PIN_WHY_BYTES: usize = 32;

/// UI-only AddUITriggeredEvent calls, screen and control: no MD cue listens for them, so they run where they are
/// made (C's uiguard_ui_only; tools/dev/ui_guard_inventory.py UI_ONLY_EVENTS).
pub const UI_ONLY: [(&[u8], &[u8]); 1] = [(b"TopLevelMenu", b"")];

/// A refusal (or an allowed UI-only call) waiting for the probe's log (C's uiguard_refusal).
#[derive(Clone, Copy)]
pub struct Refusal {
    /// The tick it was made at (stats.issued).
    pub tick: u64,
    /// The entry's index in the table.
    pub index: u32,
    /// 1: an allowed UI-only call; 0: refused.
    pub ui_only: u8,
    /// The call's arguments as the row shows them, NUL-terminated.
    pub args: [u8; ARGS_TEXT],
}

/// An empty ring slot.
pub const NO_REFUSAL: Refusal = Refusal { tick: 0, index: 0, ui_only: 0, args: [0; ARGS_TEXT] };
