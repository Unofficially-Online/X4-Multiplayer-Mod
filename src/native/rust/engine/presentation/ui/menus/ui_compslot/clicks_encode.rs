//! What a peeked click becomes: refused, the slot's own seat, or a UICS_OP event; and the clicks that stay on this
//! client (a transporter terminal's menu, the scan's start, a control panel's question, a person to talk to).
use x4::c::Word;
use x4::guard::{self, Filter};
use x4::{Address, CText, data};

use super::c_api::{self, REF, SEAT_CLICK, SLOTS, SlotArg};
use super::classes_read::{
    CLASS_COMM, CLASS_CONTROL, CLASS_PERSON, CLASS_SCAN, CLASS_TRANSPORT, CLASS_TRANSPORTER, action_class,
    name, slot_performs, verdict,
};
use super::seats_resolve::{
    other_slot_seat, post_aboard_ok, seat_carried, seat_note, seat_term, slot_airlock,
};
use super::state::{STATE, bump};
use super::types::NAME_MAX;

/// Refused: 0 where the guard's group is armed (the guard writes its row), else 1; `ret` 0 (uics_refuse).
pub fn refuse(index: u32, ret: Word<u64>) -> i32 {
    bump(&STATE.counts.refused);
    ret.set(0);
    if index < c_api::guard_count() && c_api::guard_selected(index) != 0 { 0 } else { 1 }
}

/// Slot k's click on its own seat into its stock record: GET_UP marked as the seat's, the seat's control position
/// plus one above the low byte (0: the pilot's seat; with sector loading on that seat as this PC has it,
/// c_kept_seat.h). `carried`: a seat of the ship that carries the slot's own (uics_seat_record).
pub fn seat_record(carried: bool) -> bool {
    seat_record_at(STATE.call.seen_position.get(), false, carried)
}

/// Only native input replaces a previously recorded seat. A plain get-up key is a different action.
fn seat_intent(seat: u32, fallback: bool, present: bool) -> Option<u32> {
    if present && fallback { None } else { Some(SEAT_CLICK | (seat << 8)) }
}

/// Combine the native action and the crosshair fallback into one event in either arrival order.
pub fn seat_record_at(position: i32, fallback: bool, carried: bool) -> bool {
    if c_api::native_live() == 0 {
        return false;
    }
    // in another ship: an event of its own
    match c_api::seat_walked(position, i32::from(fallback), i32::from(carried)) {
        0 => {}
        walked => return walked > 0,
    }
    let existing = (0..c_api::event_count()).find(|&i| c_api::is_seat(i) != 0);
    let word = c_api::seat_word(position, i32::from(carried));
    let Some(value) = seat_intent(word, fallback, existing.is_some()) else {
        return false;
    };
    if let Some(i) = existing {
        c_api::replace_seat(i, value);
        true
    } else {
        c_api::seat_click_record(value) != 0
    }
}

/// What a peeked action of this client's slot becomes: slot k's own seat its sit-down, an allowed class the event;
/// `ok` is the caller's answer for "done" (uics_capture).
#[allow(clippy::too_many_arguments)]
pub fn capture(
    index: u32,
    ret: Word<u64>,
    ok: u64,
    component_id: u64,
    name: &[u8],
    length: usize,
    action: u32,
    class: u32,
) -> i32 {
    STATE.call.last.set(class);
    if c_api::capture_slot() >= 2 && class == CLASS_CONTROL {
        let component = c_api::component_of(component_id);
        let term = seat_term(c_api::capture_slot(), class, component);
        if term.is_null() && seat_record(seat_carried(c_api::capture_slot(), component)) {
            c_api::guard_detail_clear();
            bump(&STATE.counts.seat_clicks);
            ret.set(ok);
            return 1;
        }
        seat_note(if term.is_null() { CText::of(c"record") } else { term }, c_api::capture_slot(), component);
        return refuse(index, ret); // no other verdict of this class for a slot 2..N
    }
    if verdict(c_api::capture_slot(), class) == 0 {
        return refuse(index, ret);
    }
    // Slot 1 on a seat of another player's ship: a secondary post while on foot is X4's own; the pilot's seat there
    // stays refused (it would adopt slot k's ship).
    if c_api::capture_slot() == 1
        && class == CLASS_CONTROL
        && other_slot_seat(c_api::component_of(component_id))
        && !post_aboard_ok()
    {
        bump(&STATE.counts.other_seats);
        return refuse(index, ret);
    }
    // A slot 2..N: its ship's airlock, or the transporter's command to a place.
    if c_api::capture_slot() >= 2
        && class != CLASS_TRANSPORT
        && !slot_performs(class)
        && !((super::parts_apply::is_part(class) || class == super::crate_open::CRATE)
            && c_api::own_walking() != 0)
        && !slot_airlock(c_api::capture_slot(), class, c_api::component_of(component_id))
    {
        return refuse(index, ret);
    }
    let action = c_api::seat_tell(class, action, c_api::component_of(component_id));
    if length == 0 || length > NAME_MAX || action > 255 {
        return refuse(index, ret);
    }
    let mut data = [0u8; REF + 1 + 4 + 1 + NAME_MAX];
    c_api::put_ref(&mut data, component_id);
    let mut n = REF;
    data[n] = action as u8;
    n += 1;
    data[n..n + 4].copy_from_slice(&class.to_le_bytes());
    n += 4;
    data[n] = length as u8;
    n += 1;
    data[n..n + length].copy_from_slice(&name[..length]);
    n += length;
    if c_api::push(&data[..n]) == 0 {
        return refuse(index, ret);
    }
    bump(&STATE.counts.captured);
    ret.set(ok);
    1
}

