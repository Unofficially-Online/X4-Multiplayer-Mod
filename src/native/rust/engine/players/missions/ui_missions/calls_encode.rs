//! The capture: the UI guard's hook asks for every call it would refuse; a mission export or a conversation
//! global of the families becomes a replay event of op 0x48 or 0x49, and X4's function does not run here.
use x4::c::Word;
use x4::{Address, CText, float, math};

use super::c_api::{self, EVENT_MAX, FAMILY_CONVERSATION, FAMILY_MISSIONS, OP_CONVERSATION, OP_MISSION};
use super::kinds_find::{find_conversation_kind, find_mission_kind};
use super::persons_hand;
use super::references_encode::encode_reference;
use super::rows_write::write_row;
use super::sends_push::send;
use super::state::{STATE, bump};
use super::types::{
    ACTIVE, BRIEFING_START, BRIEFING_STOP, C_ANSWER, C_OFFER, C_SELECT, CODEC_NUMBER, CODEC_ONE, PERSON,
    QUESTION, REF, TEXTURE_MAX,
};

/// Dialog keys have no arguments. Skip-line has no corresponding conversation global to count.
pub fn send_dialog(kind: u32) -> bool {
    if !STATE.armed.is_set() || c_api::families() & FAMILY_CONVERSATION == 0 {
        return false;
    }
    if c_api::push(OP_CONVERSATION, &[kind as u8, 0]) == 0 {
        return false;
    }
    if (kind as usize) < super::types::CONV_KINDS {
        bump(&STATE.counts.conv_captured[kind as usize]);
    }
    write_row(OP_CONVERSATION, kind, 0);
    true
}

/// What a raised interaction that is no question became at the capture.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Offer {
    /// Not a mission offer's interaction (or the monitor's offers are off): refused as before.
    Not,
    /// The offer travels: every PC raises it as the clicking player.
    Pushed,
    /// An offer's interaction whose cue cannot travel: refused.
    Refused,
}

/// The event of a mission offer's interaction: its wire number, then the offer cue's reference.
pub fn offer_event(reference: &[u8; REF]) -> [u8; 1 + REF] {
    let mut data = [0u8; 1 + REF];
    data[0] = C_OFFER;
    data[1..].copy_from_slice(reference);
    data
}

/// A mission offer's interaction (the monitor's click): its cue as a reference, raised on every PC as the clicking
/// player (the Lua core's apply); any other interaction ID stays refused (uimis_offer_capture).
fn encode_offer(name: CText, id: i32) -> Offer {
    if STATE.offer_monitor.get() == 0 {
        return Offer::Not;
    }
    let cue = c_api::offer_interaction(id);
    if cue == 0 {
        return Offer::Not;
    }
    let mut reference = [0u8; REF];
    if !encode_reference(&mut reference, cue) {
        bump(&STATE.counts.unmapped);
        c_api::note_refusal(name, CText::of(c"offer_cue"));
        return Offer::Refused;
    }
    if !send(OP_CONVERSATION, &offer_event(&reference), Some(&reference)) {
        return Offer::Refused;
    }
    bump(&STATE.counts.offer_talks);
    write_row(OP_CONVERSATION, u32::from(C_OFFER), cue);
    Offer::Pushed
}

/// Slots 2+ only with missions per player, or as the conversation's owner: false when this call is not ours
/// to take for the capturing slot.
fn slot_may(lua: bool, answer: bool) -> bool {
    if answer {
        return !(c_api::conversation_owners() == 0 && c_api::capture_slot() != 1);
    }
    if lua {
        return if c_api::conversation_owners() != 0 {
            c_api::owner_may(c_api::capture_slot()) != 0
        } else {
            c_api::capture_slot() == 1
        };
    }
    !(c_api::capture_slot() != 1 && c_api::missions_per_player() == 0)
}

