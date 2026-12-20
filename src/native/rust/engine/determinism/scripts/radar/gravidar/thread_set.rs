//! The idle radar thread made ready for a gated pass: its random word keyed and its game time synced as X4's
//! SyncThreadGameTime does (C's gravidar_thread_prepare).
use x4::data::{thread, thread_state, timer, timer_base};
use x4::sync::X4Lock;
use x4::{Address, Ordering, gate, image};

use super::c_api;
use super::state::STATE;
use super::types::FRAME_DOMAIN;

/// One more clock failure (C's InterlockedIncrement64(&gravidar_time_failures)).
fn time_failure_count() {
    STATE.thread.time_failures.fetch_add(1, Ordering::SeqCst);
}

/// The idle radar thread's word keyed and its clock synced for the pass; false when its TLS block is not
/// found or X4's clock went back (C's gravidar_thread_prepare).
pub fn thread_prepare() -> bool {
    let thread = &STATE.thread;
    if (thread.key_all.load(Ordering::Relaxed) != 0 || thread.time_sync.load(Ordering::Relaxed) != 0)
        && thread.slot.get().is_null()
    {
        thread.slot.set(c_api::find_slot());
        if thread.slot.get().is_null() {
            time_failure_count();
            return false;
        }
        if thread.rng.get().is_null() {
            thread.rng.set(thread.slot.get().offset(thread_state::RNG_STATE));
        }
    }
    if thread.key_all.load(Ordering::Relaxed) != 0 && !thread.rng.get().is_null() {
        thread.rng.get().store_plain::<u64>(c_api::lockstep_seed(FRAME_DOMAIN, gate::tick(), 0, 0, 0, 0));
    }
    if thread.time_sync.load(Ordering::Relaxed) != 0 {
        let lock = X4Lock::at(image::address(timer_base::global::LOCK.rva));
        let now = lock.plain(|| image::load_value::<f64>(&timer::global::GAME_TIME));
        let slot: Address = thread.slot.get();
        let before_bits = slot.offset(thread_state::GAME_TIME).load_plain::<u64>();
        let mut before = f64::from_bits(before_bits);
        if thread.time_syncs.get() == 0 {
            let (ahead, lead) = c_api::threads_ahead(now);
            thread.threads_ahead.set(ahead);
            thread.threads_lead_ms.set(lead);
        }
        if now.is_finite()
            && now < before
            && first_sync(thread.again_reused.get(), thread.time_syncs.get(), thread.time_again.get())
        {
            before = 0.0;
            thread.time_again.bump();
        }
        if !now.is_finite() || now < before {
            time_failure_count();
            return false;
        }
        if before != now {
            thread.time_stale.bump();
        }
        slot.offset(thread::GAME_TIME_PREVIOUS).store_plain::<u64>(before.to_bits());
        slot.offset(thread_state::GAME_TIME).store_plain::<u64>(now.to_bits());
        thread.time_syncs.bump();
    }
    true
}

/// The in-place reload's radar clock back to a fresh process's 0 at the start menu's reset, the worker idle
/// (C's gravidar_again_zero_at); a process's first load never comes here.
pub fn again_zero_at(slot: Address, idle: bool, armed: bool) -> bool {
    // The radar thread outlives an in-place reload (the resync) and keeps the finished session's clock, ahead
    // of the save's time; a pass of the load, before the first gated frame, stamped its events with it (due
    // at a later, per-PC step).
    let thread = &STATE.thread;
    thread.again_armed.set(i32::from(armed));
    thread.again_slot.set(if armed { slot } else { Address::NULL });
    if !armed || slot.is_null() {
        return false;
    }
    if !idle {
        thread.again_busy.bump();
        return false;
    }
    let before = f64::from_bits(slot.offset(thread_state::GAME_TIME).load_plain::<u64>());
    if !zero_wanted(before) {
        return false;
    }
    thread.again_clock_ms.set(clock_ms(before));
    slot.offset(thread::GAME_TIME_PREVIOUS).store_plain::<u64>(0f64.to_bits());
    slot.offset(thread_state::GAME_TIME).store_plain::<u64>(0f64.to_bits());
    thread.again_zeroed.bump();
    true
}

