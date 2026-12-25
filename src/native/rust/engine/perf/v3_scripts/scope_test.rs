//! X4MP_TEST_SCOPE beside X4MP_V3_SCRIPTS (test only, one client): player 2's scope opens before the scripts of every
//! step, while the pass runs. In a game a script opens one now and then, and the pass asks for a player's throttle once a
//! step: the two meet in one step of many hundreds. Here they meet in nearly every step.
//!   1  as a script would: the pass is waited for first (`pipe_path::before_scope`). The other clients must stay equal.
//!   2  without that wait, and open until the pass is over: this client's pass reads player 2's words for player 1's.
//!      It must part from the others, else the test shows nothing.
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::Row;

use super::super::{pipe_path::writers, switches};
use crate::players::slots::pilot_slots;

/// The player whose scope opens: one that every game of two has.
const PLAYER: u32 = 2;
/// As a script would.
const WAITS: u32 = 1;
/// Without the wait.
const RACES: u32 = 2;

/// The setting.
static MODE: AtomicU32 = AtomicU32::new(0);
/// The scope now opened is one without the wait (frame thread).
static RACING: AtomicBool = AtomicBool::new(false);
/// Scopes opened, and refused (no player 2, or X4 inside a call).
static OPENED: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// The setting's value; anything else is off.
fn parse(length: u32, first: u8) -> u32 {
    match (length, first) {
        (1, b'1') => WAITS,
        (1, b'2') => RACES,
        _ => 0,
    }
}

/// Read the setting (the arm; `on`: the scripts have their new place).
pub(super) fn arm(on: bool) {
    let mut value = [0; 4];
    let length = switches::setting(c"X4MP_TEST_SCOPE", &mut value);
    MODE.store(if on { parse(length, value[0]) } else { 0 }, Relaxed);
    for counter in &OPENED {
        counter.store(0, Relaxed);
    }
}

/// The scope being opened leaves the wait out.
pub(crate) fn races() -> bool {
    RACING.load(Relaxed)
}

/// Before the step's scripts (frame thread).
pub(super) fn run() {
    let mode = MODE.load(Relaxed);
    if mode == 0 {
        return;
    }
    RACING.store(mode == RACES, Relaxed);
    let open = pilot_slots::scope_enter(PLAYER);
    RACING.store(false, Relaxed);
    OPENED[usize::from(!open)].fetch_add(1, Relaxed);
    if !open {
        return;
    }
    if mode == RACES {
        writers::wait_for_pass();
    }
    let _ = pilot_slots::scope_leave(PLAYER); // a failed leave is kept and named by the scope itself
}

/// The scope_test fields: the setting, scopes opened, refused (only while it is on).
pub(super) fn fields(row: &mut Row<'_>) {
    let mode = MODE.load(Relaxed);
    if mode != 0 {
        row.uint("scope_test", mode);
        row.u64("scope_test_open", OPENED[0].load(Relaxed));
        row.u64("scope_test_refused", OPENED[1].load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unset and anything unknown are off.
    #[test]
    fn the_setting_takes_two_values() {
        assert_eq!((parse(0, 0), parse(1, b'0'), parse(1, b'3'), parse(2, b'1')), (0, 0, 0, 0));
        assert_eq!((parse(1, b'1'), parse(1, b'2')), (WAITS, RACES));
    }
}
