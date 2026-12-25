//! The frame hook: in U::Player's Move of every player object (in its slot's scope), a voter's conditions are
//! asked as X4's own SETA step asks them; a cancel decided at the boundary ends the vote here.
use x4::{Address, Ordering, data, gate};

use super::c_api;
use super::state::STATE;
use super::types::{FACTOR, Rule};
use super::{cancels_apply, conditions_read, own_tell, slots_find};

/// X4's SETA activity number.
pub const SETA_ACTIVITY: i32 = data::player::proposed::ACTIVITY_SETA as i32;
/// X4's conditions' reason "hit within the last real second" (a running SETA ends for any player).
const REASON_HIT: i32 = data::player::proposed::SETA_BLOCKED_HIT as i32;
/// X4's conditions' reason "under fire" (a running SETA ends for any player).
const REASON_UNDER_FIRE: i32 = data::player::proposed::SETA_BLOCKED_UNDER_FIRE as i32;

/// U::Player's Move through our stub, for every player object, UI thread only (seta_frame).
pub fn frame(player: Address) {
    STATE.calls.frames.fetch_add(1, Ordering::SeqCst);
    if c_api::armed() == 0 || !gate::active() || gate::tick() == 0 || !gate::on_frame_thread() {
        return;
    }
    let k = slots_find::slot_of(player);
    if k == 0 {
        return;
    }
    let Some(activity) = player.offset(data::player::ACTIVITY).read::<i32>() else {
        return;
    };
    if own_tell::is_loading() {
        // the rest at the replay, on every PC (own_tell::votes_end)
        own_tell::judge(k, player, activity == SETA_ACTIVITY);
        return;
    }
    if k == 1 {
        charge();
    }
    if activity != SETA_ACTIVITY {
        non_voter_verify(k, player);
        return;
    }
    if STATE.clear.get() != 0 {
        // a cancel ends every vote: this step's frame ends this one
        cancels_apply::activity_stop(k, player);
        return;
    }
    STATE.calls.checks.fetch_add(1, Ordering::SeqCst);
    let reason = conditions_read::conditions(player);
    if reason > 0 {
        cancels_apply::interrupt(k, player, reason);
    }
}

/// The player object's activity is SETA (seta_votes).
pub fn is_voting(player: Address) -> bool {
    !player.is_null() && player.offset(data::player::ACTIVITY).read::<i32>() == Some(SETA_ACTIVITY)
}

/// X4's own step tells md/modes.xml once its ramp is done ('activitycharged': the cockpit tint stops pulsing); here for
/// player 1 (MD's player) once the session's SETA runs at full speed, in its Move as X4's step does (sector loading on:
/// at the replay) (seta_charge).
pub fn charge() {
    let boundary = &STATE.boundary;
    if boundary.engaged.get() == 0 {
        STATE.charged.set(0);
    } else if boundary.speed.get() == FACTOR
        && STATE.charged.get() == 0
        && STATE.clear.get() == 0
        && if own_tell::is_loading() {
            STATE.book.get() & 1 != 0
        } else {
            is_voting(slots_find::player_of(1))
        }
    {
        STATE.charged.set(1);
        c_api::charged_post(SETA_ACTIVITY);
    }
}

/// A running SETA of a rule under which slot k, who has not voted, still ends it when in danger (majority, host).
pub fn is_non_voter_heard(k: u32) -> bool {
    let boundary = &STATE.boundary;
    let rule = STATE.rule.get();
    (boundary.engaged.get() != 0 || boundary.speed.get() != 1.0)
        && (rule == Rule::MAJORITY || rule == Rule::HOST)
        && (STATE.skip.get() >> (k - 1)) & 1 == 0
}

/// Hit or under fire: X4's reasons that end a running SETA for any player.
pub fn is_danger(reason: i32) -> bool {
    reason == REASON_HIT || reason == REASON_UNDER_FIRE
}

/// Majority and host: a player who has not voted still ends a running SETA when X4 says it is in danger (hit,
/// under fire); its other reasons (on foot, in a conversation...) are only the asking player's business.
fn non_voter_verify(k: u32, player: Address) {
    if is_non_voter_heard(k) {
        STATE.calls.checks.fetch_add(1, Ordering::SeqCst);
        let reason = conditions_read::conditions(player);
        if is_danger(reason) {
            cancels_apply::note(k, reason);
        }
    }
}
