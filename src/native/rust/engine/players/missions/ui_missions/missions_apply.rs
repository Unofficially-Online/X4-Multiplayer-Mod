//! The apply of a mission event on every PC: the cue resolved, the export called in the slot's scope, and what
//! ran written for the replay's record.
use x4::{CText, Row};

use super::c_api::{self, FAMILY_MISSIONS};
use super::calls_encode::mission_allowed_for_slot;
use super::events_verify::{verify_event, verify_mission_length};
use super::names_compute::Name;
use super::names_find;
use super::persons_hand::{self, Handover};
use super::references_resolve::{Resolved, resolve_reference};
use super::sends_push;
use super::state::{STATE, bump};
use super::types::{
    ABORT, ACTIVE, ASK_HANDOVER, ASK_OFFER, ASK_PERSON, ASK_TALK, BRIEFING_START, BRIEFING_STOP, HAVE, NO,
    REF, TEXTURE_BYTES, is_question,
};
use crate::players::factions::players_property;
use crate::players::slots::{pilot_places, ship_fittings, ship_health, ship_hold, ship_lost};

/// `what` holds exactly this text (C's `snprintf(what, capacity, "...")` of a literal).
fn write_what(what: &mut [u8], text: &str) {
    Row::begin(what).append_text(text);
}

/// A question who has a mission, or an answer to one, on every PC: it changes nothing in the world and is applied
/// everywhere alike, whatever this PC has.
fn apply_question(slot: u32, data: &[u8], what: &mut [u8]) {
    let mut row = Row::begin(what);
    if data[0] != HAVE {
        let name = Name::from_reference(data[2..2 + REF].try_into().expect("a question's shape is checked"));
        let talk = matches!(data[0], ASK_TALK | ASK_PERSON);
        let (id, have) = match data[0] {
            ASK_PERSON => sends_push::asked_person(slot, data[1], &data[2..]),
            // An offer without its person here is not to be accepted.
            ASK_OFFER if !STATE.offer_person.get() => {
                sends_push::give(slot, data[1], NO);
                (0, NO)
            }
            // An offer that holds something else here: every PC would play a mission of its own.
            ASK_OFFER if data[2 + REF..] != names_find::content(name).to_le_bytes() => {
                sends_push::give(slot, data[1], NO);
                row.append_text("other content ");
                (0, NO)
            }
            ASK_HANDOVER if !persons_hand::all_here(&data[2 + REF..]) => {
                sends_push::give(slot, data[1], NO);
                (0, NO)
            }
            _ => sends_push::asked(slot, data[1], name, talk),
        };
        row.append_text("Ask(")
            .append_hex_u64(name.key)
            .append_text(",")
            .append_uint(name.alike & 0xffff)
            .append_text("/")
            .append_uint(name.alike >> 16)
            .append_text(")=")
            .append_u64(id);
        if talk {
            row.append_text(" talk=").append_uint(u32::from(have));
        }
    } else {
        let (asker, have) = (u32::from(data[1]), data[3]);
        sends_push::answered(slot, asker, data[2], have);
        row.append_text("Have(").append_uint(asker).append_text(")=").append_uint(u32::from(have));
    }
}

