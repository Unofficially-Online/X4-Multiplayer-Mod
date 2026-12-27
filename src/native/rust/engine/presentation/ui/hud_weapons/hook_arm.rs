//! gate.hud_weapons(): in a session, on the UI thread: the pins, then kept C's page and nine sites.
use x4::CText;

use super::c_api;
use super::pins_verify;
use super::state::STATE;

/// 1 armed (an identical rerun after a UI reload too); else why= says what refused (C: hudw_arm).
pub fn arm() -> bool {
    if STATE.installed.get() != 0 {
        return true;
    }
    if !x4::gate::active() || !x4::gate::on_frame_thread() {
        STATE.why.set(CText::of(c"late"));
        return false;
    }
    if !pins_verify::verify() {
        STATE.why.set(CText::of(c"pins"));
        return false;
    }
    if !c_api::install() {
        return false;
    }
    STATE.armed.set(1);
    STATE.why.set(CText::of(c"armed"));
    true
}
