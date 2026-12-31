//! X4's calls through the two swapped vtable entries: its handler inside a scope of the entry's source.
use x4::Address;
use x4::c::Opaque;

use super::c_api;
use super::events_run::event_run;
use super::mute_check::cue_muted;
use super::types::{EventFn, SOURCE_CUE, SOURCE_STACK};
use crate::determinism::creation::dead_objects;
use crate::perf::sector_owner::news::{self, Ear};
use crate::perf::sector_owner::{events, looks};

/// X4's `original` lets the script at `handler` hear, inside a scope of `source`, now or when it is told later: whom the
/// event names and who is gone by then is nobody.
fn heard(source: u32, original: EventFn, handler: Opaque, a: Opaque, b: Opaque, c: Opaque) -> usize {
    dead_objects::event_told(Address::new(handler.value()));
    event_run(source, original, c_api::interrupt_rng(), handler, a, b, c)
}

/// The cue's script event (C's script_rng_cue_event): a muted cue, or one that hears of it at the next carry, answers 0
/// and X4's handler does not run; else X4's handler inside a cue scope.
pub fn cue_event(handler: Opaque, a: Opaque, b: Opaque, c: Opaque) -> usize {
    if cue_muted(handler) || events::hold(Address::new(handler.value())) {
        return 0;
    }
    looks::watch(handler.value(), || heard(SOURCE_CUE, c_api::cue_handler(), handler, a, b, c))
}

/// The mission script `cue` hears the event written into it, inside a cue scope, whatever would keep it from hearing.
pub(crate) fn hand_to_cue(cue: Address) {
    let cue = Opaque::of_value(cue.value());
    let nothing = Opaque::NULL;
    heard(SOURCE_CUE, c_api::cue_handler(), cue, nothing, nothing, nothing);
}

/// The call stack `stack` of a ship's or a station's script hears the event written into it, inside a stack scope.
pub(crate) fn hand_to_stack(stack: Address) {
    let nothing = Opaque::NULL;
    let stack = Opaque::of_value(stack.value());
    heard(SOURCE_STACK, c_api::stack_handler(), stack, nothing, nothing, nothing);
}

/// The AI call stack's script event (C's script_rng_stack_event): one that is told later answers 0 and X4's handler does
/// not run; else X4's handler inside a stack scope.
pub fn stack_event(handler: Opaque, a: Opaque, b: Opaque, c: Opaque) -> usize {
    let hears = || heard(SOURCE_STACK, c_api::stack_handler(), handler, a, b, c);
    news::hear(Address::new(handler.value()), Ear::Stack, hears).unwrap_or(0)
}
