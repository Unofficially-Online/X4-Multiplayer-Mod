//! The module's own numbers: the mission exports' and conversation globals' wire numbers, the reference and
//! texture sizes, the capture ring, and the buffers C keeps in function statics.
use core::ffi::c_int;

use x4::c::Opaque;

/// AbortMission's wire number (UIMIS_ABORT).
pub const ABORT: u8 = 1;
/// SetActiveMission's wire number (UIMIS_ACTIVE).
pub const ACTIVE: u8 = 2;
/// MissionBriefingInteractButtonClicked's wire number (UIMIS_INTERACT).
pub const INTERACT: u8 = 3;
/// StartBriefing's wire number (UIMIS_BRIEFING_START).
pub const BRIEFING_START: u8 = 4;
/// StopBriefing's wire number (UIMIS_BRIEFING_STOP).
pub const BRIEFING_STOP: u8 = 5;
/// The mission exports' table length, entry 0 unused (UIMIS_KINDS).
pub const KINDS: usize = 6;

/// StartConversationFromMenu's wire number, the Lua core's order (UIMIS_C_START).
pub const C_START: u8 = 1;
/// StartSubConversationFromMenu (UIMIS_C_SUB).
pub const C_SUB: u8 = 2;
/// ProceedFromMenu (UIMIS_C_PROCEED).
pub const C_PROCEED: u8 = 3;
/// ReturnFromMenu (UIMIS_C_RETURN).
pub const C_RETURN: u8 = 4;
/// CancelConversation, the first of the four globals without components (UIMIS_C_CANCEL).
pub const C_CANCEL: u8 = 5;
/// UnsuspendConversation (UIMIS_C_UNSUSPEND).
pub const C_UNSUSPEND: u8 = 6;
/// SelectDialogOption, which carries the button (UIMIS_C_SELECT).
pub const C_SELECT: u8 = 7;
/// SelectBackOption (UIMIS_C_BACK).
pub const C_BACK: u8 = 8;
/// The conversation names' table length, entry 0 unused (UIMIS_CONV_KINDS).
pub const CONV_KINDS: usize = 9;
/// The highest wire number of a conversation global (UIMIS_CONV_GLOBALS).
pub const CONV_GLOBALS: u32 = 8;
/// A fleet ship's question answered (RaisePlayerInteractionEvent), as the notice's sequence (UIMIS_C_ANSWER).
pub const C_ANSWER: u8 = 17;
/// The owner's skip-line key goes directly to the dialog handler, with no arguments.
pub const C_SKIPLINE: u8 = 18;
/// A mission offer's interaction raised (the target monitor's click on an offer), as the offer cue's reference
/// (UIMIS_C_OFFER).
pub const C_OFFER: u8 = 19;
/// The NPC's hire fee, in call order with ProceedFromMenu('g_hire'); claims no guard entry (UIMIS_C_HIRE_MONEY).
pub const C_HIRE_MONEY: u8 = 16;

/// A cue reference: the ID's 8 bytes, then the check's 4 (UIMIS_REF).
pub const REF: usize = 12;
/// The longest briefing texture name StartBriefing carries (UIMIS_TEXTURE_MAX).
pub const TEXTURE_MAX: usize = 128;
/// The capture ring's rows (UIMIS_RING).
pub const RING: u32 = 32;
/// Maximum raw offer IDs enumerated from X4's mission manager vector (UIMIS_RAW_OFFERS_MAX).
pub const RAW_OFFERS_MAX: usize = 4096;

/// The codec's count byte of one value (the Lua core's codec).
pub const CODEC_ONE: u8 = 1;
/// The codec's tag of a number, a double (the Lua core's codec).
pub const CODEC_NUMBER: u8 = 3;

/// The claim refusal's text "ui_missions_<why>:<name>" (C's `static char why[96]` in uimis_claim_entries).
pub const CLAIM_WHY_BYTES: usize = 96;
/// The pin refusal's text "pins_ui_missions:<rva>" (C's `static char pin_why[32]` in uimis_arm).
pub const PIN_WHY_BYTES: usize = 32;
/// The briefing texture handed to StartBriefing by address (C's `static char texture[129]` in uimis_run).
pub const TEXTURE_BYTES: usize = TEXTURE_MAX + 1;

/// A mission export as the guard's hook and the apply call it: three 64-bit arguments, X4's answer (uimis_call_fn).
pub type CallFn = extern "C" fn(u64, u64, u64) -> u64;
/// A Lua call's number argument reader (lua_tonumber, or a test's stand-in): state, index, the number.
pub type LuaNumberFn = extern "C" fn(Opaque, c_int) -> f64;

/// One call the guard's hook captured, for gate.ui_missions_rows (uimis_row).
#[derive(Clone, Copy)]
pub struct CapturedRow {
    /// The step it was captured at (stats.issued).
    pub tick: u64,
    /// The cue ID, the answer's sequence, or 0.
    pub id: u64,
    /// The replay op: missions or conversation.
    pub op: u8,
    /// The wire number within the op.
    pub kind: u8,
}

/// An empty ring row.
pub const NO_ROW: CapturedRow = CapturedRow { tick: 0, id: 0, op: 0, kind: 0 };
