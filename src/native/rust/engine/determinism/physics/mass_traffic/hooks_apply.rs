//! The four hooks retain the original Win32 return values and the caller's output pointers.
use x4::data::{mass_traffic, move_worker};
use x4::{Address, Row, gate, image, os, thread};

use super::types::{
    ACT_GIVE_UP, ACT_NOTE, ACT_PAY, ACT_SAVE_GOING, ACT_SAVE_HELD, ACT_WAIT, GIVE_UP_MS, NOTE_MS, OFF,
    QUIT_MS, SYNC,
};
use super::{c_api, join_apply, passes_hold};
use crate::diagnostics::crash_note::note_aside;

/// Reset the per-frame counters only on the first counted try of a new frame.
fn roll() {
    if c_api::FRAME.get() != gate::tick() {
        c_api::FRAME.set(gate::tick());
        c_api::reset_tries();
        c_api::reset_skips();
    }
}

/// Pure predicate deciding whether a failed `TryEnterCriticalSection` on `g_MassTrafficLock` is fatal.
/// Suppressed only when the local player is strictly solo under `X4MP_SPLIT_ATTENTION=2`.
const fn should_fail_on_skip(mode: i32, joins: u64, solo_skip_allowed: bool) -> bool {
    mode == SYNC && joins != 0 && !solo_skip_allowed
}

/// Count a failed try after a synchronized pass has joined as a gate failure (suppressed when solo-async).
fn skipped() {
    c_api::count_try_failed();
    c_api::count_frame_failed();
    if c_api::FIRST_SKIP.get() == 0 {
        c_api::FIRST_SKIP.set(if gate::tick() != 0 { gate::tick() } else { 1 });
    }
    let traffic = c_api::traffic();
    if should_fail_on_skip(
        traffic.fields().mode.get(),
        traffic.fields().joins.get(),
        join_apply::solo_traffic_skip_allowed(gate::tick()),
    ) {
        c_api::fail(c"skipped");
    }
}

/// Try the lock first, draining an in-flight solo traffic pass immediately if a bubble just merged.
pub fn try_enter(lock: Address) -> i32 {
    if lock == image::address(mass_traffic::global::LOCK.rva)
        && c_api::active() != 0
        && c_api::traffic().fields().mode.get() == SYNC
        && join_apply::traffic_async_in_flight()
        && !join_apply::solo_traffic_skip_allowed(gate::tick())
    {
        join_apply::drain_traffic_on_merge(gate::tick());
    }
    let result = c_api::try_lock(lock);
    if lock == image::address(mass_traffic::global::LOCK.rva)
        && c_api::active() != 0
        && c_api::traffic().fields().mode.get() != OFF
        && (gate::boot_mode() == 0 || gate::boot_phase() == 3)
    {
        roll();
        c_api::count_try();
        c_api::count_frame_try();
        if result == 0 {
            skipped();
        }
    }
    result
}

/// Mark the simulation and render frame ends before publishing the worker's park.
pub fn wait(handle: Address, ms: u32) -> u32 {
    let counted = !handle.is_null() && handle == image::load_global(&move_worker::global::SEM_SIM_START);
    if counted {
        c_api::sim_end();
        c_api::worker_end();
        c_api::count_wait();
    }
    let result = c_api::wait(handle, ms);
    if counted {
        c_api::count_wake();
    }
    result
}

/// Latch the camera poses before the frame-end release can wake any pass.
pub fn pose_release(handle: Address, count: i32, previous: Address) -> i32 {
    if !handle.is_null()
        && handle == image::load_global(&move_worker::global::SEM_SIM_DONE)
        && c_api::active() != 0
    {
        c_api::latch(c_api::traffic().running() || c_api::region().running());
    }
    c_api::release(handle, count, previous)
}

