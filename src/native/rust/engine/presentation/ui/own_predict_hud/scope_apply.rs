//! The display scope's enter: own_predict's displayed poses, render_display's follow, render_ahead's targets; and
//! our UI move (X4's UI controller entry on a client with no presentation), which closes the scope at its return.
use x4::data::ui_controller;
use x4::{Component, guard, image};

use super::c_api;
use super::scope_restore::leave;
use super::state::STATE;

/// X4's UI::CUIController::Move (its VBI handler entry): the controller.
pub type UiMove = extern "C" fn(Option<Component>);

/// 1 = the displayed poses are in place until the leave (C: ophud_enter_as). `force`: the diagnostic's own scope,
/// closed by its caller, also when not armed; otherwise only inside a UI entry of ours.
pub fn enter_as(force: bool) -> bool {
    if !force && !STATE.armed.is_set() {
        return false;
    }
    if !force && c_api::in_ui() == 0 {
        STATE.outside.bump();
        return false;
    }
    if STATE.open.is_set() {
        STATE.nested.bump();
        return false;
    }
    STATE.enters.bump();
    STATE.presented.set(c_api::present_enter_as(1));
    if STATE.presented.get() == 0 {
        return false;
    }
    STATE.followed.set(c_api::follow_enter(0));
    STATE.open.set(true);
    STATE.applied.bump();
    if c_api::more_enter_set() != 0 {
        // presentation/render/render_ahead.h: the target's drawn pose.
        c_api::more_enter();
    }
    if force && !STATE.armed.is_set() {
        STATE.forced.bump();
    }
    true
}

/// The scope inside a UI entry of ours (C: ophud_enter).
pub fn enter() -> bool {
    enter_as(false)
}

/// Our UI move: X4's own, inside the display scope; the scope closes also when X4's move faults (C: ophud_ui_move).
/// The step's word around it (determinism/random/frame_word.h): client 1's whole UI runs here.
pub extern "C" fn ui_move(controller: Option<Component>) {
    let original =
        image::address(ui_controller::function::MOVE.rva).as_c_fn::<UiMove>().expect("ui_controller move");
    STATE.ui_calls.bump();
    let word = c_api::frame_word_enter();
    c_api::set_in_ui(1);
    enter();
    guard::finally(
        || original(controller),
        || {
            leave();
            c_api::set_in_ui(0);
            c_api::frame_word_leave(word);
        },
    );
}
