//! The class of the calling thread (C's rc_thread_class) and an ancestor test on live objects (C's rc_is_below).
//! Asked on X4's threads by the highway rows, the probes and the mining part.
use x4::Address;
use x4::data::{component, thread_state};

use super::super::c_api::ui_thread;
use crate::perf::pipe_path::early;

/// Parents walked before the ancestor test gives up.
const BELOW_DEPTH: u32 = 17;

/// The calling thread's class: 0 a MoveWorker (its X4 view selector word set), 1 the gate's thread, 2 any other.
pub fn thread_class() -> u32 {
    match x4::tls::block_load::<u32>(thread_state::VIEW_SELECTOR) {
        view @ Some(_) if !early::helper(view) => 0,
        _ if x4::os::thread_id() == ui_thread() => 1,
        _ => 2,
    }
}

/// True when `frame` is `ancestor` itself or below it (+0x70 parents by plain loads: live objects of the caller).
pub fn is_below(frame: Address, ancestor: Address) -> bool {
    let mut at = frame;
    let mut depth = 0;
    while !at.is_null() && depth < BELOW_DEPTH {
        if at == ancestor {
            return true;
        }
        at = Address::new(at.offset(component::PARENT.offset).load_plain::<usize>());
        depth += 1;
    }
    false
}