/// 1 = captured (X4's function does not run here, `ret` is its answer), 0 = not ours: the guard refuses as
/// before (uimis_guard).
pub fn encode_call(name: CText, lua: bool, frame: Address, ret: Word<u64>) -> bool {
    ret.set(0);
    let families = c_api::families();
    if c_api::replay_armed() == 0
        || !STATE.armed.is_set()
        || families & (FAMILY_MISSIONS | FAMILY_CONVERSATION) == 0
    {
        return false;
    }
    let answer =
        lua && families & FAMILY_CONVERSATION != 0 && find_conversation_kind(name) == u32::from(C_ANSWER);
    if !slot_may(lua, answer) {
        return false;
    }
    if lua { encode_conversation(name, frame) } else { encode_mission(name, frame, ret) }
}

/// The guard's dispatch (uiguard_claim_by) for a claimed entry: its name and kind into encode_call (uimis_claim).
pub fn encode_claimed(index: u32, frame: Address, ret: Word<u64>) -> bool {
    encode_call(c_api::entry_name(index), c_api::entry_is_lua(index) != 0, frame, ret)
}

/// A Lua call's first number argument through the reader set at arming; `absent` when there is no Lua state or
/// no reader.
fn lua_number(frame: Address, absent: f64) -> f64 {
    c_api::read_lua_number(c_api::guard_arg(frame, 0)).unwrap_or(absent)
}

/// A conversation global or the answer, as an event of op 0x49.
fn encode_conversation(name: CText, frame: Address) -> bool {
    let families = c_api::families();
    let k = if families & FAMILY_CONVERSATION != 0 { find_conversation_kind(name) } else { 0 };
    if k == 0 {
        return false;
    }
    let mut data = [0u8; EVENT_MAX];
    let mut n = 0usize;
    data[n] = k as u8;
    n += 1;
    // The answer carries the notification's sequence: an interaction ID is this client's own.
    if k == u32::from(C_ANSWER) {
        // Without conversation owners the conversation that follows is MD's player's: slot 1 only.
        if c_api::capture_slot() != 1 && c_api::conversation_owners() == 0 {
            c_api::note_refusal(name, CText::of(c"slot"));
            return false;
        }
        let id = lua_number(frame, 0.0);
        let seq = if (1.0..=2_147_483_647.0).contains(&id) && math::floor(id) == id {
            f64::from(c_api::interaction_seq(float::to_i32_c(id)))
        } else {
            0.0
        };
        if seq.is_nan() || seq < 1.0 {
            // Not a question: a mission offer's interaction (the target monitor's click) travels as its offer cue
            if (1.0..=2_147_483_647.0).contains(&id) && math::floor(id) == id {
                let offer = encode_offer(name, float::to_i32_c(id));
                if offer != Offer::Not {
                    return offer == Offer::Pushed;
                }
            }
            bump(&STATE.counts.unmapped);
            c_api::note_refusal(name, CText::of(c"not_a_question"));
            return false;
        }
        n = put_number(&mut data, n, seq);
        let mut question = [0u8; REF];
        question[..8].copy_from_slice(&float::to_u64_c(seq).to_le_bytes());
        question[8..].copy_from_slice(&QUESTION.to_le_bytes());
        if !send(OP_CONVERSATION, &data[..n], Some(&question)) {
            return false;
        }
        bump(&STATE.counts.answers);
        write_row(OP_CONVERSATION, k, float::to_u64_c(seq));
        return true;
    }
    // The button, in the core codec's form: count 1, the number tag, the double's bytes.
    if k == u32::from(C_SELECT) {
        let button = lua_number(frame, -1.0);
        if !(0.0..=255.0).contains(&button) || math::floor(button) != button {
            bump(&STATE.counts.unmapped);
            c_api::note_refusal(name, CText::of(c"argument"));
            return false;
        }
        n = put_number(&mut data, n, button);
    } else {
        data[n] = 0;
        n += 1;
    }
    if !send(OP_CONVERSATION, &data[..n], None) {
        return false;
    }
    bump(&STATE.counts.conv_captured[k as usize]);
    write_row(OP_CONVERSATION, k, 0);
    true
}

/// One number in the codec's form at `n` (count 1, the number tag, the double's 8 bytes): the new length.
fn put_number(data: &mut [u8; EVENT_MAX], n: usize, value: f64) -> usize {
    data[n] = CODEC_ONE;
    data[n + 1] = CODEC_NUMBER;
    data[n + 2..n + 10].copy_from_slice(&value.to_ne_bytes());
    n + 10
}

