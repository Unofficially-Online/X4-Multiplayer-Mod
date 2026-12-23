//! The seal at the first live frame (main thread): it waits for an import write in progress, then closes
//! writes for good; the per-thread caches hold from here on and the reverse index is made at once.
use x4::Ordering;

use super::reverse_find::{build_locked, valid};
use super::state::{EPOCH, SEALED, STATE, TABLE};

/// Seal the table (C's world_identity_seal).
pub fn seal() {
    if TABLE.get().is_none() || SEALED.load(Ordering::SeqCst) != 0 {
        return;
    }
    STATE.lock.with_exclusive(|| {
        let mode = crate::determinism::step_checks::mode(c"X4MP_ID_STEP");
        super::phase(mode);
        SEALED.swap(1, Ordering::SeqCst);
        STATE.epochs.bump();
        EPOCH.swap(STATE.epochs.get(), Ordering::SeqCst);
    });
    STATE.rev_lock.with_exclusive(|| {
        let epoch = EPOCH.load(Ordering::Acquire);
        if !valid() || STATE.rev_epoch.get() != epoch {
            build_locked();
        }
    });
}
