//! Which of this client's own phases the calling thread is in (C's nlh_scope): uirep_local_phase's set, read
//! here without its counter, and a client-only view call. Every flag is the UI thread's own: plain reads.
use super::c_api;
use super::types::Scope;

/// The phase of the calling thread: recognizes `render_rng::on_slot_thread()` (including an `X4MP_PICTURE=4`
/// background render helper thread), otherwise NONE on any thread other than the UI thread, outside the phases,
/// and inside the claims' damage (the simulation's), in C's order of the flags.
pub fn phase() -> Scope {
    let me = x4::os::thread_id();
    let on_frame = me == x4::gate::frame_thread();
    let scope = if on_frame && c_api::presentation_open() {
        Scope::PRESENT
    } else if crate::presentation::render::render_rng::on_slot_thread() {
        Scope::RENDER
    } else if !on_frame {
        return Scope::NONE;
    } else if c_api::dispatch_depth() > 0 {
        Scope::DISPATCH
    } else if in_view_call(me) {
        Scope::VIEW
    } else if c_api::ui_move_depth() > 0 {
        Scope::UI
    } else {
        Scope::NONE
    };
    if scope != Scope::NONE && c_api::claims_damage_applying() { Scope::NONE } else { scope }
}

/// Thread `me` is in a client-only view call (C's `rid_scope_thread && rid_scope_thread == me`).
fn in_view_call(me: u32) -> bool {
    let view_thread = c_api::view_scope_thread();
    view_thread != 0 && view_thread == me
}
