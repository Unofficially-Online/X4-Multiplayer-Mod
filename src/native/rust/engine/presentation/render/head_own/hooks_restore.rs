//! X4's bytes back at the stop: the drop's entry, then the maker's; the module off.
use x4::patch;

use super::c_api;
use super::pins_verify::{DROP_ENTRY, MAKE_ENTRY};
use super::state::STATE;
use super::types::MODE_OFF;

/// Both entries' five bytes back where ours still stand, the drop first; off (hown_restore).
pub fn restore() {
    let base = c_api::image_base();
    super::speed_blur::restore(base);
    super::camera_owner::restore(base);
    super::own_look::restore();
    super::teleport_view::restore(base);
    if STATE.installed.is_set()
        && !STATE.judge_installed.is_set()
        && !STATE.blur_installed.is_set()
        && !STATE.tele_installed.is_set()
        && patch::swap_block(base, DROP_ENTRY, &STATE.drop_patched.get(), &c_api::drop_head())
        && patch::swap_block(base, MAKE_ENTRY, &STATE.make_patched.get(), &c_api::make_head())
    {
        STATE.installed.set(false);
    }
    STATE.mode.set(MODE_OFF);
}