/// One mission event, on every PC in the probe's frame: 1 and X4's answer in `what`; 0 and why nothing ran
/// (gone: the same everywhere); -1 stops (a reference that differs, a bad decode) (uimis_run).
pub fn apply_mission(slot: u32, data: &[u8], what: &mut [u8]) -> i32 {
    let mut id = 0u64;
    let mut resolved = Resolved::Same;
    write_what(what, "refused");
    if names_find::on() && is_question(data) {
        if verify_event(slot, c_api::OP_MISSION, data).is_err() {
            write_what(what, "decode");
            return -1;
        }
        apply_question(slot, data, what);
        return 1;
    }
    if players_property::is_ours(data) {
        // what a player's PC decided about its company's money and standings
        if c_api::families() & FAMILY_MISSIONS == 0
            || !players_property::apply(slot, data, &mut Row::begin(what))
        {
            write_what(what, "decode");
            return -1;
        }
        return 1;
    }
    if pilot_places::is_ours(data) {
        // where a player's PC has their ship
        if c_api::families() & FAMILY_MISSIONS == 0
            || !pilot_places::apply(c_api::capture_slot(), slot, data, &mut Row::begin(what))
        {
            write_what(what, "decode");
            return -1;
        }
        return 1;
    }
    if ship_health::is_ours(data) {
        // hull and shields of a player's ship
        if c_api::families() & FAMILY_MISSIONS == 0
            || !ship_health::apply(c_api::capture_slot(), slot, data, &mut Row::begin(what))
        {
            write_what(what, "decode");
            return -1;
        }
        return 1;
    }
    if ship_hold::is_ours(data) {
        // the wares in a player's ship, or a trade it did
        if c_api::families() & FAMILY_MISSIONS == 0
            || !ship_hold::apply(c_api::capture_slot(), slot, data, c_api::issued(), &mut Row::begin(what))
        {
            write_what(what, "decode");
            return -1;
        }
        return 1;
    }
    if ship_fittings::is_ours(data) {
        // what a player's ship is fitted with, who is aboard, what it carries for its weapons
        if c_api::families() & FAMILY_MISSIONS == 0
            || !ship_fittings::apply(c_api::capture_slot(), slot, data, &mut Row::begin(what))
        {
            write_what(what, "decode");
            return -1;
        }
        return 1;
    }
    if ship_lost::is_ours(data) {
        // a player's PC lost their ship or their spacesuit
        if c_api::families() & FAMILY_MISSIONS == 0
            || !ship_lost::apply(slot, data, c_api::issued(), &mut Row::begin(what))
        {
            write_what(what, "decode");
            return -1;
        }
        return 1;
    }
    if (slot != 1 && c_api::missions_per_player() == 0)
        || c_api::families() & FAMILY_MISSIONS == 0
        || verify_mission_length(data) as usize != data.len()
    {
        write_what(what, "decode");
        return -1;
    }
    let k = data[0];
    let mut reference = [0u8; REF];
    reference.copy_from_slice(&data[1..1 + REF]);
    let none = k == ACTIVE && reference == [0u8; REF];
    if !none {
        resolved = resolve_reference(&reference, &mut id);
    }
    if resolved == Resolved::Mismatch {
        write_what(what, "ref_mismatch");
        return -1;
    }
    let name = c_api::export_name(k);
    if resolved == Resolved::Gone {
        bump(&STATE.counts.gone);
        c_api::stale_bump();
        Row::begin(what).append_ctext(name).append_text(":gone");
        return 0;
    }
    // Another player's mission cue stays theirs; StopBriefing stays allowed so an open briefing can close.
    if c_api::missions_per_player() != 0 && !none && k != BRIEFING_STOP {
        let owner = c_api::mission_owner(id);
        if !mission_allowed_for_slot(k, id, slot, owner) {
            Row::begin(what).append_ctext(name).append_text(":owner");
            return 0;
        }
    }
    if refused_dead(k, slot, slot != 1 && c_api::slot_dead(slot) != 0) {
        Row::begin(what).append_ctext(name).append_text(":dead");
        return 0;
    }
    if let Some(call) = Handover::decode(data) {
        return persons_hand::apply(slot, &call, id, what);
    }
    let Some(function) = STATE.functions.at(usize::from(k)) else {
        write_what(what, "no_function");
        return -1;
    };
    let (mut a1, mut a2) = (0u64, 0u64);
    if k == BRIEFING_START {
        let at = 1 + REF;
        let length = usize::from(data[at + 1]);
        a2 = u64::from(data[at]);
        let name = briefing_texture(slot, c_api::local_slot(), &data[at + 2..at + 2 + length]);
        STATE.texture.with_mut(|texture| {
            texture[..name.len()].copy_from_slice(name);
            texture[name.len()] = 0;
        });
        a1 = c_api::texture_address();
    } else if k == BRIEFING_STOP {
        a1 = u64::from(data[1 + REF]);
    }
    // A click on a mission ends the clicking player's own course; a call of slot 1's runs on the mission every client
    // has as slot 1's active one, never on this client's course.
    if k == ACTIVE {
        c_api::course_end(slot);
    }
    let lent = slot == 1 && k == ABORT && c_api::one_enter() != 0;
    // Slot k's call in slot k's scope: MD's player is slot k's in what it reaches.
    if slot != 1 && c_api::call_enter(slot) == 0 {
        write_what(what, "mpp_scope");
        return -1;
    }
    let result = function(id, a1, a2);
    if lent {
        c_api::one_leave();
    }
    if slot != 1 && c_api::call_leave(slot) == 0 {
        write_what(what, "mpp_leave");
        return -1;
    }
    bump(&STATE.counts.applied);
    write_done(what, k, name, id, a1, a2, result);
    1
}

