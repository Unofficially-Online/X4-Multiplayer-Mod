//! Arming (gate.ui_missions, after gate.ui_replay and gate.ui_guard): the pins, the guard and its groups, the
//! families' guard entries claimed, the exports taken from the image; and the replay's fail-closed first pass.
use x4::data::mission;
use x4::{CText, Row};

use super::c_api::{self, FAMILY_CONVERSATION, FAMILY_MISSIONS, GROUP_CONVERSATION, GROUP_MISSIONS};
use super::kinds_find::{find_conversation_kind, find_mission_kind};
use super::persons_hand;
use super::pins_verify::verify_pins;
use super::sends_push;
use super::state::STATE;
use super::types::{ABORT, KINDS, LuaNumberFn};

/// The exports by wire number, in the order of the C table (entry 0 unused).
static EXPORTS: [Option<&x4::facts::Function>; KINDS] = [
    None,
    Some(&mission::proposed::pin::ABORT),
    Some(&mission::proposed::function::SET_ACTIVE),
    Some(&mission::proposed::pin::BRIEFING_INTERACT_BUTTON_CLICKED),
    Some(&mission::proposed::function::START_BRIEFING),
    Some(&mission::proposed::function::STOP_BRIEFING),
];

/// At the replay's first pass, fail closed: the guard armed with the families' groups, so the calls the capture
/// does not take are refused; false and `why` otherwise (uimis_ready).
pub fn verify_ready() -> bool {
    let families = c_api::families();
    if families & (FAMILY_MISSIONS | FAMILY_CONVERSATION) == 0 {
        return true;
    }
    if !STATE.armed.is_set() {
        STATE.why.set(CText::of(c"ui_missions_not_armed"));
        return false;
    }
    if c_api::guard_armed() == 0 {
        STATE.why.set(CText::of(c"ui_missions_need_guard"));
        return false;
    }
    let groups = c_api::guard_groups();
    if (families & FAMILY_MISSIONS != 0 && (groups >> GROUP_MISSIONS) & 1 == 0)
        || (families & FAMILY_CONVERSATION != 0 && (groups >> GROUP_CONVERSATION) & 1 == 0)
    {
        STATE.why.set(CText::of(c"ui_missions_need_guard_group"));
        return false;
    }
    true
}

/// The exports' addresses in the image, unless a test set stand-ins (uimis_use_image).
fn use_image() {
    for (k, export) in EXPORTS.iter().enumerate().skip(1) {
        STATE.functions.set_at(k, export.map(|function| function.as_c_fn()));
    }
    persons_hand::use_image();
}

/// Claims the families' entries (six exports, four conversation functions): false and `why` when another
/// family holds one, then nothing is claimed (uimis_claim_entries).
pub fn arm_entries() -> bool {
    c_api::unclaim();
    let mut i = 0;
    while i < c_api::guard_count() && i < c_api::guard_max() {
        let families = c_api::families();
        let name = c_api::entry_name(i);
        let ours = if c_api::entry_is_lua(i) != 0 {
            families & FAMILY_CONVERSATION != 0 && find_conversation_kind(name) != 0
        } else {
            families & FAMILY_MISSIONS != 0 && find_mission_kind(name) != 0
        };
        if ours && c_api::claim(i) == 0 {
            let why = c_api::claim_why();
            STATE.claim_why_text.with_mut(|text| {
                Row::begin(text)
                    .append_text("ui_missions_")
                    .append_ctext(why)
                    .append_text(":")
                    .append_ctext(name);
            });
            STATE.why.set(c_api::claim_why_text());
            c_api::unclaim();
            return false;
        }
        i += 1;
    }
    true
}

/// Checks the pins, the guard and its groups, and claims the entries: true, or false and `why` (uimis_arm).
pub fn arm(number: Option<LuaNumberFn>) -> bool {
    if c_api::replay_armed() == 0 || c_api::families() & (FAMILY_MISSIONS | FAMILY_CONVERSATION) == 0 {
        STATE.why.set(CText::of(c"needs_family"));
        return false;
    }
    if !verify_pins() {
        let failed = c_api::pin_failed();
        STATE.pin_why_text.with_mut(|text| {
            Row::begin(text).append_text("pins_ui_missions:").append_hex(failed);
        });
        STATE.why.set(c_api::pin_why_text());
        return false;
    }
    STATE.lua_number.set(number);
    STATE.armed.set(true);
    STATE.why.set(CText::of(c"-"));
    if !verify_ready() || !arm_entries() {
        STATE.armed.set(false);
        return false;
    }
    if STATE.functions.at(usize::from(ABORT)).is_none() {
        use_image();
    }
    STATE.row_tail.set(0);
    STATE.row_head.set(0);
    sends_push::forget();
    true
}
