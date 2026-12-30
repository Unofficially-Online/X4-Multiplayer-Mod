//! The FIRST_PERSON context edge: X4's callback in the input object's context vector is ours; a client's own edge
//! runs the input side only and is recorded for slot 1, the replay runs X4's callback on every PC.
use x4::data::input;

use super::ids_resolve::id;
use super::posts_resolve::{in_chair, seated_off_controls};
use super::state::{STATE, count};
use super::types::{FootState, ReplayId, kind};
use super::{c_api, fail_async, input_object};

/// The input object's byte of this client's own FIRST_PERSON context.
fn context_flag(input_of: x4::Address) -> x4::Address {
    input_of.offset(input::proposed::FIRST_PERSON_CONTEXT)
}

/// This client's own edge, from the context vector (X4 calls every entry, frame thread): the input side only;
/// slot 1's client records it (pfoot_context).
pub fn context(context_id: i32, active: u8) {
    if context_id != input::proposed::CONTEXT_FIRST_PERSON as i32 {
        return; // X4's callback handles FIRST_PERSON only
    }
    if !STATE.armed.is_set() || c_api::is_live() == 0 {
        c_api::context_original(context_id, active);
        return;
    }
    let Some(input_of) = input_object() else {
        fail_async(c"foot_input");
        return;
    };
    // X4 calls every entry of the vector (two or more): the first call of an edge acts.
    let on = active != 0;
    if STATE.local_fp.get() == i32::from(on) {
        return;
    }
    context_flag(input_of).store_plain::<u8>(u8::from(on));
    STATE.local_fp.set(i32::from(on));
    count(&STATE.edges_local);
    if c_api::capturing() != 0
        && c_api::capture_slot() == 1
        && c_api::record_event(kind::SPACE, input::proposed::CONTEXT_FIRST_PERSON, u32::from(on)) != 0
    {
        count(&STATE.edges_recorded);
    }
}

/// Slot 1's edge on every client at the apply tick: X4's callback, this client's own context byte kept
/// (pfoot_context_replay).
pub fn context_replay(active: u8, tick: u64) {
    let input_of = input_object();
    let keep = input_of.map_or(0, |input_of| context_flag(input_of).load_plain::<u8>());
    c_api::context_original(input::proposed::CONTEXT_FIRST_PERSON as i32, active);
    if let Some(input_of) = input_of {
        context_flag(input_of).store_plain::<u8>(keep);
    }
    STATE.on.set(active != 0);
    STATE.transition_tick.set(tick);
    count(&STATE.edges_replayed);
}

/// Every replayed event of slot 1 passes here after it ran (pfoot_note_replay).
pub fn note_replay(kind_of: u32, id_of: u32, tick: u64) {
    if !STATE.armed.is_set() {
        return;
    }
    if kind_of == kind::ACTION && id_of == input::proposed::ACTION_GET_UP {
        count(&STATE.getups_replayed);
        if STATE.state.get() == FootState::SEATED || seated_off_controls() {
            if STATE.state.get() == FootState::POST {
                count(&STATE.post_leaves);
            }
            STATE.state.set(FootState::LEAVING);
            STATE.leave_tick.set(tick);
            STATE.transition_tick.set(tick);
        } else if in_chair() {
            // It stays walking: X4 stands it up a moment later.
            count(&STATE.chair_leaves);
            STATE.transition_tick.set(tick);
        }
    }
    if kind_of == kind::RANGE && id(kind_of, id_of as i32) == ReplayId::SPLIT {
        count(&STATE.split_replayed);
    }
}
