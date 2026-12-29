//! One X4 handler run inside a script RNG scope of its source: the scope closes however the handler leaves, and
//! its answer comes back unchanged.
use x4::c::Opaque;
use x4::guard::{self, Flow};
use x4::{Address, Cell, script_cuts};

use super::c_api;
use super::types::{EventFn, FRAME_BYTES, FrameSpace};

/// X4's `original` on `handler` (three registers passed through) inside a scope of `source` on the thread's RNG
/// word `rng` (C's script_rng_event_run).
pub fn event_run(
    source: u32,
    original: EventFn,
    rng: Address,
    handler: Opaque,
    a: Opaque,
    b: Opaque,
    c: Opaque,
) -> usize {
    let frame = FrameSpace(Cell::new([0; FRAME_BYTES]));
    let scoped = c_api::scope_enter(&frame, source, handler, rng);
    if scoped == 0 && script_cuts::on(script_cuts::DICE) {
        return original(handler, a, b, c);
    }
    guard::finally_flow(
        || Flow::Done(original(handler, a, b, c)),
        |abnormal| c_api::scope_leave(&frame, scoped, rng, abnormal),
    )
}
