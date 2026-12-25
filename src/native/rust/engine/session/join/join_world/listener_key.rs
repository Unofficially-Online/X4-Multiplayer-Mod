//! The listener key LSTN and SRCS share (session/join/join_world/lookups.h): an event source keeps a vector of
//! {type, vector of listeners} entries sorted by type, which DeliverEvent walks in order; a listener's key is its
//! kind, owner and script.
use x4::Address;
use x4::c::*;
use x4::image;

use super::c_api::{self, JoinEngine};

/// AI::AIScriptContext's vtable (C's JOIN_LSTN_AI_VT).
pub const LSTN_AI_VT: u32 = x4::data::ai_script_context::global::VTABLE.rva;
/// AI::AICallStackContext's vtable (C's JOIN_LSTN_STACK_VT).
pub const LSTN_STACK_VT: u32 = x4::data::ai_call_stack_context::global::VTABLE.rva;
/// MD::Cue's vtable (C's JOIN_LSTN_CUE_VT).
pub const LSTN_CUE_VT: u32 = x4::data::cue::global::VTABLE.rva;
/// A story script's cue (C's JOIN_LSTN_CUE).
pub const LSTN_CUE: c_uint = 4;
/// An AICallStackContext's script context pointer.
const STACK_CONTEXT: usize = 0xc8;

// Kinds: 1 an AIScriptContext, 2 an AICallStackContext (owner and script from the context's key, 0 without one),
// 3 a component (owner its portable key), 4 a story script's cue (owner its runtime ID, the session's at the joiner
// too: CUEI), 0 anything else (owner its vtable's RVA when in the image, else 0).
/// A listener's kind, owner and script (C's join_lstn_key).
pub fn listener_key(
    engine: *const JoinEngine,
    listener: Address,
    owner: &mut u64,
    script: &mut u64,
) -> c_uint {
    let reader = c_api::reader();
    *owner = 0;
    *script = 0;
    if listener.is_null() {
        return 0;
    }
    let Some(vtable) = reader.read::<usize>(listener) else {
        return 0;
    };
    let (context, kind): (Address, c_uint) = if vtable == image::p(LSTN_AI_VT) as usize {
        (listener, 1)
    } else if vtable == image::p(LSTN_STACK_VT) as usize {
        (reader.read::<Address>(listener.offset(STACK_CONTEXT)).unwrap_or(Address::NULL), 2)
    } else {
        (Address::NULL, 0)
    };
    if kind != 0 {
        if !context.is_null() {
            c_api::context_key(engine, context, owner, script);
        }
        return kind;
    }
    if vtable == image::p(LSTN_CUE_VT) as usize {
        *owner = reader.read::<u64>(listener.offset(8)).unwrap_or(0);
        return LSTN_CUE;
    }
    if let Some(runtime) = reader.read::<u64>(listener.offset(8))
        && runtime != 0
        && c_api::object(runtime) == listener
    {
        *owner = c_api::portable_key(runtime);
        return 3;
    }
    // C's `vt >= image && X4R(vt) < JOIN_FLIGHT_IMAGE ? X4R(vt) : 0` (X4R only past the first test).
    let rva = (vtable >= image::base() as usize).then(|| image::rva900_of(Address::new(vtable)));
    *owner = match rva {
        Some(rva) if rva < image::IMAGE_SPAN as usize => rva as u64,
        _ => 0,
    };
    0
}
