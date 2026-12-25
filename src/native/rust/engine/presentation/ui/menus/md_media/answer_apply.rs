//! The apply of a captured answer, every client at one tick: the question of notification `seq` (questions_name) is answered as
//! the UI's call does (X4's raise of the interaction).
use core::sync::atomic::Ordering::SeqCst;

use x4::Address;
use x4::data::notification_manager;
use x4::image;

use super::c_api;
use super::pictures_find::{live, valid};
use super::questions_find::interaction_id;
use super::questions_name;
use super::state::STATE;
use super::types::Picture;

/// A scope refusal returns -1 without raising the event or consuming the question (C: mdv_answer_as).
pub fn answer(seq: u32, slot: u32) -> i32 {
    if !live() || seq == 0 || !c_api::has_raise() {
        return 0;
    }
    let notes =
        image::address_in(STATE.base.get(), notification_manager::global::INSTANCE.rva).read::<Address>();
    let Some(notes) = notes.filter(|notes| !notes.is_null()) else {
        return 0;
    };
    if let Some(picture) = questions_name::find(seq) {
        let id = valid(picture).map_or(0, interaction_id);
        let scope = Picture::answer_scope(u32::from(picture.scope.get()), c_api::player_slots());
        let result = picture.take_answer(id, || {
            if scope != 0 && scope != slot {
                STATE.answers_foreign.fetch_add(1, SeqCst);
            }
            scope == 0 || c_api::enter_answer(scope) != 0
        });
        if result < 0 {
            STATE.answers_refused.fetch_add(1, SeqCst);
            return -1;
        }
        if result == 1 {
            c_api::raise(notes, id);
            if scope != 0 {
                c_api::leave_answer(scope);
                STATE.answers_scoped.fetch_add(1, SeqCst);
            }
            STATE.answers.fetch_add(1, SeqCst);
            return 1;
        }
    }
    STATE.answers_gone.fetch_add(1, SeqCst);
    0
}
