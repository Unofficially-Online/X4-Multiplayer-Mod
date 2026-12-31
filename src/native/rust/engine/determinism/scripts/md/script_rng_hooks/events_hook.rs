//! X4's calls through the two swapped vtable entries: its handler inside a scope of the entry's source.
use x4::Address;
use x4::c::Opaque;

use super::c_api;
use super::events_run::event_run;
use super::mute_check::cue_muted;
use super::types::{SOURCE_CUE, SOURCE_STACK};
use crate::determinism::creation::dead_objects;

/// The cue's script event (C's script_rng_cue_event): a muted cue answers 0 and X4's handler does not run; else
/// X4's handler inside a cue scope.
pub fn cue_event(handler: Opaque, a: Opaque, b: Opaque, c: Opaque) -> usize {
    if cue_muted(handler) {
        return 0;
    }
    dead_objects::event_told(Address::new(handler.value()));
    event_run(SOURCE_CUE, c_api::cue_handler(), c_api::interrupt_rng(), handler, a, b, c)
}

/// The AI call stack's script event (C's script_rng_stack_event): X4's handler inside a stack scope.
pub fn stack_event(handler: Opaque, a: Opaque, b: Opaque, c: Opaque) -> usize {
    dead_objects::event_told(Address::new(handler.value()));
    event_run(SOURCE_STACK, c_api::stack_handler(), c_api::interrupt_rng(), handler, a, b, c)
}
