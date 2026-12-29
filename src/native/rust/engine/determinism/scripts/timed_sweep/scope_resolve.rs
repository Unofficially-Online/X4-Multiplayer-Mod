//! Whose read a sweep is: a client's own scope or the simulation's (C: tsw_scope).
use x4::c::c_int;
use x4::os;

use super::c_api;
use super::state::STATE;
use super::types::{
    BY_CACHE, BY_CAMERA, BY_MAIN, BY_PRESENT, BY_RENDER, BY_SIMULATION, BY_UI, BY_VIEW, UI_CAMERA, UI_NONE,
    UI_PRESENT, UI_RENDER, UI_SLOT6, UI_VIEW,
};

/// The caller's own scope (BY_*), BY_SIMULATION for the simulation's (a replayed action's dispatch included).
pub fn scope() -> c_int {
    if let Some(test) = STATE.scope_test.get() {
        return test();
    }
    let main = c_api::main_thread();
    // A helper of the save writes a part of it in the main thread's place, and what it reads is a save's read.
    if c_api::saver() != 0 || (main != 0 && os::thread_id() == main) {
        return BY_MAIN;
    }
    match c_api::view_ui_scope() {
        UI_RENDER => BY_RENDER,
        UI_CAMERA => BY_CAMERA,
        UI_SLOT6 => BY_UI,
        UI_PRESENT => BY_PRESENT,
        UI_VIEW => BY_VIEW,
        UI_NONE => {
            if crate::perf::bank_writer::in_walk()
                || (os::thread_id() == c_api::ui_thread() && c_api::animl_local_context() != 0)
            {
                BY_CACHE
            } else {
                BY_SIMULATION
            }
        }
        _ => BY_SIMULATION,
    }
}