/// Write the complete shutdown diagnostic, including its Windows line ending.
fn note(gave: u64, start: u64, result: u32) {
    let mut line = [0; 256];
    let tick = gate::tick();
    let gives = c_api::GIVES.get().wrapping_sub(gave);
    let elapsed = os::tick_count64().wrapping_sub(start);
    let mut row = Row::begin(&mut line);
    row.format_u64(c"[X4LAN] NATIVE_GATE EXIT_NOTE what=pass_given tick=%llu", tick);
    row.format_u64(c" gives=%llu", gives);
    row.format_u64(c" waited_ms=%llu", elapsed);
    row.format_u32(c" stride=%u", c_api::STRIDE.get());
    row.format_u32(c" result=%u\r\n", result);
    let n = row.end();
    if n > 0 {
        c_api::crash_note(&line[..n as usize]);
    }
}

/// The quit wait's walk (C's mt_quit_walk): the save looked at, the held teardown seen on one slice, the owed
/// pass given its token, the last row.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Walk {
    /// The quit's save was looked at (made, cancelled or none armed).
    pub saved: bool,
    /// The teardown with an owed kick was seen on one slice already.
    pub held_seen: bool,
    /// The owed pass was given its token (once).
    pub paid: bool,
    /// The last long-wait row, in ms since the wait began.
    pub noted: u64,
}

/// The quit wait's next act after a slice (C's mt_quit_next; pure): `owed` a render-only kick waits, `going` the
/// teardown began, `spent` ms waited, `forever` INFINITE asked; a held save needs the teardown seen on two slices.
pub fn next(walk: &mut Walk, owed: bool, going: bool, spent: u64, forever: bool) -> i32 {
    if forever && spent >= GIVE_UP_MS {
        return ACT_GIVE_UP;
    }
    if !walk.saved && going && owed {
        if walk.held_seen {
            walk.saved = true;
            walk.paid = true;
            return ACT_SAVE_HELD;
        }
        walk.held_seen = true;
        return ACT_WAIT;
    }
    if !walk.saved && going {
        walk.saved = true;
        return ACT_SAVE_GOING;
    }
    if walk.saved && owed && !walk.paid {
        walk.paid = true;
        return ACT_PAY;
    }
    if forever && spent.wrapping_sub(walk.noted) >= NOTE_MS {
        walk.noted = spent;
        return ACT_NOTE;
    }
    ACT_WAIT
}

/// One row of the quit wait into the crash note (C's mt_quit_note).
fn quit_note(what: &str, value: i32, spent: u64) {
    let mut line = [0u8; 192];
    let mut row = Row::begin(&mut line);
    row.append_text("[X4LAN] NATIVE_GATE EXIT_NOTE what=")
        .append_text(what)
        .append_text(" tick=")
        .append_u64(gate::tick())
        .append_text(" value=")
        .append_int(value)
        .append_text(" waited_ms=")
        .append_u64(spent)
        .append_text("\r\n");
    let n = row.end();
    if n > 0 {
        c_api::crash_note(&line[..n.unsigned_abs() as usize]); // a c_int above 0: no sign, no loss
    }
}

/// The owed pass's token, with its row (rf_quit_pay: 0 none owed, 1 paid, 2 its release failed).
fn quit_pay(spent: u64) {
    let paid = c_api::quit_pay();
    if paid != 0 {
        quit_note(if paid == 1 { "pass_owed_paid" } else { "pass_owed_failed" }, paid, spent);
    }
}

/// What the long-wait rows say: 2 a kick owed, plus 1 the teardown under way.
fn quit_value() -> i32 {
    2 * c_api::quit_owed() + i32::from(passes_hold::world_going())
}

