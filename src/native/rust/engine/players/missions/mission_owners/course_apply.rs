//! A course is one client's own: it takes the active place on its player's client only, the simulation's active
//! mission stays. So the two messages X4 raises with every change of that place, "gained" and "lost", never reach
//! the scripts of the missions there: they would run on one client. SIMULATION-AFFECTING. Frame thread.
use x4::Address;
use x4::data::{md_cue, md_event, mission_manager};

use super::active_apply::{active_put, cue_of_module, display, is_course, manager_now};
use super::c_api::{self, sample_into};
use super::slot1_active_apply::{frame_is_guidance, local_slot};
use super::state::{STATE, count};
use super::types::SLOTS_U32;

/// X4's message that a mission gained or lost the active place.
fn is_active_place(event: u32) -> bool {
    event == md_event::proposed::MISSION_ACTIVATED || event == md_event::proposed::MISSION_DEACTIVATED
}

/// Before a listener of a raised cue event is checked: whether it must not hear it. The listener holds the event it
/// is about to check. The Guidance script's own cues hear everything (mpp_course_silent).
pub fn course_silent(listener: Address) -> bool {
    if c_api::armed() == 0 || listener.is_null() {
        return false;
    }
    let Some(event) = listener.offset(md_cue::proposed::EVENT).read::<u32>() else {
        return false;
    };
    if !is_active_place(event) {
        return false;
    }
    let open = STATE.a1_open.get() != 0 && STATE.a1_guidance.get() != 0;
    if !(frame_is_guidance() || open) || cue_of_module(listener, b"Guidance") {
        return false;
    }
    count(&STATE.counts.course_unheard);
    true
}

/// Before `slot`'s replayed SetActiveMission, on every client: on the slot's own client a course ends first, by X4's own
/// script (it hears that it lost the place, as when X4 itself gives the place away). Then the manager holds slot 1's
/// simulation value on every client, and the call raises the same messages everywhere (mpp_course_end).
pub fn course_end(slot: u32) {
    if c_api::armed() == 0 || !(1..=SLOTS_U32).contains(&slot) || slot != local_slot() {
        return;
    }
    let s = slot as usize;
    if STATE.course.at(s) == 0 {
        return;
    }
    let m = c_api::mission_manager();
    if m.is_null() {
        return;
    }
    let course = display(m, slot);
    if course != STATE.active.at(s) && is_course(course) {
        count(&STATE.counts.course_ended);
        c_api::course_raise(c_api::mission_cue(course));
    }
    STATE.course.set_at(s, 0);
    let one = STATE.active.at(1);
    if slot == 1 && STATE.a1_known.get() != 0 && manager_now().is_some_and(|(_, now)| now != one) {
        active_put(m, one);
        STATE.a1_left.set(one);
        sample_into(m.offset(mission_manager::ACTIVE_ID), &STATE.a1_left);
    }
}

#[cfg(test)]
mod tests {
    use super::is_active_place;

    #[test]
    fn only_the_two_messages_of_the_active_place_are_withheld() {
        assert!(is_active_place(0x63c) && is_active_place(0x63d));
        // a cue was activated, a cue was signalled: every listener hears them
        assert!(!is_active_place(0x633) && !is_active_place(0x637) && !is_active_place(0));
    }
}
