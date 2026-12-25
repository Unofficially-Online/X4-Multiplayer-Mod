//! Foot bodies: the players of slots 2..N sit in X4's world tree at their seats and walk between its rooms.
//! Each is connected to its seat's room by X4's own ConnectTo while everyone sits and parked off the tree while
//! anyone walks; X4's per-frame Move runs in its slot's scope; X4's kills and room changes are guarded.
//! Turn on: native_gate_pilot_foot_bodies (on by default; needs native_gate_pilot_foot). Stop reason 185.
//! History: docs/native/history/pilot_foot_body.md
mod bodies_apply;
mod bodies_arm;
mod c_api;
mod kill_install;
mod kill_resolve;
mod kill_restore;
mod kill_verify;
mod lua_export;
mod marks_set;
mod moves_apply;
mod parent_guard;
mod parks_resolve;
mod pass_apply;
mod patches_install;
mod pins_verify;
mod rooms_apply;
mod state;
mod status_write;
mod types;

use x4::{Address, CText};

use state::STATE;

/// Stop reason 185 with the first why: stage "failed", the foot module told; always false (pfbody_fail).
fn fail(why: &'static core::ffi::CStr) -> bool {
    fail_text(CText::of(why))
}

/// As `fail`, for a why that is already a C text (X4's answer from a call).
fn fail_text(why: CText) -> bool {
    let why = c_api::leave_named(why);
    STATE.stage.set(CText::of(c"failed"));
    if STATE.why.get().bytes().expect("pfbody_why") == b"-" {
        STATE.why.set(why);
    }
    STATE.failed.set(true);
    c_api::set_foot_failed(STATE.why.get());
    false
}

/// Whether slot `k`'s body is in its seat's room (its mask bit).
fn in_room(k: u32) -> bool {
    STATE.mask.get() >> (k - 1) & 1 != 0
}

/// The parent of a slot's player: X4's upward pointer, or 1 when it cannot be read (pfbody_parent).
fn parent_of(player: Address) -> Address {
    player.offset(x4::data::component::PARENT.offset).read::<usize>().map_or(Address::new(1), Address::new)
}
