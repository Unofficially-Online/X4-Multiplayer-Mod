//! Restore the reload branch at the stop. Only a leave for the start menu cancels a held reload.
use super::branch_swap::{original, patched, swap};
use super::state::STATE;

/// A later reload requested after the restore belongs to X4.
fn should_drop(leave: i32, dropped: i32, held: i32) -> bool {
    leave != 0 && dropped == 0 && held != 0
}

/// Clear X4's pending flag once, keeping the held tick for a second query after the restore.
fn drop_held() {
    if !should_drop(STATE.leave.get(), STATE.dropped.get(), STATE.held.get()) {
        return;
    }
    let flag = STATE.flag.get();
    if !flag.is_null() && flag.load_plain::<u8>() != 0 {
        flag.store_plain(0u8);
        STATE.dropped.set(1);
        STATE.dropped_since.set(STATE.first_tick.get());
    }
}

/// The probe may announce the leave before the stop or immediately after the restore.
pub fn leave_now() {
    STATE.leave.set(1);
    if STATE.armed.get() != 0 && STATE.patched.get() == 0 {
        drop_held();
    }
}

/// Clear the held flag before the branch is restored. Never replace a word that is no longer ours.
pub fn uninstall() -> bool {
    if STATE.patched.get() != 0 {
        drop_held();
        if swap(patched(), original()) {
            STATE.patched.set(0);
        }
    }
    STATE.patched.get() == 0
}

#[cfg(test)]
mod tests {
    use super::should_drop;

    /// Ordinary stops, later requests and repeated drops leave the flag alone.
    #[test]
    fn only_the_held_reload_is_cancelled() {
        assert!(should_drop(1, 0, 1));
        assert!(!should_drop(0, 0, 1));
        assert!(!should_drop(1, 1, 1));
        assert!(!should_drop(1, 0, 0));
    }
}