/// On the main thread only, tell the session about shutdown, return held passes between waits, make or cancel an
/// armed save, give an owed render-only pass its token, and end X4 after GIVE_UP_MS of an endless wait.
pub fn quit_wait(handle: Address, ms: u32) -> u32 {
    if os::thread_id() != c_api::main_thread() {
        return c_api::wait(handle, ms);
    }
    c_api::leave(6);
    c_api::count_quit_wait();
    let gave = c_api::GIVES.get();
    let start = os::tick_count64();
    let mut walk = Walk::default();
    let result = loop {
        passes_hold::teardown_watch();
        let spent = os::tick_count64().wrapping_sub(start);
        let owed = c_api::quit_owed() != 0;
        match next(&mut walk, owed, passes_hold::world_going(), spent, ms == thread::WAIT_FOREVER) {
            ACT_SAVE_HELD => {
                c_api::quit_save(1);
                quit_pay(os::tick_count64().wrapping_sub(start));
            }
            ACT_SAVE_GOING => {
                c_api::quit_save(0);
            }
            ACT_PAY => quit_pay(spent),
            ACT_NOTE => quit_note("quit_wait", quit_value(), spent),
            ACT_GIVE_UP => {
                if !walk.saved {
                    c_api::quit_save(0);
                }
                quit_note("quit_given_up", quit_value(), os::tick_count64().wrapping_sub(start));
                note_aside::write_out_at_end(); // no EXIT_NOTE of the process's end comes behind this
                c_api::end_process();
            }
            _ => {}
        }
        let used = slice_left(ms, start);
        let result = c_api::wait(handle, used);
        if result != thread::WAIT_TIMED_OUT || used == 0 {
            break result;
        }
    };
    if !walk.saved {
        c_api::quit_save(0); // the MoveWorker ended first: the armed save is cancelled, its jobs waited for
    }
    if c_api::GIVES.get() != gave {
        c_api::add_quit_gives(c_api::GIVES.get().wrapping_sub(gave));
        note(gave, start, result);
    }
    result
}

/// The next slice's length: QUIT_MS for an endless wait, else what is left of `ms` (at most QUIT_MS; 0 at its end:
/// the final zero-duration wait).
fn slice_left(ms: u32, start: u64) -> u32 {
    if ms == thread::WAIT_FOREVER {
        return QUIT_MS;
    }
    let elapsed = os::tick_count64().wrapping_sub(start);
    u32::try_from(u64::from(ms).saturating_sub(elapsed).min(u64::from(QUIT_MS))).unwrap_or(QUIT_MS)
}

#[cfg(test)]
mod tests {
    use super::{
        ACT_GIVE_UP, ACT_NOTE, ACT_PAY, ACT_SAVE_GOING, ACT_SAVE_HELD, ACT_WAIT, GIVE_UP_MS, NOTE_MS, OFF,
        SYNC, Walk, next, should_fail_on_skip,
    };

    /// X4's quit x the save (armed and held, the world going, a timed wait), as C's test_mass_traffic.
    #[test]
    fn the_walk_saves_once_pays_once_and_ends_on_time() {
        let mut walk = Walk::default();
        assert_eq!(next(&mut walk, true, false, 0, true), ACT_WAIT);
        assert_eq!(next(&mut walk, true, true, 16, true), ACT_WAIT);
        assert_eq!(next(&mut walk, true, true, 32, true), ACT_SAVE_HELD);
        assert_eq!(next(&mut walk, true, true, 48, true), ACT_WAIT);
        assert_eq!(next(&mut walk, false, true, NOTE_MS, true), ACT_NOTE);
        assert_eq!(next(&mut walk, false, true, GIVE_UP_MS, true), ACT_GIVE_UP);
        let mut going = Walk::default();
        assert_eq!(next(&mut going, false, true, 0, true), ACT_SAVE_GOING);
        assert_eq!(next(&mut going, true, true, 16, true), ACT_PAY);
        assert_eq!(next(&mut going, true, true, 32, true), ACT_WAIT);
        let mut timed = Walk::default();
        assert_eq!(next(&mut timed, false, false, GIVE_UP_MS, false), ACT_WAIT);
    }

    /// `skipped()` suppresses fail-closed stop ONLY when solo-async is active, re-engaging immediately on merge.
    #[test]
    fn skipped_fail_closed_reengages_on_merge() {
        assert!(should_fail_on_skip(SYNC, 1, false));
        assert!(!should_fail_on_skip(SYNC, 1, true));
        assert!(!should_fail_on_skip(SYNC, 0, false));
        assert!(!should_fail_on_skip(OFF, 5, false));
    }
}