/// A dead player's click runs nowhere: their player has no ship and no zone for a mission's script to read. Dead
/// is the simulation's own state, so every PC answers alike. An open briefing may close.
fn refused_dead(k: u8, slot: u32, dead: bool) -> bool {
    dead && slot != 1 && k != BRIEFING_STOP
}

/// What ran: "Name(id)=answer", "Name(id,texture,flag)", "Name(id,flag)" or "Name(id)".
fn write_done(what: &mut [u8], k: u8, name: CText, id: u64, a1: u64, a2: u64, result: u64) {
    let mut row = Row::begin(what);
    row.append_ctext(name).append_text("(").append_u64(id);
    if k == ACTIVE {
        row.append_text(")=").append_uint((result & 0xff) as u32);
    } else if k == BRIEFING_START {
        let texture: [u8; TEXTURE_BYTES] = STATE.texture.load();
        row.append_text(",").append_chars(&texture).append_text(",").append_uint(a2 as u32).append_text(")");
    } else if k == BRIEFING_STOP {
        row.append_text(",").append_uint(a1 as u32).append_text(")");
    } else {
        row.append_text(")");
    }
}

/// Every client starts the same briefing. Only the opener uses the menu's render target.
fn briefing_texture(slot: u32, local: u32, name: &[u8]) -> &[u8] {
    if slot == local { name } else { br"x4lan\briefing\hidden" }
}

#[cfg(test)]
mod dead_tests {
    use super::super::types::{ABORT, ACTIVE, BRIEFING_START, BRIEFING_STOP, INTERACT};
    use super::refused_dead;

    /// Checks that a dead player's mission clicks run nowhere, but a briefing still closes, and that a living
    /// player's clicks and player 1's (whose death is X4's own) are untouched.
    #[test]
    fn a_dead_player_starts_nothing() {
        for slot in 2..=8 {
            for k in [ABORT, ACTIVE, INTERACT, BRIEFING_START] {
                assert!(refused_dead(k, slot, true));
                assert!(!refused_dead(k, slot, false));
            }
            assert!(!refused_dead(BRIEFING_STOP, slot, true));
        }
        assert!(!refused_dead(ABORT, 1, true));
    }
}

#[cfg(test)]
mod texture_tests {
    use super::super::calls_encode::mission_allowed_for_slot;
    use super::super::types::{ABORT, ACTIVE, BRIEFING_START, BRIEFING_STOP, INTERACT};
    use super::{TEXTURE_BYTES, briefing_texture};

    /// Checks that only the client that opened the briefing gets its texture.
    #[test]
    fn briefing_only_draws_on_the_opening_client() {
        let full = [b't'; TEXTURE_BYTES - 1];
        for slot in [1, 2, 3, 8] {
            for local in [1, 2, 3, 8] {
                let name = briefing_texture(slot, local, &full);
                if slot == local {
                    assert_eq!(name, &full);
                } else {
                    assert_eq!(name, br"x4lan\briefing\hidden");
                }
            }
        }
    }

    /// Checks that foreign-owned mission cues are rejected for abort/active/interact/start-briefing
    /// while unowned cues, own cues, SetActiveMission(0), and StopBriefing stay allowed.
    #[test]
    fn mission_ownership_rejects_foreign_actions_except_stop_briefing() {
        for k in [ABORT, ACTIVE, INTERACT, BRIEFING_START] {
            // Unowned or own cues are always allowed.
            assert!(mission_allowed_for_slot(k, 0x9001, 1, 0));
            assert!(mission_allowed_for_slot(k, 0x9001, 1, 1));
            assert!(mission_allowed_for_slot(k, 0x9001, 2, 0));
            assert!(mission_allowed_for_slot(k, 0x9001, 2, 2));
            // Foreign-owned cues are rejected for both host and guests.
            assert!(!mission_allowed_for_slot(k, 0x9001, 1, 2));
            assert!(!mission_allowed_for_slot(k, 0x9001, 2, 1));
            assert!(!mission_allowed_for_slot(k, 0x9001, 2, 3));
        }
        // SetActiveMission(0) clears the caller's active mission and stays allowed.
        assert!(mission_allowed_for_slot(ACTIVE, 0, 1, 2));
        assert!(mission_allowed_for_slot(ACTIVE, 0, 2, 1));
        // StopBriefing stays allowed so a briefing opened before another player claimed the offer can close.
        assert!(mission_allowed_for_slot(BRIEFING_STOP, 0x9001, 1, 2));
        assert!(mission_allowed_for_slot(BRIEFING_STOP, 0x9001, 2, 1));
    }
}