/// A transporter terminal whose menu this client may open: slot 1's, or slot k's while it walks.
pub fn slot_terminal(k: u32, class: u32, component: Address) -> bool {
    if class != CLASS_TRANSPORTER || component.is_null() {
        return false;
    }
    if k == 1 {
        return true;
    }
    (2..=SLOTS).contains(&k) && c_api::own_walking() != 0
}

/// An action this client's UI runs as X4's own, with no event: the scan's start (uics_local_scan).
pub fn local_scan(k: u32, class: u32) -> bool {
    class == CLASS_SCAN && (1..=SLOTS).contains(&k)
}

/// This client's slot may use a station's control panel: slot 1, or a slot 2..N while it walks (uics_hack_may).
pub fn hack_may(k: u32) -> bool {
    k == 1 || ((2..=SLOTS).contains(&k) && c_api::own_walking() != 0)
}

/// The panel's type is a hack, whose execute only opens the question; false unpinned, unreadable or no hack
/// (uics_panel_ishack). `connection` is a NUL-terminated name of ours.
fn panel_ishack(component: u64, connection: &[u8]) -> bool {
    let mut info = [0u64; data::control_panel_info::proposed::SIZE as usize / 8];
    let slot = SlotArg::of(component, connection);
    if let Some(test) = STATE.seams.ishack.get() {
        return c_api::ishack_test(test, component, connection) != 0;
    }
    let Some(panel_info) = STATE.functions.panel_info.get() else { return false };
    if !STATE.arming.hack_pinned.is_set() || component == 0 {
        return false;
    }
    info.fill(0);
    if guard::catch(Filter::AccessViolation, || c_api::panel_info(panel_info, &mut info, &slot)).is_err() {
        bump(&STATE.counts.faults);
        return false;
    }
    info[data::control_panel_info::proposed::IS_HACK / 8].to_le_bytes()
        [data::control_panel_info::proposed::IS_HACK % 8]
        != 0
}

/// A control panel's action asked of this client: true the question (X4's own), false refused.
pub fn hack_question(component: u64, connection: Address) -> bool {
    let mut buffer = [0u8; NAME_MAX + 1];
    if hack_may(c_api::capture_slot())
        && name(connection, &mut buffer) != 0
        && panel_ishack(component, &buffer)
    {
        return true;
    }
    bump(&STATE.counts.hack_refused);
    false
}

/// A person clicked on foot, kept for the Lua core's frame; the last click of a frame counts (uics_talk_click).
pub fn talk_click(slot: u32, walking: bool, class: u32, action: Address, person: u64) -> bool {
    if class != CLASS_PERSON
        || person == 0
        || action.is_null()
        || !(slot == 1 || ((2..=SLOTS).contains(&slot) && walking))
    {
        return false;
    }
    let Some(inner) =
        action.offset(data::first_person_action::proposed::INNER_ACTION.offset).read::<Address>()
    else {
        return false;
    };
    if inner.is_null() || action_class(inner) != CLASS_COMM {
        return false;
    }
    STATE.talk.set(person);
    bump(&STATE.counts.talks);
    true
}

/// The person clicked since the last call, 0 none (uics_talk_take).
pub fn talk_take() -> u64 {
    let person = STATE.talk.get();
    STATE.talk.set(0);
    if person != 0 {
        bump(&STATE.counts.talks_taken);
    }
    person
}

#[cfg(test)]
/// Seat event priority under crosshair and native input.
mod seat_tests {
    use super::*;

    /// A native click updates a fallback, and the reverse order preserves the native click.
    #[test]
    fn native_position_survives_a_second_pick() {
        assert_eq!(seat_intent(0, true, false), Some(SEAT_CLICK));
        assert_eq!(seat_intent(7, true, true), None);
        assert_eq!(seat_intent(8, false, true), Some(SEAT_CLICK | (8 << 8)));
        assert_eq!(seat_intent(7, false, false), seat_intent(7, false, true));
    }
}

/// Validate the slot before looking up the walking flag. Only physical consoles require it.
fn may_open(k: u32, kind: i32, walking: impl FnOnce() -> bool) -> bool {
    (1..=SLOTS).contains(&k) && kind >= 0 && (k == 1 || kind == 0 || walking())
}

/// Workbench and console actions open this client's menu without posting an event.
pub fn local_workbench(k: u32, class: u32) -> bool {
    may_open(k, c_api::menu_kind(class), || c_api::own_walking() != 0)
}

#[cfg(test)]
/// No menu results from an unknown class or an invalid player number.
mod menu_tests {
    use super::{SLOTS, may_open};

    /// Trade and info work while seated. A guest at a bench must be walking.
    #[test]
    fn seated_actions_are_limited_to_map_menus() {
        assert!(!may_open(0, 0, || true));
        assert!(!may_open(SLOTS + 1, 0, || true));
        assert!(!may_open(1, -1, || true));
        assert!(may_open(1, 1, || false));
        assert!(may_open(2, 0, || false));
        assert!(!may_open(2, 1, || false));
        assert!(may_open(SLOTS, 1, || true));
    }
}
