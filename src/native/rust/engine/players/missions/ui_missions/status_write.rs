//! The texts other code compares: the receipt part UIMIS_1, the managers' row UI_MISSIONS_STATE and the status
//! row (tools parse its keys).
use x4::{Row, data};

use super::c_api::{self, FAMILY_CONVERSATION, FAMILY_MISSIONS};
use super::managers_read::{read_conversation, read_count, read_manager};
use super::names_find;
use super::sends_push;
use super::state::{STATE, count};
use super::types::{
    ABORT, ACTIVE, BRIEFING_START, BRIEFING_STOP, C_BACK, C_CANCEL, C_SELECT, C_UNSUSPEND, INTERACT,
};
use crate::perf::sector_owner::compared;
use crate::players::factions::{company_books, players_property};
use crate::players::slots::{pilot_places, ship_fittings, ship_health, ship_hold, ship_lost};

/// The mission manager, NULL when unreadable.
fn mission_manager() -> x4::Address {
    read_manager(data::mission_manager::global::INSTANCE.rva)
}

/// The offers' count, -1 when unreadable.
fn offers(manager: x4::Address) -> i32 {
    read_count(manager, data::mission_manager::OFFERS, data::mission_offer::proposed::SIZE)
}

/// The receipt part: "UIMIS_1:", with missions the offers "o<n>", with conversation "/c<state>.<current>"; 0 when
/// any part does not fit (uimis_frame_text). X4's one conversation is player 1's: where one PC works out that player's place
/// (`compared`) somebody may speak on that PC alone, and "/cown" stands there.
pub fn write_frame_text(out: &mut [u8]) -> i32 {
    let mut n = {
        let mut part = Row::begin(out);
        part.append_text("UIMIS_1:");
        part.length()
    };
    if n < 0 || n as usize >= out.len() {
        return 0;
    }
    if c_api::families() & FAMILY_MISSIONS != 0 {
        let offers = offers(mission_manager());
        let room = out.len() - n as usize;
        let more = {
            let mut part = Row::begin(&mut out[n as usize..]);
            part.append_text("o").append_int(offers);
            part.length()
        };
        if more < 0 || more as usize >= room {
            return 0;
        }
        n += more;
    }
    if c_api::families() & FAMILY_CONVERSATION != 0 {
        let (mut state, mut current) = (-1, 0);
        read_conversation(&mut state, &mut current);
        let room = out.len() - n as usize;
        let more = {
            let mut part = Row::begin(&mut out[n as usize..]);
            if compared::is_apart(1) {
                part.append_text("/cown");
            } else {
                part.append_text("/c").append_int(state).append_text(".").append_int(current);
            }
            part.length()
        };
        if more < 0 || more as usize >= room {
            return 0;
        }
        n += more;
    }
    n
}

/// What a person and the live test compare (not hashed): missions, offers, the conversation manager
/// (uimis_state_text; status_end's answer).
pub fn write_state(row: &mut Row<'_>) -> i32 {
    let manager = mission_manager();
    let (mut state, mut current) = (-1, 0);
    read_conversation(&mut state, &mut current);
    row.int(
        "missions",
        read_count(manager, data::mission_manager::MISSIONS, data::mission_entry::proposed::SIZE),
    );
    row.int("offers", offers(manager));
    row.key("conversation").append_int(state).append_text(".").append_int(current);
    row.end()
}

/// The status row; tools parse its keys (uimis_status; status_end's answer).
pub fn write_status(row: &mut Row<'_>) -> i32 {
    let counts = &STATE.counts;
    row.text("ui_missions", if STATE.armed.is_set() { "armed" } else { "off" });
    row.ctext("why", STATE.why.get());
    row.hex("families", c_api::families() & (FAMILY_MISSIONS | FAMILY_CONVERSATION));
    row.key("captured");
    let missions = [ABORT, ACTIVE, INTERACT, BRIEFING_START, BRIEFING_STOP];
    for (i, k) in missions.into_iter().enumerate() {
        if i != 0 {
            row.append_text("/");
        }
        row.append_i64(count(&counts.captured[usize::from(k)]));
    }
    row.key("conversation");
    let conversation = [C_CANCEL, C_UNSUSPEND, C_SELECT, C_BACK];
    for (i, k) in conversation.into_iter().enumerate() {
        if i != 0 {
            row.append_text("/");
        }
        row.append_i64(count(&counts.conv_captured[usize::from(k)]));
    }
    row.i64("applied", count(&counts.applied));
    row.i64("gone", count(&counts.gone));
    row.i64("unmapped", count(&counts.unmapped));
    row.i64("lost", count(&counts.rows_lost));
    // native_gate_offer_monitor: the target monitor's offer clicks that travelled, or off
    if STATE.offer_monitor.get() != 0 {
        row.i64("offer_talks", count(&counts.offer_talks));
    } else {
        row.text("offer_talks", "off");
    }
    // people handed over for a mission: this PC's player's calls sent, everybody's run here
    row.key("persons")
        .append_i64(count(&counts.persons_sent))
        .append_text("/")
        .append_i64(count(&counts.persons_applied));
    // dynamic sector loading: this PC's questions, its actions sent after the answers, its actions refused
    if names_find::on() {
        let [asked, sent, refused] = sends_push::counts();
        row.key("asks")
            .append_u64(asked)
            .append_text("/")
            .append_u64(sent)
            .append_text("/")
            .append_u64(refused);
    }
    company_books::fields(row);
    players_property::fields(row);
    pilot_places::fields(row);
    ship_health::fields(row);
    ship_hold::fields(row);
    ship_fittings::fields(row);
    ship_lost::fields(row);
    row.end()
}
