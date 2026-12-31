//! Hold local UI refreshes. All other calls run X4's original with the same arguments, also that of a ship that is flown on
//! through steps it missed, though that is done in a phase of the UI (path_parallel/alone.rs).
use core::ffi::c_void;

use x4::data::thread_state;
use x4::os::thread_id;
use x4::{Address, Ordering, gate, image, tls};

use super::calls_hold::hold;
use super::phases_find::phase;
use super::state::STATE;
use super::types::{RefreshFn, Scope, TRAMPOLINE};
use crate::determinism::navigation::path_parallel::alone;

/// The calling thread's game time (X4's per-thread block once its initialised flag is set); None before.
fn thread_now() -> Option<f64> {
    let block = tls::x4_block();
    if block.is_null() || block.offset(thread_state::INITIALIZED).load_plain::<u8>() == 0 {
        return None;
    }
    Some(block.offset(thread_state::GAME_TIME).load_plain::<f64>())
}

/// The read selector through the word the install found (C's `*nrw_selector`).
fn selected() -> u32 {
    Address::new(STATE.hook.selector.get() as usize).load_plain::<u32>()
}

/// X4's original: the trampoline on our page.
fn original() -> RefreshFn {
    let trampoline = STATE.hook.page.get().offset(TRAMPOLINE);
    trampoline.as_c_fn::<RefreshFn>().expect("the trampoline on the hook's page")
}

/// X4's refresh of controller `nav` called from `ret` (X4's return address): what the caller gets back.
pub fn route(nav: *mut c_void, a2: *mut c_void, a3: *mut c_void, a4: *mut c_void, ret: Address) -> u64 {
    let me = thread_id();
    let ui = me == gate::frame_thread() || crate::presentation::render::render_rng::on_slot_thread();
    let controller = Address::new(nav as usize);
    if ui {
        super::super::path_parallel::writes_probe::refresh(controller);
    }
    if ui && STATE.hold.on.load(Ordering::SeqCst) != 0 {
        let scope = phase();
        if scope != Scope::NONE && !alone::lets_refresh() {
            let now = thread_now();
            let (have_now, now) = (now.is_some(), now.unwrap_or(0.0));
            let caller = image::rva900_of(ret);
            let held = hold(controller, scope, selected(), have_now, now, gate::tick(), caller);
            if held.is_some_and(|answer| answer.held) {
                return 0; // as the original returns when the cursor is current: nothing written
            }
        }
    }
    original()(nav, a2, a3, a4)
}
