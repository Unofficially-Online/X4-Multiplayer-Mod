//! The walk camera's fragment of pilot_present's PILOT_INPUTS present row, written as C's status calls wrote it.
use x4::{Ordering, Row};

use super::state::{EFFECTS_OFF, JOLTS, STATE, TRANSLATION_VTABLE};

/// " walk_cam=<on>/<scopes>/<other>/<lost>[/<vtable>] seat_cam=<on>/<scopes>/<whole>/<shake>/<long>
/// cam_aged=<aged>/<faults>" (pwcam_status), and on a client whose camera is armed " cam_jolt=<known>/<scopes>/
/// <off>": 1 when X4's hit jolt was recognised, the scopes it came off in, and the scopes where slot 1's effects
/// came off in front of a link of another class.
pub fn status(row: &mut Row) {
    row.key("walk_cam").append_int(STATE.on.raw());
    row.append_text("/").append_i64(STATE.scopes.load(Ordering::Relaxed));
    row.append_text("/").append_i64(STATE.other.load(Ordering::Relaxed));
    row.append_text("/").append_i64(STATE.lost.load(Ordering::Relaxed));
    let other_vtable = STATE.other_vtable.get();
    if other_vtable != 0 {
        row.append_text("/").append_hex(other_vtable);
    }
    row.key("seat_cam").append_int(STATE.seat_on.raw());
    row.append_text("/").append_i64(STATE.seat_scopes.load(Ordering::Relaxed));
    row.append_text("/").append_i64(STATE.seat_whole.load(Ordering::Relaxed));
    row.append_text("/").append_i64(STATE.seat_shake.load(Ordering::Relaxed));
    row.append_text("/").append_i64(STATE.long.load(Ordering::Relaxed));
    row.key("cam_aged").append_i64(STATE.aged.load(Ordering::Relaxed));
    row.append_text("/").append_i64(STATE.age_faults.load(Ordering::Relaxed));
    if STATE.on.is_set() || STATE.seat_on.is_set() {
        row.key("cam_jolt").append_int(i32::from(!TRANSLATION_VTABLE.get().is_null()));
        row.append_text("/").append_i64(JOLTS.load(Ordering::Relaxed));
        row.append_text("/").append_i64(EFFECTS_OFF.load(Ordering::Relaxed));
    }
    if STATE.foreign.is_set() {
        row.append_text(" cam_foreign=X4_VR:GetOffset/").append_i64(STATE.holds.load(Ordering::Relaxed));
        row.append_text("/").append_i64(STATE.hold_lost.load(Ordering::Relaxed));
    }
}
