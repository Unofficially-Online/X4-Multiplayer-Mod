//! A place event's first player (pilot_death's forward): what slot k's forwarded place event starts in a script
//! nobody owns is slot k's; a static cue it made fire is claimed "once", until it waits again.
use x4::Address;
use x4::data::cue;

use super::c_api::sample_u32;
use super::claims_set;
use super::notices_resolve::notice_script;
use super::owners_find;
use super::place_resolve::{cue_state, static_id};
use super::state::{STATE, count};
use super::types::{NOTICE_CAMERA, SLOT_ONCE, SLOTS_U32, STATE_DISABLED};

/// The forward's call of one cue begins (k, cue) and ends (0, NULL) (mpp_place_call).
pub fn place_call(k: u32, cue_at: Address) {
    let slot = if !cue_at.is_null() && (2..=SLOTS_U32).contains(&k) { k } else { 0 };
    STATE.place_slot.set(slot);
    STATE.place_cue.set(if slot != 0 { cue_at } else { Address::NULL });
}

/// After the call: a static cue nobody owned that the event made fire is slot k's until it waits again
/// (mpp_place_fired).
pub fn place_fired(k: u32, cue_at: Address, before: u32) {
    if super::c_api::armed() == 0 || !(2..=SLOTS_U32).contains(&k) || before != cue::proposed::STATE_WAITING {
        return;
    }
    let after = cue_state(cue_at);
    if after != cue::proposed::STATE_ACTIVE && after != cue::proposed::STATE_COMPLETE {
        return;
    }
    let id = static_id(cue_at);
    if id == 0 || owners_find::slot_of(cue_at) != 0 {
        return;
    }
    if claims_set::claim_id(k | SLOT_ONCE, id) {
        count(&STATE.counts.place_claims);
    }
}

/// The live stream's manager is reset now (mpp_camera_resets).
fn camera_resets(cue_at: Address) -> bool {
    // X4 disables it and lets it listen again in this one frame, on whoever is its player then; in slot k's scope
    // that was slot k's player, and player 1's next stream was heard by nobody
    !cue_at.is_null()
        && sample_u32(cue_at.offset(cue::TARGET_STATE)) == Some(STATE_DISABLED)
        && notice_script(cue_at) == NOTICE_CAMERA
}

/// A frame of a static cue claimed "once", while it waits again: the claim goes (the same frame on every client)
/// (mpp_once_check).
pub fn once_check(cue_at: Address) {
    if STATE.once_count.get() == 0
        || (cue_state(cue_at) != cue::proposed::STATE_WAITING && !camera_resets(cue_at))
    {
        return;
    }
    let id = static_id(cue_at);
    if id == 0 {
        return;
    }
    let n = STATE.count.get() as usize;
    let Some(i) = (0..n).find(|&i| STATE.owners.at(i).cue == id) else {
        return;
    };
    if STATE.owners.at(i).slot & SLOT_ONCE == 0 {
        return;
    }
    // C's memmove of the later claims one down.
    for j in i..n - 1 {
        STATE.owners.set_at(j, STATE.owners.at(j + 1));
    }
    STATE.count.drop_one();
    if STATE.once_count.get() != 0 {
        STATE.once_count.drop_one();
    }
    count(&STATE.counts.place_released);
}
