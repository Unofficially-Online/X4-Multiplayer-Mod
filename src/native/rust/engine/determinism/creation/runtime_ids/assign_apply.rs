//! The allocation hook (world_created's created_assign with the module on): the stack, the route, X4's
//! AssignNewID exactly once on the chosen list, the notes; GetLastError kept around our own work.
use x4::Address;
use x4::c::{Opaque, c_char};

use super::lists_apply::{ASSIGN_UI, ASSIGN_VIEW};
use super::state::STATE;
use super::types::{AssignFn, CUE, ROUTE_SHARED, ROUTE_UI, ROUTE_VIEW, STACK};
use super::{c_api, callers_count, frames_read, names_read, routes_resolve, rows_log};
use crate::perf::fight_move::numbers;

/// Assign `object` its runtime ID; `caller` is AssignNewID's caller (C's rid_assign).
pub fn assign(object: Opaque, caller: Address) -> u64 {
    let error = x4::os::last_error();
    let mut frames = [0u32; STACK];
    let count = frames_read::frames_of(caller, &mut frames);
    let thread = c_api::created_thread_class();
    let frames = &frames[..count];
    let route = routes_resolve::route_of(frames);
    let sealed = STATE.sealed.get() != 0;
    if sealed && c_api::unwind_compare_on() != 0 {
        routes_resolve::compare_route(frames);
    }
    let mut cue_buf = [0u8; CUE];
    let mut cue_len = 0usize;
    if sealed {
        let is_cue = names_read::is_cue(frames);
        if is_cue || names_read::is_ai(frames) {
            let mut cue = [0 as c_char; CUE];
            if is_cue {
                names_read::cue_name(&mut cue);
            } else {
                names_read::ai_name(&mut cue);
            }
            if cue[0] != 0 {
                cue_len = cue.iter().position(|&c| c == 0).unwrap_or(CUE);
                for (dst, &src) in cue_buf[..cue_len].iter_mut().zip(&cue[..cue_len]) {
                    *dst = src as u8;
                }
            }
        }
    }
    x4::os::set_last_error(error);
    let mut assign: Option<AssignFn> = Some(match route {
        ROUTE_UI => ASSIGN_UI,
        ROUTE_VIEW => ASSIGN_VIEW,
        _ => routes_resolve::assign_original(),
    });
    if route == ROUTE_SHARED {
        // A hot joiner's load (session/join/join_ids.h).
        assign = c_api::join_ids_route(assign, frames.first().copied().unwrap_or(0));
    }
    let take = || {
        let result = c_api::created_assign_execute(assign, object);
        let after = x4::os::last_error();
        let name = if cue_len != 0 { Some(&cue_buf[..cue_len]) } else { None };
        let key = callers_count::note_caller(frames, route, thread, name);
        rows_log::row_note(key, thread, route, result);
        if let Some(observer) = STATE.assign_observer.get() {
            observer(route, result);
        }
        x4::os::set_last_error(after);
        result
    };
    if route == ROUTE_SHARED {
        // Inside the threaded walk the order of the walk decides who comes first, not the threads.
        numbers::in_turn(frames.first().copied().unwrap_or(0), take)
    } else {
        take()
    }
}
