//! Sector loading on: each PC's world holds the enemies and shots of its own sectors, so X4's conditions answer
//! differently on two PCs for one player. The player's own PC judges alone, once a frame, and tells the reason in its
//! stock record (the SETA key's event with a value); every PC notes it at the replay of the same step.
//! The votes too: a player has one activity, and X4's autopilot takes it from SETA for the travel drive at the step this
//! PC's world says, another one on the next PC. So only the voter's own PC reads its activity and tells its vote; every PC
//! counts the votes from the records alone (STATE.book).
use x4::{Address, CText, Ordering, gate};

use super::c_api;
use super::c_api::PILOT_SLOTS;
use super::state::STATE;
use super::types::{ASK_AGAIN_TICKS, REASON_NO_CONTROLS, REASON_NO_SETA, Rule, TELL_OFF, TELL_ON};
use super::{cancels_apply, conditions_read, slots_find, votes_verify};

/// Sector loading is on: the same on every PC for the whole session (seta_loading).
pub fn is_loading() -> bool {
    let test = STATE.loading_test.get();
    if test >= 0 { test != 0 } else { x4::perf_hooks::satt_mode() == 2 }
}

/// A reason X4 reads from the world around the player (hit, under fire, an enemy near...). The two others, no SETA and
/// not at the controls, are the player's own state, the same on every PC, and X4 asks them first (seta_of_world).
pub fn is_of_world(reason: i32) -> bool {
    reason > 0 && reason != REASON_NO_SETA && reason != REASON_NO_CONTROLS
}

/// Whether `reason` ends a SETA now: a voter's by any reason, a running one of a player who has not voted by a hit or
/// fire (majority and host) (seta_ends).
fn is_ending(k: u32, voter: bool, reason: i32) -> bool {
    if voter { reason > 0 } else { votes_verify::is_non_voter_heard(k) && votes_verify::is_danger(reason) }
}

/// The frame of slot k's player: this PC judges its own player's and keeps the reason for the record; X4's answer about
/// any other player is not asked (seta_own_judge).
pub fn judge(k: u32, player: Address, voter: bool) {
    if k != c_api::own_slot() {
        return;
    }
    let own = &STATE.own;
    STATE.calls.checks.fetch_add(1, Ordering::SeqCst);
    let reason = conditions_read::conditions(player);
    own.reason.set(reason);
    if !is_ending(k, voter, reason) {
        own.wanted.set(0);
        own.asked_tick.set(0);
        return;
    }
    let asked = own.asked_tick.get();
    let again = asked == 0 || gate::tick().wrapping_sub(asked) >= ASK_AGAIN_TICKS;
    own.wanted.set(if again { reason } else { 0 });
}

/// This PC's own player's vote against the book: what differs goes into the next record, again after a while
/// (seta_own_vote_look).
fn vote_look() {
    let own = &STATE.own;
    let k = c_api::own_slot();
    own.vote.set(0);
    if k == 0 || k > PILOT_SLOTS {
        return;
    }
    let on = votes_verify::is_voting(slots_find::player_of(k));
    if !on {
        own.held.set(0);
    }
    let vote = on && own.held.get() == 0;
    let asked = own.vote_asked_tick.get();
    if vote == ((STATE.book.get() >> (k - 1)) & 1 != 0) {
        own.vote_asked_tick.set(0);
    } else if asked == 0 || gate::tick().wrapping_sub(asked) >= ASK_AGAIN_TICKS {
        own.vote.set(if vote { TELL_ON } else { TELL_OFF });
    }
}

/// What this PC's record of this tick carries, once: the vote, else X4's reason; 0 none (seta_take).
pub fn take() -> u32 {
    let own = &STATE.own;
    let (vote, reason) = (own.vote.get(), own.wanted.get());
    own.vote.set(0);
    if c_api::armed() != 0 && vote != 0 {
        own.vote_asked_tick.set(gate::tick());
        own.votes.bump();
        return vote as u32;
    }
    own.wanted.set(0);
    if c_api::armed() == 0 || !(1..TELL_ON).contains(&reason) {
        return 0;
    }
    own.asked_tick.set(gate::tick());
    own.asks.bump();
    reason as u32
}

/// Every PC, at the replay of slot k's record: its own PC says that its vote is on or off, or that X4 ends its SETA. That
/// is noted for the next boundary by the book; the vote ends behind the records (votes_end) (seta_told).
pub fn told(k: u32, reason: i32) {
    if c_api::armed() == 0 || k == 0 || k > PILOT_SLOTS || !is_loading() {
        return;
    }
    let bit = 1u32 << (k - 1);
    let book = STATE.book.get();
    if reason == TELL_ON {
        STATE.book.set(book | bit);
        return;
    }
    if reason == TELL_OFF {
        STATE.book.set(book & !bit);
        if k != c_api::own_slot() {
            STATE.book_off.set(STATE.book_off.get() | bit);
        }
        return;
    }
    let voter = book & bit != 0;
    if !is_ending(k, voter, reason) {
        // the vote ended while the reason was on its way
        STATE.own.stale.bump();
        return;
    }
    STATE.own.told.bump();
    cancels_apply::note(k, reason);
    if voter {
        STATE.told_ends.fetch_or(bit as i32, Ordering::SeqCst);
    }
}

/// Every PC, once a step, behind the step's records (pilot_stock's replay, no scope open): the votes that a cancel at the
/// boundary or a player's own PC ended, and MD's word that the ramp is done. X4 runs a far player's Move on that player's
/// own PC only, so nothing every PC needs may wait for it. A vote still on its way stays (seta_end_votes).
pub fn votes_end() {
    if c_api::armed() == 0 || !is_loading() {
        return;
    }
    let ends = STATE.told_ends.swap(0, Ordering::SeqCst) as u32 & STATE.book.get();
    let off = STATE.book_off.get();
    STATE.book.set(STATE.book.get() & !ends);
    STATE.book_off.set(0);
    for k in 1..=slots_find::slot_total() {
        let player = slots_find::player_of(k);
        if (ends >> (k - 1)) & 1 != 0 {
            STATE.own.ended.bump();
        }
        if ((ends | off) >> (k - 1)) & 1 == 0 || !votes_verify::is_voting(player) {
            continue;
        }
        if k == c_api::own_slot() {
            STATE.own.held.set(1);
        }
        let scoped = k > 1 && c_api::slot_enter(k) != 0;
        cancels_apply::activity_stop(k, player);
        if scoped && c_api::slot_leave(k) == 0 {
            c_api::slot_async(CText::of(c"seta_leave"));
        }
    }
    vote_look();
    votes_verify::charge();
}

/// This player's own SETA key or start while X4 refuses it for something in this PC's world: not sent. A SETA that is on
/// is turned off by the key as ever, and what every PC refuses alike goes its usual way (seta_start_kept).
pub fn is_start_kept() -> bool {
    if c_api::armed() == 0
        || STATE.rule.get() == Rule::OFF
        || !is_loading()
        || !is_of_world(STATE.own.reason.get())
    {
        return false;
    }
    let player = slots_find::player_of(c_api::own_slot());
    if player.is_null() || votes_verify::is_voting(player) {
        return false;
    }
    STATE.own.kept.bump();
    STATE.calls.refused.fetch_add(1, Ordering::SeqCst);
    true
}
