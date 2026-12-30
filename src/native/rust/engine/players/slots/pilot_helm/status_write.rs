//! The helm part of the PILOT_INPUTS row (pfslot_status appends it), written as C's snprintf calls wrote it.
use x4::{Ordering, Row};

use super::c_api;
use super::c_api::PLAYER_SLOTS;
use super::state::STATE;

/// " helm=<stage>/<left>/<returned>/<first>/<refused>/<digest> helm_why=<why>", then " helm<slot>=" with the six
/// counters of every slot in the mask, while the text fits (phelm_status), then " helm_first=" with the first clicks
/// that sent the NPC away and seated: player 1's / the others'. With sector loading on also
/// " helm_told=<clicks carried out as told>/<those this PC's world had otherwise>".
pub fn status(row: &mut Row) {
    let (mut left, mut returned, mut first, mut refused) = (0i64, 0i64, 0i64, 0i64);
    for helm in &STATE.slots[2..=PLAYER_SLOTS] {
        left = left.wrapping_add(helm.left.load(Ordering::Relaxed));
        returned = returned.wrapping_add(helm.returned.load(Ordering::Relaxed));
        first = first.wrapping_add(helm.first.load(Ordering::Relaxed));
        refused = refused.wrapping_add(helm.refused.load(Ordering::Relaxed));
    }
    row.append_text(" helm=").append_ctext(STATE.stage.get()).append_text("/");
    row.append_i64(left).append_text("/").append_i64(returned).append_text("/").append_i64(first);
    row.append_text("/").append_i64(refused).append_text("/").append_hex64(STATE.digest.get());
    row.append_text(" helm_why=").append_ctext(STATE.why.get());
    for slot in 2..=PLAYER_SLOTS as u32 {
        if row.is_empty() || !row.fits() {
            break;
        }
        if (c_api::slot_mask() >> (slot - 1)) & 1 == 0 {
            continue;
        }
        let helm = &STATE.slots[slot as usize];
        row.append_text(" helm").append_uint(slot).append_text("=");
        row.append_i64(helm.left.load(Ordering::Relaxed)).append_text("/");
        row.append_i64(helm.returned.load(Ordering::Relaxed)).append_text("/");
        row.append_i64(helm.first.load(Ordering::Relaxed)).append_text("/");
        row.append_i64(helm.refused.load(Ordering::Relaxed)).append_text("/");
        row.append_i64(helm.kept.load(Ordering::Relaxed)).append_text("/");
        row.append_i64(helm.held.load(Ordering::Relaxed));
    }
    if !row.is_empty() && row.fits() {
        row.append_text(" helm_first=").append_i64(STATE.slots[1].first.load(Ordering::Relaxed));
        row.append_text("/").append_i64(first);
    }
    let told = STATE.told.load(Ordering::Relaxed);
    if told != 0 && !row.is_empty() && row.fits() {
        row.append_text(" helm_told=").append_i64(told).append_text("/");
        row.append_i64(STATE.apart.load(Ordering::Relaxed));
    }
}
