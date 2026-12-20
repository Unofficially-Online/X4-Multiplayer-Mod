//! The hook: serve or hold. A set-state with listeners waiting is held in a client-local view scope or under a
//! cache build; else it is served by X4's function (and noted).
use x4::{Address, Ordering};

use super::c_api::{self, Frames, ServeFn};
use super::cache_find::under_cache;
use super::served_write::{Served, note_served};
use super::state::{SCOPES, STATE};
use super::types::FRAMES;
use super::watch_write;

/// The last hold: its tick, scope and the state's first word (0 unreadable).
fn note_hold(scope: u32, state: Address) {
    STATE.last_tick.set(x4::gate::tick());
    STATE.last_scope.set(scope);
    STATE.last_state.set(0);
    if !state.is_null() {
        STATE.last_state.set(state.read::<u64>().unwrap_or(0));
    }
}

/// 1: served by X4's function; 0: held (the listeners keep waiting) (C: animl_serve_impl).
pub fn serve(original: ServeFn, controller: Address, state: Address) -> bool {
    STATE.calls.fetch_add(1, Ordering::SeqCst);
    if STATE.watch_count.get() != 0 {
        watch_write::note(controller, state);
    }
    let waiting = if controller.is_null() {
        None
    } else {
        controller
            .offset(x4::data::animation_controller::WAITING_LISTENERS_BEGIN)
            .read::<usize>()
            .and_then(|begin| {
                controller
                    .offset(x4::data::animation_controller::WAITING_LISTENERS_END)
                    .read::<usize>()
                    .map(|end| (begin, end))
            })
            .filter(|(begin, end)| begin != end)
    };
    if let Some((begin, end)) = waiting {
        STATE.waiting.fetch_add(1, Ordering::SeqCst);
        let scope = c_api::view_scope();
        if scope != c_api::SCOPE_NONE && (scope as usize) < SCOPES {
            STATE.held[scope as usize].fetch_add(1, Ordering::SeqCst);
            note_hold(scope, state);
            return false;
        }
        if STATE.cache_rule.get() != 0 && crate::perf::bank_writer::in_walk() {
            STATE.held_cache.fetch_add(1, Ordering::SeqCst);
            note_hold(SCOPES as u32, state);
            return false;
        }
        let mut frames = [0usize; FRAMES];
        let got = match STATE.capture_test.get() {
            Some(test) => c_api::capture_of_test(test, &mut frames),
            None => c_api::capture_unwind(&mut frames),
        };
        if STATE.cache_rule.get() != 0 && STATE.capture_test.get().is_none() && c_api::unwind_compare_on() {
            let mut old = [0usize; FRAMES];
            let old_got = c_api::capture_rtl(&mut old);
            c_api::unwind_compare_note(
                got > old_got,
                u32::from(under_cache(&Frames::Ours(&old[..old_got]))),
                u32::from(under_cache(&Frames::Ours(&frames[..got]))),
            );
        }
        if STATE.cache_rule.get() != 0 && under_cache(&Frames::Ours(&frames[..got])) {
            STATE.held_cache.fetch_add(1, Ordering::SeqCst);
            note_hold(SCOPES as u32, state);
            return false;
        }
        note_served(&Served { controller, begin, end, state, scope, frames: Frames::Ours(&frames[..got]) });
    }
    c_api::call_serve(original, controller, state);
    true
}

/// X4's serve function at its entry, through the stub on the slots' near page (C: animl_serve).
pub fn serve_entry(controller: Address, state: Address) {
    let original = STATE.original_test.get().unwrap_or_else(c_api::trampoline);
    serve(original, controller, state);
}
