//! The decision on every guarded call, any thread (the shared routine asks): run X4's function, or refuse it
//! with an empty answer. Only in a local phase, outside the probe's frame and the replay's apply: simulation
//! callers pass. A claimed entry's handler answers first.
use x4::Address;
use x4::c::Opaque;
use x4::lua::LuaState;

use super::args_read::{read_arg, read_args, read_caller};
use super::c_api;
use super::caller_find;
use super::entries_filter::is_selected;
use super::state::{STATE, bump};
use super::types::{ARGS_TEXT, GROUP_MODS, KIND_LUA, MAX, RET_STRING, RET_STRUCT, RING, Refusal, WAIT_ON};
use super::wait_resolve::resolve_waiting;

/// The shared routine's question (uiguard_decide): 0 = run X4's function, 1 = refused (uiguard_ret is the answer).
pub fn resolve_call(index: u64, frame: Address) -> i32 {
    if index >= u64::from(c_api::guard_count()) {
        return 0;
    }
    let i = index as u32;
    if STATE.wait.get() == WAIT_ON {
        let asks = c_api::wait_asks(read_caller(frame));
        if asks != 0 {
            if asks == 2 {
                bump(&STATE.wait_late);
            }
            return resolve_waiting(i, frame);
        }
        bump(&STATE.counts.passed); // every other call is the load's or asks for it: X4's
        return 0;
    }
    if STATE.live.get() == 0
        || c_api::replay_stopped() != 0
        || c_api::replaying() != 0
        || c_api::probe_frame() != 0
        || c_api::local_phase() == 0
    {
        bump(&STATE.counts.passed);
        return 0;
    }
    let check_only = c_api::entry_check_only(i);
    if check_only >= 0 && read_arg(frame, check_only as u32) & 0xff != 0 {
        bump(&STATE.counts.queries);
        return 0;
    }
    STATE.detail.set_at(0, 0);
    let handler = if (index as usize) < MAX && STATE.claimed.at(index as usize) != 0 {
        STATE.claim_by.at(index as usize)
    } else {
        None
    };
    if let Some(handler) = handler {
        let mut value = 0u64;
        if c_api::call_claim(handler, i, frame, &mut value) {
            c_api::set_answer(value);
            return 1;
        }
    }
    if !is_selected(i) {
        // installed for a claim only
        bump(&STATE.counts.passed);
        return 0;
    }
    if c_api::entry_group(i) == GROUP_MODS {
        return resolve_mods(i, frame);
    }
    let mut args = [0u8; ARGS_TEXT];
    let ui_only = read_args(
        STATE.args_kind.at(index as usize),
        Opaque::of_value(read_arg(frame, 0) as usize),
        &mut args,
    );
    if args[0] == b'-' && args[1] == 0 && STATE.detail.at(0) != 0 {
        args = STATE.detail.get().map(|c| c as u8);
    }
    if ui_only {
        // runs here, as X4's own; one row
        bump(&STATE.counts.allowed);
        write_ring(i, 1, &args);
        return 0;
    }
    write_answer(i, frame);
    bump(&STATE.counts.refused);
    bump(&STATE.counts.refused_by[index as usize]);
    write_ring(i, 0, &args);
    1
}

/// The answer a refused call gets: 0, the empty text, or the empty record (C's uiguard_empty_answer).
pub fn write_answer(index: u32, frame: Address) {
    let ret = c_api::entry_ret(index);
    c_api::set_answer(if ret == RET_STRING {
        c_api::empty_text().value() as u64
    } else if ret == RET_STRUCT {
        write_empty_record(index, frame)
    } else {
        0
    });
}

/// A deed no road of ours shares is refused, whoever calls: the page goes on with a 0. One row a deed and game, with the
/// page that called.
fn resolve_mods(index: u32, frame: Address) -> i32 {
    c_api::set_answer(0);
    bump(&STATE.counts.refused);
    if STATE.counts.refused_by[index as usize].fetch_add(1, x4::Ordering::SeqCst) == 0 {
        let lua = if c_api::entry_kind(index) == KIND_LUA {
            Some(LuaState::from_address(Address::new(read_arg(frame, 0) as usize)))
        } else {
            STATE.lua.get()
        };
        let mut args = [0u8; ARGS_TEXT];
        caller_find::name(lua, &mut args);
        write_ring(index, 0, &args);
    }
    1
}

/// The answer of a function that writes a struct (its first argument, hidden) and is not run: zeros (C's memset of
/// e->size bytes), then the empty text in every word e->strings marks.
pub fn write_empty_record(index: u32, frame: Address) -> u64 {
    let out = Address::new(read_arg(frame, 0) as usize);
    if out.is_null() {
        return 0;
    }
    for k in 0..usize::from(c_api::entry_size(index)) {
        out.offset(k).store_plain::<u8>(0);
    }
    let strings = c_api::entry_strings(index);
    for word in 0..8 {
        if (strings >> word) & 1 != 0 {
            out.offset(8 * word).store_plain::<u64>(c_api::empty_text().value() as u64);
        }
    }
    out.value() as u64
}

/// One row for the probe's log, or a lost row when the ring is full (UI thread, plain).
fn write_ring(index: u32, ui_only: u8, args: &[u8; ARGS_TEXT]) {
    let head = STATE.ring_head.get();
    if head.wrapping_sub(STATE.ring_tail.get()) < RING {
        let row = Refusal { tick: c_api::issued(), index, ui_only, args: *args };
        STATE.ring.set_at((head % RING) as usize, row);
        STATE.ring_head.set(head.wrapping_add(1));
    } else {
        bump(&STATE.counts.ring_lost);
    }
}