/// The start menu's reset (core/gate.c lua_again_clock_reset): the thread found by its name, the worker idle
/// (C's gravidar_again_zero).
pub fn again_zero(armed: bool) -> bool {
    if !armed {
        return again_zero_at(Address::NULL, false, false);
    }
    again_zero_at(c_api::find_slot(), c_api::worker_idle(AGAIN_IDLE_WAIT_MS), true)
}

/// A pass let through before the first gated frame (passes_apply::defer): the reused thread's clock no later
/// than the world's (C's gravidar_early_clamp).
pub fn early_clamp() -> bool {
    let thread = &STATE.thread;
    let slot = thread.again_slot.get();
    if thread.again_armed.get() == 0 || thread.again_reused.get() == 0 || slot.is_null() {
        return false;
    }
    let before = f64::from_bits(slot.offset(thread_state::GAME_TIME).load_plain::<u64>());
    let lock = X4Lock::at(image::address(timer_base::global::LOCK.rva));
    let now = lock.plain(|| image::load_value::<f64>(&timer::global::GAME_TIME));
    let previous = f64::from_bits(slot.offset(thread::GAME_TIME_PREVIOUS).load_plain::<u64>());
    let Some((clock, last)) = clamp_to(before, previous, now) else {
        return false;
    };
    if !c_api::worker_idle(0) {
        return false;
    }
    slot.offset(thread::GAME_TIME_PREVIOUS).store_plain::<u64>(last.to_bits());
    slot.offset(thread_state::GAME_TIME).store_plain::<u64>(clock.to_bits());
    thread.early_clamped.bump();
    true
}

/// The start menu waits this long for a radar pass still running before it leaves the clock.
const AGAIN_IDLE_WAIT_MS: u32 = 2000;

/// A kept clock is zeroed unless it is a fresh one already.
fn zero_wanted(before: f64) -> bool {
    before != 0.0
}

/// The clock found, in ms for the row (0 when not a plain positive time).
fn clock_ms(before: f64) -> u64 {
    if before.is_finite() && before > 0.0 && before < 1e12 {
        x4::float::to_u64_c(before * 1000.0) // inside u64 by the guard above
    } else {
        0
    }
}

/// The clamped (clock, previous) when the clock is ahead of a finite world time; None otherwise.
fn clamp_to(before: f64, previous: f64, now: f64) -> Option<(f64, f64)> {
    if !now.is_finite() || before.partial_cmp(&now) != Some(core::cmp::Ordering::Greater) {
        return None;
    }
    Some((now, if previous <= now { previous } else { now }))
}

/// Only the first sync of a reused thread can carry over the previous world's later time.
fn first_sync(reused: i32, syncs: u64, resets: u64) -> bool {
    reused != 0 && syncs == 0 && resets == 0
}

/// Only the first sync of a reused session may reset its clock.
#[test]
fn reset_once_per_reuse() {
    assert!(first_sync(1, 0, 0));
    assert!(!first_sync(0, 0, 0));
    assert!(!first_sync(1, 1, 0));
    assert!(!first_sync(1, 0, 1));
}

/// A stale clock found at the start menu's reset is zeroed; a fresh one (0) is left.
#[test]
fn stale_clock_zeroed_at_again_reset() {
    assert!(zero_wanted(7300.5));
    assert!(zero_wanted(f64::NAN));
    assert!(!zero_wanted(0.0));
    assert_eq!(clock_ms(7300.5), 7_300_500);
    assert_eq!(clock_ms(f64::INFINITY), 0);
    assert_eq!(clock_ms(-1.0), 0);
}

/// A clock ahead of the world's before the first gated frame is clamped to it; one behind or equal is left.
#[test]
fn early_clock_clamped() {
    assert_eq!(clamp_to(7300.5, 7300.4, 7200.25), Some((7200.25, 7200.25)));
    assert_eq!(clamp_to(7300.5, 7100.0, 7200.25), Some((7200.25, 7100.0)));
    assert_eq!(clamp_to(7300.5, f64::NAN, 7200.25), Some((7200.25, 7200.25)));
    assert_eq!(clamp_to(7100.0, 7000.0, 7200.25), None);
    assert_eq!(clamp_to(7200.25, 7000.0, 7200.25), None);
    assert_eq!(clamp_to(7300.5, 7000.0, f64::NAN), None);
    assert_eq!(clamp_to(f64::NAN, 7000.0, 7200.25), None);
}
