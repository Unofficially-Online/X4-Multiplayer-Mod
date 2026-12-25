//! The speed at the step boundary: every present player's vote, the session's rule, the cancels, the ramp in
//! ticks, X4's speed word. Main thread, the MoveWorker joined, before the FrameTick of the step.
use x4::float::to_u64_c;
use x4::{Ordering, data, image};

use super::c_api;
use super::c_api::PILOT_SLOTS;
use super::state::STATE;
use super::types::{Cause, DEFAULT_TICK_HZ, FACTOR, RAMP_DOWN_SECONDS, RAMP_UP_SECONDS, Rule};
use super::{own_tell, slots_find};

/// X4's SETA activity number.
const SETA_ACTIVITY: i32 = data::player::proposed::ACTIVITY_SETA as i32;

/// The smoothstep from `from` to `to` after i of n ticks (pure, double; every client computes the same bits)
/// (seta_ramp_at).
pub fn ramp_at(from: f64, to: f64, i: u64, n: u64) -> f64 {
    if n == 0 || i >= n {
        return to;
    }
    let x = i as f64 / n as f64;
    let s = x * x * (3.0 - 2.0 * x);
    from + (to - from) * s
}

/// A ramp's length in ticks at the gate's tick rate, at least 1 (seta_ticks).
pub fn ticks_of(seconds: f64) -> u64 {
    let hz = c_api::tick_hz();
    let t = seconds * f64::from(if hz != 0 { hz } else { DEFAULT_TICK_HZ });
    if t < 1.0 { 1 } else { to_u64_c(t + 0.5) }
}

/// The speed is normal and nothing ramps, runs or is held: a join save may go (seta_at_rest).
pub fn is_at_rest() -> bool {
    let boundary = &STATE.boundary;
    boundary.speed.get() == 1.0
        && boundary.ramp_ticks.get() == 0
        && boundary.engaged.get() == 0
        && boundary.veto.get() == 0
        && STATE.told_ends.load(Ordering::SeqCst) == 0
}

/// Starts a ramp from the speed now to `to` in n ticks, its first step at tick t (seta_ramp).
fn ramp_set(t: u64, to: f64, n: u64) {
    let boundary = &STATE.boundary;
    boundary.ramp_from.set(boundary.speed.get());
    boundary.ramp_to.set(to);
    boundary.ramp_start_tick.set(t.wrapping_sub(1));
    boundary.ramp_ticks.set(n);
    boundary.ramps.bump();
}

/// Writes X4's speed word (TimerBase speed) (seta_word_write).
pub fn word_write(value: f64) {
    image::store_value::<f64>(&data::timer_base::global::SPEED, value);
}

/// The rule: whether these votes of the present players run SETA, the slots that never vote left out
/// (seta_wants).
fn wants(present: u32, voters: u32) -> bool {
    let humans = present & !STATE.skip.get();
    // host: the lowest present slot that plays
    let host = humans & humans.wrapping_neg();
    let voters = voters & humans;
    match STATE.rule.get() {
        Rule::ALL => humans != 0 && voters == humans,
        Rule::MAJORITY => humans != 0 && 2 * voters.count_ones() > humans.count_ones(),
        Rule::HOST => host != 0 && (voters & host) != 0,
        _ => false,
    }
}

/// The present slots and those asking for SETA in the step of tick t (bit k-1 each).
fn votes_read(t: u64) -> (u32, u32) {
    let (mut present, mut requests) = (0u32, 0u32);
    let n = slots_find::slot_total();
    for k in 1..=n {
        if !slots_find::is_present(k, t) {
            continue;
        }
        present |= 1u32 << (k - 1);
        let player = slots_find::player_of(k);
        if !player.is_null()
            && let Some(activity) = player.offset(data::player::ACTIVITY).read::<i32>()
            && activity == SETA_ACTIVITY
        {
            requests |= 1u32 << (k - 1);
        }
    }
    (present, requests)
}

