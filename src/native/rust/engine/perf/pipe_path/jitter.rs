//! X4MP_TEST_JOIN_JITTER=1 beside X4MP_PIPE_PATH (test only, one client): the pass begins up to 2 ms late and its
//! groups up to 2 ms later still, by that client's own clock. The other client's pass is not touched: a desync is
//! the switch's. No random stream of the simulation is read.
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::{Row, os};

/// The setting, while the switch is on.
static ENABLED: AtomicBool = AtomicBool::new(false);
/// Calls reaching each scheduling point.
static CALLS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// At most two milliseconds a call.
const LIMIT: u64 = 2_000_000;

/// Read the setting (the arm; `armed`: the switch is on).
pub(super) fn arm(armed: bool) {
    ENABLED.store(armed && super::one(c"X4MP_TEST_JOIN_JITTER"), Relaxed);
}

/// Before the pass (false) and again before its groups (true): this thread spins for a while of its clock's choice.
pub(crate) fn path(groups: bool) {
    if !ENABLED.load(Relaxed) {
        return;
    }
    CALLS[usize::from(groups)].fetch_add(1, Relaxed);
    let start = os::now_ns();
    let ns = (start.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 16) % (LIMIT + 1);
    while os::now_ns().saturating_sub(start) < ns {
        core::hint::spin_loop();
    }
}

/// The jit_* fields (only while it is on).
pub(super) fn status(row: &mut Row<'_>) {
    if ENABLED.load(Relaxed) {
        row.u64("jit_path", CALLS[0].load(Relaxed));
        row.u64("jit_groups", CALLS[1].load(Relaxed));
    }
}
