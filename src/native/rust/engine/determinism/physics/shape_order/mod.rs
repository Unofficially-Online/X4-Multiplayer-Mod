//! Shape order: compound children stay in build order on every client, whatever the asset loader's timing. A
//! stand-in child replaced after its collision file loaded goes back to its stand-in's index; 'wait' repeats the
//! step's pre-pass until X4's loader is through with every file asked for; 'sync' loads a missing file before the part is built. Every replaced
//! body gets the mass of its final shape. Stop 135. On in every session: native_gate_shape_order = 'sync',
//! native_gate_shape_keep = true. C twin: determinism/physics/shape_order.h. History: docs/native/history/shape_order.md

pub mod c_api;

mod child_write;
mod file_count;
mod file_find;
mod hang_write;
mod hook_arm;
mod hook_restore;
mod keep_set;
mod lua_export;
mod notify_filter;
mod prepass_apply;
mod removal_latch;
mod request_filter;
mod requests_read;
mod site_verify;
mod state;
mod status_write;
mod types;

use core::ffi::CStr;

use x4::{CText, Ordering};

use state::STATE;
use types::{BOOT_ADMITTED, PLACE, WAIT};

/// Pure mode resolver: downgrades blocking `SYNC`/`WAIT` to async `PLACE` while strictly solo under
/// `X4MP_SPLIT_ATTENTION=2`, returning automatically to `armed_mode` whenever merged or in a quiet window.
pub const fn effective_mode(armed_mode: i32, solo_async: bool) -> i32 {
    if solo_async && armed_mode >= WAIT { PLACE } else { armed_mode }
}

/// Active shape-order mode for the current step (never mutates `STATE.mode`).
pub fn active_mode() -> i32 {
    let armed = STATE.mode.get();
    if armed < WAIT || c_api::boot_phase() != BOOT_ADMITTED {
        return armed;
    }
    effective_mode(armed, crate::determinism::physics::mass_traffic::solo_async_active(c_api::stats_issued()))
}

/// A failure: the stage named, the failure counted (the next tick check stops the gate); always false (C's
/// sorder_fail).
pub fn fail(why: &'static CStr) -> bool {
    STATE.stage.set(CText::of(why));
    STATE.failures.fetch_add(1, Ordering::SeqCst);
    false
}

/// In-place moves and mass requests: every frame after arming, the MoveWorker only (and a late join's admission,
/// where it stands), no failure yet (C's sorder_ready).
pub fn ready() -> bool {
    STATE.installed.is_set()
        && c_api::stats_active() != 0
        && c_api::makes_here() != 0
        && STATE.failures.load(Ordering::SeqCst) == 0
}

/// Waiting and synchronous loads: admitted frames only (C's sorder_live).
pub fn live() -> bool {
    ready() && c_api::boot_phase() == BOOT_ADMITTED
}

#[cfg(test)]
mod tests {
    use super::effective_mode;
    use super::types::{OFF, PLACE, SYNC, WAIT};

    /// Solo bubble downgrades `SYNC`/`WAIT` to async `PLACE`; merged bubble restores `SYNC`/`WAIT` immediately.
    #[test]
    fn effective_mode_downgrades_solo_and_restores_on_merge() {
        assert_eq!(effective_mode(SYNC, true), PLACE);
        assert_eq!(effective_mode(WAIT, true), PLACE);
        assert_eq!(effective_mode(PLACE, true), PLACE);
        assert_eq!(effective_mode(OFF, true), OFF);

        assert_eq!(effective_mode(SYNC, false), SYNC);
        assert_eq!(effective_mode(WAIT, false), WAIT);
        assert_eq!(effective_mode(PLACE, false), PLACE);
        assert_eq!(effective_mode(OFF, false), OFF);
    }
}
