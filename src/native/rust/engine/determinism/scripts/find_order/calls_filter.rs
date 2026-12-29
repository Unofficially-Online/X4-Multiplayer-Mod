//! The admission both sites share: a call is measured only from its own site, while armed and a session runs, on
//! the UI thread; every other call is counted and passed through.
use x4::{Address, Ordering, gate};

use super::state::{STATE, count, fail};
use super::types::mode;

/// True to measure the call that returns to `back` (the site's `expected` return); false when it failed (another
/// return address) or is passed through (counted). C's find_order_admit.
pub fn filter_call(back: usize, expected: Address) -> bool {
    let counters = &STATE.counters;
    if back != expected.value() {
        fail(&counters.foreign);
        return false;
    }
    if STATE.install.active.load(Ordering::Acquire) == 0
        || !gate::active()
        || STATE.install.mode.get() == mode::OFF
    {
        count(&counters.passed);
        return false;
    }
    if !gate::on_frame_thread() {
        count(&counters.threads);
        return false;
    }
    true
}
