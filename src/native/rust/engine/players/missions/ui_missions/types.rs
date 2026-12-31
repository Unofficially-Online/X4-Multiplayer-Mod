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
/// A player's PC asks which PCs have a mission or an offer (asks_run): the question's number, the reference. No export.
pub const ASK: u8 = 6;
/// A name's second part (names_compute) for the question of a notification in place of a mission: the first is its
/// number (md_media's questions_name).
pub const QUESTION: u32 = u32::MAX;
/// A PC's answer: the slot that asked, the question's number, NO, YES or BUSY. No export.
pub const HAVE: u8 = 7;
/// As ASK, and is this PC's conversation free for the slot that asks; a reference of zeros asks for that alone.
/// No export.
pub const ASK_TALK: u8 = 8;
/// As ASK_TALK for a talk with a person: the reference is the person's, a component's. No export.
pub const ASK_PERSON: u8 = 9;
/// As ASK for the accept of an offer: it is signalled to the person behind the offer, so that person must be here too.
/// Behind the reference what the offer holds on the asking PC (CONTENT bytes): another content here is a no, or each PC
/// would play a mission of its own. No export.
pub const ASK_OFFER: u8 = 10;
/// The bytes of an offer's content (names_find's `content`).
pub const CONTENT: usize = 4;
/// As ASK for wares or a person handed over for a mission, with the references of the objects the signal names behind
/// the mission's: each of them must be here too. Behind the two of a person's handover stands the person's number: they
/// must be aboard the second. No export.
pub const ASK_HANDOVER: u8 = 11;
/// A person of a ship's crew handed over for a mission (persons_hand). Its export is no entry of the C table.
pub const PERSON: u8 = 12;
/// Whether a reference carries its object's identity (its last four bytes). Without one only the sender's number is
/// left, and with dynamic sector loading that number is another object's on another PC.
pub fn has_identity(reference: &[u8]) -> bool {
    reference.len() == REF && reference[REF - 4..] != [0; 4]
}

/// Objects of such a question, at most.
pub const OBJECTS: usize = 3;
/// Whether an event of the missions' op is a question or an answer to one.
pub fn is_question(data: &[u8]) -> bool {
    matches!(data.first(), Some(&(ASK | ASK_TALK | ASK_PERSON | ASK_OFFER | ASK_HANDOVER | HAVE)))
}
/// An answer: it is not here.
pub const NO: u8 = 0;
/// An answer: it is here, and the conversation is free when that was asked.
pub const YES: u8 = 1;
/// An answer: another player's conversation runs here, or was asked for just before.
pub const BUSY: u8 = 2;
/// An answer: the conversation is free here, but the person is not here. The talk may begin; what it may do is less
/// (talks_verify).
pub const ALONE: u8 = 3;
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
/// The longest section of a conversation's choice we read (X4's names are under 50; a longer one is not known to us).
pub const SECTION_MAX: usize = 64;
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