/// The speed of the step of tick t (seta_step).
pub fn step(t: u64) {
    if c_api::armed() == 0 {
        return;
    }
    let boundary = &STATE.boundary;
    let cancels = STATE.cancel_mask.swap(0, Ordering::SeqCst) as u32;
    let (present, mut requests) = votes_read(t);
    if own_tell::is_loading() {
        // the votes the records told; a save's own ones at the first step
        let start = boundary.present_seen.get() == 0 && t <= 1;
        requests = if start { requests } else { STATE.book.get() } & present;
        STATE.book.set(requests);
    }
    STATE.clear.set(0);
    // A cancel ends every vote (the session's rule, any mode): while SETA runs, X4's interruption of any player
    // (its conditions, the STOP key, game over) or a voter turning it off; at any time a player joining or
    // leaving, a client the relay saw fall behind, and the first step of a session whose save holds requests.
    // Every SETA activity ends in this step's frame (votes_verify); the requests still on until then are held.
    let running = boundary.engaged.get() != 0 || boundary.speed.get() != 1.0;
    let seen = boundary.present_seen.get() != 0;
    let joined = if seen { present & !boundary.present_mask.get() } else { 0 };
    let left = if seen { boundary.present_mask.get() & !present } else { 0 };
    let withdrew = if boundary.engaged.get() != 0 {
        boundary.request_mask.get() & present & !requests & !cancels & !boundary.veto.get()
    } else {
        0
    };
    let (cause, who) = if !seen && t <= 1 && requests != 0 {
        (Cause::START, requests)
    } else if left != 0 {
        (Cause::LEFT, left)
    } else if joined != 0 {
        (Cause::JOINED, joined)
    } else if stall_at(t) {
        (Cause::STALL, 0)
    } else if running && cancels != 0 {
        (Cause::INTERRUPT, cancels)
    } else if withdrew != 0 {
        (Cause::WITHDREW, withdrew)
    } else {
        (Cause::NONE, 0)
    };
    if cause != Cause::NONE && (running || requests != 0) {
        cancel_apply(t, cause, who, requests, running);
    } else {
        // an interrupted request counts again once its activity was off
        boundary.veto.set((boundary.veto.get() | cancels) & requests);
        let want = i32::from(wants(present, requests & !boundary.veto.get()));
        if want != boundary.engaged.get() {
            boundary.engaged.set(want);
            if want != 0 {
                ramp_set(t, FACTOR, ticks_of(RAMP_UP_SECONDS));
                boundary.engages.bump();
            } else {
                ramp_set(t, 1.0, ticks_of(RAMP_DOWN_SECONDS));
                boundary.drops.bump();
            }
        }
    }
    boundary.present_mask.set(present);
    boundary.present_seen.set(1);
    boundary.request_mask.set(requests);
    if boundary.ramp_ticks.get() != 0 {
        let i = t.wrapping_sub(boundary.ramp_start_tick.get());
        boundary.speed.set(ramp_at(
            boundary.ramp_from.get(),
            boundary.ramp_to.get(),
            i,
            boundary.ramp_ticks.get(),
        ));
        if i >= boundary.ramp_ticks.get() {
            boundary.ramp_ticks.set(0);
        }
    }
    word_write(boundary.speed.get());
    boundary.written.set(boundary.speed.get());
    c_api::set_step_speed(boundary.speed.get());
    boundary.steps.bump();
    if boundary.speed.get() != 1.0 {
        boundary.fast_steps.bump();
        boundary.game_fast_seconds.set(boundary.game_fast_seconds.get() + c_api::step_dt());
    }
}

/// A cancel at tick t: every SETA activity ends in this step's frame, the requests are held, a running SETA
/// ramps down (a voter withdrew, as X4's own ramp down) or goes back to normal at once.
fn cancel_apply(t: u64, cause: Cause, who: u32, requests: u32, running: bool) {
    let boundary = &STATE.boundary;
    STATE.clear.set(1);
    if own_tell::is_loading() {
        // at the next replay, on every PC (own_tell::votes_end)
        STATE.told_ends.fetch_or(((1u32 << slots_find::slot_total()) - 1) as i32, Ordering::SeqCst);
    }
    STATE.clears.bump();
    boundary.veto.set(boundary.veto.get() | requests);
    STATE.cause.set(cause);
    STATE.cause_mask.set(who);
    STATE.cause_tick.set(t);
    if running {
        boundary.engaged.set(0);
        if cause == Cause::WITHDREW {
            // X4's own ramp down
            ramp_set(t, 1.0, ticks_of(RAMP_DOWN_SECONDS));
            boundary.drops.bump();
        } else {
            // at once
            boundary.speed.set(1.0);
            boundary.ramp_ticks.set(0);
            boundary.forced.bump();
        }
    }
}

/// The stall mark on tick t: a stock record that applies at t says its client stood still a second or more.
/// Records are inputs every client holds alike, so every client cancels at t (seta_stall_at).
pub fn stall_at(t: u64) -> bool {
    if let Some(stall_test) = STATE.stall_test.get() {
        return c_api::stall_test_call(stall_test, t) != 0;
    }
    for k in 1..=PILOT_SLOTS {
        if (c_api::stock_slot_mask() >> (k - 1)) & 1 == 0 {
            continue;
        }
        if c_api::staged_hitch(k, t) != 0 {
            return true;
        }
    }
    false
}

/// Stop 3: X4's speed word is what the gate wrote, or normal after a noted cancel; unarmed, normal
/// (seta_speed_ok).
pub fn speed_ok() -> bool {
    let word = image::load_value::<f64>(&data::timer_base::global::SPEED);
    if c_api::armed() == 0 {
        return word == 1.0;
    }
    word == STATE.boundary.written.get() || (word == 1.0 && STATE.cancel_mask.load(Ordering::SeqCst) != 0)
}
