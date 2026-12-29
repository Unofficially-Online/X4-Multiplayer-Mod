//! gate.ui_reload_hold() (C's uirh_arm): after gate.pilot_stock, before the first tick.
use x4::data::{ui, universe};
use x4::{CText, image, require};

use super::branch_swap::{original, patched, swap};
use super::c_api;
use super::state::STATE;

/// The scripts start again while the save loads: X4 has made its menus for this game, so the hold goes in now.
/// X4 carries out a reload in the common wait otherwise, before the first pass (C's uirh_wait).
fn wait() -> bool {
    if STATE.patched.get() != 0 || c_api::load_asked() == 0 {
        return true;
    }
    if !swap(original(), patched()) {
        STATE.why.set(CText::of(c"reload_hold_install"));
        return false;
    }
    STATE.patched.set(1);
    c_api::test_pass(0);
    true
}

/// Armed once (a rerun: see wait). Refused with `why` after the first tick, without stock piloting, or when the
/// frame update's block is not X4's; then the site and flag are the image's and the counts start from zero.
pub fn arm() -> bool {
    if STATE.armed.get() != 0 {
        return wait();
    }
    if c_api::stats_issued() != 0 {
        STATE.why.set(CText::of(c"reload_hold_after_first_tick"));
        return false;
    }
    if c_api::native_stock() == 0 {
        STATE.why.set(CText::of(c"reload_hold_without_stock"));
        return false;
    }
    if !require::pin_ok(&universe::proposed::pin::FRAME_UPDATE_RELOAD_BLOCK) {
        STATE.why.set(CText::of(c"reload_hold_pins"));
        return false;
    }
    STATE.site.set(image::address(universe::proposed::site::FRAME_UPDATE_RELOAD_BRANCH.rva));
    STATE.flag.set(image::address(ui::global::RELOAD_REQUESTED.rva));
    STATE.patched.set(0);
    STATE.held.set(0);
    STATE.first_tick.set(0);
    STATE.passes.set(0);
    STATE.why.set(CText::of(c"-"));
    STATE.leave.set(0);
    STATE.dropped.set(0);
    STATE.dropped_since.set(0);
    c_api::test_read();
    STATE.armed.set(1);
    true
}
