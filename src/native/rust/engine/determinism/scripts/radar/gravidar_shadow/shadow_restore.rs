//! gravidar.h's restore, at the stop: the window closed, then the three sites given back where they are still ours.
use x4::Ordering;

use super::sites_verify::{Sites, sites_state};
use super::sites_write::patch;
use super::state::{STATE, stage_set};
use super::window_set::close;

/// Give the sites back (C's gshadow_restore).
pub fn restore() {
    if !STATE.installed.is_set() {
        return;
    }
    close();
    if sites_state() == Sites::Ours && patch(false) {
        STATE.installed.set(false);
        STATE.restored.set(true);
        STATE.verify_on.store(1, Ordering::Relaxed);
        STATE.patched.swap(0, Ordering::SeqCst);
        stage_set(c"restored");
    }
}
