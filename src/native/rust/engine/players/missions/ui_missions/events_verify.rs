//! Validation of an event of op 0x48 or 0x49: the slot, the family and the exact length, at capture and apply.
use core::ffi::CStr;

use super::c_api::{self, FAMILY_CONVERSATION, FAMILY_MISSIONS, OP_CONVERSATION, OP_MISSION};
use super::names_find;
use super::persons_hand;
use super::types::{
    ALONE, ASK, ASK_HANDOVER, ASK_OFFER, ASK_PERSON, ASK_TALK, BRIEFING_START, BRIEFING_STOP, C_ANSWER,
    C_HIRE_MONEY, C_OFFER, C_SKIPLINE, CONTENT, CONV_GLOBALS, HAVE, KINDS, OBJECTS, PERSON, REF, TEXTURE_MAX,
    is_question,
};
use crate::players::factions::players_property;
use crate::players::slots::{pilot_places, ship_fittings, ship_health, ship_hold, ship_lost};

/// A mission event's length from its kind and arguments, 0 when it cannot be one (uimis_mission_length).
pub fn verify_mission_length(data: &[u8]) -> u32 {
    if data.first() == Some(&PERSON) {
        return persons_hand::BYTES as u32;
    }
    if data.is_empty() || data[0] == 0 || usize::from(data[0]) >= KINDS {
        return 0;
    }
    let n = data.len();
    let mut at = 1 + REF;
    if data[0] == BRIEFING_START {
        if n < at + 2 || data[at] > 1 || usize::from(data[at + 1]) > TEXTURE_MAX {
            return 0;
        }
        at += 2 + usize::from(data[at + 1]);
    } else if data[0] == BRIEFING_STOP {
        if n < at + 1 || data[at] > 1 {
            return 0;
        }
        at += 1;
    }
    at as u32
}

/// A mission offer's interaction: its wire number and the offer cue's reference, nothing more (uimis_offer_shape).
pub fn offer_shape(data: &[u8]) -> bool {
    data.len() == 1 + REF && data[0] == C_OFFER
}

/// A question who has a mission, or an answer to one (asks_run): the exact shape.
fn question_shape(data: &[u8]) -> bool {
    match data.first() {
        Some(&(ASK | ASK_TALK | ASK_PERSON)) => data.len() == 2 + REF,
        Some(&ASK_OFFER) => data.len() == 2 + REF + CONTENT,
        Some(&ASK_HANDOVER) => {
            let named = data.len().saturating_sub(2 + REF);
            named == persons_hand::NAMED || (1..=OBJECTS).any(|n| named == n * REF)
        }
        Some(&HAVE) => {
            data.len() == 4 && (1..=c_api::PLAYER_SLOTS).contains(&u32::from(data[1])) && data[3] <= ALONE
        }
        _ => false,
    }
}

/// Ok when `slot` may send this event of op 0x48 or 0x49 as it is; else the reason (uimis_event_ok).
/// Slots 2+ send conversation events, an offer's interaction among them, only with conversation owners.
pub fn verify_event(slot: u32, op: u32, data: &[u8]) -> Result<(), &'static CStr> {
    let families = c_api::families();
    let n = data.len();
    if op == OP_MISSION && names_find::on() && is_question(data) {
        return if question_shape(data) { Ok(()) } else { Err(c"ui_missions") };
    }
    if op == OP_MISSION && players_property::is_ours(data) {
        return if players_property::is_valid(slot, data) { Ok(()) } else { Err(c"players_property") };
    }
    if op == OP_MISSION && pilot_places::is_ours(data) {
        return if pilot_places::is_valid(slot, data) { Ok(()) } else { Err(c"pilot_places") };
    }
    if op == OP_MISSION && ship_health::is_ours(data) {
        return if ship_health::is_valid(slot, data) { Ok(()) } else { Err(c"ship_health") };
    }
    if op == OP_MISSION && ship_hold::is_ours(data) {
        return if ship_hold::is_valid(slot, data) { Ok(()) } else { Err(c"ship_hold") };
    }
    if op == OP_MISSION && ship_fittings::is_ours(data) {
        return if ship_fittings::is_valid(slot, data) { Ok(()) } else { Err(c"ship_fittings") };
    }
    if op == OP_MISSION && ship_lost::is_ours(data) {
        return if ship_lost::is_valid(slot, data) { Ok(()) } else { Err(c"ship_lost") };
    }
    if op == OP_MISSION {
        if families & FAMILY_MISSIONS == 0
            || (slot != 1 && c_api::missions_per_player() == 0)
            || verify_mission_length(data) as usize != n
        {
            return Err(c"ui_missions");
        }
        return Ok(());
    }
    if op == OP_CONVERSATION {
        let refused = families & FAMILY_CONVERSATION == 0
            || (slot != 1 && c_api::conversation_owners() == 0)
            || n < 2
            || data[0] == 0
            || (u32::from(data[0]) > CONV_GLOBALS
                && !matches!(data[0], C_HIRE_MONEY | C_ANSWER | C_SKIPLINE | C_OFFER))
            || (data[0] == C_SKIPLINE && data != [C_SKIPLINE, 0])
            || (data[0] == C_OFFER && !offer_shape(data))
            || (data[0] == C_ANSWER
                && ((slot != 1 && c_api::conversation_owners() == 0)
                    || n != 11
                    || data[1] != 1
                    || data[2] != 3));
        if refused {
            return Err(c"ui_conversation");
        }
        return Ok(());
    }
    Err(c"ui_op")
}

#[cfg(test)]
mod question_tests {
    use super::super::asks_run::answer;
    use super::super::types::YES;
    use super::{
        ALONE, ASK, ASK_OFFER, ASK_PERSON, ASK_TALK, CONTENT, REF, question_shape, verify_mission_length,
    };

    /// A question and an answer pass in their exact shape only, and neither is ever taken for a mission call.
    #[test]
    fn a_question_has_one_shape() {
        let mut ask = [0u8; 2 + REF];
        ask[0] = ASK;
        assert!(question_shape(&ask));
        assert!(!question_shape(&ask[..1 + REF]));
        assert_eq!(verify_mission_length(&ask), 0);
        ask[0] = ASK_TALK;
        assert!(question_shape(&ask) && verify_mission_length(&ask) == 0);
        ask[0] = ASK_PERSON;
        assert!(question_shape(&ask) && verify_mission_length(&ask) == 0);
        ask[0] = ASK_OFFER;
        assert!(!question_shape(&ask));
        let mut accept = [0u8; 2 + REF + CONTENT];
        accept[0] = ASK_OFFER;
        assert!(question_shape(&accept) && verify_mission_length(&accept) == 0);
        let mut have = answer(2, 9, YES);
        assert!(question_shape(&have));
        assert_eq!(verify_mission_length(&have), 0);
        assert!(question_shape(&answer(2, 9, ALONE)) && !question_shape(&answer(2, 9, ALONE + 1)));
        have[1] = 9;
        assert!(!question_shape(&have));
        assert!(!question_shape(&[]));
    }
}
