//! The event hook: X4's AIScriptContext::HandleScriptEvent (its vtable entry names our hook) inside the script
//! RNG's scope, with the NPC pilot and the registry origin around it and a fixture actor's row.
use x4::c::Opaque;
use x4::data::ai_script_context;
use x4::guard::{self, Flow};
use x4::{Address, Cell, image, script_cuts, tls};

use super::c_api;
use super::sample_begin::{sample_begin, sample_end, unwind_fault};
use super::state::STATE;
use super::types::{EventFn, FRAME_BYTES, FrameScope, KIND_EVENT, OPTION_NPC_DIAG, PilotScope};
use crate::determinism::creation::dead_objects;
use crate::perf::sector_owner::news;

/// The script `context` of a ship or a station hears the event written into it.
pub(crate) fn hand_to_script(context: Address) {
    deliver(Opaque::of_value(context.value()), Address::NULL);
}

/// X4's event delivery to `context` entered from `back` (C's interrupt_event: X4's handler itself, the thread's
/// RNG word). Not when the event is told later (perf/sector_owner/news).
pub extern "C" fn event_body(context: Opaque, back: Address) {
    news::hear(Address::new(context.value()), news::Ear::Script, || deliver(context, back));
}

/// See `event_body`.
fn deliver(context: Opaque, back: Address) {
    let original = image::address(ai_script_context::function::HANDLE_SCRIPT_EVENT.rva)
        .as_c_fn::<EventFn>()
        .expect("AIScriptContext::HandleScriptEvent");
    dead_objects::event_told(Address::new(context.value()));
    event_observe(original, tls::random_word_address(), context, back.value());
}

/// The script RNG's scope of the event around the observers (C's interrupt_event_observe).
pub fn event_observe(original: EventFn, rng: Address, context: Opaque, caller: usize) {
    let frame = FrameScope(Cell::new([0; FRAME_BYTES]));
    let scoped = c_api::event_scope_enter(&frame, context, rng);
    // Normal play without NPC diag or fixture seeding: pilot_begin returns 0 and sample_begin returns None,
    // so collapse both SEH frames into one and skip PilotScope / observer FFI entirely.
    if c_api::boot_options() & OPTION_NPC_DIAG == 0
        && c_api::gate_play_mode() != 0
        && STATE.seeded.get() == 0
        && script_cuts::taken(script_cuts::INTERRUPT)
    {
        guard::finally_flow(
            || {
                original(context);
                Flow::Done(())
            },
            |abnormal| {
                if abnormal {
                    unwind_fault(None, true);
                }
                if scoped != 0 {
                    c_api::scope_leave(&frame, scoped, rng, abnormal);
                }
            },
        );
        return;
    }
    if scoped == 0 && script_cuts::on(script_cuts::INTERRUPT) {
        event_observe_native(original, rng, context, caller);
        return;
    }
    guard::finally_flow(
        || {
            event_observe_native(original, rng, context, caller);
            Flow::Done(())
        },
        |abnormal| c_api::scope_leave(&frame, scoped, rng, abnormal),
    );
}

/// The observers around X4's handler (C's interrupt_event_observe_native): the row closed, the origin closed and
/// the pilot ended when it returns; an EVENT_UNWIND fault and the origin aborted when X4 unwinds through it.
fn event_observe_native(original: EventFn, rng: Address, context: Opaque, _caller: usize) {
    let pilot = PilotScope(Cell::new([0; 64]));
    let pilot_entered = c_api::pilot_begin_event(&pilot, context, rng);
    let sample = sample_begin(context, KIND_EVENT, rng);
    guard::finally_flow(
        || {
            original(context);
            sample_end(sample, context, rng);
            c_api::pilot_end(&pilot, pilot_entered, rng);
            Flow::Done(())
        },
        |abnormal| {
            if abnormal {
                unwind_fault(sample, true);
            }
        },
    );
}
