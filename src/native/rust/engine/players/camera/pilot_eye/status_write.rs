//! Reset at pilot_present's arming, and the eye's fragment of the PILOT_INPUTS present row (tools parse its keys).
use x4::{Address, CText, Ordering, Row};

use super::holder_rest;
use super::pose_compose::identity;
use super::state::STATE;

/// Everything of a session back to off (peye_reset).
pub fn reset() {
    STATE.on.set(false);
    STATE.seat_mode.set(false);
    STATE.walk_fpc.set(Address::NULL);
    STATE.live.set(false);
    STATE.published.set(false);
    STATE.main_published.set(false);
    STATE.main_scopes.store(0, Ordering::SeqCst);
    STATE.stage.set(CText::of(c"off"));
    STATE.key.set([Address::NULL; 4]);
    STATE.ctl.set(Address::NULL);
    for counter in [&STATE.updates, &STATE.scopes, &STATE.poses, &STATE.lost, &STATE.other] {
        counter.store(0, Ordering::SeqCst);
    }
    STATE.other_vtable.set(0);
    STATE.delta.set(identity());
    STATE.walk_rooms.store(0, Ordering::SeqCst);
    STATE.walk_stale.store(0, Ordering::SeqCst);
    STATE.target_seats.store(0, Ordering::SeqCst);
    holder_rest::reset();
}

/// " eye=<stage>/<scopes>/<poses>/<lost>/<D x,y,z>" and the counters that are not zero (peye_status).
pub fn status(row: &mut Row) {
    let delta = STATE.delta.get();
    row.key("eye").append_ctext(STATE.stage.get());
    row.append_text("/").append_i64(STATE.scopes.load(Ordering::Relaxed));
    row.append_text("/").append_i64(STATE.poses.load(Ordering::Relaxed));
    row.append_text("/").append_i64(STATE.lost.load(Ordering::Relaxed));
    row.append_text("/").append_fixed(f64::from(delta[0]), 3);
    row.append_text(",").append_fixed(f64::from(delta[1]), 3);
    row.append_text(",").append_fixed(f64::from(delta[2]), 3);
    let main_scopes = STATE.main_scopes.load(Ordering::Relaxed);
    if row.fits() && main_scopes != 0 {
        row.i64("eye_main", main_scopes); // scopes that covered the frame thread's bank too
    }
    let target_seats = STATE.target_seats.load(Ordering::Relaxed);
    if row.fits() && target_seats != 0 {
        row.i64("eye_target", target_seats); // seats taken from the seat's target (an L or XL ship's bridge)
    }
    let anchor_scopes = STATE.anchor_scopes.load(Ordering::Relaxed);
    if row.fits() && anchor_scopes != 0 {
        row.i64("eye_anchor", anchor_scopes); // scopes with the HUD's anchor scene at rest
    }
    let (rooms, stale) = (STATE.walk_rooms.load(Ordering::Relaxed), STATE.walk_stale.load(Ordering::Relaxed));
    if row.fits() && (rooms != 0 || stale != 0) {
        // walking scopes after a room move; a stale walker
        row.key("eye_walk").append_i64(rooms);
        row.append_text("/").append_i64(stale);
    }
    let other = STATE.other.load(Ordering::Relaxed);
    if row.fits() && other != 0 {
        row.key("eye_controller").append_hex_u64(u64::from(STATE.other_vtable.get()));
        row.append_text(":").append_i64(other);
    }
}
