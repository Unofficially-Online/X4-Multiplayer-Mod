//! What the C unit sees of the walk camera while C code still reads it (tools/dev/rust_shell.py), and the calls
//! into X4's detach and into fpc_base's pin view.
use core::ffi::c_void;

use x4::c::*;
use x4::data::{
    camera, camera_movement_controller as link, cockpit_head_camera_movement_controller as head, lib,
    shaking_camera_movement_controller as shake, ui_anchor_camera_movement_controller as ui_anchor,
};
use x4::facts::Function;
use x4::{Address, CText, Row};

use super::own_shake::between;
use super::state::STATE;
use super::types::{AGE_LINKS_BOUND, LINKS_BOUND};
use super::{chain_restore, enter, offset_hold, own_shake, pins_verify, reset, status_write};

/// C's pwcam_detach_fn: X4's link detach (link, free) -> its next link.
pub type Detach = Option<extern "C" fn(Opaque, u8) -> Opaque>;

/// X4's detach in the running image (pwcam_pins keeps it).
pub fn image_detach() -> Detach {
    Some(link::proposed::function::DETACH_675F50.as_c_fn())
}

/// Takes `link` off its owner's chain and frees it (free = 1, as the render): its next link (pwcam_detach).
pub fn detach(link: Address) -> Address {
    let detach = STATE.detach.get().expect("pwcam_detach");
    Address::new(detach(Opaque::of_value(link.value()), 1).value())
}

/// fpc_base's pin hash of `function` (X4's own bytes where fpc_base patched one).
pub fn pin_hash(function: &'static Function) -> bool {
    is(fpcb_pin_hash(function.rva, function.size, CText::of(function.sha())))
}

/// pwcam_status: the fragment continues the present row and answers status_end.
fn status(out: *mut c_char, capacity: usize) -> c_int {
    let mut row = Row::continue_c(out, capacity);
    status_write::status(&mut row);
    row.end()
}

/// The first `link` of the menus' camera answers with the movement in the picture's table (`own_shake::seat`), into the
/// 16 floats at `out`; false: nothing written.
fn seat_moved(link: Address, out: Address) -> bool {
    let moved = own_shake::seat::moved(link);
    if let Some(pose) = moved {
        out.store_plain(pose);
    }
    moved.is_some()
}

x4::c_api! {
    module "players/camera/pilot_walk_camera" prefix x4pwcam;
    state {
        pwcam_foreign: c_int = STATE.foreign;
        pwcam_hold_open: c_int = STATE.hold_open;
        pwcam_holds: Volatile<i64> = STATE.holds;
        pwcam_hold_lost: Volatile<i64> = STATE.hold_lost;
        pwcam_on: c_int = STATE.on;
        pwcam_asked: c_int = STATE.asked;
        pwcam_seat_on: c_int = STATE.seat_on;
        pwcam_seat_asked: c_int = STATE.seat_asked;
        pwcam_vtables: [Address; 3] = STATE.vtables;
        pwcam_open: c_int = STATE.open;
        pwcam_saved: Address = STATE.saved;
        pwcam_scopes: Volatile<i64> = STATE.scopes;
        pwcam_other: Volatile<i64> = STATE.other;
        pwcam_lost: Volatile<i64> = STATE.lost;
        pwcam_seat_scopes: Volatile<i64> = STATE.seat_scopes;
        pwcam_seat_whole: Volatile<i64> = STATE.seat_whole;
        pwcam_seat_shake: Volatile<i64> = STATE.seat_shake;
        pwcam_long: Volatile<i64> = STATE.long;
        pwcam_detach: Option<extern "C" fn(Opaque, u8) -> Opaque> = STATE.detach;
        pwcam_age_stopped: c_int = STATE.age_stopped;
        pwcam_aged: Volatile<i64> = STATE.aged;
        pwcam_age_faults: Volatile<i64> = STATE.age_faults;
    }
    functions {
        fn pwcam_pins() -> c_int = flag(pins_verify::pins());
        fn pwcam_enter(camera: Address, s: *const c_void) = enter(camera, || is(slot_walking(s)));
        fn pwcam_hold_enter(camera: Address) = offset_hold::enter(camera, false);
        fn pwcam_hold_leave() = offset_hold::leave();
        fn pwcam_leave() = chain_restore::leave();
        fn pwcam_reset() = reset();
        fn pwcam_status(out: *mut c_char, capacity: usize) -> c_int = status(out, capacity);
        fn pwcam_seat_refilled(camera: Address) = own_shake::seat::refilled_in_scope(camera);
        fn pwcam_seat_moved(link: Address, out: Address) -> c_int = flag(seat_moved(link, out));
        fn pwcam_shake_sampled() -> c_int = flag(between::sampled());
        fn pwcam_shake_off(eye: Address) = between::off(eye);
        fn pwcam_shake_on(eye: Address, s: f64) = between::on(eye, s);
        fn pwcam_shake_row(row: Address, s: f64) = between::row(row, s);
        fn pwcam_shake_drawn(row: Address) = between::drawn(row);
    }
    imports {
        fn patched_offset() -> c_int = "foreign_patch_active(FOREIGN_GETOFFSET)";
        fn fpcb_pin_hash(rva: c_uint, size: c_uint, sha: CText) -> c_int = "fpcb_pin_hash(image, rva, size, sha)";
        fn set_pin_failed_rva(rva: c_uint) = "(void)(pin_failed_rva = rva)";
        fn slot_walking(s: *const c_void) -> c_int = "((const pslot_slot *)s)->walking";
        fn eye_walk_fpc() -> Address = "peye_walk_fpc";
        fn eye_published() -> c_int = "peye_published";
        fn eye_seat_mode() -> c_int = "peye_seat_mode";
        fn refill_was_seen() -> c_int = "pres_pins_checked || stats.issued";
        fn eye_still() -> c_int = "fpcb_ui_trans_installed && fpcb_ui_still()";
    }
    constants {
        PWCAM_LOCAL = camera::OFFSET;
        PWCAM_CHAIN = camera::MOVEMENT_CONTROLLER;
        PWCAM_NEXT = link::proposed::NEXT;
        PWCAM_LINKS = LINKS_BOUND;
        PWCAM_UIANCHOR_VTABLE = ui_anchor::global::VTABLE.rva;
        PWCAM_HEAD_VTABLE = head::global::VTABLE.rva;
        PWCAM_SHAKE_VTABLE = shake::global::VTABLE.rva;
        PWCAM_SHAKE_ISA = shake::proposed::pin::IS_OF_CLASS.rva;
        PWCAM_ISA_SLOT = link::slot::IS_OF_CLASS.0;
        PWCAM_POSE_SLOT = link::proposed::slot::POSE.0;
        PWCAM_POSE_FN = link::proposed::function::POSE.rva;
        PWCAM_FINISHED_SLOT = link::slot::FINISHED.0;
        PWCAM_SHAKE_FINISHED = shake::proposed::pin::FINISHED.rva;
        PWCAM_NEVER = lib::proposed::pin::RETURN_FALSE.rva;
        PWCAM_DETACH = link::proposed::pin::DETACH.rva;
        PWCAM_AGE_LINKS = AGE_LINKS_BOUND;
    }
}
