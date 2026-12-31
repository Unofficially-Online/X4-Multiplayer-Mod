//! X4's bytes back: at the replay's last pass, at a failed install, and at the stop. Restored when no wanted
//! entry is left patched.
use x4::image;
use x4::state::CText;

use super::c_api;
use super::entries_filter::is_wanted;
use super::pins_verify::verify_bytes;
use super::state::STATE;
use super::types::{JUMP_BYTES, WAIT_OFF};

/// X4's bytes back at every entry still ours, last entry first; restored when no wanted entry is left patched
/// (uiguard_uninstall).
pub fn restore_entries() {
    let base = c_api::image_base();
    let count = c_api::guard_count();
    for i in (0..count).rev() {
        let at = image::address_in(base, c_api::entry_rva(i));
        if STATE.on.at(i as usize) == 0 || !verify_bytes(at, c_api::patched_bytes(i), JUMP_BYTES) {
            continue;
        }
        if c_api::swap(c_api::entry_rva(i), c_api::patched_bytes(i), c_api::entry_bytes(i)) != 0 {
            STATE.on.set_at(i as usize, 0);
            STATE.wait_only.set_at(i as usize, 0);
        }
    }
    let mut clean = true;
    for i in 0..count {
        let at = image::address_in(base, c_api::entry_rva(i));
        if (STATE.on.at(i as usize) != 0 || !verify_bytes(at, c_api::entry_bytes(i), JUMP_BYTES))
            && (is_wanted(i) || STATE.wait_only.at(i as usize) != 0)
        {
            clean = false;
        }
    }
    STATE.restored.set(i32::from(clean));
    STATE.live.set(0);
    if clean {
        STATE.installed.set(0);
    }
}

/// The replay's stop (uiguard_restore): the guard off and X4's bytes back; "restore_refused" when some stay ours.
pub fn restore() {
    if c_api::guard_armed() == 0 {
        return;
    }
    STATE.live.set(0);
    STATE.wait.set(WAIT_OFF);
    if STATE.installed.get() != 0 {
        restore_entries();
    }
    if STATE.installed.get() != 0 {
        STATE.stage.set(CText::of(c"restore_refused"));
    }
}
