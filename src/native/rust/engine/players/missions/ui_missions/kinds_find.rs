//! A guard entry's wire number from its name: a mission export's, or a conversation global's (the four without
//! components, and the answer to a question).
use x4::CText;

use super::c_api;
use super::persons_hand;
use super::types::{C_ANSWER, C_CANCEL, CONV_KINDS, KINDS, PERSON};

/// C's `!strcmp(a, b)`: both must be texts (C faults on NULL).
fn same(a: CText, b: CText) -> bool {
    a.bytes().expect("ui_missions name") == b.bytes().expect("ui_missions table name")
}

/// The mission export's wire number of `name`, 0 when it is none of the five and does not hand a person over
/// (uimis_kind_of).
pub fn find_mission_kind(name: CText) -> u32 {
    if same(name, CText::of(persons_hand::NAME)) {
        return u32::from(PERSON);
    }
    (1..KINDS as u32).find(|&k| same(name, c_api::export_name(k as u8))).unwrap_or(0)
}

/// A conversation entry's wire number: the four globals without components, and the answer; 0 others
/// (uimis_conv_kind_of).
pub fn find_conversation_kind(name: CText) -> u32 {
    if let Some(k) =
        (u32::from(C_CANCEL)..CONV_KINDS as u32).find(|&k| same(name, c_api::conversation_name(k as u8)))
    {
        return k; // the four without components
    }
    if same(name, CText::of(c"RaisePlayerInteractionEvent")) {
        return u32::from(C_ANSWER); // the answer to a notification's question
    }
    0
}