/// Whether `slot` may act on mission `id` of export kind `k` when `owner` owns `id` (0 = unowned).
/// `StopBriefing` stays allowed so a briefing opened on an offer claimed mid-briefing can still close cleanly.
pub(crate) fn mission_allowed_for_slot(k: u8, id: u64, slot: u32, owner: u32) -> bool {
    id == 0 || k == BRIEFING_STOP || owner == 0 || owner == slot
}

/// A mission export, as an event of op 0x48: which export, the cue as a reference, the briefing's arguments.
fn encode_mission(name: CText, frame: Address, ret: Word<u64>) -> bool {
    let k = if c_api::families() & FAMILY_MISSIONS != 0 { find_mission_kind(name) } else { 0 };
    if k == 0 {
        return false;
    }
    if k == u32::from(PERSON) {
        return persons_hand::capture(name, frame);
    }
    let id = c_api::guard_arg(frame, 0);
    let mut named = None;
    let mut data = [0u8; EVENT_MAX];
    let mut n = 0usize;
    data[n] = k as u8;
    n += 1;
    // SetActiveMission(0), no active mission, travels as a reference of zeros.
    if k == u32::from(ACTIVE) && id == 0 {
        data[n..n + REF].fill(0);
        n += REF;
    } else {
        let mut reference = [0u8; REF];
        if !encode_reference(&mut reference, id) {
            bump(&STATE.counts.unmapped);
            c_api::note_refusal(name, CText::of(c"unmapped"));
            return false;
        }
        data[n..n + REF].copy_from_slice(&reference);
        n += REF;
        named = Some(reference);
    }
    // Another player's mission cue stays theirs; StopBriefing stays allowed so an open briefing can close.
    if c_api::missions_per_player() != 0 && id != 0 && k != u32::from(BRIEFING_STOP) {
        let owner = c_api::mission_owner(id);
        if !mission_allowed_for_slot(k as u8, id, c_api::capture_slot(), owner) {
            c_api::note_refusal(name, CText::of(c"owner"));
            return false;
        }
    }
    if k == u32::from(BRIEFING_START) {
        let texture = c_api::texture_text(c_api::guard_arg(frame, 1));
        let Some(texture) = texture.filter(|texture| texture.len() <= TEXTURE_MAX) else {
            c_api::note_refusal(name, CText::of(c"texture"));
            return false;
        };
        data[n] = u8::from(c_api::guard_arg(frame, 2) & 0xff != 0);
        data[n + 1] = texture.len() as u8;
        n += 2;
        data[n..n + texture.len()].copy_from_slice(texture);
        n += texture.len();
    } else if k == u32::from(BRIEFING_STOP) {
        data[n] = u8::from(c_api::guard_arg(frame, 1) & 0xff != 0);
        n += 1;
    }
    if !send(OP_MISSION, &data[..n], named.as_ref()) {
        return false;
    }
    bump(&STATE.counts.captured[k as usize]);
    write_row(OP_MISSION, k, id);
    if k == u32::from(ACTIVE) {
        ret.set(1); // the menus do not read it; the call took
    }
    true
}

/// A mission offer's interaction travels as its wire number and the offer cue's reference, the shape the apply's
/// check takes; a question's answer keeps its own shape.
#[cfg(test)]
mod offer_tests {
    use super::super::events_verify::offer_shape;
    use super::{C_ANSWER, C_OFFER, REF, offer_event};

    /// The offer's event is its number and the reference, and only that shape passes as an offer.
    #[test]
    fn offer_interaction_encodes_its_cue() {
        let reference: [u8; REF] = core::array::from_fn(|i| i as u8 + 1);
        let data = offer_event(&reference);
        assert_eq!(data[0], C_OFFER);
        assert_eq!(&data[1..], &reference);
        assert!(offer_shape(&data));
        assert!(!offer_shape(&data[..REF]));
        let mut answer = data;
        answer[0] = C_ANSWER;
        assert!(!offer_shape(&answer));
    }
}
