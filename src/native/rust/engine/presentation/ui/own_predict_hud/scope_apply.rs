//! The display scope's enter: own_predict's displayed poses, render_display's follow, render_ahead's targets; and
//! our UI move (X4's UI controller entry on a client with no presentation), which closes the scope at its return.
use x4::data::ui_controller;
use x4::{Component, Flag, guard, image};

use super::c_api;
use super::scope_restore::leave_scope;
use super::state::STATE;

/// Set by `enter()` when Client 2's `pres_ui_move` entered `window::ui_entry()` (consumed at outer `leave()`).
static PRES_UI_ENTERED: Flag = Flag::new(false);

/// Consume `PRES_UI_ENTERED`, returning `true` once for the matching outer `pres_ui_move` leave.
pub(super) fn take_pres_ui_entered() -> bool {
    if !PRES_UI_ENTERED.is_set() {
        return false;
    }
    PRES_UI_ENTERED.set(false);
    true
}

/// Test helper: mark `PRES_UI_ENTERED` as set for `scope_restore` unit tests.
#[cfg(test)]
pub(super) fn mark_pres_ui_entered_for_test() {
    PRES_UI_ENTERED.set(true);
}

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
    // X4MP_PICTURE_WINDOW=3..=6: the display scopes have one owner; while the window's job holds them, no HUD scope.
    if !crate::perf::background::window::ui_scope_take() {
        return false;
    }
    STATE.enters.bump();
    STATE.presented.set(c_api::present_enter_as(1));
    if STATE.presented.get() == 0 {
        crate::perf::background::window::ui_scope_give();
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

/// The scope inside a UI entry of ours (C: ophud_enter), bridging Client 2's `pres_ui_move` into `window`.
pub fn enter() -> bool {
    if c_api::in_ui() != 0 && crate::presentation::render::render_rng::early::presenting_other() {
        super::scope_restore::reset_lua_leave();
        if crate::presentation::ui::replay::ui_replay::ui_thread::on_move_thread()
            && crate::presentation::render::render_display::step_frame()
        {
            crate::perf::step_breakdown::begin_ui();
        }
        crate::perf::background::window::ui_entry();
        PRES_UI_ENTERED.set(true);
    }
    enter_as(false)
}

/// Our UI move: X4's own, inside the display scope; the scope closes also when X4's move faults (C: ophud_ui_move).
/// The step's word around it (determinism/random/frame_word.h): client 1's whole UI runs here.
pub extern "C" fn ui_move(controller: Option<Component>) {
    let original =
        image::address(ui_controller::function::MOVE.rva).as_c_fn::<UiMove>().expect("ui_controller move");
    STATE.ui_calls.bump();
    let time_ui = crate::presentation::ui::replay::ui_replay::ui_thread::on_move_thread()
        && crate::presentation::render::render_display::step_frame();
    if time_ui {
        crate::perf::step_breakdown::begin_ui();
    }
    // X4MP_PICTURE_WINDOW: the window's job holds the same display scopes on a helper; it closes first (modes 3..=6:
    // it stays open: enter_as takes the scopes' one owner instead).
    crate::perf::background::window::ui_entry();
    let word = c_api::frame_word_enter();
    c_api::set_in_ui(1);
    enter_as(false);
    c_api::view_mark(c_api::local_slot()); // this client's company view (company vision's map)
    c_api::first_rooms(); // the rooms of a dock player 1 reached in another player's ship
    guard::finally(
        || original(controller),
        || {
            c_api::view_mark(0);
            leave_scope();
            c_api::set_in_ui(0);
            c_api::frame_word_leave(word);
            if time_ui {
                crate::perf::step_breakdown::end_ui();
            }
            // X4MP_PICTURE_WINDOW=2|5|6: the step's window opens here if deferred, after the display scope closed.
            crate::perf::background::window::ui_exit();
        },
    );
}
